//! Enemy assembly from the client's archives alone.
//!
//! Resolves an enemy's archive list tag (`EM%06X`), its model, material change, spawn montage,
//! montage bit table, status changes and motion lists into one glTF scene.

mod erosion;

pub use erosion::{DEFAULT_EROSION_ACTIVE_SCALE, ErosionState};

use crate::gltf_builder::BufferError;
use crate::model::{Container, Exported as ModelExported};
use crate::motion::{
    self, ExportOptions, ListSource, ListSummary, ModelDocument, RigSource, RootChoice, Sidecar,
};
use crate::npc::client::{
    Client, ClientModel, FetchError, Found, export_model, fetch, read_model, resolver,
};
use crate::scene::{self, Part, Placement};
use ddon_client::Layout;
use ddon_client::archive_list::{ArchiveList, ArchiveListArray, ArchiveListTag};
use ddon_client::character_edit::pose::SkeletonJoint;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, ResourceKey};
use ddon_client::dti::ResPathId;
use ddon_client::enemy::{
    self, BIT_MONTAGE, EROSION_SMALL_INFO, EROSION_SUPER_INFO, MATERIAL_CHANGE, MODEL, MONTAGE,
    MOTIONS, SPAWN_MONTAGES, STATUS_CHANGE,
};
use ddon_client::index::{ArchiveIndex, ByteSource};
use ddon_client::model::Model;
use ddon_client::montage::color::{ItemColor, MaterialColor};
use ddon_client::montage_em::{ModelMontageEm, MontageEm};
use ddon_client::motion_list::MotionList;
use ddon_client::resolve::{Node, Origin, Resolver};
use ddon_client::shader::Effect;
use ddon_client::tbl2::{BitTable, EnemyStatusChange};
use glam::Mat4;
use std::collections::BTreeSet;

/// Why an enemy could not be read or exported.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct EnemyError(pub String);

/// Where an enemy export reads the client's archives and effect file.
pub struct Source<'a> {
    /// The archive index of the client.
    pub index: &'a ArchiveIndex,
    /// The byte source holding archives and loose files.
    pub source: &'a dyn ByteSource,
    /// The archives' cipher.
    pub cipher: &'a Cipher,
    /// The effect file whose input layouts the model's vertices use.
    pub effect: &'a Effect,
    /// The layout the client's files are in.
    pub layout: Layout,
}

/// Summary of an enemy's spawn montages and motions without running glTF export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MontageSummary {
    /// Number of selectable spawn montages (`0..spawn_count`), at least 1 when no montage exists.
    pub spawn_count: u32,
    /// Whether the enemy's tag names a montage table (`rDDOModelMontageEm`).
    pub has_montage: bool,
    /// Number of motion list files named by the enemy's tag.
    pub motion_lists: usize,
    /// Total motions across those motion lists.
    pub motions: usize,
}

/// An exported enemy: its glTF model part, assembled scene (with motions when present), and
/// dependency tree.
#[derive(Debug)]
pub struct Exported {
    /// The enemy's archive name (`EM010100`).
    pub name: String,
    /// The lower-case scene file stem (`em010100`).
    pub scene_name: String,
    /// The model part's folder and file stem.
    pub label: String,
    /// Where the model was found, as shown in diagnostics.
    pub model_shown: String,
    /// The part numbers drawn in the scene; `None` draws every part.
    pub drawn: Option<BTreeSet<u16>>,
    /// The colour set description and material slots applied, if any.
    pub colours_applied: Option<(String, Vec<u32>)>,
    /// The model's exported glTF document, buffer, images and sidecar.
    pub model: ModelExported,
    /// The assembled scene glTF document.
    pub scene: Vec<u8>,
    /// The combined scene buffer (`<scene_name>.bin`) when motions were exported.
    pub scene_buffer: Option<Vec<u8>>,
    /// The motion sidecar when motions were exported.
    pub motion_sidecar: Option<Sidecar>,
    /// Each exported motion list's summary.
    pub lists: Vec<ListSummary>,
    /// Diagnostic lines (`note`, `inferred`, `montages`) before the model.
    pub report: Vec<String>,
    /// The enemy's dependency tree.
    pub tree: Node,
}

