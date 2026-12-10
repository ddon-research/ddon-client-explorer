//! 3D preview mesh builders for NPC looks, enemy montages, and equipment models.

use crate::content::{Records, Selected};
use crate::model3d::{self, Kind as MeshKind, Mesh};
use crate::state::LOOSE;
use crate::tree::Tree;
use ddon_client::Layout;
use ddon_export::{enemy, npc};
use ddon_render::{Image, Input, Scene};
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

/// Builds the combined 3D preview mesh for NPC `id` with look `look`.
pub(crate) fn build_npc_mesh(records: &Records, id: u32, look: u32) -> Result<Mesh, String> {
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
    let scene = read_scene(&exported.scene, &file)?;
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
    let scene = read_scene(&exported.scene, &file)?;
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
