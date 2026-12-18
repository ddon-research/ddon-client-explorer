//! View-only sprite PNG cutting from a screen's resolved texture atlases.

use super::{GuiDocument, GuiError, InitParamDoc, KeyedParamDoc, ObjectDoc, ParamValueDoc};
use crate::texture::encode_png;
use ddon_client::gui_scene::TextureSource;
use image::RgbaImage;
use image::imageops::{crop_imm, flip_horizontal_in_place, flip_vertical_in_place};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// One sprite cropped from a screen's texture atlas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpriteEntry {
    /// Output PNG file name under `sprites/`.
    pub file: String,
    /// `TEXTURE` record id.
    pub texture_id: u32,
    /// Texture record name or path stem.
    pub texture: String,
    /// Source object id.
    pub object_id: u32,
    /// Source object name.
    pub object: String,
    /// Source `[l, t, r, b]` rectangle in atlas pixels.
    pub rect: [f32; 4],
    /// Cropped PNG dimensions `[width, height]`.
    pub size: [u32; 2],
    /// Encoded PNG bytes (not serialized into the sidecar JSON).
    #[serde(skip)]
    pub png: Vec<u8>,
}

/// Output of [`cut_sprites`]: view-only sprite PNGs and their sidecar metadata.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpritesReport {
    /// Reminder that sprite PNGs are view-only and ignored by `gui import`.
    pub note: String,
    /// Cut sprite entries.
    pub sprites: Vec<SpriteEntry>,
    /// Objects/rectangles skipped because the texture atlas was unavailable or empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<String>,
}

/// Cuts referenced `mTextureRect` sprites from `images` for every textured object in `doc`.
///
/// # Errors
///
/// Returns [`GuiError::SpriteEncode`] if PNG encoding fails.
pub fn cut_sprites(
    doc: &GuiDocument,
    images: &BTreeMap<TextureSource, RgbaImage>,
) -> Result<SpritesReport, GuiError> {
    let tex_names: BTreeMap<u32, String> = doc
        .resources
        .textures
        .iter()
        .map(|tex| {
            let label = tex
                .name
                .as_ref()
                .map(|t| String::from_utf8_lossy(t.as_bytes()).into_owned())
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    tex.path.as_ref().and_then(|t| {
                        let s = String::from_utf8_lossy(t.as_bytes());
                        Path::new(s.as_ref())
                            .file_stem()
                            .map(|stem| stem.to_string_lossy().into_owned())
                    })
                })
                .unwrap_or_else(|| format!("tex_{}", tex.id));
            (tex.id, label)
        })
        .collect();

    let mut used_names = BTreeSet::new();
    let mut sprites = Vec::new();
    let mut skipped = Vec::new();

    for anim in &doc.animations {
        let mut stack: Vec<&ObjectDoc> =
            anim.objects.iter().chain(&anim.unlinked_objects).collect();
        while let Some(obj) = stack.pop() {
            for child in obj.children.iter().rev() {
                stack.push(child);
            }
            collect_object_sprites(
                obj,
                &tex_names,
                images,
                &mut used_names,
                &mut sprites,
                &mut skipped,
            )?;
        }
    }

    Ok(SpritesReport {
        note: "View-only sprite PNGs cut from referenced texture atlases; gui import ignores these files."
            .to_owned(),
        sprites,
        skipped,
    })
}

fn collect_object_sprites(
    obj: &ObjectDoc,
    tex_names: &BTreeMap<u32, String>,
    images: &BTreeMap<TextureSource, RgbaImage>,
    used_names: &mut BTreeSet<String>,
    sprites: &mut Vec<SpriteEntry>,
    skipped: &mut Vec<String>,
) -> Result<(), GuiError> {
    let obj_name = obj
        .name
        .as_ref()
        .map(|t| String::from_utf8_lossy(t.as_bytes()).into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("obj_{}", obj.id));

    let init_tex = find_init_int(&obj.init_params, "Texture");
    let mut rects: Vec<(Option<i64>, [f32; 4])> = Vec::new();

    if let Some(rect) = find_init_rect(&obj.init_params) {
        rects.push((init_tex, rect));
    }
    for seq in &obj.sequences {
        let seq_tex = find_init_int(&seq.init_params, "Texture").or(init_tex);
        if let Some(rect) = find_init_rect(&seq.init_params) {
            rects.push((seq_tex, rect));
        }
        let keyed_tex = find_keyed_int(&seq.params, "Texture").or(seq_tex);
        for rect in find_keyed_rects(&seq.params) {
            rects.push((keyed_tex, rect));
        }
    }

    let mut seen_for_obj = BTreeSet::new();
    for (tex_opt, rect) in rects {
        let Some(tex_id_signed) = tex_opt else {
            continue;
        };
        let Ok(tex_id) = u32::try_from(tex_id_signed) else {
            continue;
        };
        let key = (tex_id, rect.map(f32::to_bits));
        if !seen_for_obj.insert(key) {
            continue;
        }
        let tex_name = tex_names
            .get(&tex_id)
            .cloned()
            .unwrap_or_else(|| format!("tex_{tex_id}"));
        let Some(atlas) = images.get(&TextureSource::Screen { id: tex_id }) else {
            skipped.push(format!(
                "{obj_name}: texture {tex_id} ({tex_name}) has no image"
            ));
            continue;
        };
        let Some(cropped) = crop_rect(atlas, rect) else {
            skipped.push(format!(
                "{obj_name}: empty rect {rect:?} in texture {tex_name}"
            ));
            continue;
        };
        let file = unique_filename(&tex_name, &obj_name, used_names);
        let size = [cropped.width(), cropped.height()];
        let png = encode_png(&cropped).map_err(|why| GuiError::SpriteEncode {
            name: file.clone(),
            why: why.to_string(),
        })?;
        sprites.push(SpriteEntry {
            file,
            texture_id: tex_id,
            texture: tex_name,
            object_id: obj.id,
            object: obj_name.clone(),
            rect,
            size,
            png,
        });
    }
    Ok(())
}

