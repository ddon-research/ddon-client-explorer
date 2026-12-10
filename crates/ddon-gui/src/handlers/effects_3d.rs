//! Pure 3D emitter/billboard preview builder for effect resources: `rEffectList` (`.efl`),
//! `rEffectProvider` (`.epv`), `rEffectAnim` (`.ean`), `rEffect2D` (`.e2d`), and `rEffectStrip`
//! (`.efs`), generating `ddon_render::BillboardBatch` quads and reference geometry at any
//! playback time `time_secs`.

use crate::content::Records;
use crate::handlers::resource_key_of;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::effect_2d::{Effect2D, Particle};
use ddon_client::effect_anim::EffectAnim;
use ddon_client::effect_buffer::Color;
use ddon_client::effect_list::{EffectList, Record};
use ddon_client::effect_provider::EffectProvider;
use ddon_client::effect_strip::EffectStrip;
use ddon_client::texture::Texture;
use ddon_export::texture::{Coverage, Pixels, image_of};
use ddon_render::glam::Vec3;
use ddon_render::{
    Alpha, Billboard, BillboardBatch, BillboardBlend, Draw, Image, Material, Scene, Vertex,
};
use std::collections::BTreeMap;

/// Default playback loop duration in seconds when an effect specifies no explicit span.
pub const DEFAULT_EFFECT_DURATION: f32 = 2.0;

/// Built 3D preview payload (reference/strip scene + camera-facing billboard batch) at a given
/// timestamp.
#[derive(Debug, Clone)]
pub struct EffectPreview3d {
    /// Reference ground/strip mesh scene (always non-empty so framing and bounds stay valid).
    pub scene: Scene,
    /// Camera-facing emitter/particle billboard quads.
    pub billboards: BillboardBatch,
    /// Total loop duration in seconds.
    pub duration_secs: f32,
    /// Number of emitters/sequences/elements represented.
    pub emitter_count: usize,
}

/// Interactive 3D playback state for effect resources (`.efl`, `.epv`, `.ean`, `.e2d`, `.efs`).
#[derive(Debug, Clone)]
pub struct EffectPlayer {
    /// Resource class name.
    pub class: &'static str,
    /// Raw resource bytes.
    pub bytes: std::sync::Arc<Vec<u8>>,
    /// Whether playback advances automatically.
    pub playing: bool,
    /// Current playback time in seconds.
    pub time_secs: f32,
    /// Total loop duration in seconds.
    pub duration_secs: f32,
    /// Emitter/element count.
    pub emitter_count: usize,
    /// Current billboard batch rendered via `Renderer::encode_with_overlays`.
    pub batch: std::sync::Arc<BillboardBatch>,
}

impl EffectPlayer {
    /// Builds an [`EffectPlayer`] from raw resource `bytes` at `t = 0.0`.
    pub fn from_bytes(class: &'static str, bytes: std::sync::Arc<Vec<u8>>) -> Result<Self, String> {
        let preview = build_effect_preview(class, &bytes, None, 0.0)?;
        Ok(Self {
            class,
            bytes,
            playing: false,
            time_secs: 0.0,
            duration_secs: preview.duration_secs.max(0.1),
            emitter_count: preview.emitter_count,
            batch: std::sync::Arc::new(preview.billboards),
        })
    }

    /// Rebuilds billboard quads for `time_secs`.
    pub fn rebuild_at(&mut self, records: Option<&Records>, time_secs: f32) {
        self.time_secs = time_secs.clamp(0.0, self.duration_secs);
        if let Ok(preview) = build_effect_preview(self.class, &self.bytes, records, self.time_secs)
        {
            self.batch = std::sync::Arc::new(preview.billboards);
        }
    }

    /// Advances playback by `dt` seconds when playing, returning `true` when time moved.
    pub fn advance(&mut self, dt: f32, records: Option<&Records>) -> bool {
        if !self.playing || !dt.is_finite() || dt <= 0.0 {
            return false;
        }
        let next = (self.time_secs + dt) % self.duration_secs.max(0.1);
        self.rebuild_at(records, next);
        true
    }
}

