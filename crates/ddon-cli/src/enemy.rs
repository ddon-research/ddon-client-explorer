//! `enemy export <id> [--montage <n>] [--client <dir>] [--strict | --strict-applied] --out <dir>`:
//! an enemy as the game draws it when it appears, with its motions, from the client's archives
//! alone.
//!
//! The enemy's resources are those its archive list's tag names ([`ddon_client::enemy`]), each
//! the entry of the tag's archive with the node's resource id. The model is exported as `model
//! export --client` exports it, into a folder of its own under `--out` with its sidecar, so it
//! still imports alone. The parts it draws are those of the montages the enemy shows when it
//! appears (`ddon_client::enemy::spawn_bits`, `ddon_client::montage_em`): the spawn montage
//! `--montage` names, the game's own a number the server or the layout gives at run time, and
//! the montage status changes that apply at once. Then `<em>.gltf` under `--out` is the scene
//! of the model with its parts drawn ([`crate::scene`]) and every motion list the tag names as
//! its animations ([`crate::motion`]).
//!
//! The output lists the model with the parts it draws, each file written, each rule taken on
//! a run-time value, each motion list, each resource of the enemy's dependency tree that is
//! missing or not applied, and a `completeness` line. An id no archive list holds, a tag with
//! no model and a montage past the montage table are refused by name.

use crate::model::client::{self, ClientFiles, ClientModel, Found, fetch};
use crate::model::lookup::{self, Client, StrictArgs};
use crate::model::{self, Container, write_files};
use crate::motion::{self, ExportOptions, ListSource, ModelDocument, RigSource, RootChoice};
use crate::scene::{self, Part, Placement};
use crate::{Context, Failure, inputs};
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::archive_list::{ArchiveList, ArchiveListArray, ArchiveListTag};
use ddon_client::character_edit::pose::SkeletonJoint;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, ResourceKey};
use ddon_client::dti::ResPathId;
use ddon_client::enemy::{
    self, BIT_MONTAGE, MATERIAL_CHANGE, MODEL, MONTAGE, MOTIONS, SPAWN_MONTAGES, STATUS_CHANGE,
};
use ddon_client::model::{Model, ModelFile};
use ddon_client::montage::color::{ItemColor, MaterialColor};
use ddon_client::montage_em::{ModelMontageEm, MontageEm};
use ddon_client::tbl2::{BitTable, EnemyStatusChange};
use ddon_client_fs::{Node, Origin, Resolver};
use glam::Mat4;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The enemy commands.
#[derive(Subcommand, Debug)]
pub(crate) enum EnemyCommand {
    /// Write an enemy as the game draws it when it appears: its model in a folder of its own
    /// with its sidecar, and one glTF scene of the model with the parts its montages draw and
    /// its motion lists as animations; then list the parts, each resource missing or not
    /// applied, and the completeness line.
    Export(ExportArgs),
}

/// `enemy export`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The enemy id: `0x010100`, `em010100`, or a decimal number.
    #[arg(value_parser = parse_id)]
    id: u32,
    /// The spawn montage, which the server or the layout gives at run time: a number below 5
    /// and below the montage table's length.
    #[arg(long, default_value_t = 0)]
    montage: u32,
    /// The client folder (its native folder or `rom`); without it, the one `DDON_CLIENT_DIR`
    /// names.
    #[arg(long)]
    client: Option<PathBuf>,
    /// The folder to write the model and the scene in.
    #[arg(long)]
    out: PathBuf,
    #[command(flatten)]
    strict: StrictArgs,
}

/// An enemy id: hexadecimal after `0x` or `em`, else decimal.
fn parse_id(text: &str) -> Result<u32, String> {
    let lower = text.to_ascii_lowercase();
    let parsed = match lower
        .strip_prefix("0x")
        .or_else(|| lower.strip_prefix("em"))
    {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => lower.parse(),
    };
    parsed.map_err(|error| format!("{text}: not an enemy id ({error})"))
}

/// Runs an enemy command.
pub(crate) fn run(
    command: &EnemyCommand,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    match command {
        EnemyCommand::Export(args) => export(args, context, out),
    }
}

/// The enemy's resources the export reads, each found in the tag's archive.
#[derive(Default)]
struct Read {
    model: Option<Found>,
    material: Option<Found>,
    montage: Option<Found>,
    bits: Option<Found>,
    changes: Option<Found>,
    motions: Vec<Found>,
    /// The nodes of every other resource, and of each one not found.
    other: Vec<Node>,
}

