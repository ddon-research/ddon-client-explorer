//! 3D preview mesh builders for NPC looks, enemy montages, and equipment models.

use super::domains::equipment;
use crate::content::{Records, Selected};
use crate::model3d::{self, Kind as MeshKind, Mesh};
use crate::state::LOOSE;
use crate::tree::Tree;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::dti::ResPathId;
use ddon_client::model::ModelFile;
use ddon_client::montage::color::ItemColor;
use ddon_client::montage::{ModelMontage, Montage};
use ddon_client::shader::Effect;
use ddon_export::model::resolved::{self, Lookups};
use ddon_export::model::{Applied, Colors, Container, ViewerExported};
use ddon_export::texture::{BcFormat, GpuTexture, decode_bc_to_rgba8};
use ddon_export::{enemy, npc};
use ddon_render::{CompressedFormat, CompressedImage, DecodedImage, Image, Input, Scene};
use std::sync::Arc;

/// Builds the 3D preview mesh for an `rModel` entry in `tree`.
pub(crate) fn build_entry_mesh(
    records: &Records,
    tree: &Tree,
    entry_idx: usize,
) -> Result<Mesh, String> {
    let entry = tree
        .entries
        .get(entry_idx)
        .ok_or_else(|| "model entry missing from tree".to_owned())?
        .clone();
    let archive = entry.archive.map_or_else(
        || LOOSE.to_owned(),
        |a| tree.archives.get(a).cloned().unwrap_or_default(),
    );
    let bytes = records.read_held(&entry.held).map(Arc::new);
    let selected = Selected {
        entry,
        archive,
        bytes,
    };
    model3d::of(&selected, records).ok_or_else(|| "entry is not a 3D model".to_owned())?
}

/// Builds the 3D preview mesh for an equipment `rModel` entry in `tree`, applying `item_id`'s
/// `color_no` and `model_parts` from `rItemList` when a montage is present.
///
/// # Errors
///
/// Returns an explanation if the model entry is missing, fails to read, or fails to export.
pub fn build_equip_mesh(
    records: &Records,
    tree: &Tree,
    effect: Option<&Effect>,
    item_id: u32,
    entry_idx: usize,
) -> Result<Mesh, String> {
    let entry = tree
        .entries
        .get(entry_idx)
        .ok_or_else(|| "model entry missing from tree".to_owned())?
        .clone();
    let archive = entry.archive.map_or_else(
        || LOOSE.to_owned(),
        |a| tree.archives.get(a).cloned().unwrap_or_default(),
    );
    let bytes = records.read_held(&entry.held)?;
    let mut model = match ModelFile::read(&bytes, Layout::Pc) {
        Ok(ModelFile::V210(model)) => model,
        Ok(ModelFile::Unknown { version, .. }) => {
            return Err(format!("model version {version} has no layout here"));
        }
        Err(error) => return Err(error.to_string()),
    };
    let (equip, entries) = equipment::model_entries_with_montages(records, tree, item_id);
    let montage_id = entries
        .iter()
        .find(|e| e.entry_idx == entry_idx)
        .and_then(|e| e.montage_id);
    let montage = resolve_equip_montage(
        records,
        &entry.path,
        entry.archive.map(|_| archive.as_str()),
        montage_id,
    );
    if let (Some(equip), Some(montage)) = (&equip, &montage)
        && let Ok(visible) = montage.visible(u32::from(equip.model_parts))
    {
        for primitive in &mut model.primitives {
            if visible.0.get(&primitive.parts_no) == Some(&false) {
                primitive.disp = false;
            }
        }
    }
    let own_effect = match effect {
        Some(_) => None,
        None => Some(model3d::effect(records)?),
    };
    let effect_ref = effect
        .or(own_effect.as_ref())
        .ok_or_else(|| "no effect file: the client holds no shader package".to_owned())?;
    let resolver = records.resolver_for(entry.archive.map(|_| archive.as_str()));
    let lookups = Lookups {
        resolver: &resolver,
        path: &entry.path,
        layout: Layout::Pc,
        effect: effect_ref,
    };
    let colors = equip.zip(montage.as_ref()).map(|(eq, mtg)| Colors {
        montage: mtg,
        item: ItemColor {
            model_parts: u32::from(eq.model_parts),
            color_no: i32::from(eq.color_no),
        },
    });
    let applied = Applied {
        colors: colors.as_ref(),
        edit: None,
        set: &[],
    };
    let stem = entry.path.rsplit('\\').next().unwrap_or(&entry.path);
    let exported = resolved::export_viewer(&lookups, &model, &applied, Container::Glb, stem, None)
        .map_err(|error| error.0)?;
    let mut scene = read_viewer_scene(&exported)?;
    crate::handlers::shader_diag::attach_native_shaders(&mut scene, &exported.document, records);
    let triangles: usize = scene.draws.iter().map(|draw| draw.indices.len() / 3).sum();
    let suffix = equip.map_or_else(String::new, |eq| {
        format!(" (parts {}, color {})", eq.model_parts, eq.color_no)
    });
    let summary = format!(
        "{stem}{suffix}: {} primitives, {triangles} triangles, {} materials, {} images",
        scene.draws.len(),
        scene.materials.len(),
        scene.images.len()
    );
    scene_to_mesh(scene, summary)
}