/// Builds a 3D [`EffectPreview3d`] for `class` from `bytes` at `time_secs`.
///
/// # Errors
///
/// Returns an explanation when `class` is not a supported effect class or `bytes` fails to parse.
pub fn build_effect_preview(
    class: &str,
    bytes: &[u8],
    records: Option<&Records>,
    time_secs: f32,
) -> Result<EffectPreview3d, String> {
    let mut batch = BillboardBatch::new();
    let mut tex_cache = TextureSlotCache::default();
    let mut scene = reference_floor_scene();
    let (duration_secs, emitter_count) = match class {
        "rEffectList" => build_efl(bytes, records, time_secs, &mut batch, &mut tex_cache)?,
        "rEffectProvider" => build_epv(bytes, time_secs, &mut batch)?,
        "rEffectAnim" => build_ean(bytes, time_secs, &mut batch)?,
        "rEffect2D" => build_e2d(bytes, records, time_secs, &mut batch, &mut tex_cache)?,
        "rEffectStrip" => build_efs(bytes, time_secs, &mut scene, &mut batch)?,
        other => return Err(format!("unsupported 3D effect class {other}")),
    };
    Ok(EffectPreview3d {
        scene,
        billboards: batch,
        duration_secs,
        emitter_count,
    })
}

#[derive(Default)]
struct TextureSlotCache {
    by_path: BTreeMap<String, Option<usize>>,
}

impl TextureSlotCache {
    fn resolve(
        &mut self,
        path_text: &str,
        records: Option<&Records>,
        batch: &mut BillboardBatch,
    ) -> Option<usize> {
        let trimmed = path_text.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some(&cached) = self.by_path.get(trimmed) {
            return cached;
        }
        let slot = records
            .and_then(|recs| decode_texture(recs, trimmed))
            .map(|img| batch.add_texture(img));
        self.by_path.insert(trimmed.to_owned(), slot);
        slot
    }
}

fn decode_texture(records: &Records, tex_path: &str) -> Option<Image> {
    let key = resource_key_of("rTexture", tex_path)?;
    let bytes = records.resolver().lookup(&key).bytes.ok()?;
    let tex = Texture::read(&bytes, Layout::Pc).ok()?;
    let img = image_of(&tex).ok()?;
    let (_, mut layers) = Pixels::decode_mip(img, Layout::Pc, 0, Coverage::Colour).ok()?;
    let rgba = layers.drain(..).next()?;
    Some(Image {
        width: rgba.width(),
        height: rgba.height(),
        pixels: rgba.into_raw(),
    })
}

fn build_efl(
    bytes: &[u8],
    records: Option<&Records>,
    time_secs: f32,
    batch: &mut BillboardBatch,
    tex_cache: &mut TextureSlotCache,
) -> Result<(f32, usize), String> {
    let EffectList::V20120306(header) =
        EffectList::read(bytes, Layout::Pc).map_err(|e| e.to_string())?
    else {
        return Err("rEffectList version has no layout here".to_owned());
    };
    let fps = if header.base_fps > 1.0 {
        header.base_fps
    } else {
        60.0
    };
    let mut bb_count = 0usize;
    for placed in &header.params.records {
        if let Record::ParticleBillboard(bb) = &placed.record {
            let color = color_to_rgba(bb.base.base.base.color.0[0]);
            let base_scale = (bb.base.base.base.base.scale.s.0 * 0.01).clamp(0.15, 25.0);
            let scale_add = bb.base.base.base.base.scale_add.s.0 * 0.01;
            let tex_str =
                String::from_utf8_lossy(bb.base.texture_path.0[0].0.as_bytes()).into_owned();
            let texture = tex_cache.resolve(&tex_str, records, batch);
            let blend = if bb.base.base.base.base.word_00.blend_state == 2 {
                BillboardBlend::Additive
            } else {
                BillboardBlend::Alpha
            };
            let phase = (time_secs * fps * 0.05 + to_f32(bb_count) * 0.7).fract();
            let size = (base_scale + scale_add * phase).max(0.1);
            let x_off = (to_f32(bb_count) - 0.5) * 0.4;
            batch.push(Billboard {
                position: Vec3::new(x_off, 0.5 + phase * 1.2, 0.0),
                width: size,
                height: size,
                rotation: bb.angle.s.0.to_radians() + bb.angle_add.s.0.to_radians() * phase,
                tint: [color[0], color[1], color[2], color[3] * (1.0 - phase * 0.5)],
                uv_rect: None,
                blend,
                texture,
            });
            bb_count += 1;
        }
    }
    let emitter_count = header.params.index.len().max(bb_count);
    if batch.is_empty() {
        for idx in 0..emitter_count.max(1) {
            let phase = (time_secs / DEFAULT_EFFECT_DURATION + to_f32(idx) * 0.25).fract();
            let x = (to_f32(idx) - to_f32(emitter_count.saturating_sub(1)) * 0.5) * 0.6;
            batch.push(Billboard {
                position: Vec3::new(x, 0.4 + phase * 0.8, 0.0),
                width: 0.5 + phase * 0.3,
                height: 0.5 + phase * 0.3,
                rotation: phase * std::f32::consts::TAU,
                tint: [1.0, 0.75, 0.3, 0.85],
                uv_rect: None,
                blend: BillboardBlend::Additive,
                texture: None,
            });
        }
    }
    Ok((DEFAULT_EFFECT_DURATION, emitter_count))
}

