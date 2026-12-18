//! Non-player character assembly from the client's archives alone.
//!
//! Each look (`n<id>_<look>.ned`) resolves its equipment and character edit, body and face joint
//! presets, body/equipment parts display lists, weapon offsets, and every part model (`body`,
//! `hair`, `beard`, equipment slots and weapons) into one glTF scene with posed joints.

mod body;
pub(crate) mod client;
mod enemy_backing;
mod error;
mod face;
mod look;
mod motions;

pub use client::FetchError;
pub use error::NpcError;
pub use look::looks;
pub use motions::{NpcMotionEntry, motions_for_npc};

use crate::model::Exported as ModelExported;
use crate::scene::{self, Part, Placement};
use client::{Client, ClientEdit, ClientModel, Found, export_model, fetch, read_model, resolver};
use ddon_client::Layout;
use ddon_client::character_edit::colors::EditPart;
use ddon_client::character_edit::pose::{CharacterPose, SkeletonJoint};
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, Reading, ResourceKey};
use ddon_client::index::{ArchiveIndex, ByteSource};
use ddon_client::item_list::{WEAPON_CATEGORY_BOW, WEAPON_CATEGORY_GUN, WEAPON_CATEGORY_QUIVER};
use ddon_client::model::Model;
use ddon_client::montage::color::ItemColor;
use ddon_client::montage::{ModelMontage, Montage};
use ddon_client::npc_edit::EquipSlot;
use ddon_client::parts_display::{self, DisplayInput, FirstWeapon, Piece, Scars, Slot};
use ddon_client::parts_info::{EquipPartsInfo, PartsTable, PlPartsInfo};
use ddon_client::resolve::{Node, Resolver};
use ddon_client::shader::Effect;
use ddon_client::tbl2::{CWeaponOffset, WeaponOffset};
use glam::{Mat4, Quat, Vec3};
use look::{Look, Named, Reader, WeaponModel, key};
use std::collections::BTreeSet;

const PL_PARTS: &str = "obj\\pl\\pl000000\\param\\etc\\pl_parts";
const EQUIP_PARTS: &str = "obj\\pl\\pl000000\\param\\etc\\equip_parts";
const WEAPON_OFFSETS: &str = "obj\\pl\\pl000000\\param\\weapon_offset\\";
const CONST_OFFSET: u32 = 0;
const CONST_SKIN: u32 = 1;

/// Where an NPC export reads the client's archives and effect file.
pub struct Source<'a> {
    /// The archive index of the client.
    pub index: &'a ArchiveIndex,
    /// The byte source holding archives and loose files.
    pub source: &'a dyn ByteSource,
    /// The archives' cipher.
    pub cipher: &'a Cipher,
    /// The effect file whose input layouts the models' vertices use.
    pub effect: &'a Effect,
    /// The layout the client's files are in.
    pub layout: Layout,
}

/// One part of an exported NPC look, with its glTF model export and drawn part numbers.
#[derive(Debug)]
pub struct ExportedPart {
    /// The part's folder and file stem (`body_pl000000_01`, `armour_...`).
    pub label: String,
    /// Where the part's model was found, as shown in diagnostics.
    pub shown: String,
    /// The part numbers drawn; `None` draws every part.
    pub drawn: Option<BTreeSet<u16>>,
    /// The exported model document, buffer, images and sidecar.
    pub model: ModelExported,
}

/// An exported NPC look: its scene document, parts, diagnostic lines and dependency tree.
#[derive(Debug)]
pub struct Exported {
    /// The look's name (`n<id>_<look>`).
    pub name: String,
    /// The assembled glTF scene document.
    pub scene: Vec<u8>,
    /// Each exported part, in scene order.
    pub parts: Vec<ExportedPart>,
    /// Diagnostic lines (`inferred`, `face`, `body`, `weapon`) before the parts.
    pub report: Vec<String>,
    /// Notes on slots or palettes that produced no model.
    pub notes: Vec<String>,
    /// The look's dependency tree.
    pub tree: Node,
}