#[derive(Default)]
struct Read {
    model: Option<Found>,
    material: Option<Found>,
    montage: Option<Found>,
    bits: Option<Found>,
    changes: Option<Found>,
    erosion_small: Option<Found>,
    erosion_super: Option<Found>,
    motions: Vec<Found>,
    other: Vec<Node>,
}

struct WrittenModel {
    label: String,
    model_shown: String,
    exported: ModelExported,
    scene: Vec<u8>,
    tree: Option<Node>,
}

struct SceneOutput {
    scene: Vec<u8>,
    scene_buffer: Option<Vec<u8>>,
    motion_sidecar: Option<Sidecar>,
    lists: Vec<ListSummary>,
}

#[derive(Default)]
struct ColourSet {
    set: Vec<MaterialColor>,
    applied: Option<String>,
    not_applied: Vec<String>,
}

fn same_archive(archive: &str, arc_path: &str) -> bool {
    let shown = archive.replace('\\', "/");
    shown.eq_ignore_ascii_case(&format!("{}.arc", arc_path.replace('\\', "/")))
}

impl From<FetchError> for EnemyError {
    fn from(error: FetchError) -> Self {
        Self(error.to_string())
    }
}

/// Inspects enemy `id`'s spawn montage table and motion lists without needing an effect file.
pub fn inspect(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    layout: Layout,
    id: u32,
) -> Result<MontageSummary, EnemyError> {
    inspect_inner(index, source, cipher, layout, id)
}

fn inspect_inner(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    layout: Layout,
    id: u32,
) -> Result<MontageSummary, EnemyError> {
    let (_, _, arc_path, read) = read_enemy(index, source, cipher, layout, id, ErosionState::Idle)?;
    let _ = arc_path;
    let montage = read
        .montage
        .as_ref()
        .map(|found| read_montage(found, layout))
        .transpose()?;
    let (has_montage, spawn_count) = match montage {
        Some(montage) => {
            let table = u32::try_from(montage.mindex.len()).unwrap_or(u32::MAX);
            (true, SPAWN_MONTAGES.min(table).max(1))
        }
        None => (false, 1),
    };
    let motions = read
        .motions
        .iter()
        .filter_map(|found| match MotionList::read(&found.bytes, layout).ok()? {
            MotionList::V67(list) => Some(list.motions.len()),
            MotionList::Unknown { .. } => None,
        })
        .sum();
    Ok(MontageSummary {
        spawn_count,
        has_montage,
        motion_lists: read.motions.len(),
        motions,
    })
}

/// Exports enemy `id` at spawn montage `montage` into an in-memory glTF scene and part files.
pub fn export(source: &Source<'_>, id: u32, montage: u32) -> Result<Exported, EnemyError> {
    export_with_erosion(source, id, montage, ErosionState::Idle)
}

/// Exports enemy `id` at spawn montage `montage` with `erosion` state into an in-memory glTF
/// scene and part files.
pub fn export_with_erosion(
    source: &Source<'_>,
    id: u32,
    montage: u32,
    erosion: ErosionState,
) -> Result<Exported, EnemyError> {
    let client = Client {
        index: source.index,
        source: source.source,
        cipher: source.cipher,
        effect: source.effect,
        layout: source.layout,
    };
    export_inner(&client, id, montage, erosion, Motions::Include)
}

/// Exports enemy `id` at spawn montage `montage` without baking the enemy's own combat motion
/// lists, for scenes that supply their own motions (such as event cutscenes).
pub(crate) fn export_model_only(
    source: &Source<'_>,
    id: u32,
    montage: u32,
) -> Result<Exported, EnemyError> {
    let client = Client {
        index: source.index,
        source: source.source,
        cipher: source.cipher,
        effect: source.effect,
        layout: source.layout,
    };
    export_inner(&client, id, montage, ErosionState::Idle, Motions::Skip)
}