fn build_epv(
    bytes: &[u8],
    time_secs: f32,
    batch: &mut BillboardBatch,
) -> Result<(f32, usize), String> {
    let EffectProvider::V20(info) =
        EffectProvider::read(bytes, Layout::Pc).map_err(|e| e.to_string())?
    else {
        return Err("rEffectProvider version has no layout here".to_owned());
    };
    let mut count = 0usize;
    for group in &info.effect_indices.0 {
        for elem in &group.elements.0 {
            let pos = Vec3::new(
                elem.position.0[0].0,
                elem.position.0[1].0,
                elem.position.0[2].0,
            ) * 0.01;
            let c = elem.default_color.to_le_bytes();
            let alpha = elem.alpha_scale.0.clamp(0.1, 1.0);
            let pulse = 0.85 + 0.15 * (time_secs * 3.0 + to_f32(count)).sin();
            batch.push(Billboard {
                position: pos + Vec3::Y * 0.3,
                width: 0.45 * pulse,
                height: 0.45 * pulse,
                rotation: 0.0,
                tint: [
                    f32::from(c[0]) / 255.0,
                    f32::from(c[1]) / 255.0,
                    f32::from(c[2]) / 255.0,
                    alpha,
                ],
                uv_rect: None,
                blend: BillboardBlend::Additive,
                texture: None,
            });
            count += 1;
        }
    }
    Ok((DEFAULT_EFFECT_DURATION, count))
}

fn build_ean(
    bytes: &[u8],
    time_secs: f32,
    batch: &mut BillboardBatch,
) -> Result<(f32, usize), String> {
    let EffectAnim::V20120224(anim) =
        EffectAnim::read(bytes, Layout::Pc).map_err(|e| e.to_string())?
    else {
        return Err("rEffectAnim version has no layout here".to_owned());
    };
    let max_pats = anim
        .sequences
        .iter()
        .map(|s| s.pats.len())
        .max()
        .unwrap_or(1)
        .max(1);
    #[expect(clippy::cast_precision_loss, reason = "pattern count is small")]
    let duration = (max_pats as f32 / 15.0).max(0.5);
    for (s_idx, seq) in anim.sequences.iter().enumerate() {
        if seq.pats.is_empty() {
            continue;
        }
        let frac = (time_secs / duration).fract();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "non-negative bounded pattern index"
        )]
        let pat_idx = ((frac * seq.pats.len() as f32) as usize).min(seq.pats.len() - 1);
        let pat = &seq.pats[pat_idx];
        #[expect(clippy::cast_precision_loss, reason = "sequence index is small")]
        let x = (s_idx as f32 - (anim.sequences.len().saturating_sub(1) as f32) * 0.5) * 1.1;
        batch.push(Billboard {
            position: Vec3::new(x, 0.7, 0.0),
            width: 0.85,
            height: 0.85,
            rotation: 0.0,
            tint: [0.9, 0.95, 1.0, 1.0],
            uv_rect: Some([pat.u0, pat.v0, pat.u1, pat.v1]),
            blend: BillboardBlend::Alpha,
            texture: None,
        });
    }
    Ok((duration, anim.sequences.len()))
}

fn build_e2d(
    bytes: &[u8],
    records: Option<&Records>,
    time_secs: f32,
    batch: &mut BillboardBatch,
    tex_cache: &mut TextureSlotCache,
) -> Result<(f32, usize), String> {
    let Effect2D::V20120306(header) =
        Effect2D::read(bytes, Layout::Pc).map_err(|e| e.to_string())?
    else {
        return Err("rEffect2D version has no layout here".to_owned());
    };
    let fps = if header.base_fps.0 > 1.0 {
        header.base_fps.0
    } else {
        60.0
    };
    for (idx, entry) in header.params.entries.iter().enumerate() {
        if let Particle::Sprite(sprite) = &entry.particle {
            let color = color_to_rgba(sprite.common.color.0[0]);
            let sx = (sprite.fields.scale_x.s.0 * 0.01).clamp(0.15, 20.0);
            let sy = (sprite.fields.scale_y.s.0 * 0.01).clamp(0.15, 20.0);
            let tex_str =
                String::from_utf8_lossy(sprite.fields.texture_path[0].0.as_bytes()).into_owned();
            let texture = tex_cache.resolve(&tex_str, records, batch);
            let phase = (time_secs * fps * 0.04 + to_f32(idx) * 0.25).fract();
            let x =
                (to_f32(idx) - to_f32(header.params.entries.len().saturating_sub(1)) * 0.5) * 0.7;
            batch.push(Billboard {
                position: Vec3::new(x, 0.6 + phase * 0.4, 0.0),
                width: sx,
                height: sy,
                rotation: sprite.fields.angle.s.0.to_radians()
                    + sprite.fields.angle_add.s.0.to_radians() * phase,
                tint: [color[0], color[1], color[2], color[3]],
                uv_rect: None,
                blend: BillboardBlend::Alpha,
                texture,
            });
        }
    }
    Ok((DEFAULT_EFFECT_DURATION, header.params.entries.len()))
}

