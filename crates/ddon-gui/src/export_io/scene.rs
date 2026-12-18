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
use ddon_client::dti::extension_of;
use ddon_client::model::ModelFile;
use ddon_client::resolve::Origin;
use ddon_client::shader::Effect;
use ddon_export::collision::{self, ExportSource as CollisionSource};
use ddon_export::enemy::{self, ErosionState};
use ddon_export::modding::validate::sha256_hex;
use ddon_export::model::resolved::{self, Dependencies, Lookups};
use ddon_export::model::{
    Container, ExportOptions, Exported as ModelExported, MaterialStatus, StatusPreset,
};
use ddon_export::npc;
use ddon_export::scene::{Frame, Instance, Part, Placement};
use ddon_export::sink::MemorySink;
use ddon_export::stage::{self, Layer, LayoutRead};
use ddon_export::texture;
use ddon_render::glam::{Mat4, Vec3};
use ddon_render::{Look, Renderer, Scene, Shot, View};
use serde::{Deserialize, Serialize};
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

/// Runtime material status preset (`cDDMaterialCtrl`) for model glTF/GLB export.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ModelStatusPreset {
    /// Keep each material's own constants (`MaterialOwn`).
    #[default]
    Own,
    /// Active infection / erosion (`cShaderDataErosion`).
    Erosion,
    /// Petrification (`cShaderDataStone`).
    Stone,
    /// Freeze (`cShaderDataFreeze`).
    Freeze,
    /// Fire damage (`cShaderDataFireDamage`).
    FireDamage,
    /// Blood stain (`cShaderDataBloodStain`).
    BloodStain,
}

impl ModelStatusPreset {
    /// Every selectable preset in display order.
    pub const ALL: [Self; 6] = [
        Self::Own,
        Self::Erosion,
        Self::Stone,
        Self::Freeze,
        Self::FireDamage,
        Self::BloodStain,
    ];

    /// Display label for the UI selector.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Own => "Own",
            Self::Erosion => "Erosion",
            Self::Stone => "Stone",
            Self::Freeze => "Freeze",
            Self::FireDamage => "FireDamage",
            Self::BloodStain => "BloodStain",
        }
    }
}

impl From<ModelStatusPreset> for MaterialStatus {
    fn from(preset: ModelStatusPreset) -> Self {
        match preset {
            ModelStatusPreset::Own => Self::MaterialOwn,
            ModelStatusPreset::Erosion => Self::Preset {
                preset: StatusPreset::Erosion,
                intensity: 1.0,
            },
            ModelStatusPreset::Stone => Self::Preset {
                preset: StatusPreset::Stone,
                intensity: 1.0,
            },
            ModelStatusPreset::Freeze => Self::Preset {
                preset: StatusPreset::Freeze,
                intensity: 1.0,
            },
            ModelStatusPreset::FireDamage => Self::Preset {
                preset: StatusPreset::FireDamage,
                intensity: 1.0,
            },
            ModelStatusPreset::BloodStain => Self::Preset {
                preset: StatusPreset::BloodStain,
                intensity: 1.0,
            },
        }
    }
}

/// Exports the selected `rModel` as glTF or GLB with its textures and `.ddon.json` sidecar,
/// applying `state.model_status`.
pub fn export_model(state: &State, container: ModelContainer) -> Result<ExportPayload, String> {
    export_model_with_status(state, container, state.model_status.into())
}