/// Whether `archive` (relative to `rom`) is `arc_path`'s archive: without ASCII case, either
/// separator.
fn same_archive(archive: &Path, arc_path: &str) -> bool {
    let shown = archive.to_string_lossy().replace('\\', "/");
    shown.eq_ignore_ascii_case(&format!("{}.arc", arc_path.replace('\\', "/")))
}

/// `enemy export`.
fn export(args: &ExportArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let opened = client::open(args.client.as_ref(), context)?;
    let layout = Layout::Pc;
    let reader = opened.reader();
    let files = opened.files(&reader)?;
    let client = &opened.client;
    let name = enemy::archive_name(args.id);
    let tag_id = enemy::tag(args.id);
    let list_path = enemy::list_path(tag_id);
    let any = client::resolver(&files, None);
    let list_key = ResourceKey::of_class(ArchiveListArray::CLASS, &list_path)
        .ok_or_else(|| Failure::Refused("rArchiveListArray has no DTI id".to_owned()))?;
    let refused = |why: String| Failure::Refused(format!("{name}: {why}"));
    let list_file =
        fetch(&any, client, &Edge::ArchiveList, &list_key).map_err(|failure| match failure {
            Failure::Refused(why) => refused(format!("no enemy of this id: {why}")),
            other => other,
        })?;
    let list = ArchiveListArray::read(&list_file.bytes, layout)
        .map_err(|error| refused(format!("{}: {error}", list_file.shown)))?;
    let list = list
        .list()
        .ok_or_else(|| refused(format!("{}: a version with no layout", list_file.shown)))?;
    let tag = list.tag(tag_id).ok_or_else(|| {
        refused(format!(
            "no enemy of this id: {} holds no tag 0x{tag_id:08x}",
            list_file.shown
        ))
    })?;
    let arc_path = list
        .arc_path(tag)
        .map(|path| String::from_utf8_lossy(path.as_bytes()).into_owned())
        .ok_or_else(|| refused(format!("tag 0x{tag_id:08x} names no archive")))?;
    let arc_file = PathBuf::from(format!("{arc_path}.arc"));
    let own = client::resolver(&files, Some(&arc_file));
    let mut read = read_resources(client, &own, list, tag, &arc_path);
    let Some(model_file) = read.model.take() else {
        return Err(refused(format!(
            "tag 0x{tag_id:08x} names no RES_ID_MODEL in {arc_path}: an enemy drawn through an \
             equipment preset, which enemy export does not follow"
        )));
    };
    let model = read_model(&model_file, layout)?;
    let montage = read
        .montage
        .as_ref()
        .map(|found| read_montage(found, layout))
        .transpose()?;
    let drawn = drawn_parts(args, &name, montage.as_ref(), &read, out)?;
    let colours = montage.as_ref().map_or_else(ColourSet::default, |montage| {
        colour_set(montage, args.montage, model.materials.len())
    });
    let written = write_model(
        args,
        &files,
        &model_file,
        &model,
        drawn.as_ref(),
        &colours,
        out,
    )?;
    let scene_name = name.to_ascii_lowercase();
    write_scene(args, &scene_name, &written.scene, &read.motions, out)?;
    let tree = tree(
        &list_file,
        &model_file,
        written.tree,
        &read,
        colours.not_applied,
        &written.label,
    );
    let findings = lookup::report(&tree, &name, args.strict.strictness(), out)?;
    match findings {
        0 => Ok(()),
        count => Err(Failure::Findings(count)),
    }
}

