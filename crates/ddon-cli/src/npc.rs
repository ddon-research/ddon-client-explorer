//! `npc export <id> [--look <n>] [--client <dir>] [--strict | --strict-applied] --out <dir>`: an
//! NPC as the game draws one of its looks, from the client's archives alone.
//!
//! The look's files are found as [`look`] says. Each model is exported as `model export
//! --client` exports it, into a folder of its own under `--out` with its sidecar, so each part
//! still imports alone; its montage's colour set is the one its item's `ModelParts` and
//! `ColorNo` pick, and the body, hair and beard take the character edit's colours. The parts
//! each model draws are those the parts display gives (`ddon_client::parts_display`). Then
//! `n<id>_<look>.gltf` under `--out` is the scene of every part ([`crate::scene`]): the body's
//! joints are its skeleton, the hair, beard and equipment are joined on it, and each weapon is
//! attached at the joint its weapon offset row names.
//!
//! A weapon item makes two models (`cpEquip::setEquip`), each placed by a row of the weapon
//! offsets under the human archive's `param\weapon_offset` (`uWeapon::createWeaponModelCore`):
//! the first model by `primary`, the second by `secondary`, each at the row of the item's
//! weapon category (a bow's second model, its quiver, at the quiver's row). A character out of
//! battle draws the row's first pose (`uWeapon::updateOffset`): `mJntNo`, `mRot` and `mOfs`.
//! A row of `mConstType` 0 places the model at the joint numbered `mJntNo` by `T(mOfs) ·
//! Rz · Ry · Rx`, the angles in degrees (`uWeapon::callbackUpdateMatrix`,
//! `uCnsWeapon::adjust`); a row of `mConstType` 1 gives the model's joints the body's joints of
//! the same number, as a joined part. `mFat` scales the offset only on a joint scaled past 1,
//! which a joint at its bind pose is not.
//!
//! The body's face joints are posed by the look's face edit ([`face`]): the normal face's joint
//! preset moved by the eye, nose and mouth presets and the sliders the edit names, each joint's
//! local matrix as `cpCharacterEdit::adjustFacial` poses its bind pose.
//!
//! The output lists each part with the parts it draws, each file written, each inferred rule,
//! each resource of the look's dependency tree that is missing or not applied, and a
//! `completeness` line. An NPC the ledger does not hold, a look no file holds and a model no
//! route finds are refused by name.

mod face;
mod look;

use crate::model::client::{ClientEdit, ClientFiles, ClientModel};
use crate::model::lookup::{self, Client};
use crate::model::{self, PartArg, write_files};
use crate::scene::{self, Part, Placement};
use crate::{Context, Failure, inputs};
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::character_edit::face::NECK_JOINT;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, ResourceKey};
use ddon_client::item_list::{WEAPON_CATEGORY_BOW, WEAPON_CATEGORY_GUN, WEAPON_CATEGORY_QUIVER};
use ddon_client::model::{Model, ModelFile};
use ddon_client::montage::color::ItemColor;
use ddon_client::montage::{ModelMontage, Montage};
use ddon_client::npc_edit::EquipSlot;
use ddon_client::parts_display::{self, DisplayInput, FirstWeapon, Piece, Scars, Slot};
use ddon_client::parts_info::{EquipPartsInfo, PartsTable, PlPartsInfo};
use ddon_client::tbl2::{CWeaponOffset, WeaponOffset};
use ddon_client_fs::{ClientFolder, Node, Origin, Resolver, Strictness};
use glam::{Mat4, Quat, Vec3};
use look::{Look, Named, Reader, WeaponModel, key};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The body-part and equipment-part lists' paths.
const PL_PARTS: &str = "obj\\pl\\pl000000\\param\\etc\\pl_parts";
const EQUIP_PARTS: &str = "obj\\pl\\pl000000\\param\\etc\\equip_parts";
/// The weapon offsets' folder.
const WEAPON_OFFSETS: &str = "obj\\pl\\pl000000\\param\\weapon_offset\\";

/// The NPC commands.
#[derive(Subcommand, Debug)]
pub(crate) enum NpcCommand {
    /// Write an NPC as the game draws one of its looks: each model in a folder of its own with
    /// its sidecar, and one glTF scene of them all on the body's skeleton; then list each part,
    /// each resource missing or not applied, and the completeness line.
    Export(ExportArgs),
}