/// An NPC look's resolved files without running model glTF export.
#[derive(Debug)]
pub struct ResolvedLook {
    /// The look's name (`n<id>_<look>`).
    pub name: String,
    /// Notes on slots or palettes that produced no model.
    pub notes: Vec<String>,
    /// The look's dependency tree.
    pub tree: Node,
}

struct Loaded<'a> {
    named: &'a Named,
    file: Found,
    model: Model,
    montage: Option<Montage>,
    parts: Vec<u16>,
}

impl Loaded<'_> {
    fn label(&self) -> String {
        let slot = match &self.named.edge {
            Edge::EquipModel { slot } => slot.trim_start_matches('m').to_lowercase(),
            other => other.to_string(),
        };
        let stem = self.file.path.rsplit('\\').next().unwrap_or_default();
        format!("{slot}_{stem}")
    }
}

struct Written {
    part: ExportedPart,
    tree: Option<Node>,
}

/// How an NPC's appearance is defined in the client's archives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NpcBacking {
    /// Humanoid character edit and equipment looks (`n<id>_<look>.ned`).
    Character {
        /// Available `.ned` look numbers, sorted.
        looks: Vec<u32>,
    },
    /// Enemy-backed NPC (`mUnitType == 3`, `mUnitTypeParam == enemy_id`).
    Enemy {
        /// Enemy identifier (`mUnitTypeParam`).
        enemy_id: u32,
        /// Number of spawn montages (`0..spawn_count`), at least 1.
        spawn_count: u32,
    },
}

/// Determines whether NPC `id` uses humanoid `.ned` looks or an enemy archive (`mUnitType == 3`).
pub fn backing(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    layout: Layout,
    id: u32,
) -> Result<NpcBacking, NpcError> {
    let ned_looks = looks(index, id);
    if !ned_looks.is_empty() {
        return Ok(NpcBacking::Character { looks: ned_looks });
    }
    if let Some(target) = enemy_backing::enemy_for_npc(index, source, cipher, layout, id)? {
        let summary = crate::enemy::inspect(index, source, cipher, layout, target.enemy_id)?;
        return Ok(NpcBacking::Enemy {
            enemy_id: target.enemy_id,
            spawn_count: summary.spawn_count,
        });
    }
    Ok(NpcBacking::Character { looks: ned_looks })
}

/// Returns every selectable look number for NPC `id`: sorted `.ned` look numbers for humanoid
/// NPCs, or `0..spawn_count` for enemy-backed NPCs (`mUnitType == 3`).
pub fn available_looks(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    layout: Layout,
    id: u32,
) -> Result<Vec<u32>, NpcError> {
    match backing(index, source, cipher, layout, id)? {
        NpcBacking::Character { looks } => Ok(looks),
        NpcBacking::Enemy { spawn_count, .. } => Ok((0..spawn_count).collect()),
    }
}

/// Resolves NPC `id` look `look`'s files and dependency tree without needing an effect file.
pub fn inspect(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    layout: Layout,
    id: u32,
    look: u32,
) -> Result<ResolvedLook, NpcError> {
    if looks(index, id).is_empty()
        && let Some(target) = enemy_backing::enemy_for_npc(index, source, cipher, layout, id)?
    {
        return enemy_backing::inspect_enemy_look(index, source, cipher, layout, id, look, &target);
    }
    let resolver = resolver(index, source, cipher, None);
    let fetch_file = |edge: &Edge, key: &ResourceKey| -> Result<Found, NpcError> {
        Ok(fetch(&resolver, index, edge, key)?)
    };
    let reader = Reader {
        index,
        fetch: &fetch_file,
        layout,
    };
    let look = look::look(&reader, id, look)?;
    let reading = Reading {
        layout,
        effect: None,
        objects: None,
    };
    let mut extra = Vec::new();
    let mut report = Vec::new();
    let _ = face::face_edit(&look, &fetch_file, layout, &mut extra, &mut report);
    let _ = body::body_edit(&look, &fetch_file, layout, &mut extra, &mut report);
    let mut part_trees = Vec::new();
    for named in &look.models {
        let slot = match &named.edge {
            Edge::EquipModel { slot } => slot.clone(),
            other => other.to_string(),
        };
        let mut node = resolver.tree(&named.key, &reading);
        node.edge = Some(Edge::EquipModel { slot });
        part_trees.push(node);
    }
    let tree = build_tree(&look, &extra, part_trees);
    Ok(ResolvedLook {
        name: look.name,
        notes: look.notes,
        tree,
    })
}

