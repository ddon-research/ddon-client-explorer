//! Every stage's dependency tree, resolved through the archive index alone: each node counted
//! by edge and status, and each node missing or unreadable by its reason; and the White Dragon
//! Temple (stage 200) through `stage deps --json`, checked for its scenery and object models,
//! its collision meshes, its model-less objects, its non-player characters and its one
//! render target.

use crate::support::{FamilyInfo, walked};
use ddon_cli::verify::{self, Files};
use ddon_cli::{Context, run};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, Reading, ResourceKey};
use ddon_client::shader::Shader;
use ddon_client::stage_info::StageInfo;
use ddon_client_fs::{
    ArchiveIndex, ClientArchives, ClientFolder, EFFECT_FILE, Node, Origin, Resolver, Status,
    archive_paths, layouts, object_table, read_range, stage_infos,
};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(crate) const FAMILY: FamilyInfo = FamilyInfo::NONE;

/// A node's edge kind, for the counts.
fn kind(edge: Option<&Edge>) -> String {
    let Some(edge) = edge else {
        return "stage info".to_owned();
    };
    match edge {
        Edge::SchedulerUnit { prop, .. } => format!("scheduler unit {prop}"),
        Edge::LayoutFile { .. } => "layout file".to_owned(),
        Edge::LayoutUnit { .. } => "object".to_owned(),
        Edge::Npc { .. } => "npc".to_owned(),
        Edge::Enemy { .. } => "enemy".to_owned(),
        Edge::Condition { .. } => "condition".to_owned(),
        Edge::Texture { .. } => "texture".to_owned(),
        Edge::Collision { role, .. } => format!("collision {role}"),
        Edge::Zone { role, .. } => format!("zone {role}"),
        other => other.to_string(),
    }
}

/// Why a node is missing or not applied, cut for the counts.
fn reason(node: &Node) -> String {
    let why = match (&node.origin, &node.unreadable) {
        (_, Some(why)) => format!("unreadable: {why}"),
        (Origin::RunTimeOnly { .. }, _) => "run-time only".to_owned(),
        (Origin::Absent { held_as, .. }, _) if held_as.is_empty() => "absent".to_owned(),
        (Origin::Absent { held_as, .. }, _) => format!("absent: held as {}", held_as.join("+")),
        _ => node.not_applied.join("; "),
    };
    why.chars().take(90).collect()
}

/// The counts of a set of stages' trees.
#[derive(Default)]
struct Tally {
    stages: usize,
    /// Nodes by edge kind and status.
    nodes: BTreeMap<(String, Status), usize>,
    /// Nodes neither resolved nor not applied, by edge kind and reason.
    missing: BTreeMap<(String, String), usize>,
    /// Stage infos that did not read.
    unread: Vec<String>,
}

impl Tally {
    fn merge(mut self, other: Self) -> Self {
        self.stages += other.stages;
        for (key, count) in other.nodes {
            *self.nodes.entry(key).or_default() += count;
        }
        for (key, count) in other.missing {
            *self.missing.entry(key).or_default() += count;
        }
        self.unread.extend(other.unread);
        self
    }

    /// Counts each node of one stage's tree.
    fn count(&mut self, tree: &Node) {
        for placed in tree.walk() {
            let node = placed.node;
            let edge = kind(node.edge.as_ref());
            let status = node.status();
            *self.nodes.entry((edge.clone(), status)).or_default() += 1;
            if status.missing() {
                *self.missing.entry((edge, reason(node))).or_default() += 1;
            }
        }
    }

    /// Prints the counts, one line each.
    fn report(&self) {
        eprintln!(
            "conformance: stage deps: {} stage infos, {} unread",
            self.stages,
            self.unread.len()
        );
        for ((edge, status), count) in &self.nodes {
            eprintln!("conformance: stage deps: {edge}: {status:?}: {count}");
        }
        for ((edge, why), count) in &self.missing {
            eprintln!("conformance: stage deps: missing: {edge}: {why}: {count}");
        }
    }

    /// The missing nodes whose reason starts with `prefix`.
    fn missing_as(&self, prefix: &str) -> usize {
        self.missing
            .iter()
            .filter(|((_, why), _)| why.starts_with(prefix))
            .map(|(_, count)| count)
            .sum()
    }
}