/// `npc export`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The NPC's id in the NPC ledger.
    id: u32,
    /// The look: the number of its equipment file, `n<id>_<look>.ned`.
    #[arg(long, default_value_t = 0)]
    look: u32,
    /// The client folder (its native folder or `rom`); without it, the one `DDON_CLIENT_DIR`
    /// names.
    #[arg(long)]
    client: Option<PathBuf>,
    /// The folder to write the parts and the scene in.
    #[arg(long)]
    out: PathBuf,
    /// Exit 1 on each missing resource but one drawn at run time.
    #[arg(long)]
    strict: bool,
    /// As `--strict`, and on each resource not applied.
    #[arg(long)]
    strict_applied: bool,
}

impl ExportArgs {
    fn strictness(&self) -> Strictness {
        if self.strict_applied {
            Strictness::MissingAndNotApplied
        } else if self.strict {
            Strictness::Missing
        } else {
            Strictness::Lenient
        }
    }
}

/// A file of the look found through the archives: its edge and key, where it was found, its
/// path as shown and its bytes.
pub(crate) struct Found {
    edge: Edge,
    key: ResourceKey,
    origin: Origin,
    /// The path in the archives, without the extension.
    path: String,
    /// The archive, relative to `rom`.
    archive: Option<PathBuf>,
    shown: String,
    bytes: Vec<u8>,
}

impl Found {
    /// The file's node of the dependency tree.
    fn node(&self) -> Node {
        Node {
            edge: Some(self.edge.clone()),
            key: self.key.clone(),
            origin: self.origin.clone(),
            unreadable: None,
            not_applied: Vec::new(),
            children: Vec::new(),
        }
    }
}

/// Runs an NPC command.
pub(crate) fn run(
    command: &NpcCommand,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    match command {
        NpcCommand::Export(args) => export(args, context, out),
    }
}

/// The file of `key` as `resolver` finds it, an id key first made the path its entry has;
/// refused by its key and path where no route finds it.
fn fetch(
    resolver: &Resolver<'_>,
    client: &Client,
    edge: &Edge,
    key: &ResourceKey,
) -> Result<Found, Failure> {
    let key = match key {
        ResourceKey::Id(id) => {
            let holder = client.index.holders_of_key(*id).first().ok_or_else(|| {
                Failure::Refused(format!(
                    "{edge}: no entry of the client's archives has the resource id 0x{:016x}",
                    id.0
                ))
            })?;
            ResourceKey::Path {
                type_id: holder.info.type_id,
                path: holder.info.path_text(),
            }
        }
        other => other.clone(),
    };
    let lookup = resolver.lookup(&key);
    let origin = lookup.origin.unwrap_or_else(|| Origin::Absent {
        tried: Vec::new(),
        held_as: Vec::new(),
    });
    let (archive, shown) = match &origin {
        Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. } => {
            (Some(PathBuf::from(archive)), format!("{archive}: {key}"))
        }
        Origin::Loose { file } => (None, file.clone()),
        Origin::RunTimeOnly { .. } | Origin::Absent { .. } => {
            let why = Node {
                edge: None,
                key: key.clone(),
                origin,
                unreadable: None,
                not_applied: Vec::new(),
                children: Vec::new(),
            }
            .why()
            .unwrap_or_default();
            return Err(Failure::Refused(format!("{edge}: {key}: {why}")));
        }
    };
    let bytes = lookup
        .bytes
        .map_err(|why| Failure::Refused(format!("{edge}: {shown}: {why}")))?;
    let path = match &key {
        ResourceKey::Path { path, .. } => path.clone(),
        _ => String::new(),
    };
    Ok(Found {
        edge: edge.clone(),
        key,
        origin,
        path,
        archive,
        shown,
        bytes,
    })
}

/// A model of the look, read.
struct Loaded<'a> {
    named: &'a Named,
    file: Found,
    model: Model,
    montage: Option<Montage>,
    parts: Vec<u16>,
}

impl Loaded<'_> {
    /// The folder and the file name the part is written as.
    fn label(&self) -> String {
        let slot = match &self.named.edge {
            Edge::EquipModel { slot } => slot.trim_start_matches('m').to_lowercase(),
            other => other.to_string(),
        };
        let stem = self.file.path.rsplit('\\').next().unwrap_or_default();
        format!("{slot}_{stem}")
    }
}