/// Exports NPC `id` look `look` as a glTF scene and its exported model parts.
pub fn export(source: &Source<'_>, id: u32, look: u32) -> Result<Exported, NpcError> {
    let client = Client {
        index: source.index,
        source: source.source,
        cipher: source.cipher,
        effect: source.effect,
        layout: source.layout,
    };
    export_inner(&client, id, look)
}

fn export_inner(client: &Client<'_>, id: u32, look: u32) -> Result<Exported, NpcError> {
    if looks(client.index, id).is_empty()
        && let Some(target) = enemy_backing::enemy_for_npc(
            client.index,
            client.source,
            client.cipher,
            client.layout,
            id,
        )?
    {
        return enemy_backing::export_enemy_look(client, id, look, &target);
    }
    let layout = client.layout;
    let res = resolver(client.index, client.source, client.cipher, None);
    let fetch_file = |edge: &Edge, key: &ResourceKey| -> Result<Found, NpcError> {
        Ok(fetch(&res, client.index, edge, key)?)
    };
    let reader = Reader {
        index: client.index,
        fetch: &fetch_file,
        layout,
    };
    let look = look::look(&reader, id, look)?;
    let mut report = Vec::new();
    if let Some(body) = look.models.first() {
        report.push(format!(
            "inferred\t{}\tthe body model {} by the body type {}",
            look.name,
            body.key,
            look.edit.body_type()
        ));
    }
    let (pl_parts, pl_table) =
        read_parts_list(&fetch_file, "body", "rPlPartsInfo", PL_PARTS, layout, false)?;
    let (equip_parts, equip_table) = read_parts_list(
        &fetch_file,
        "equipment",
        "rEquipPartsInfo",
        EQUIP_PARTS,
        layout,
        true,
    )?;
    let loaded = load_models(&res, client.index, &look.models, layout)?;
    let mut extra = vec![pl_parts, equip_parts];
    let face = face::face_edit(&look, &fetch_file, layout, &mut extra, &mut report)?;
    let body = body::body_edit(&look, &fetch_file, layout, &mut extra, &mut report)?;
    let weapons = weapon_placements(&look, &loaded, &fetch_file, &mut extra, &mut report)?;
    let drawn = display(&look, &loaded, &pl_table, &equip_table)?;
    let written = write_parts(client, &look, &loaded, &drawn)?;
    let edit = CharacterPose {
        body: &body,
        face: &face,
    };
    let pose = |joints: &[SkeletonJoint]| edit.pose(joints);
    let scene = assemble_scene(&written, &loaded, &drawn, &weapons, &pose)?;
    let (parts, trees): (Vec<_>, Vec<_>) = written
        .into_iter()
        .map(|written| {
            let tree = written.tree.map(|mut node| {
                node.edge = Some(Edge::EquipModel {
                    slot: written.part.label.clone(),
                });
                node
            });
            (written.part, tree)
        })
        .unzip();
    let tree = build_tree(&look, &extra, trees.into_iter().flatten().collect());
    Ok(Exported {
        name: look.name,
        scene,
        parts,
        report,
        notes: look.notes,
        tree,
    })
}

