//! 3D exports (models, collisions, stages, NPCs, enemies) and offscreen 3D viewport
//! screenshots.

use super::{ExportPayload, open_records, selected_record, stem_of};
use crate::content::Records;
use crate::model3d::{self, Mesh};
use crate::objects::Kind;
use crate::orbit::{Orbit, valid_aspect};
use crate::state::{LOOSE, State};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::model::ModelFile;
use ddon_client::resolve::Origin;
use ddon_client::shader::Effect;
use ddon_export::collision::{self, ExportSource as CollisionSource};
use ddon_export::enemy;
use ddon_export::model::resolved::{self, Dependencies, Lookups};
use ddon_export::model::{Applied, Container, Exported as ModelExported};
use ddon_export::npc;
use ddon_export::scene::{self, Frame, Instance, Part, Placement};
use ddon_export::sink::MemorySink;
use ddon_export::stage::{self, Layer, LayoutRead};
use ddon_export::texture;
use ddon_render::glam::{Mat4, Vec3};
use ddon_render::{Look, Renderer, Scene, Shot, View};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Output glTF container format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelContainer {
    /// Separate `.gltf`, `.bin`, images, and sidecar.
    Gltf,
    /// Binary `.glb` container with images and sidecar.
    Glb,
}

impl From<ModelContainer> for Container {
    fn from(value: ModelContainer) -> Self {
        match value {
            ModelContainer::Gltf => Self::Gltf,
            ModelContainer::Glb => Self::Glb,
        }
    }
}

/// Exports the selected `rModel` as glTF or GLB with its textures and `.ddon.json` sidecar.
pub fn export_model(state: &State, container: ModelContainer) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rModel" {
        return Err(format!(
            "model export requires rModel, not {}",
            selected.entry.class
        ));
    }
    let records = open_records(state)?;
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let effect = model3d::effect(records)?;
    let stem = stem_of(&selected.entry.path);
    let own = (selected.archive != LOOSE).then_some(selected.archive.as_str());
    let exported = export_resolved_model(
        bytes,
        &selected.entry.path,
        own,
        records,
        &effect,
        layout,
        container,
        &stem,
    )?;
    let mut files = BTreeMap::new();
    collect_model_files(&exported, "", &stem, container.into(), &mut files)?;
    let label = match container {
        ModelContainer::Gltf => "Export Model glTF + Sidecar",
        ModelContainer::Glb => "Export Model GLB + Sidecar",
    };
    Ok(ExportPayload::Folder {
        title: label.to_owned(),
        files,
    })
}

/// Exports the selected `rCollision` (`.sbc`) or `rObjCollision` (`.obc`) as glTF or GLB.
pub fn export_collision(state: &State, container: ModelContainer) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    let kind = match selected.entry.class {
        "rCollision" => collision::Kind::Mesh,
        "rObjCollision" => collision::Kind::Object,
        other => {
            return Err(format!(
                "collision export requires rCollision or rObjCollision, not {other}"
            ));
        }
    };
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let stem = stem_of(&selected.entry.path);
    let exported = collision::export(&CollisionSource {
        bytes,
        kind,
        layout,
        stem: &stem,
        container: container.into(),
        name: &stem,
    })
    .map_err(|error| error.0)?;
    if container == ModelContainer::Glb {
        return Ok(ExportPayload::SingleFile {
            title: "Export Collision GLB".to_owned(),
            default_name: format!("{stem}.glb"),
            filter_name: "Binary glTF (*.glb)".to_owned(),
            extensions: vec!["glb".to_owned()],
            bytes: exported.document,
            sidecars: BTreeMap::new(),
        });
    }
    let mut files = BTreeMap::new();
    files.insert(format!("{stem}.gltf"), exported.document);
    if let Some(buffer) = exported.buffer {
        files.insert(format!("{stem}.bin"), buffer);
    }
    Ok(ExportPayload::Folder {
        title: "Export Collision glTF".to_owned(),
        files,
    })
}