/// The resources `tag` names, each fetched from the tag's archive `arc_path` where the export
/// reads it.
fn read_resources(
    client: &Client,
    own: &Resolver<'_>,
    list: &ArchiveList,
    tag: &ArchiveListTag,
    arc_path: &str,
) -> Read {
    let mut read = Read::default();
    for resource in enemy::resources(list, tag) {
        let edge = Edge::ListNode {
            name: resource.name(),
        };
        let key = ResourceKey::Id(ResPathId(resource.node.res_id));
        let in_tag = client
            .index
            .holders_of_key(ResPathId(resource.node.res_id))
            .iter()
            .any(|holder| same_archive(client.index.archive_of(holder), arc_path));
        let slot = match resource.kind {
            Some(MODEL) => Some(&mut read.model),
            Some(MATERIAL_CHANGE) => Some(&mut read.material),
            Some(MONTAGE) => Some(&mut read.montage),
            Some(BIT_MONTAGE) => Some(&mut read.bits),
            Some(STATUS_CHANGE) => Some(&mut read.changes),
            _ => None,
        };
        let motion = resource.kind.is_some_and(|kind| MOTIONS.contains(&kind));
        let wanted = slot.is_some() || motion;
        let found = if wanted && in_tag {
            fetch(own, client, &edge, &key).ok()
        } else {
            None
        };
        match (found, slot) {
            (Some(found), Some(slot)) => *slot = Some(found),
            (Some(found), None) => read.motions.push(found),
            (None, _) => {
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
                read.other.push(Node {
                    edge: Some(edge),
                    key,
                    origin,
                    unreadable: None,
                    not_applied,
                    children: Vec::new(),
                });
            }
        }
    }
    read
}

/// The model written into its folder: its label, the scene of it with `drawn`'s parts, and its
/// dependency tree.
struct WrittenModel {
    label: String,
    scene: Vec<u8>,
    tree: Option<Node>,
}

/// `model` exported into its folder under `--out` with `colours`' set written over its
/// materials, with a `part` line and a `colours` line for the set, and the scene of it with the
/// parts `drawn` names (every part for `None`) at its joints' rest.
fn write_model(
    args: &ExportArgs,
    files: &ClientFiles<'_>,
    model_file: &Found,
    model: &Model,
    drawn: Option<&BTreeSet<u16>>,
    colours: &ColourSet,
    out: &mut impl Write,
) -> Result<WrittenModel, Failure> {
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
    let (exported, tree) = model::client::export(files, &part, &label)?;
    let part_path = args.out.join(&label).join(format!("{label}.gltf"));
    let mut lines = Vec::new();
    write_files(&part_path, &label, &exported, &mut lines)?;
    let shown = match drawn {
        Some(drawn) => format!("{drawn:?}"),
        None => "every part".to_owned(),
    };
    writeln!(out, "part\t{label}\t{}\tdraws {shown}", model_file.shown)?;
    if let Some(applied) = &colours.applied {
        let slots: Vec<u32> = colours.set.iter().map(|color| color.slot).collect();
        writeln!(out, "colours\t{label}\t{applied}\tmaterials {slots:?}")?;
    }
    out.write_all(&lines)?;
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
        .map_err(|error| Failure::Refused(format!("{label}: {}", error.0)))?;
    Ok(WrittenModel { label, scene, tree })
}

/// The model of `found`, refused by its file where it does not read.
fn read_model(found: &Found, layout: Layout) -> Result<Model, Failure> {
    match ModelFile::read(&found.bytes, layout) {
        Ok(ModelFile::V210(model)) => Ok(model),
        Ok(ModelFile::Unknown { version, .. }) => Err(Failure::Refused(format!(
            "{}: model version {version} has no layout here",
            found.shown
        ))),
        Err(error) => Err(Failure::Refused(format!("{}: {error}", found.shown))),
    }
}

/// The montage of `found`, refused by its file where it does not read.
fn read_montage(found: &Found, layout: Layout) -> Result<MontageEm, Failure> {
    match ModelMontageEm::read(&found.bytes, layout) {
        Ok(ModelMontageEm::V2(montage)) => Ok(montage),
        Ok(ModelMontageEm::Unknown { version, .. }) => Err(Failure::Refused(format!(
            "{}: montage version {version} has no layout here",
            found.shown
        ))),
        Err(error) => Err(Failure::Refused(format!("{}: {error}", found.shown))),
    }
}