fn find_init_int(params: &[InitParamDoc], name: &str) -> Option<i64> {
    params.iter().rev().find_map(|p| {
        if p.name
            .as_ref()
            .is_some_and(|t| t.as_bytes() == name.as_bytes())
            && let ParamValueDoc::Int(v) = p.value
        {
            Some(v)
        } else {
            None
        }
    })
}

fn find_keyed_int(params: &[KeyedParamDoc], name: &str) -> Option<i64> {
    params.iter().rev().find_map(|p| {
        if p.name
            .as_ref()
            .is_some_and(|t| t.as_bytes() == name.as_bytes())
            && let Some(ParamValueDoc::Int(v)) = p.keys.first().and_then(|k| k.value.as_ref())
        {
            Some(*v)
        } else {
            None
        }
    })
}

fn find_init_rect(params: &[InitParamDoc]) -> Option<[f32; 4]> {
    params.iter().rev().find_map(|p| {
        if p.name
            .as_ref()
            .is_some_and(|t| t.as_bytes() == b"mTextureRect")
            && let ParamValueDoc::Vector(v) = p.value
        {
            Some(v.map(|f| f.0))
        } else {
            None
        }
    })
}

fn find_keyed_rects(params: &[KeyedParamDoc]) -> Vec<[f32; 4]> {
    let mut rects = Vec::new();
    for p in params {
        if p.name
            .as_ref()
            .is_some_and(|t| t.as_bytes() == b"mTextureRect")
        {
            for key in &p.keys {
                if let Some(ParamValueDoc::Vector(v)) = key.value {
                    rects.push(v.map(|f| f.0));
                }
            }
        }
    }
    rects
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "clamped non-negative coordinates inside atlas bounds"
)]
fn crop_rect(atlas: &RgbaImage, [left, top, right, bottom]: [f32; 4]) -> Option<RgbaImage> {
    if !left.is_finite() || !top.is_finite() || !right.is_finite() || !bottom.is_finite() {
        return None;
    }
    let width = atlas.width() as f32;
    let height = atlas.height() as f32;
    let x0 = left.min(right).round().clamp(0.0, width) as u32;
    let x1 = left.max(right).round().clamp(0.0, width) as u32;
    let y0 = top.min(bottom).round().clamp(0.0, height) as u32;
    let y1 = top.max(bottom).round().clamp(0.0, height) as u32;
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let mut cropped = crop_imm(atlas, x0, y0, x1 - x0, y1 - y0).to_image();
    if right < left {
        flip_horizontal_in_place(&mut cropped);
    }
    if bottom < top {
        flip_vertical_in_place(&mut cropped);
    }
    Some(cropped)
}

fn sanitize_component(raw: &str) -> String {
    let out: String = raw
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0' => '_',
            _ if c.is_control() => '_',
            _ => c,
        })
        .collect();
    if out.is_empty() {
        "unnamed".to_owned()
    } else {
        out
    }
}

fn unique_filename(texture: &str, object: &str, used: &mut BTreeSet<String>) -> String {
    let base = format!(
        "{}_{}",
        sanitize_component(texture),
        sanitize_component(object)
    );
    let candidate = format!("{base}.png");
    if used.insert(candidate.clone()) {
        return candidate;
    }
    for n in 2u32.. {
        let numbered = format!("{base}_{n}.png");
        if used.insert(numbered.clone()) {
            return numbered;
        }
    }
    candidate
}