/// Exports the selected `rModel` as glTF or GLB with its textures and `.ddon.json` sidecar,
/// applying an explicit [`MaterialStatus`].
pub fn export_model_with_status(
    state: &State,
    container: ModelContainer,
    status: MaterialStatus,
) -> Result<ExportPayload, String> {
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
        status,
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
    .map_err(|error| error.to_string())?;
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

/// Exports the stage named by `stage_id` as an assembled glTF scene, its `st<NNNN>.ddon-stage.json`
/// sidecar, and its placed parts.
pub fn export_stage(state: &State, stage_id: &str) -> Result<ExportPayload, String> {
    let records = open_records(state)?;
    let effect = model3d::effect(records)?;
    let layout = state.client_build().layout();
    let mut found = crate::objects::stage(records, Some(&effect), stage_id)?;
    let mut resolver = records.resolver();
    if let Some(archives) = &mut resolver.archives {
        archives.own = Some(&found.own);
    }
    let layouts = |key: &ResourceKey| -> LayoutRead<Option<StageClientEntry>> {
        let lookup = resolver.lookup(key);
        let bytes = lookup.bytes?;
        let entry = stage_client_entry(records, key, lookup.origin.as_ref(), &bytes);
        Ok((stage::records(&bytes)?, entry))
    };
    let planned = stage::plan(&mut found.tree, &layouts);
    let placed_layouts: Vec<StagePlacedLayout> = planned
        .layouts
        .into_iter()
        .filter_map(|layout| {
            Some(StagePlacedLayout {
                file: layout.file,
                entry: layout.held?,
                placed: layout.placed,
            })
        })
        .collect();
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
    let document = build_stage_document(&scene_name, &assembled)?;
    files.insert(format!("{scene_name}.gltf"), document);
    let sidecar = assemble_stage_sidecar(found.number, placed_layouts, &assembled);
    let sidecar_bytes = serde_json::to_vec_pretty(&sidecar)
        .map_err(|error| format!("{scene_name} sidecar: {error}"))?;
    files.insert(format!("{scene_name}.ddon-stage.json"), sidecar_bytes);
    Ok(ExportPayload::Folder {
        title: format!("Export Stage {scene_name} glTF"),
        files,
    })
}

fn build_stage_document(scene_name: &str, assembled: &[StagePart]) -> Result<Vec<u8>, String> {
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
        name: scene_name.to_owned(),
        matrix: Mat4::from_scale(Vec3::splat(0.01)).to_cols_array(),
    };
    let rest = |joints: &[ddon_client::character_edit::pose::SkeletonJoint]| -> Vec<Mat4> {
        joints.iter().map(|joint| joint.local).collect()
    };
    stage::assemble(&parts, &rest, frame).map_err(|error| format!("{scene_name}: {}", error.0))
}

fn assemble_stage_sidecar(
    stage: u32,
    layouts: Vec<StagePlacedLayout>,
    assembled: &[StagePart],
) -> StageSidecar {
    let parts_layouts = layouts
        .iter()
        .filter(|layout| layout.file.starts_with("scr\\pd\\"))
        .map(|layout| layout.file.clone())
        .collect();
    let drawn = assembled
        .iter()
        .filter_map(|part| {
            Some(StageDrawnFile {
                folder: part.folder.clone(),
                name: part.name.clone(),
                layer: part.layer.name().to_owned(),
                entry: part.entry.clone()?,
                written: part.hashes.clone(),
            })
        })
        .collect();
    StageSidecar {
        stage,
        layouts,
        parts_layouts,
        drawn,
    }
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
        ResourceKey::Id(id) => records
            .id_path(*id, lookup.origin.as_ref())
            .unwrap_or_else(|| key.to_string()),
        ResourceKey::Record { .. } => key.to_string(),
    };
    let name = stem_of(&path);
    let folder = path.replace('\\', "/");
    let entry = stage_client_entry(records, key, lookup.origin.as_ref(), &bytes);
    let own = match &lookup.origin {
        Some(Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. }) => {
            Some(archive.as_str())
        }
        _ => Some(stage_own),
    };
    let mut hashes = BTreeMap::new();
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
            MaterialStatus::MaterialOwn,
        ) else {
            return Ok(None);
        };
        collect_model_files(&exported, &folder, &name, Container::Gltf, files)?;
        hashes.insert(format!("{name}.gltf"), sha256_hex(&exported.document));
        if let Some(buffer) = &exported.buffer {
            hashes.insert(format!("{name}.bin"), sha256_hex(buffer));
        }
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
        hashes.insert(format!("{name}.gltf"), sha256_hex(&exported.document));
        files.insert(format!("{folder}/{name}.gltf"), exported.document.clone());
        if let Some(buf) = exported.buffer {
            hashes.insert(format!("{name}.bin"), sha256_hex(&buf));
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
        entry,
        hashes,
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
    let exported = npc::export(&source, id, look).map_err(|error| error.to_string())?;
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

/// Exports enemy `id` at `montage` as an assembled glTF scene with motions and sidecars,
/// applying `state.game.enemy_erosion`.
pub fn export_enemy(state: &State, id: u32, montage: u32) -> Result<ExportPayload, String> {
    export_enemy_with_erosion(state, id, montage, state.game.enemy_erosion)
}

/// Exports enemy `id` at `montage` with explicit `erosion` state as an assembled glTF scene with
/// motions and sidecars.
pub fn export_enemy_with_erosion(
    state: &State,
    id: u32,
    montage: u32,
    erosion: ErosionState,
) -> Result<ExportPayload, String> {
    let records = open_records(state)?;
    let effect = model3d::effect(records)?;
    let source = enemy::Source {
        index: &records.index,
        source: records.source.as_ref(),
        cipher: &records.cipher,
        effect: &effect,
        layout: state.client_build().layout(),
    };
    let exported =
        enemy::export_with_erosion(&source, id, montage, erosion).map_err(|error| error.0)?;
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
                return export_enemy_with_erosion(state, id, montage, state.game.enemy_erosion);
            }
            _ => {}
        }
    }
    let selected = selected_record(state)?;
    match selected.entry.class {
        "rModel" => export_model(state, container),
        "rCollision" | "rObjCollision" => export_collision(state, container),
        "rMotionList" => super::motion_cam::export_motion(state, container),
        "rCameraList" => super::motion_cam::export_camera(state, container),
        "rNavigationMesh" => super::navmesh::export_navmesh(state, container),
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
    texture::encode_rgba_png(image.width, image.height, image.pixels).map_err(|e| e.to_string())
}