/// Exports the stage named by `stage_id` as an assembled glTF scene and its placed parts.
pub fn export_stage(state: &State, stage_id: &str) -> Result<ExportPayload, String> {
    let records = open_records(state)?;
    let effect = model3d::effect(records)?;
    let layout = state.client_build().layout();
    let mut found = crate::objects::stage(records, Some(&effect), stage_id)?;
    let mut resolver = records.resolver();
    if let Some(archives) = &mut resolver.archives {
        archives.own = Some(&found.own);
    }
    let layouts = |key: &ResourceKey| -> LayoutRead<()> {
        let bytes = resolver.lookup(key).bytes?;
        Ok((stage::records(&bytes)?, ()))
    };
    let planned = stage::plan(&mut found.tree, &layouts);
    let mut files = BTreeMap::new();
    let mut assembled = Vec::new();
    for ((layer, key), drawn) in planned.drawn {
        if let Some(part) = export_stage_part(
            &resolver,
            records,
            &effect,
            layout,
            &found.own,
            layer,
            &key,
            drawn.instances,
            &mut files,
        )? {
            assembled.push(part);
        }
    }
    if assembled.is_empty() {
        return Err(format!("stage {stage_id} has no exportable parts"));
    }
    let scene_name = format!("st{:04}", found.number);
    let parts: Vec<Part<'_>> = assembled
        .iter()
        .map(|part| Part {
            name: &part.name,
            folder: &part.folder,
            document: &part.document,
            placement: Placement::Placed {
                layer: part.layer.name(),
                instances: &part.instances,
            },
            drawn: None,
        })
        .collect();
    let frame = Frame {
        name: scene_name.clone(),
        matrix: Mat4::from_scale(Vec3::splat(0.01)).to_cols_array(),
    };
    let rest = |joints: &[ddon_client::character_edit::pose::SkeletonJoint]| -> Vec<Mat4> {
        joints.iter().map(|joint| joint.local).collect()
    };
    let document = scene::assemble_in(&parts, &rest, Some(frame))
        .map_err(|error| format!("{scene_name}: {}", error.0))?;
    files.insert(format!("{scene_name}.gltf"), document);
    Ok(ExportPayload::Folder {
        title: format!("Export Stage {scene_name} glTF"),
        files,
    })
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal helper assembling one stage part into the export bundle"
)]
fn export_stage_part(
    resolver: &ddon_client::resolve::Resolver<'_>,
    records: &Records,
    effect: &Effect,
    layout: Layout,
    stage_own: &str,
    layer: Layer,
    key: &ResourceKey,
    instances: Vec<Instance>,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<Option<StagePart>, String> {
    let lookup = resolver.lookup(key);
    let Ok(bytes) = lookup.bytes else {
        return Ok(None);
    };
    let path = match key {
        ResourceKey::Path { path, .. } | ResourceKey::File(path) => path.clone(),
        _ => key.to_string(),
    };
    let name = stem_of(&path);
    let folder = path.replace('\\', "/");
    let own = match &lookup.origin {
        Some(Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. }) => {
            Some(archive.as_str())
        }
        _ => Some(stage_own),
    };
    let document = if layer.is_model() {
        let Ok(exported) = export_resolved_model(
            &bytes,
            &path,
            own,
            records,
            effect,
            layout,
            ModelContainer::Gltf,
            &name,
        ) else {
            return Ok(None);
        };
        collect_model_files(&exported, &folder, &name, Container::Gltf, files)?;
        exported.document
    } else {
        let kind = if layer == Layer::ObjectCollision {
            collision::Kind::Object
        } else {
            collision::Kind::Mesh
        };
        let Ok(exported) = collision::export(&CollisionSource {
            bytes: &bytes,
            kind,
            layout,
            stem: &name,
            container: Container::Gltf,
            name: &name,
        }) else {
            return Ok(None);
        };
        files.insert(format!("{folder}/{name}.gltf"), exported.document.clone());
        if let Some(buf) = exported.buffer {
            files.insert(format!("{folder}/{name}.bin"), buf);
        }
        exported.document
    };
    Ok(Some(StagePart {
        name,
        folder,
        document,
        layer,
        instances,
    }))
}