#[derive(Clone, Copy)]
enum Motions {
    Include,
    Skip,
}

fn export_inner(
    client: &Client<'_>,
    id: u32,
    spawn_montage: u32,
    erosion: ErosionState,
    motions: Motions,
) -> Result<Exported, EnemyError> {
    let layout = client.layout;
    let name = enemy::archive_name(id);
    let tag_id = enemy::tag(id);
    let (list_file, _, arc_path, mut read) = read_enemy(
        client.index,
        client.source,
        client.cipher,
        layout,
        id,
        erosion,
    )?;
    let Some(model_file) = read.model.take() else {
        return Err(EnemyError(format!(
            "{name}: tag 0x{tag_id:08x} names no RES_ID_MODEL in {arc_path}: an enemy drawn \
             through an equipment preset, which enemy export does not follow"
        )));
    };
    let model = read_model(&model_file, layout)?;
    let montage = read
        .montage
        .as_ref()
        .map(|found| read_montage(found, layout))
        .transpose()?;
    let mut report = Vec::new();
    let drawn = drawn_parts(
        id,
        spawn_montage,
        &name,
        montage.as_ref(),
        &read,
        &mut report,
    )?;
    let colours = montage.as_ref().map_or_else(ColourSet::default, |montage| {
        colour_set(montage, spawn_montage, model.materials.len())
    });
    let written = build_model(client, &model_file, &model, drawn.as_ref(), &colours)?;
    let scene_name = name.to_ascii_lowercase();
    let motion_lists = match motions {
        Motions::Include => read.motions.as_slice(),
        Motions::Skip => &[],
    };
    let mut scene_out = build_scene(&scene_name, &written, motion_lists)?;
    if let Some(scale) = erosion::resolve_scale(
        &name,
        erosion,
        read.erosion_small.as_ref(),
        read.erosion_super.as_ref(),
        layout,
        &mut report,
    )? {
        scene_out.scene = erosion::apply_root_scale(scene_out.scene, &scene_name, scale)?;
    }
    let colours_applied = colours.applied.map(|applied| {
        let slots: Vec<u32> = colours.set.iter().map(|color| color.slot).collect();
        (applied, slots)
    });
    let tree = build_tree(
        &list_file,
        &model_file,
        written.tree,
        &read,
        colours.not_applied,
        &written.label,
    );
    Ok(Exported {
        name,
        scene_name,
        label: written.label,
        model_shown: written.model_shown,
        drawn,
        colours_applied,
        model: written.exported,
        scene: scene_out.scene,
        scene_buffer: scene_out.scene_buffer,
        motion_sidecar: scene_out.motion_sidecar,
        lists: scene_out.lists,
        report,
        tree,
    })
}

fn read_enemy(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    layout: Layout,
    id: u32,
    erosion: ErosionState,
) -> Result<(Found, ArchiveListTag, String, Read), EnemyError> {
    let name = enemy::archive_name(id);
    let tag_id = enemy::tag(id);
    let list_path = enemy::list_path(tag_id);
    let any = resolver(index, source, cipher, None);
    let list_key = ResourceKey::of_class(ArchiveListArray::CLASS, &list_path)
        .ok_or_else(|| EnemyError("rArchiveListArray has no DTI id".to_owned()))?;
    let list_file = fetch(&any, index, &Edge::ArchiveList, &list_key)
        .map_err(|why| EnemyError(format!("{name}: no enemy of this id: {why}")))?;
    let list = ArchiveListArray::read(&list_file.bytes, layout)
        .map_err(|error| EnemyError(format!("{name}: {}: {error}", list_file.shown)))?;
    let list = list.list().ok_or_else(|| {
        EnemyError(format!(
            "{name}: {}: a version with no layout",
            list_file.shown
        ))
    })?;
    let tag = list.tag(tag_id).ok_or_else(|| {
        EnemyError(format!(
            "{name}: no enemy of this id: {} holds no tag 0x{tag_id:08x}",
            list_file.shown
        ))
    })?;
    let arc_path = list
        .arc_path(tag)
        .map(|path| String::from_utf8_lossy(path.as_bytes()).into_owned())
        .ok_or_else(|| EnemyError(format!("{name}: tag 0x{tag_id:08x} names no archive")))?;
    let arc_file = format!("{arc_path}.arc");
    let own = resolver(index, source, cipher, Some(&arc_file));
    let read = read_resources(index, &own, list, tag, &arc_path, erosion);
    Ok((list_file, *tag, arc_path, read))
}