struct StagePart {
    name: String,
    folder: String,
    document: Vec<u8>,
    layer: Layer,
    instances: Vec<Instance>,
    entry: Option<StageClientEntry>,
    hashes: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageClientEntry {
    archive: String,
    entry: String,
    base_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StagePlacedLayout {
    file: String,
    #[serde(flatten)]
    entry: StageClientEntry,
    placed: Vec<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageDrawnFile {
    folder: String,
    name: String,
    layer: String,
    #[serde(flatten)]
    entry: StageClientEntry,
    written: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageSidecar {
    stage: u32,
    layouts: Vec<StagePlacedLayout>,
    parts_layouts: Vec<String>,
    drawn: Vec<StageDrawnFile>,
}

fn stage_client_entry(
    records: &Records,
    key: &ResourceKey,
    origin: Option<&Origin>,
    bytes: &[u8],
) -> Option<StageClientEntry> {
    let Some(Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. }) = origin else {
        return None;
    };
    let (type_id, path) = match key {
        ResourceKey::Path { type_id, path } => (*type_id, path.clone()),
        ResourceKey::Id(id) => (id.type_id(), records.id_path(*id, origin)?),
        _ => return None,
    };
    let entry = ddon_client_fs::entry_file(&path, &extension_of(type_id)).ok()?;
    Some(StageClientEntry {
        archive: archive.replace('\\', "/"),
        entry: entry.to_string_lossy().replace('\\', "/"),
        base_sha256: sha256_hex(bytes),
    })
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal bridge between GUI state and ddon_export::model::resolved::export_with_options"
)]
pub(super) fn export_resolved_model(
    bytes: &[u8],
    path: &str,
    own: Option<&str>,
    records: &Records,
    effect: &Effect,
    layout: Layout,
    container: ModelContainer,
    stem: &str,
    status: MaterialStatus,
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
    let options = ExportOptions {
        colors: None,
        edit: None,
        set: &[],
        status,
    };
    resolved::export_with_options(
        &lookups,
        &model,
        &options,
        container.into(),
        stem,
        Dependencies::Direct,
    )
    .map_err(|error| error.to_string())
}

pub(super) fn collect_model_files(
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