/// Exports NPC `id` at `look` as an assembled glTF scene with each part folder and sidecar.
pub fn export_npc(state: &State, id: u32, look: u32) -> Result<ExportPayload, String> {
    let records = open_records(state)?;
    let effect = model3d::effect(records)?;
    let source = npc::Source {
        index: &records.index,
        source: records.source.as_ref(),
        cipher: &records.cipher,
        effect: &effect,
        layout: state.client_build().layout(),
    };
    let exported = npc::export(&source, id, look).map_err(|error| error.0)?;
    let mut files = BTreeMap::new();
    for part in &exported.parts {
        collect_model_files(
            &part.model,
            &part.label,
            &part.label,
            Container::Gltf,
            &mut files,
        )?;
    }
    files.insert(format!("{}.gltf", exported.name), exported.scene);
    Ok(ExportPayload::Folder {
        title: format!("Export NPC {} glTF", exported.name),
        files,
    })
}

/// Exports enemy `id` at `montage` as an assembled glTF scene with motions and sidecars.
pub fn export_enemy(state: &State, id: u32, montage: u32) -> Result<ExportPayload, String> {
    let records = open_records(state)?;
    let effect = model3d::effect(records)?;
    let source = enemy::Source {
        index: &records.index,
        source: records.source.as_ref(),
        cipher: &records.cipher,
        effect: &effect,
        layout: state.client_build().layout(),
    };
    let exported = enemy::export(&source, id, montage).map_err(|error| error.0)?;
    let mut files = BTreeMap::new();
    collect_model_files(
        &exported.model,
        &exported.label,
        &exported.label,
        Container::Gltf,
        &mut files,
    )?;
    files.insert(format!("{}.gltf", exported.scene_name), exported.scene);
    if let Some(buffer) = exported.scene_buffer {
        files.insert(format!("{}.bin", exported.scene_name), buffer);
    }
    if let Some(sidecar) = &exported.motion_sidecar {
        let json = serde_json::to_vec_pretty(sidecar)
            .map_err(|error| format!("motion sidecar failed to serialize: {error}"))?;
        files.insert(format!("{}.ddon-motion.json", exported.scene_name), json);
    }
    Ok(ExportPayload::Folder {
        title: format!("Export Enemy {} glTF", exported.name),
        files,
    })
}

/// Exports whatever 3D subject is currently active (chosen Stage/NPC/Enemy in 3D or the
/// selected `rModel`/`rCollision`/`rObjCollision`).
pub fn export_active_3d(state: &State, container: ModelContainer) -> Result<ExportPayload, String> {
    if state.game.stage_shown().is_some()
        && let Some(chosen) = state
            .game
            .chosen
            .and_then(|at| state.game.catalogue.as_ref()?.objects.get(at))
    {
        match chosen.kind {
            Kind::Stage => return export_stage(state, &chosen.id),
            Kind::Npc => {
                let id = parse_npc_id(&chosen.id)?;
                let look = state
                    .game
                    .npc
                    .as_ref()
                    .and_then(|npc| npc.looks.get(npc.selected).copied())
                    .unwrap_or(0);
                return export_npc(state, id, look);
            }
            Kind::Enemy => {
                let id = parse_enemy_id(&chosen.id)?;
                let montage = u32::try_from(state.game.enemy_montage).unwrap_or(0);
                return export_enemy(state, id, montage);
            }
            _ => {}
        }
    }
    let selected = selected_record(state)?;
    match selected.entry.class {
        "rModel" => export_model(state, container),
        "rCollision" | "rObjCollision" => export_collision(state, container),
        other => Err(format!("3D glTF export does not apply to {other}")),
    }
}