fn read_parts_list(
    fetch_file: &dyn Fn(&Edge, &ResourceKey) -> Result<Found, NpcError>,
    kind: &str,
    class: &str,
    path: &str,
    layout: Layout,
    equipment: bool,
) -> Result<(Found, PartsTable), NpcError> {
    let found = fetch_file(
        &Edge::PartsList {
            kind: kind.to_owned(),
        },
        &key(class, path)?,
    )?;
    let table = parts_table(&found, layout, equipment)?;
    Ok((found, table))
}

fn load_models<'a>(
    res: &Resolver<'_>,
    index: &ArchiveIndex,
    models: &'a [Named],
    layout: Layout,
) -> Result<Vec<Loaded<'a>>, NpcError> {
    models
        .iter()
        .map(|named| load(res, index, named, layout))
        .collect()
}

fn load<'a>(
    resolver: &Resolver<'_>,
    index: &ArchiveIndex,
    named: &'a Named,
    layout: Layout,
) -> Result<Loaded<'a>, NpcError> {
    let file = fetch(resolver, index, &named.edge, &named.key)?;
    let model = read_model(&file, layout)?;
    let montage_key = match named.montage {
        Some(id) => Some(ResourceKey::Id(id)),
        None => ResourceKey::of_class(ModelMontage::CLASS, &file.path),
    };
    let montage = montage_key
        .and_then(|key| fetch(resolver, index, &Edge::Montage, &key).ok())
        .map(|found| match ModelMontage::read(&found.bytes, layout) {
            Ok(ModelMontage::V10(montage)) => Ok(montage),
            Ok(ModelMontage::Unknown { version, .. }) => Err(NpcError::UnsupportedMontageVersion {
                shown: found.shown.clone(),
                version,
            }),
            Err(source) => Err(NpcError::Schema {
                shown: found.shown.clone(),
                source,
            }),
        })
        .transpose()?;
    let parts: BTreeSet<u16> = model
        .primitives
        .iter()
        .map(|primitive| primitive.parts_no)
        .collect();
    Ok(Loaded {
        named,
        file,
        model,
        montage,
        parts: parts.into_iter().collect(),
    })
}

fn parts_table(found: &Found, layout: Layout, equipment: bool) -> Result<PartsTable, NpcError> {
    let table = if equipment {
        EquipPartsInfo::read(&found.bytes, layout)
            .map_err(|source| NpcError::Schema {
                shown: found.shown.clone(),
                source,
            })?
            .table()
            .cloned()
    } else {
        PlPartsInfo::read(&found.bytes, layout)
            .map_err(|source| NpcError::Schema {
                shown: found.shown.clone(),
                source,
            })?
            .table()
            .cloned()
    };
    table.ok_or_else(|| NpcError::UnsupportedVersion {
        shown: found.shown.clone(),
    })
}

fn offsets(found: &Found, layout: Layout) -> Result<Vec<CWeaponOffset>, NpcError> {
    match WeaponOffset::read(&found.bytes, layout) {
        Ok(WeaponOffset::V3(table)) => Ok(table.records),
        Ok(WeaponOffset::Unknown { .. }) => Err(NpcError::UnsupportedVersion {
            shown: found.shown.clone(),
        }),
        Err(source) => Err(NpcError::Schema {
            shown: found.shown.clone(),
            source,
        }),
    }
}

fn placement(row: &CWeaponOffset) -> Placement<'static> {
    match row.const_type {
        CONST_OFFSET => {
            let Ok(joint) = u8::try_from(row.jnt_no) else {
                return Placement::Free;
            };
            let [x, y, z] = row.rot.0.map(|angle| angle.0.to_radians());
            let rotation =
                Quat::from_rotation_z(z) * Quat::from_rotation_y(y) * Quat::from_rotation_x(x);
            let [ox, oy, oz] = row.ofs.0.map(|value| value.0);
            let matrix = Mat4::from_rotation_translation(rotation, Vec3::new(ox, oy, oz));
            Placement::Attached {
                joint,
                matrix: matrix.to_cols_array(),
            }
        }
        CONST_SKIN => Placement::Joined,
        _ => Placement::Free,
    }
}

