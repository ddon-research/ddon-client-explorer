//! Screens' dependency trees: the EXP gauge (`ui\01_hud\gauge_exp` in `ui/uGUIGaugeExp.arc`)
//! with the common screen archive loaded, and the launcher's title (`ui\05_title\title_00` in
//! `launcher/ui/l_uGUITitle.arc`), through `gui deps --json`; and every screen of every archive,
//! each node counted by edge kind and where it was taken from.

use crate::support::{PC, archive_names, rom, run_cli, walked};
use ddon_client::deps::{Edge, Reading, ResourceKey};
use ddon_client::dti::type_id_of_class;
use ddon_client::resolve::Status;
use ddon_client_fs::{ArchiveIndex, ClientArchives, FsSource, Node, Origin, Resolver};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use rayon::prelude::*;
use std::collections::BTreeMap;

/// The tree and the `differing` lines of `gui deps --json` over `args`, which exits clean;
/// `None` without the client folder.
fn tree(args: &[&str]) -> Option<(Node, Vec<String>)> {
    rom().map(|rom| deps(&rom, args))
}

fn deps(rom: &std::path::Path, args: &[&str]) -> (Node, Vec<String>) {
    let rom = rom.to_str().expect("a UTF-8 path");
    let mut argv = vec!["gui", "deps", "--client", rom, "--json", "--strict"];
    argv.extend_from_slice(args);
    let (result, output) = run_cli(&argv);
    assert!(result.is_ok(), "{result:?}\n{output}");
    let lines: Vec<&str> = output.lines().collect();
    let json: Vec<&str> = lines
        .iter()
        .skip(1)
        .take_while(|line| !line.starts_with("differing\t") && !line.starts_with("completeness\t"))
        .copied()
        .collect();
    let tree: Node = serde_json::from_str(&json.join("\n")).expect("the tree reads");
    let differing = lines
        .iter()
        .filter(|line| line.starts_with("differing\t"))
        .map(|line| (*line).to_owned())
        .collect();
    (tree, differing)
}

/// Each node of `tree` but the root: its key, where it was taken from and its page count.
fn taken(tree: &Node) -> Vec<String> {
    tree.walk()
        .iter()
        .skip(1)
        .filter(|placed| !matches!(placed.node.edge, Some(Edge::FontPage { .. })))
        .map(|placed| {
            let node = placed.node;
            let archive = match &node.origin {
                Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. } => {
                    archive.clone()
                }
                other => format!("{other:?}"),
            };
            format!("{} {archive} {}", node.key, node.children.len())
        })
        .collect()
}

#[test]
fn the_exp_gauge_resolves_with_the_common_archive_loaded() {
    let Some((tree, differing)) = tree(&[
        "ui/01_hud/gauge_exp",
        "--archive",
        "ui/uGUIGaugeExp.arc",
        "--loaded",
        "ui/gui_cmn.arc",
    ]) else {
        return;
    };
    assert!(tree.walk().iter().all(|placed| placed.node.status() == Status::Resolved));
    assert_eq!(
        taken(&tree),
        [
            "ui\\01_hud\\hud00_ID.tex ui/gui_cmn.arc 0",
            "ui\\00_common\\window_ID.tex ui/gui_cmn.arc 0",
            "ui\\00_font\\ddo_font_vivi.gfd ui/gui_cmn.arc 2",
            "ui\\00_font\\ddo_font_number03.gfd ui/uGUIGaugeExp.arc 1",
            "ui\\00_font\\ddo_font_jpn_win.gfd ui/gui_cmn.arc 9",
            "ui\\00_font\\ddo_font_rodan_mini.gfd ui/uGUIGaugeExp.arc 1",
        ]
    );
    assert_eq!(
        differing,
        [
            "differing\tgui texture 1\tui\\01_hud\\hud00_ID.tex\tui/gui_cmn.arc\tlauncher/ui/l_uGUITitle.arc",
            "differing\tgui font 0/page 0\tui\\00_font\\ddo_font_vivi_00_ID_HQ.tex\tui/gui_cmn.arc\tlauncher/ui/l_uGUITitle.arc",
        ]
    );
}

#[test]
fn gui_deps_normalizes_mixed_case_and_gui_suffix() {
    let Some((tree, _)) = tree(&[
        "UI/01_HUD/GAUGE_EXP.GUI",
        "--archive",
        "UI\\uGUIGaugeExp.arc",
        "--loaded",
        "ui/gui_cmn.arc",
    ]) else {
        return;
    };
    assert!(
        tree.walk()
            .iter()
            .all(|placed| placed.node.status() == Status::Resolved)
    );
}