/// The model `named`, and its montage: the one the row names, else the one at its path.
fn load<'a>(
    resolver: &Resolver<'_>,
    client: &Client,
    named: &'a Named,
    layout: Layout,
) -> Result<Loaded<'a>, Failure> {
    let file = fetch(resolver, client, &named.edge, &named.key)?;
    let model = match ModelFile::read(&file.bytes, layout) {
        Ok(ModelFile::V210(model)) => model,
        Ok(ModelFile::Unknown { version, .. }) => {
            return Err(Failure::Refused(format!(
                "{}: model version {version} has no layout here",
                file.shown
            )));
        }
        Err(error) => return Err(Failure::Refused(format!("{}: {error}", file.shown))),
    };
    let montage_key = match named.montage {
        Some(id) => Some(ResourceKey::Id(id)),
        None => ResourceKey::of_class(ModelMontage::CLASS, &file.path),
    };
    let montage = montage_key
        .and_then(|key| fetch(resolver, client, &Edge::Montage, &key).ok())
        .map(|found| match ModelMontage::read(&found.bytes, layout) {
            Ok(ModelMontage::V10(montage)) => Ok(montage),
            Ok(ModelMontage::Unknown { version, .. }) => Err(Failure::Refused(format!(
                "{}: montage version {version} has no layout here",
                found.shown
            ))),
            Err(error) => Err(Failure::Refused(format!("{}: {error}", found.shown))),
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

/// A part list's table, refused by its file.
fn parts_table(found: &Found, layout: Layout, equipment: bool) -> Result<PartsTable, Failure> {
    let refused = |why: String| Failure::Refused(format!("{}: {why}", found.shown));
    let table = if equipment {
        EquipPartsInfo::read(&found.bytes, layout)
            .map_err(|error| refused(error.to_string()))?
            .table()
            .cloned()
    } else {
        PlPartsInfo::read(&found.bytes, layout)
            .map_err(|error| refused(error.to_string()))?
            .table()
            .cloned()
    };
    table.ok_or_else(|| refused("a version with no layout here".to_owned()))
}

/// The weapon offset table's rows.
fn offsets(found: &Found, layout: Layout) -> Result<Vec<CWeaponOffset>, Failure> {
    match WeaponOffset::read(&found.bytes, layout) {
        Ok(WeaponOffset::V3(table)) => Ok(table.records),
        Ok(WeaponOffset::Unknown { .. }) => Err(Failure::Refused(format!(
            "{}: a version with no layout here",
            found.shown
        ))),
        Err(error) => Err(Failure::Refused(format!("{}: {error}", found.shown))),
    }
}

/// `mConstType`'s value that places a weapon at a joint by an offset.
const CONST_OFFSET: u32 = 0;
/// `mConstType`'s value that gives a weapon's joints the body's joints.
const CONST_SKIN: u32 = 1;

/// Where a weapon offset row's first pose puts a weapon: at the joint `mJntNo` by `T(mOfs) ·
/// Rz · Ry · Rx` (column-major, the angles of `mRot` in degrees), joined on the body, or among
/// the roots for a joint number past a byte or another constraint type.
fn placement(row: &CWeaponOffset) -> Placement {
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

/// `npc export`.
fn export(args: &ExportArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let folder = match &args.client {
        Some(dir) => ClientFolder::resolve(Some(dir.clone().into_os_string()), context.is_dir),
        None => context.client_from_env.clone(),
    };
    let Some(client) = lookup::client(Some(folder))? else {
        return Err(Failure::Refused("no client folder".to_owned()));
    };
    let layout = Layout::Pc;
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let rom = client.dirs.rom.clone();
    let read = move |archive: &Path, offset: u64, len: usize| {
        ddon_client_fs::read_range(&rom.join(archive), offset, len)
    };
    let (effect_path, shader) = model::effect_file(None, Some(&client.dirs), context, layout)?;
    let effect = shader.effect().ok_or_else(|| {
        Failure::Refused(format!(
            "{}: an effect file version with no layout here",
            effect_path.display()
        ))
    })?;
    let files = ClientFiles {
        client: &client,
        read: &read,
        cipher: &cipher,
        effect,
        layout,
    };
    let resolver = crate::model::client::resolver(&files, None);
    let fetch_file = |edge: &Edge, key: &ResourceKey| fetch(&resolver, &client, edge, key);
    let reader = Reader {
        index: &client.index,
        fetch: &fetch_file,
        layout,
    };
    let look = look::look(&reader, args.id, args.look)?;
    if let Some(body) = look.models.first() {
        writeln!(
            out,
            "inferred\t{}\tthe body model {} by the body type {}",
            look.name,
            body.key,
            look.edit.body_type()
        )?;
    }
    let pl_parts = fetch_file(
        &Edge::PartsList {
            kind: "body".to_owned(),
        },
        &key("rPlPartsInfo", PL_PARTS)?,
    )?;
    let equip_parts = fetch_file(
        &Edge::PartsList {
            kind: "equipment".to_owned(),
        },
        &key("rEquipPartsInfo", EQUIP_PARTS)?,
    )?;
    let pl_table = parts_table(&pl_parts, layout, false)?;
    let equip_table = parts_table(&equip_parts, layout, true)?;
    let mut loaded = Vec::new();
    for named in &look.models {
        loaded.push(load(&resolver, &client, named, layout)?);
    }
    let mut extra = vec![pl_parts, equip_parts];
    let face = face::face_edit(&look, &fetch_file, layout, &mut extra, out)?;
    let weapons = weapon_placements(&look, &loaded, &fetch_file, &mut extra, out)?;
    let drawn = display(&look, &loaded, &pl_table, &equip_table)?;
    let written = write_parts(args, &files, &look, &loaded, &drawn, out)?;
    let scene_path = args.out.join(format!("{}.gltf", look.name));
    let pose = |joint: u8, local: Mat4| face.pose(joint, local);
    write_scene(&scene_path, &written, &loaded, &drawn, &weapons, &pose)?;
    writeln!(out, "wrote\t{}", scene_path.display())?;
    let tree = tree(&look, &extra, written);
    for note in &look.notes {
        writeln!(out, "note\t{note}")?;
    }
    let findings = lookup::report(&tree, &look.name, args.strictness(), out)?;
    match findings {
        0 => Ok(()),
        count => Err(Failure::Findings(count)),
    }
}

/// The scene of the written parts at `path`: the body is the skeleton, each weapon goes where
/// its placement says, and every other part is joined on the body.
fn write_scene(
    path: &Path,
    written: &[Written],
    loaded: &[Loaded<'_>],
    drawn: &[Option<BTreeSet<u16>>],
    weapons: &[Option<Placement>],
    pose: scene::Pose<'_>,
) -> Result<(), Failure> {
    let parts: Vec<Part<'_>> = written
        .iter()
        .zip(loaded)
        .zip(drawn)
        .zip(weapons)
        .map(|(((written, loaded), drawn), weapon)| Part {
            name: &written.label,
            folder: &written.label,
            document: &written.document,
            placement: match (&loaded.named.edge, weapon) {
                (_, Some(placement)) => *placement,
                (Edge::EquipModel { slot }, None) if slot == "body" => Placement::Skeleton,
                _ => Placement::Joined,
            },
            drawn: drawn.as_ref(),
        })
        .collect();
    let document = scene::assemble(&parts, pose).map_err(|error| Failure::Refused(error.0))?;
    inputs::write(path, &document).map_err(Failure::Output)
}

/// The weapon category of a weapon item's model: the item's, or the quiver's for a bow's
/// second model (`cpEquip::setEquip`).
fn weapon_row(model: WeaponModel, category: u8) -> u8 {
    match (model, category) {
        (WeaponModel::Secondary, WEAPON_CATEGORY_BOW) => WEAPON_CATEGORY_QUIVER,
        _ => category,
    }
}

/// Each model's placement where it is a weapon: as its weapon offset row's first pose places
/// it, or among the scene's roots where no row places it; a `weapon` line for each.
fn weapon_placements(
    look: &Look,
    loaded: &[Loaded<'_>],
    fetch_file: &dyn Fn(&Edge, &ResourceKey) -> Result<Found, Failure>,
    extra: &mut Vec<Found>,
    out: &mut impl Write,
) -> Result<Vec<Option<Placement>>, Failure> {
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
        let at = match placement {
            Placement::Attached { joint, matrix } => {
                format!("joint {joint}, matrix {matrix:?}")
            }
            Placement::Joined => "the body's joints (mConstType 1)".to_owned(),
            Placement::Skeleton | Placement::Free => "no joint".to_owned(),
        };
        writeln!(
            out,
            "weapon\t{}\t{}: weapon offset {table} row {category}: {at}",
            look.name,
            part.label()
        )?;
        placements.push(Some(placement));
        if !extra.iter().any(|file| file.key == found.key) {
            extra.push(found);
        }
    }
    Ok(placements)
}

/// The parts each model draws, `None` for a weapon's (every part).
fn display(
    look: &Look,
    loaded: &[Loaded<'_>],
    pl_parts: &PartsTable,
    equip_parts: &PartsTable,
) -> Result<Vec<Option<BTreeSet<u16>>>, Failure> {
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
    let display = parts_display::display(&input)
        .map_err(|error| Failure::Refused(format!("{}: {error}", look.name)))?;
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

/// A part written: its label (folder and file name), its document and its dependency tree.
struct Written {
    label: String,
    document: Vec<u8>,
    tree: Option<Node>,
}

/// Each model exported into its folder under `--out`, with a `part` line each.
fn write_parts(
    args: &ExportArgs,
    files: &ClientFiles<'_>,
    look: &Look,
    loaded: &[Loaded<'_>],
    drawn: &[Option<BTreeSet<u16>>],
    out: &mut impl Write,
) -> Result<Vec<Written>, Failure> {
    let mut written = Vec::new();
    for (part, drawn) in loaded.iter().zip(drawn) {
        let label = part.label();
        let edit_part = match &part.named.edge {
            Edge::EquipModel { slot } if slot == "body" => Some(PartArg::Body),
            Edge::EquipModel { slot } if slot == "hair" => Some(PartArg::Hair),
            Edge::EquipModel { slot } if slot == "beard" => Some(PartArg::Beard),
            _ => None,
        };
        let quiver = part.named.weapon == Some(WeaponModel::Secondary)
            && part
                .named
                .equipment
                .and_then(|equipment| equipment.weapon_category)
                == Some(WEAPON_CATEGORY_BOW);
        let item = match part.named.equipment {
            Some(equipment) if !quiver => ItemColor {
                model_parts: u32::from(equipment.model_parts),
                color_no: i32::from(equipment.color_no),
            },
            _ => ItemColor {
                model_parts: 0,
                color_no: -1,
            },
        };
        let archive = part.file.archive.clone().unwrap_or_default();
        let model = ClientModel {
            model: &part.model,
            path: &part.file.path,
            archive: &archive,
            montage: part.montage.as_ref(),
            item,
            edit: edit_part.map(|part| ClientEdit {
                bytes: &look.edit_file.bytes,
                shown: &look.edit_file.shown,
                part,
            }),
        };
        let (exported, tree) = model::client::export(files, &model, &label)?;
        let path = args.out.join(&label).join(format!("{label}.gltf"));
        let mut lines = Vec::new();
        write_files(&path, &label, &exported, &mut lines)?;
        let shown = match drawn {
            Some(drawn) => format!("{drawn:?}"),
            None => "every part".to_owned(),
        };
        writeln!(out, "part\t{label}\t{}\tdraws {shown}", part.file.shown)?;
        out.write_all(&lines)?;
        written.push(Written {
            label,
            document: exported.document,
            tree,
        });
    }
    Ok(written)
}

/// The look's dependency tree: the equipment file, with each file the look read and each
/// model's tree under it; the body edit's part in the face's pose is not applied.
fn tree(look: &Look, extra: &[Found], written: Vec<Written>) -> Node {
    let mut nodes: Vec<Node> = look.files.iter().map(Found::node).collect();
    let mut root = look.equipment.node();
    root.edge = None;
    let mut edit = look.edit_file.node();
    edit.not_applied.push(format!(
        "the body edit's part in the face's pose (cpCharacterEdit::adjustFacial): the face \
         joints' scale times mHeadScale and joint {NECK_JOINT}'s pose by the neck constraint \
         mpCnsEdit[31] (cpCharacterEdit::calcBodyEdit); the face joints are posed at a head \
         scale of 1 and joint {NECK_JOINT} at its bind pose"
    ));
    nodes.push(edit);
    nodes.extend(extra.iter().map(Found::node));
    for part in written {
        if let Some(mut tree) = part.tree {
            tree.edge = Some(Edge::EquipModel { slot: part.label });
            nodes.push(tree);
        }
    }
    nodes.sort_by(|a, b| (&a.edge, &a.key).cmp(&(&b.edge, &b.key)));
    root.children = nodes;
    root
}