fn resolve_equip_montage(
    records: &Records,
    model_path: &str,
    own_archive: Option<&str>,
    montage_id: Option<u64>,
) -> Option<Montage> {
    let bytes = if let Some(id) = montage_id {
        let holders = records.index.holders_of_key(ResPathId(id));
        let holder = own_archive
            .and_then(|own| {
                holders.iter().find(|h| {
                    records
                        .index
                        .archive_of(h)
                        .replace('\\', "/")
                        .eq_ignore_ascii_case(&own.replace('\\', "/"))
                })
            })
            .or_else(|| holders.first())?;
        records.read(holder).ok()?
    } else {
        let key = ResourceKey::of_class(ModelMontage::CLASS, model_path)?;
        records.resolver_for(own_archive).lookup(&key).bytes.ok()?
    };
    match ModelMontage::read(&bytes, Layout::Pc).ok()? {
        ModelMontage::V10(montage) => Some(montage),
        ModelMontage::Unknown { .. } => None,
    }
}

fn read_viewer_scene(exported: &ViewerExported) -> Result<Scene, String> {
    let no_external = |uri: &str| Err(format!("{uri}: unexpected external buffer"));
    let decode_image =
        |uri: Option<&str>, embedded: Option<&[u8]>| -> Result<DecodedImage, String> {
            if let Some(uri) = uri {
                if let Some(gpu) = exported.textures.get(uri) {
                    return Ok(gpu_to_decoded(gpu));
                }
                if let Some((_, png)) = exported.images.iter().find(|(n, _)| n == uri) {
                    return decode_png(png).map(DecodedImage::Rgba8);
                }
                return Err(format!("{uri}: the export wrote no such image"));
            }
            if let Some(bytes) = embedded {
                return decode_png(bytes).map(DecodedImage::Rgba8);
            }
            Err("image has neither URI nor buffer view".to_owned())
        };
    Scene::read_decoded(&exported.document, &no_external, &decode_image)
        .map_err(|error| error.to_string())
}

fn gpu_to_decoded(gpu: &GpuTexture) -> DecodedImage {
    match gpu {
        GpuTexture::Compressed {
            width,
            height,
            format,
            srgb,
            mips,
        } => {
            let (w, h, fmt) = (*width, *height, *format);
            let comp_fmt = match (fmt, *srgb) {
                (BcFormat::Bc1, false) => CompressedFormat::Bc1Unorm,
                (BcFormat::Bc1, true) => CompressedFormat::Bc1UnormSrgb,
                (BcFormat::Bc2, false) => CompressedFormat::Bc2Unorm,
                (BcFormat::Bc2, true) => CompressedFormat::Bc2UnormSrgb,
                (BcFormat::Bc3, false) => CompressedFormat::Bc3Unorm,
                (BcFormat::Bc3, true) => CompressedFormat::Bc3UnormSrgb,
                (BcFormat::Bc4, _) => CompressedFormat::Bc4Unorm,
                (BcFormat::Bc5Unorm, _) => CompressedFormat::Bc5Unorm,
                (BcFormat::Bc5Snorm, _) => CompressedFormat::Bc5Snorm,
                (BcFormat::Bc7, false) => CompressedFormat::Bc7Unorm,
                (BcFormat::Bc7, true) => CompressedFormat::Bc7UnormSrgb,
            };
            let mip0 = mips.first().cloned().unwrap_or_default();
            let fallback = Arc::new(move || {
                let pixels = decode_bc_to_rgba8(w, h, fmt, &mip0).map_err(|e| e.to_string())?;
                Ok(Image {
                    width: w,
                    height: h,
                    pixels,
                })
            });
            DecodedImage::Compressed(CompressedImage {
                width: w,
                height: h,
                format: comp_fmt,
                mips: mips.clone(),
                fallback: Some(fallback),
            })
        }
        GpuTexture::Rgba8 {
            width,
            height,
            pixels,
            ..
        } => DecodedImage::Rgba8(Image {
            width: *width,
            height: *height,
            pixels: pixels.clone(),
        }),
    }
}