/// The parts the enemy's montages draw when it appears, with an `inferred` line for each rule
/// taken on a run-time value; `None` (every part) without a montage. A spawn montage past
/// the montage table is refused.
fn drawn_parts(
    args: &ExportArgs,
    name: &str,
    montage: Option<&MontageEm>,
    read: &Read,
    out: &mut impl Write,
) -> Result<Option<BTreeSet<u16>>, Failure> {
    let refused = |why: String| Failure::Refused(format!("{name}: {why}"));
    let Some(montage) = montage else {
        writeln!(out, "note\t{name}\tno RES_ID_MONTAGE: every part drawn")?;
        return Ok(None);
    };
    let table = u32::try_from(montage.mindex.len()).unwrap_or(u32::MAX);
    if args.montage >= SPAWN_MONTAGES.min(table) {
        return Err(refused(format!(
            "montage {} is past the montage table: montage_max {table}, and the spawn \
             montage is taken modulo {SPAWN_MONTAGES}",
            args.montage
        )));
    }
    let changes = read
        .changes
        .as_ref()
        .map(|found| {
            EnemyStatusChange::read(&found.bytes, Layout::Pc)
                .map_err(|error| refused(format!("{}: {error}", found.shown)))
        })
        .transpose()?;
    let bits = read
        .bits
        .as_ref()
        .map(|found| {
            BitTable::read(&found.bytes, Layout::Pc)
                .map_err(|error| refused(format!("{}: {error}", found.shown)))
        })
        .transpose()?;
    let spawn = enemy::spawn_bits(args.montage, changes.as_ref(), bits.as_ref())
        .map_err(|error| refused(error.to_string()))?;
    writeln!(
        out,
        "inferred\t{name}\tthe spawn montage {}: the server's m_ucMontageFixNo, or \
         mMontageRandom with the layout's set number, gives it at run time",
        args.montage
    )?;
    writeln!(
        out,
        "inferred\t{name}\tthe montage status changes of group 0, sub-group 0, applied at once \
         ({:?}); mMontageBitProg 0; the eyelids montage 70 not applied",
        spawn.applied
    )?;
    let montages: Vec<u32> = spawn.bits.montages().collect();
    writeln!(out, "montages\t{name}\t{montages:?}")?;
    let visible = montage
        .visible(spawn.bits)
        .map_err(|error| refused(error.to_string()))?;
    Ok(Some(visible.drawn()))
}

/// The scene at `<out>/<name>.gltf`: the model with its drawn parts and, where the tag names
/// motion lists, each list's motions as animations, with a `list` line each.
fn write_scene(
    args: &ExportArgs,
    name: &str,
    document: &[u8],
    lists: &[Found],
    out: &mut impl Write,
) -> Result<(), Failure> {
    let path = args.out.join(format!("{name}.gltf"));
    if lists.is_empty() {
        inputs::write(&path, document).map_err(Failure::Output)?;
        writeln!(out, "wrote\t{}", path.display())?;
        return Ok(());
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
    let buffer = |uri: &str| motion::buffer_under(&args.out, uri);
    let rig = RigSource::Model(ModelDocument {
        document,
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
        .map_err(|error| Failure::Refused(format!("{name}: the motions: {}", error.0)))?;
    let sidecar = serde_json::to_vec(&exported.sidecar)
        .map_err(|error| Failure::Refused(format!("the sidecar does not write: {error}")))?;
    let mut written = vec![(path.clone(), exported.document.as_slice())];
    if let Some(buffer) = &exported.buffer {
        written.push((args.out.join(format!("{name}.bin")), buffer.as_slice()));
    }
    let sidecar_path = inputs::with_suffix(&path, "ddon-motion.json");
    written.push((sidecar_path, sidecar.as_slice()));
    for (file, bytes) in written {
        inputs::write(&file, bytes).map_err(Failure::Output)?;
        writeln!(out, "wrote\t{}", file.display())?;
    }
    for list in &exported.lists {
        writeln!(
            out,
            "list\t{}\tmotions {}\ttracks {}\td_motion {}",
            list.name, list.motions, list.tracks, list.d_motion
        )?;
        for (index, why) in &list.refused {
            writeln!(out, "not-exported\t{}_{index:03}\t{why}", list.name)?;
        }
    }
    Ok(())
}

/// The colour set an enemy's montage writes over its model's materials.
#[derive(Default)]
struct ColourSet {
    /// Each record's colours for a material the model has.
    set: Vec<MaterialColor>,
    /// The set and montage, where one is written.
    applied: Option<String>,
    /// What of the set is not written, by name.
    not_applied: Vec<String>,
}

/// The colour set `applyCore`'s `setColor` writes with the spawn montage `spawn`'s first-set
/// montage, over a model of `materials` materials: none for a `modelColor` below 0; a set past
/// the montage's `color_num` and a record whose material the model lacks are named, and not
/// written.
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

/// The enemy's dependency tree: the archive list, with each resource its tag names under it,
/// the model's own tree under the model, and `colour` not applied on the montage.
fn tree(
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
    nodes.extend(read.motions.iter().map(Found::node));
    nodes.sort_by(|a, b| (&a.edge, &a.key).cmp(&(&b.edge, &b.key)));
    root.children = nodes;
    root
}