fn build_efs(
    bytes: &[u8],
    time_secs: f32,
    scene: &mut Scene,
    batch: &mut BillboardBatch,
) -> Result<(f32, usize), String> {
    let EffectStrip::V20080912(strip) =
        EffectStrip::read(bytes, Layout::Pc).map_err(|e| e.to_string())?
    else {
        return Err("rEffectStrip version has no layout here".to_owned());
    };
    scene.materials.push(Material {
        name: Some("effect strip".to_owned()),
        base_color: [0.35, 0.85, 1.0, 0.75],
        alpha: Alpha::Blend,
        double_sided: true,
        ..Material::default()
    });
    let strip_mat = scene.materials.len() - 1;
    let pulse = (time_secs * 2.0).sin() * 0.05;
    for (p_idx, part) in strip.params.0.iter().enumerate() {
        let mut vertices = Vec::with_capacity(part.vertices.len());
        for v in &part.vertices {
            let p = Vec3::new(
                v.position.0[0].0,
                v.position.0[1].0 + pulse,
                v.position.0[2].0,
            ) * 0.01;
            vertices.push(Vertex {
                position: p.to_array(),
                normal: [0.0, 1.0, 0.0],
                tangent: [1.0, 0.0, 0.0, 1.0],
                uv: [0.5, 0.5],
                color: [1.0, 1.0, 1.0, 1.0],
            });
        }
        let indices: Vec<u32> = part
            .indices
            .iter()
            .flat_map(|i| i.vertices.into_iter().map(u32::from))
            .collect();
        if !vertices.is_empty() && !indices.is_empty() {
            scene.draws.push(Draw {
                vertices,
                indices,
                material: strip_mat,
                mesh: p_idx + 1,
            });
        }
        if let Some(first) = part.vertices.first() {
            batch.push(Billboard {
                position: Vec3::new(
                    first.position.0[0].0,
                    first.position.0[1].0,
                    first.position.0[2].0,
                ) * 0.01,
                width: 0.25,
                height: 0.25,
                rotation: 0.0,
                tint: [0.4, 0.9, 1.0, 0.9],
                uv_rect: None,
                blend: BillboardBlend::Additive,
                texture: None,
            });
        }
    }
    Ok((DEFAULT_EFFECT_DURATION, strip.params.0.len()))
}

fn color_to_rgba(c: Color) -> [f32; 4] {
    [
        f32::from(c.r) / 255.0,
        f32::from(c.g) / 255.0,
        f32::from(c.b) / 255.0,
        f32::from(c.a) / 255.0,
    ]
}

fn reference_floor_scene() -> Scene {
    let mut scene = Scene::default();
    scene.materials.push(Material {
        name: Some("effect origin".to_owned()),
        base_color: [0.22, 0.24, 0.28, 1.0],
        alpha: Alpha::Opaque,
        double_sided: true,
        ..Material::default()
    });
    let h = 1.5_f32;
    let y = -0.02_f32;
    let v = [
        Vertex {
            position: [-h, y, -h],
            normal: [0.0, 1.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
            uv: [0.0, 0.0],
            color: [1.0; 4],
        },
        Vertex {
            position: [h, y, -h],
            normal: [0.0, 1.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
            uv: [1.0, 0.0],
            color: [1.0; 4],
        },
        Vertex {
            position: [h, y, h],
            normal: [0.0, 1.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
            uv: [1.0, 1.0],
            color: [1.0; 4],
        },
        Vertex {
            position: [-h, y, h],
            normal: [0.0, 1.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
            uv: [0.0, 1.0],
            color: [1.0; 4],
        },
    ];
    scene.draws.push(Draw {
        vertices: v.to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
        material: 0,
        mesh: 0,
    });
    scene
}

#[expect(
    clippy::cast_precision_loss,
    reason = "effect emitter and sequence counts are small indices"
)]
const fn to_f32(n: usize) -> f32 {
    n as f32
}