/// Builds the combined 3D preview mesh for NPC `id` with look `look`.
///
/// # Errors
///
/// Returns an explanation if the NPC look is absent or fails to export or decode.
pub fn build_npc_mesh(records: &Records, id: u32, look: u32) -> Result<Mesh, String> {
    let effect = model3d::effect(records)?;
    let source = npc::Source {
        index: &records.index,
        source: records.source.as_ref(),
        cipher: &records.cipher,
        effect: &effect,
        layout: Layout::Pc,
    };
    let exported = npc::export(&source, id, look).map_err(|error| error.0)?;
    let file = |uri: &str| {
        let Some((folder, rest)) = uri.split_once('/') else {
            return Err(format!("{uri}: unexpected NPC asset URI"));
        };
        let Some(part) = exported.parts.iter().find(|part| part.label == folder) else {
            return Err(format!("{uri}: unknown NPC part {folder}"));
        };
        if is_bin(rest) {
            return part
                .model
                .buffer
                .clone()
                .ok_or_else(|| format!("{uri}: part wrote no buffer"));
        }
        part.model
            .images
            .iter()
            .find(|(name, _)| name == rest)
            .map(|(_, bytes)| bytes.clone())
            .ok_or_else(|| format!("{uri}: part wrote no such image"))
    };
    let mut scene = read_scene(&exported.scene, &file)?;
    crate::handlers::shader_diag::attach_native_shaders(&mut scene, &exported.scene, records);
    let summary = format!(
        "NPC n{id:04}_{look:02}: {} parts, {} draws, {} images",
        exported.parts.len(),
        scene.draws.len(),
        scene.images.len()
    );
    scene_to_mesh(scene, summary)
}

/// Builds the 3D preview mesh for enemy `id` with spawn `montage` and `erosion` state.
pub(crate) fn build_enemy_mesh_with_erosion(
    records: &Records,
    id: u32,
    montage: u32,
    erosion: enemy::ErosionState,
) -> Result<Mesh, String> {
    let effect = model3d::effect(records)?;
    let source = enemy::Source {
        index: &records.index,
        source: records.source.as_ref(),
        cipher: &records.cipher,
        effect: &effect,
        layout: Layout::Pc,
    };
    let exported =
        enemy::export_with_erosion(&source, id, montage, erosion).map_err(|error| error.0)?;
    let scene_bin = format!("{}.bin", exported.scene_name);
    let file = |uri: &str| {
        if uri == scene_bin {
            return exported
                .scene_buffer
                .clone()
                .ok_or_else(|| format!("{uri}: enemy scene wrote no buffer"));
        }
        let Some((folder, rest)) = uri.split_once('/') else {
            return Err(format!("{uri}: unexpected enemy asset URI"));
        };
        if folder != exported.label {
            return Err(format!("{uri}: unexpected folder {folder}"));
        }
        if is_bin(rest) {
            return exported
                .model
                .buffer
                .clone()
                .ok_or_else(|| format!("{uri}: model wrote no buffer"));
        }
        exported
            .model
            .images
            .iter()
            .find(|(name, _)| name == rest)
            .map(|(_, bytes)| bytes.clone())
            .ok_or_else(|| format!("{uri}: model wrote no such image"))
    };
    let mut scene = read_scene(&exported.scene, &file)?;
    crate::handlers::shader_diag::attach_native_shaders(&mut scene, &exported.scene, records);
    let summary = format!(
        "{} (montage {montage}): {} draws, {} images",
        exported.name,
        scene.draws.len(),
        scene.images.len()
    );
    scene_to_mesh(scene, summary)
}

fn is_bin(rest: &str) -> bool {
    std::path::Path::new(rest)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("bin"))
}

fn read_scene(
    document: &[u8],
    file: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Scene, String> {
    Scene::read(&Input {
        document,
        file,
        decode: &decode_png,
    })
    .map_err(|error| error.to_string())
}

fn decode_png(bytes: &[u8]) -> Result<Image, String> {
    let decoded = ddon_export::texture::decode_png(bytes).map_err(|error| error.to_string())?;
    Ok(Image {
        width: decoded.width(),
        height: decoded.height(),
        pixels: decoded.into_raw(),
    })
}

fn scene_to_mesh(scene: Scene, summary: String) -> Result<Mesh, String> {
    let bounds = scene
        .bounds()
        .ok_or_else(|| "nothing drawn: scene has no triangle vertices".to_owned())?;
    Ok(Mesh {
        kind: MeshKind::Model,
        scene,
        bounds,
        framed: bounds,
        summary,
    })
}