#[test]
#[ignore = "milestone: every stage, through the index of every archive"]
fn every_stage_s_dependencies_resolve_through_the_index() {
    let Some((rom, _)) = walked() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let shader = Shader::read(
        &std::fs::read(native.join(EFFECT_FILE)).expect("the effect file reads"),
        Layout::Pc,
    )
    .expect("the effect file parses");
    let effect = shader.effect().expect("an effect version with layouts");
    let archives = archive_paths(&rom).expect("the archives list");
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let read =
        |archive: &Path, offset: u64, len: usize| read_range(&rom.join(archive), offset, len);
    let index = ArchiveIndex::build(&archives, &read, &cipher);
    let base = Resolver {
        native: Some(native.clone()),
        archives: Some(ClientArchives {
            index: &index,
            read: &read,
            cipher: &cipher,
            own: None,
        }),
        ..Resolver::default()
    };
    let objects = object_table(&base).expect("the object parameter table reads");
    let reading = Reading {
        layout: Layout::Pc,
        effect: Some(effect),
        objects: Some(&objects),
    };
    let infos = stage_infos(&index);
    let tally = infos
        .par_iter()
        .map(|holder| {
            let mut tally = Tally {
                stages: 1,
                ..Tally::default()
            };
            let path = holder.info.path_text();
            let own = index.archive_of(holder);
            if !matches!(
                index
                    .read_entry(holder, &read, &cipher)
                    .map(|bytes| StageInfo::read(&bytes, Layout::Pc)),
                Ok(Ok(StageInfo::V81(_)))
            ) {
                tally.unread.push(path);
                return tally;
            }
            let resolver = Resolver {
                native: Some(native.clone()),
                archives: Some(ClientArchives {
                    index: &index,
                    read: &read,
                    cipher: &cipher,
                    own: Some(own),
                }),
                ..Resolver::default()
            };
            let key = ResourceKey::of_class(StageInfo::CLASS, &path).expect("rStageInfo's id");
            let tree = resolver.tree_with(&key, layouts(&index, own), &reading);
            tally.count(&tree);
            tally
        })
        .reduce(Tally::default, Tally::merge);
    tally.report();
    assert_eq!(tally.stages, infos.len());
    assert!(tally.unread.is_empty(), "{:?}", tally.unread);
    let unreadable = tally.missing_as("unreadable");
    assert_eq!(unreadable, 0, "every file a stage names reads");
    let absent = tally.missing_as("absent");
    assert!(
        absent <= ABSENT,
        "{absent} nodes absent, past the {ABSENT} allowed"
    );
}

/// The most nodes of every stage's tree that no route finds: two object units with no record,
/// and two object collisions no archive holds. A resolved one lowers it, and nothing raises it.
const ABSENT: usize = 4;

/// The tree `stage deps 200 --json` prints, and its completeness line.
fn stage_200(rom: &Path) -> (Node, String) {
    let context = Context {
        client_from_env: ClientFolder::resolve(Some(rom.as_os_str().to_owned()), Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: verify::walk,
            read: |path| std::fs::read(path),
        },
    };
    let args = ["ddon-client-explorer", "stage", "deps", "200", "--json"].map(str::to_owned);
    let mut output = Vec::new();
    run(args.to_vec(), &context, &mut output).expect("stage deps runs");
    let output = String::from_utf8(output).expect("UTF-8");
    let mut lines = output.lines();
    assert_eq!(
        lines.next(),
        Some("stage\t200\tThe White Dragon Temple\tscr\\st0200\\etc\\st0200.sti")
    );
    let mut json = String::new();
    for line in lines.by_ref() {
        json.push_str(line);
        json.push('\n');
        if line == "}" {
            break;
        }
    }
    let completeness = output
        .lines()
        .find(|line| line.starts_with("completeness\t"))
        .unwrap_or_default()
        .to_owned();
    (
        serde_json::from_str(&json).expect("the tree reads"),
        completeness,
    )
}

#[test]
#[ignore = "milestone: the index of every archive"]
fn stage_200_resolves_its_models_and_marks_its_npcs() {
    let Some((rom, _)) = walked() else {
        return;
    };
    let (tree, completeness) = stage_200(&rom);
    let walked = tree.walk();
    let keys = |wanted: &dyn Fn(&Node) -> bool| -> BTreeSet<String> {
        walked
            .iter()
            .filter(|placed| wanted(placed.node))
            .map(|placed| placed.node.key.to_string())
            .collect()
    };
    let resolved = |node: &Node| node.status() == Status::Resolved;
    let scenery = keys(&|node| {
        resolved(node)
            && matches!(&node.edge, Some(Edge::SchedulerUnit { prop, .. }) if prop == "mpModel")
            && node.key.type_id() == ddon_client::dti::type_id_of_class("rModel")
    });
    let objects = keys(&|node| resolved(node) && node.edge == Some(Edge::OmModel));
    let collisions =
        keys(&|node| resolved(node) && matches!(node.edge, Some(Edge::Collision { .. })));
    let model_less: BTreeSet<String> = walked
        .iter()
        .filter(|placed| matches!(placed.node.edge, Some(Edge::LayoutUnit { .. })))
        .filter(|placed| {
            !placed
                .node
                .children
                .iter()
                .any(|child| child.edge == Some(Edge::OmModel))
        })
        .map(|placed| {
            placed
                .node
                .edge
                .as_ref()
                .map_or_default(ToString::to_string)
        })
        .collect();
    let npcs = walked
        .iter()
        .filter(|placed| matches!(placed.node.edge, Some(Edge::Npc { .. })))
        .filter(|placed| placed.node.status() == Status::NotApplied)
        .count();
    let run_time: Vec<String> = walked
        .iter()
        .filter(|placed| placed.node.status() == Status::RunTimeOnly)
        .map(|placed| placed.node.key.to_string())
        .collect();
    eprintln!(
        "conformance: stage 200: {} scenery models, {} object models, {} collision meshes, \
         {} model-less objects {model_less:?}, {npcs} npc records, run-time only {run_time:?}; \
         {completeness}",
        scenery.len(),
        objects.len(),
        collisions.len(),
        model_less.len()
    );
    assert_eq!(scenery.len(), 86);
    assert_eq!(objects.len(), 83);
    assert_eq!(collisions.len(), 4);
    assert_eq!(
        model_less,
        [
            "object 511150",
            "object 511151",
            "object 511158",
            "object 522570",
            "object 522590"
        ]
        .map(str::to_owned)
        .into()
    );
    assert_eq!(npcs, 53);
    assert_eq!(run_time, ["scr\\sky\\DDCube4_CM.rtex"]);
}