fn assemble_scene(
    written: &[Written],
    loaded: &[Loaded<'_>],
    drawn: &[Option<BTreeSet<u16>>],
    weapons: &[Option<Placement>],
    pose: scene::Pose<'_>,
) -> Result<Vec<u8>, NpcError> {
    let parts: Vec<Part<'_>> = written
        .iter()
        .zip(loaded)
        .zip(drawn)
        .zip(weapons)
        .map(|(((written, loaded), drawn), weapon)| Part {
            name: &written.part.label,
            folder: &written.part.label,
            document: &written.part.model.document,
            placement: match (&loaded.named.edge, weapon) {
                (_, Some(placement)) => *placement,
                (Edge::EquipModel { slot }, None) if slot == "body" => Placement::Skeleton,
                _ => Placement::Joined,
            },
            drawn: drawn.as_ref(),
        })
        .collect();
    Ok(scene::assemble(&parts, pose)?)
}

fn weapon_row(model: WeaponModel, category: u8) -> u8 {
    match (model, category) {
        (WeaponModel::Secondary, WEAPON_CATEGORY_BOW) => WEAPON_CATEGORY_QUIVER,
        _ => category,
    }
}

fn weapon_placements(
    look: &Look,
    loaded: &[Loaded<'_>],
    fetch_file: &dyn Fn(&Edge, &ResourceKey) -> Result<Found, NpcError>,
    extra: &mut Vec<Found>,
    report: &mut Vec<String>,
) -> Result<Vec<Option<Placement<'static>>>, NpcError> {
    let mut placements = Vec::new();
    for part in loaded {
        let Some(model) = part.named.weapon else {
            placements.push(None);
            continue;
        };
        let table = match model {
            WeaponModel::Primary => "primary",
            WeaponModel::Secondary => "secondary",
        };
        let category = part
            .named
            .equipment
            .and_then(|equipment| equipment.weapon_category)
            .map_or(0, |category| weapon_row(model, category));
        let found = fetch_file(
            &Edge::WeaponOffset {
                table: table.to_owned(),
            },
            &key("rWeaponOffset", &format!("{WEAPON_OFFSETS}{table}"))?,
        )?;
        let rows = offsets(&found, Layout::Pc)?;
        let placement = rows
            .get(usize::from(category))
            .map_or(Placement::Free, placement);
        report.push(format!(
            "weapon\t{}\t{}: weapon offset {table} row {category}: {}",
            look.name,
            part.label(),
            placement_text(&placement)
        ));
        placements.push(Some(placement));
        if !extra.iter().any(|file| file.key == found.key) {
            extra.push(found);
        }
    }
    Ok(placements)
}

fn placement_text(placement: &Placement<'_>) -> String {
    match placement {
        Placement::Attached { joint, matrix } => format!("joint {joint}, matrix {matrix:?}"),
        Placement::Joined => "the body's joints (mConstType 1)".to_owned(),
        Placement::Skeleton | Placement::Free | Placement::Placed { .. } => "no joint".to_owned(),
    }
}

fn display(
    look: &Look,
    loaded: &[Loaded<'_>],
    pl_parts: &PartsTable,
    equip_parts: &PartsTable,
) -> Result<Vec<Option<BTreeSet<u16>>>, NpcError> {
    let slot_of = |part: &Loaded<'_>| {
        part.named
            .equipment
            .and_then(|equipment| Slot::of_equip_category(equipment.category))
    };
    let pieces: Vec<Piece<'_>> = loaded
        .iter()
        .filter_map(|part| {
            Some(Piece {
                slot: slot_of(part)?,
                model_type: part
                    .montage
                    .as_ref()
                    .map_or(0, |montage| montage.model_type),
                montage: part.montage.as_ref(),
                model_parts: part
                    .named
                    .equipment
                    .map_or(0, |equipment| u32::from(equipment.model_parts)),
                parts: &part.parts,
            })
        })
        .collect();
    let by_slot = |name: &str| {
        loaded
            .iter()
            .find(|part| matches!(&part.named.edge, Edge::EquipModel { slot } if slot == name))
            .map_or(&[][..], |part| part.parts.as_slice())
    };
    let gun = loaded.iter().any(|part| {
        part.named.slot == Some(EquipSlot::WepMain)
            && part
                .named
                .equipment
                .and_then(|equipment| equipment.weapon_category)
                == Some(WEAPON_CATEGORY_GUN)
    });
    let input = DisplayInput {
        body: by_slot("body"),
        pieces: &pieces,
        hair: by_slot("hair"),
        beard: by_slot("beard"),
        makeup: &[],
        pl_parts,
        equip_parts,
        scars: Scars::from_flag(look.edit.flag),
        weapon: if gun {
            FirstWeapon::Gun
        } else {
            FirstWeapon::Other
        },
    };
    let display = parts_display::display(&input).map_err(|source| NpcError::PartsDisplay {
        name: look.name.clone(),
        source,
    })?;
    let mut pieces = display.pieces.into_iter();
    Ok(loaded
        .iter()
        .map(|part| match &part.named.edge {
            _ if slot_of(part).is_some() => pieces.next(),
            Edge::EquipModel { slot } if slot == "body" => Some(display.body.clone()),
            Edge::EquipModel { slot } if slot == "hair" => Some(display.hair.clone()),
            Edge::EquipModel { slot } if slot == "beard" => Some(display.beard.clone()),
            _ => None,
        })
        .collect())
}

fn write_parts(
    client: &Client<'_>,
    look: &Look,
    loaded: &[Loaded<'_>],
    drawn: &[Option<BTreeSet<u16>>],
) -> Result<Vec<Written>, NpcError> {
    let mut written = Vec::new();
    for (part, drawn) in loaded.iter().zip(drawn) {
        let label = part.label();
        let edit_part = match &part.named.edge {
            Edge::EquipModel { slot } if slot == "body" => Some(EditPart::Body),
            Edge::EquipModel { slot } if slot == "hair" => Some(EditPart::Hair),
            Edge::EquipModel { slot } if slot == "beard" => Some(EditPart::Beard),
            _ => None,
        };
        let item = item_color(part.named);
        let archive = part.file.archive.clone().unwrap_or_default();
        let model = ClientModel {
            model: &part.model,
            path: &part.file.path,
            archive: &archive,
            montage: part.montage.as_ref(),
            item,
            set: &[],
            edit: edit_part.map(|part| ClientEdit {
                bytes: &look.edit_file.bytes,
                shown: &look.edit_file.shown,
                part,
            }),
        };
        let (exported, tree) = export_model(client, &model, &label)?;
        written.push(Written {
            part: ExportedPart {
                label,
                shown: part.file.shown.clone(),
                drawn: drawn.clone(),
                model: exported,
            },
            tree,
        });
    }
    Ok(written)
}

fn item_color(named: &Named) -> ItemColor {
    let quiver = named.weapon == Some(WeaponModel::Secondary)
        && named
            .equipment
            .and_then(|equipment| equipment.weapon_category)
            == Some(WEAPON_CATEGORY_BOW);
    match named.equipment {
        Some(equipment) if !quiver => ItemColor {
            model_parts: u32::from(equipment.model_parts),
            color_no: i32::from(equipment.color_no),
        },
        _ => ItemColor {
            model_parts: 0,
            color_no: -1,
        },
    }
}

fn build_tree(look: &Look, extra: &[Found], part_trees: Vec<Node>) -> Node {
    let mut nodes: Vec<Node> = look.files.iter().map(Found::node).collect();
    let mut root = look.equipment.node();
    root.edge = None;
    nodes.push(look.edit_file.node());
    nodes.extend(extra.iter().map(Found::node));
    nodes.extend(part_trees);
    nodes.sort_by(|a, b| (&a.edge, &a.key).cmp(&(&b.edge, &b.key)));
    root.children = nodes;
    root
}