fn read_resources(
    index: &ArchiveIndex,
    own: &Resolver<'_>,
    list: &ArchiveList,
    tag: &ArchiveListTag,
    arc_path: &str,
    erosion: ErosionState,
) -> Read {
    let mut read = Read::default();
    for resource in enemy::resources(list, tag) {
        let edge = Edge::ListNode {
            name: resource.name(),
        };
        let key = ResourceKey::Id(ResPathId(resource.node.res_id));
        let in_tag = index
            .holders_of_key(ResPathId(resource.node.res_id))
            .iter()
            .any(|holder| same_archive(index.archive_of(holder), arc_path));
        let active_erosion = erosion == ErosionState::Active
            && matches!(resource.kind, Some(EROSION_SMALL_INFO | EROSION_SUPER_INFO));
        let slot = match resource.kind {
            Some(MODEL) => Some(&mut read.model),
            Some(MATERIAL_CHANGE) => Some(&mut read.material),
            Some(MONTAGE) => Some(&mut read.montage),
            Some(BIT_MONTAGE) => Some(&mut read.bits),
            Some(STATUS_CHANGE) => Some(&mut read.changes),
            Some(EROSION_SMALL_INFO) if erosion == ErosionState::Active => {
                Some(&mut read.erosion_small)
            }
            Some(EROSION_SUPER_INFO) if erosion == ErosionState::Active => {
                Some(&mut read.erosion_super)
            }
            _ => None,
        };
        let motion = resource.kind.is_some_and(|kind| MOTIONS.contains(&kind));
        let wanted = slot.is_some() || motion;
        let found = if wanted && (in_tag || active_erosion) {
            fetch(own, index, &edge, &key).ok()
        } else {
            None
        };
        match (found, slot) {
            (Some(found), Some(slot)) => *slot = Some(found),
            (Some(found), None) => read.motions.push(found),
            (None, _) => read
                .other
                .push(absent_node(own, edge, key, arc_path, in_tag, wanted)),
        }
    }
    read
}

fn absent_node(
    own: &Resolver<'_>,
    edge: Edge,
    key: ResourceKey,
    arc_path: &str,
    in_tag: bool,
    wanted: bool,
) -> Node {
    let origin = if in_tag {
        own.locate(&key)
    } else {
        Origin::Absent {
            tried: vec![format!("the tag's archive {arc_path}.arc")],
            held_as: Vec::new(),
        }
    };
    let not_applied = if wanted || !in_tag {
        Vec::new()
    } else {
        vec!["enemy export does not follow it".to_owned()]
    };
    Node {
        edge: Some(edge),
        key,
        origin,
        unreadable: None,
        not_applied,
        children: Vec::new(),
    }
}