/// Builds an [`ExportPayload::Screenshot3d`] from the active 3D mesh, camera orbit, shading
/// look, and target pixel size.
pub fn screenshot_3d(
    mesh: &Mesh,
    orbit: &Orbit,
    look: Look,
    width: u32,
    height: u32,
    stem: &str,
) -> ExportPayload {
    let width = width.max(1);
    let height = height.max(1);
    #[expect(
        clippy::cast_precision_loss,
        reason = "viewport dimensions in pixels are far below 2^24"
    )]
    let aspect = valid_aspect(width as f32 / height as f32);
    let shot = Shot {
        camera: orbit.camera(aspect),
        look,
        background: View::BACKGROUND,
    };
    ExportPayload::Screenshot3d {
        title: "Save 3D Screenshot PNG".to_owned(),
        default_name: format!("{stem}.png"),
        scene: Arc::new(mesh.scene.clone()),
        shot,
        width,
        height,
    }
}

/// Renders `scene` through `shot` offscreen on the system graphics adapter and encodes the
/// RGBA pixels as a PNG file.
pub fn render_screenshot_png(
    scene: &Scene,
    shot: &Shot,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let renderer = Renderer::new().map_err(|error| error.to_string())?;
    let image = renderer
        .draw_shot(scene, shot, width, height)
        .map_err(|error| error.to_string())?;
    texture::encode_rgba_png(image.width, image.height, image.pixels)
}

struct StagePart {
    name: String,
    folder: String,
    document: Vec<u8>,
    layer: Layer,
    instances: Vec<Instance>,
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal bridge between GUI state and ddon_export::model::resolved::export"
)]
fn export_resolved_model(
    bytes: &[u8],
    path: &str,
    own: Option<&str>,
    records: &Records,
    effect: &Effect,
    layout: Layout,
    container: ModelContainer,
    stem: &str,
) -> Result<ModelExported, String> {
    let model = match ModelFile::read(bytes, layout) {
        Ok(ModelFile::V210(model)) => model,
        Ok(ModelFile::Unknown { version, .. }) => {
            return Err(format!("model version {version} has no layout here"));
        }
        Err(error) => return Err(error.to_string()),
    };
    let mut resolver = records.resolver();
    if let Some(archives) = &mut resolver.archives {
        archives.own = own;
    }
    let lookups = Lookups {
        resolver: &resolver,
        path,
        layout,
        effect,
    };
    let applied = Applied {
        colors: None,
        edit: None,
        set: &[],
    };
    resolved::export(
        &lookups,
        &model,
        &applied,
        container.into(),
        stem,
        Dependencies::Direct,
    )
    .map_err(|error| error.0)
}

fn collect_model_files(
    exported: &ModelExported,
    prefix: &str,
    name: &str,
    container: Container,
    out: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    let mut sink = MemorySink::new();
    exported
        .write_to(name, container, &mut sink)
        .map_err(|error| error.to_string())?;
    for (file, (_, bytes)) in sink.into_files() {
        let key = if prefix.is_empty() {
            file
        } else {
            format!("{prefix}/{file}")
        };
        out.insert(key, bytes);
    }
    Ok(())
}

/// Parses an NPC catalogue id (`"1001"` or `"n1001"`) to its numeric id.
pub(crate) fn parse_npc_id(id: &str) -> Result<u32, String> {
    let trimmed = id.trim().trim_start_matches(['n', 'N']);
    trimmed
        .parse()
        .map_err(|error| format!("invalid NPC id `{id}`: {error}"))
}

/// Parses an enemy catalogue id (`"0x010100"`, `"em010100"`, or decimal) to its numeric id.
pub(crate) fn parse_enemy_id(id: &str) -> Result<u32, String> {
    let lower = id.trim().to_ascii_lowercase();
    let parsed = match lower
        .strip_prefix("0x")
        .or_else(|| lower.strip_prefix("em"))
    {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => lower.parse(),
    };
    parsed.map_err(|error| format!("invalid enemy id `{id}`: {error}"))
}