#[test]
fn the_launcher_title_resolves_from_its_own_archive() {
    let Some((tree, _)) = tree(&[
        "ui/05_title/title_00",
        "--archive",
        "launcher/ui/l_uGUITitle.arc",
    ]) else {
        return;
    };
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for placed in tree.walk().iter().skip(1) {
        let node = placed.node;
        assert_eq!(node.status(), Status::Resolved, "{}", node.key);
        assert!(
            matches!(&node.origin, Origin::OwnArchive { archive, .. } if archive == "launcher/ui/l_uGUITitle.arc"),
            "{} from {:?}",
            node.key,
            node.origin
        );
        *kinds.entry(kind(node.edge.as_ref())).or_default() += 1;
    }
    assert_eq!(
        kinds,
        BTreeMap::from([
            ("font".to_owned(), 2),
            ("page".to_owned(), 11),
            ("texture".to_owned(), 8),
        ])
    );
}

/// A node's edge kind, for the counts.
fn kind(edge: Option<&Edge>) -> String {
    match edge {
        Some(Edge::GuiTexture { .. }) => "texture",
        Some(Edge::GuiFont { .. }) => "font",
        Some(Edge::FontPage { .. }) => "page",
        Some(Edge::GuiMessage { .. }) => "message",
        Some(Edge::GuiResource { .. }) => "screen",
        Some(Edge::GuiGeneral { .. }) => "general",
        _ => "other",
    }
    .to_owned()
}

/// Where a node was taken from, for the counts.
fn outcome(node: &Node) -> &'static str {
    match (&node.origin, node.status()) {
        (_, Status::Unreadable) => "unreadable",
        (Origin::OwnArchive { .. }, _) => "own archive",
        (Origin::Indexed { .. }, _) => "another archive",
        (Origin::Loose { .. }, _) => "loose",
        (Origin::RunTimeOnly { .. }, _) => "render target",
        (Origin::Absent { .. }, _) => "absent",
    }
}

/// The counts of every screen's tree.
#[derive(Default)]
struct Tally {
    screens: usize,
    /// Nodes by edge kind and where they were taken from.
    nodes: BTreeMap<(String, &'static str), usize>,
    /// Nodes whose path other archives hold with other content.
    differing: usize,
}

impl Tally {
    fn merge(mut self, other: Self) -> Self {
        self.screens += other.screens;
        for (key, count) in other.nodes {
            *self.nodes.entry(key).or_default() += count;
        }
        self.differing += other.differing;
        self
    }

    fn count(&mut self, tree: &Node) {
        self.screens += 1;
        for placed in tree.walk().iter().skip(1) {
            let node = placed.node;
            *self
                .nodes
                .entry((kind(node.edge.as_ref()), outcome(node)))
                .or_default() += 1;
            if matches!(&node.origin, Origin::OwnArchive { differing, .. } | Origin::Indexed { differing, .. } if !differing.is_empty())
            {
                self.differing += 1;
            }
        }
    }
}

#[test]
#[ignore = "milestone: every screen of every archive, through the index of every archive"]
fn every_screen_s_dependencies_resolve_through_the_index() {
    let Some((rom, _)) = walked() else {
        return;
    };
    let source = FsSource::archives(&rom);
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let index = ArchiveIndex::build(&source, &archive_names(&rom), &cipher, PC);
    let gui = type_id_of_class("rGUI").expect("rGUI's id");
    let screens: Vec<_> = index
        .entries()
        .filter(|holder| holder.info.type_id == gui)
        .collect();
    let reading = Reading {
        layout: Layout::Pc,
        effect: None,
        objects: None,
    };
    let tally = screens
        .par_iter()
        .map(|holder| {
            let resolver = Resolver {
                archives: Some(ClientArchives {
                    index: &index,
                    source: &source,
                    cipher: &cipher,
                    own: Some(index.archive_of(holder)),
                }),
                ..Resolver::default()
            };
            let key = ResourceKey::Path {
                type_id: gui,
                path: holder.info.path_text(),
            };
            let mut tally = Tally::default();
            tally.count(&resolver.tree(&key, &reading));
            tally
        })
        .reduce(Tally::default, Tally::merge);
    eprintln!(
        "conformance: gui deps: {} screens, {} nodes with differing holders",
        tally.screens, tally.differing
    );
    for ((edge, outcome), count) in &tally.nodes {
        eprintln!("conformance: gui deps: {edge}: {outcome}: {count}");
    }
    assert_eq!(tally.screens, SCREENS);
    assert_eq!(tally.differing, DIFFERING);
    let counts: Vec<(&str, &str, usize)> = tally
        .nodes
        .iter()
        .map(|((edge, outcome), count)| (edge.as_str(), *outcome, *count))
        .collect();
    assert_eq!(counts, COUNTS);
}

/// The screens the archives hold.
const SCREENS: usize = 484;
/// The nodes whose path other archives hold with other content.
const DIFFERING: usize = 491;
/// The nodes by edge kind and where they were taken from: every one found, none loose, none
/// absent or unreadable, and no screen names a message file.
const COUNTS: &[(&str, &str, usize)] = &[
    ("font", "another archive", 1172),
    ("font", "own archive", 107),
    ("general", "own archive", 1),
    ("other", "own archive", 18),
    ("page", "another archive", 7573),
    ("page", "own archive", 377),
    ("screen", "another archive", 847),
    ("screen", "own archive", 253),
    ("texture", "another archive", 2239),
    ("texture", "own archive", 913),
    ("texture", "render target", 14),
];