fn build_model(
    client: &Client<'_>,
    model_file: &Found,
    model: &Model,
    drawn: Option<&BTreeSet<u16>>,
    colours: &ColourSet,
) -> Result<WrittenModel, EnemyError> {
    let label = model_file
        .path
        .rsplit('\\')
        .next()
        .unwrap_or_default()
        .to_owned();
    let archive = model_file.archive.clone().unwrap_or_default();
    let part = ClientModel {
        model,
        path: &model_file.path,
        archive: &archive,
        montage: None,
        item: ItemColor {
            model_parts: 0,
            color_no: -1,
        },
        edit: None,
        set: &colours.set,
    };
    let (exported, tree) = export_model(client, &part, &label)?;
    let scene_part = Part {
        name: &label,
        folder: &label,
        document: &exported.document,
        placement: Placement::Skeleton,
        drawn,
    };
    let rest = |joints: &[SkeletonJoint]| -> Vec<Mat4> {
        joints.iter().map(|joint| joint.local).collect()
    };
    let scene = scene::assemble(&[scene_part], &rest)
        .map_err(|error| EnemyError(format!("{label}: {}", error.0)))?;
    Ok(WrittenModel {
        label,
        model_shown: model_file.shown.clone(),
        exported,
        scene,
        tree,
    })
}

fn read_montage(found: &Found, layout: Layout) -> Result<MontageEm, EnemyError> {
    match ModelMontageEm::read(&found.bytes, layout) {
        Ok(ModelMontageEm::V2(montage)) => Ok(montage),
        Ok(ModelMontageEm::Unknown { version, .. }) => Err(EnemyError(format!(
            "{}: montage version {version} has no layout here",
            found.shown
        ))),
        Err(error) => Err(EnemyError(format!("{}: {error}", found.shown))),
    }
}

fn drawn_parts(
    id: u32,
    spawn_montage: u32,
    name: &str,
    montage: Option<&MontageEm>,
    read: &Read,
    report: &mut Vec<String>,
) -> Result<Option<BTreeSet<u16>>, EnemyError> {
    let Some(montage) = montage else {
        report.push(format!("note\t{name}\tno RES_ID_MONTAGE: every part drawn"));
        return Ok(None);
    };
    let table = u32::try_from(montage.mindex.len()).unwrap_or(u32::MAX);
    if spawn_montage >= SPAWN_MONTAGES.min(table) {
        return Err(EnemyError(format!(
            "{name}: montage {spawn_montage} is past the montage table: montage_max {table}, and \
             the spawn montage is taken modulo {SPAWN_MONTAGES}"
        )));
    }
    let changes = read
        .changes
        .as_ref()
        .map(|found| {
            EnemyStatusChange::read(&found.bytes, Layout::Pc)
                .map_err(|error| EnemyError(format!("{name}: {}: {error}", found.shown)))
        })
        .transpose()?;
    let bits = read
        .bits
        .as_ref()
        .map(|found| {
            BitTable::read(&found.bytes, Layout::Pc)
                .map_err(|error| EnemyError(format!("{name}: {}: {error}", found.shown)))
        })
        .transpose()?;
    let spawn = enemy::spawn_bits(spawn_montage, changes.as_ref(), bits.as_ref())
        .map_err(|error| EnemyError(format!("{name}: {error}")))?;
    report.push(format!(
        "inferred\t{name}\tthe spawn montage {spawn_montage}: the server's m_ucMontageFixNo, or \
         mMontageRandom with the layout's set number, gives it at run time"
    ));
    let eyelids = if enemy::eyelids_montage(id) {
        "; the eyelids montage 70 not applied: its flag follows the motion being played and an \
         effect state"
    } else {
        ""
    };
    report.push(format!(
        "inferred\t{name}\tthe montage status changes of group 0, sub-group 0, applied at once \
         ({:?}); mMontageBitProg 0{eyelids}",
        spawn.applied
    ));
    let montages: Vec<u32> = spawn.bits.montages().collect();
    report.push(format!("montages\t{name}\t{montages:?}"));
    let visible = montage
        .visible(spawn.bits)
        .map_err(|error| EnemyError(format!("{name}: {error}")))?;
    Ok(Some(visible.drawn()))
}

fn build_scene(
    name: &str,
    written: &WrittenModel,
    lists: &[Found],
) -> Result<SceneOutput, EnemyError> {
    if lists.is_empty() {
        return Ok(SceneOutput {
            scene: written.scene.clone(),
            scene_buffer: None,
            motion_sidecar: None,
            lists: Vec::new(),
        });
    }
    let sources: Vec<ListSource<'_>> = lists
        .iter()
        .map(|found| ListSource {
            path: found.shown.clone(),
            name: found
                .path
                .rsplit('\\')
                .next()
                .unwrap_or_default()
                .to_owned(),
            bytes: &found.bytes,
        })
        .collect();
    let expected_uri = format!("{}/{}.bin", written.label, written.label);
    let buffer =
        |uri: &str| {
            if uri == expected_uri {
                written.exported.buffer.clone().ok_or_else(|| {
                    BufferError::Missing(format!("{uri}: the model wrote no buffer"))
                })
            } else {
                Err(BufferError::Missing(format!(
                    "{uri}: unexpected buffer URI"
                )))
            }
        };
    let rig = RigSource::Model(ModelDocument {
        document: &written.scene,
        buffer: &buffer,
    });
    let options = ExportOptions {
        motions: None,
        root: RootChoice::Travel,
        layout: Layout::Pc,
        container: Container::Gltf,
        name: name.to_owned(),
        uri_prefix: String::new(),
    };
    let exported = motion::export(&sources, &rig, &options)
        .map_err(|error| EnemyError(format!("{name}: the motions: {error}")))?;
    Ok(SceneOutput {
        scene: exported.document,
        scene_buffer: exported.buffer,
        motion_sidecar: Some(exported.sidecar),
        lists: exported.lists,
    })
}

fn colour_set(montage: &MontageEm, spawn: u32, materials: usize) -> ColourSet {
    let Some(record) = enemy::first_set(montage, spawn) else {
        return ColourSet::default();
    };
    let shown = format!(
        "the colour set {} of montage {}",
        record.model_color, record.id
    );
    if record.model_color < 0 {
        return ColourSet::default();
    }
    let Some(colors) = montage.material_colors(record.model_color) else {
        return ColourSet {
            not_applied: vec![format!(
                "{shown}: past the montage's {} colour sets of {} materials, so applyCore's \
                 setColor writes none",
                montage.color_num, montage.material_num
            )],
            ..ColourSet::default()
        };
    };
    let (set, past): (Vec<MaterialColor>, Vec<MaterialColor>) = colors
        .into_iter()
        .partition(|color| usize::try_from(color.slot).is_ok_and(|slot| slot < materials));
    let applied = (!set.is_empty()).then(|| shown.clone());
    ColourSet {
        set,
        applied,
        not_applied: past
            .iter()
            .map(|color| {
                format!(
                    "{shown}: its record for material {}, past the model's {materials} \
                     materials",
                    color.slot
                )
            })
            .collect(),
    }
}

fn build_tree(
    list: &Found,
    model: &Found,
    model_tree: Option<Node>,
    read: &Read,
    colour: Vec<String>,
    label: &str,
) -> Node {
    let mut root = list.node();
    root.edge = None;
    let mut nodes = read.other.clone();
    let mut model_node = model_tree.unwrap_or_else(|| model.node());
    model_node.edge = Some(model.edge.clone());
    nodes.push(model_node);
    if let Some(material) = &read.material {
        let mut node = material.node();
        if material.path != model.path {
            node.not_applied.push(format!(
                "the material file that replaces {label}'s: the model takes the one at its path"
            ));
        }
        nodes.push(node);
    }
    if let Some(found) = &read.montage {
        let mut node = found.node();
        node.not_applied.extend(colour);
        nodes.push(node);
    }
    nodes.extend(read.bits.iter().map(Found::node));
    nodes.extend(read.changes.iter().map(Found::node));
    nodes.extend(read.erosion_small.iter().map(Found::node));
    nodes.extend(read.erosion_super.iter().map(Found::node));
    nodes.extend(read.motions.iter().map(Found::node));
    nodes.sort_by(|a, b| (&a.edge, &a.key).cmp(&(&b.edge, &b.key)));
    root.children = nodes;
    root
}
