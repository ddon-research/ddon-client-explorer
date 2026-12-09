//! A screen's resources and a font's pages as references, the loaded variant of their paths,
//! and where the resolver takes each from: the own archive, the archives named as loaded, the
//! fixed order, a loose file, nowhere; with the holders whose content differs, a render target
//! and a cycle through an included screen.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::deps::{
    Edge, Named, Need, Reading, Reference, ResourceKey, language_path, loaded_variant,
    platform_path, references,
};
use ddon_client::dti::type_id_of_class;
use ddon_client::index::{ArchiveIndex, ByteSource, SourceName};
use ddon_client::resolve::{ClientArchives, Node, Origin, Resolver, Status};
use ddon_client::source::MemorySource;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::gui::{self, Named as On};
use rstest::rstest;

const OWN: &str = "ui/own.arc";
const SCREEN: &str = "ui\\01_hud\\screen";

fn id(class: &str) -> u32 {
    type_id_of_class(class).expect("the class has a DTI id")
}

fn key(class: &str, path: &str) -> ResourceKey {
    ResourceKey::Path {
        type_id: id(class),
        path: path.to_owned(),
    }
}

const PC: Reading<'static> = Reading {
    layout: Layout::Pc,
    effect: None,
    objects: None,
};

#[rstest]
#[case::a_language_token(Edge::GuiMessage { id: 0 }, "ui\\msg\\word_jpn", Some("eng"), Layout::Pc, Some("ui\\msg\\word_eng"))]
#[case::a_platform_token(Edge::GuiTexture { id: 0 }, "ui\\font_ps4", None, Layout::Pc, Some("ui\\font_win"))]
#[case::both_tokens(Edge::GuiFont { id: 0 }, "ui\\ddo_font_jpn_ps4", Some("eng"), Layout::Pc, Some("ui\\ddo_font_eng_win"))]
#[case::no_token(Edge::GuiTexture { id: 0 }, "ui\\01_hud\\hud00_ID", None, Layout::Pc, None)]
#[case::the_token_as_written(Edge::GuiFont { id: 0 }, "ui\\ddo_font_jpn_win", None, Layout::Pc, None)]
#[case::a_token_naming_neither(Edge::GuiTexture { id: 0 }, "ui\\abc_def", Some("eng"), Layout::Pc, None)]
#[case::a_digit_bounded_language(Edge::GuiTexture { id: 0 }, "ui\\jpn01", Some("eng"), Layout::Pc, Some("ui\\eng01"))]
#[case::a_message_keeps_its_platform(Edge::GuiMessage { id: 0 }, "ui\\word_ps4", None, Layout::Pc, None)]
#[case::the_ps4_platform(Edge::GuiTexture { id: 0 }, "ui\\font_win", None, Layout::Ps4, Some("ui\\font_ps4"))]
#[case::an_edge_without_variants(Edge::Material, "ui\\font_ps4", Some("eng"), Layout::Pc, None)]
#[case::uppercase_tokens(Edge::GuiFont { id: 0 }, "ui\\ddo_font_JPN_PS4", Some("eng"), Layout::Pc, Some("ui\\ddo_font_eng_win"))]
#[case::uppercase_same_token(Edge::GuiFont { id: 0 }, "ui\\ddo_font_JPN_WIN", None, Layout::Pc, None)]
fn a_path_has_its_loaded_variant(
    #[case] edge: Edge,
    #[case] path: &str,
    #[case] language: Option<&str>,
    #[case] layout: Layout,
    #[case] expected: Option<&str>,
) {
    assert_eq!(
        loaded_variant(&edge, path, language, layout).as_deref(),
        expected
    );
}

#[rstest]
#[case::a_language_between_separators("a\\jpn-b.c", "a\\eng-b.c")]
#[case::an_uppercase_language("a\\JPN-b.c", "a\\eng-b.c")]
#[case::a_platform_is_no_language("a\\win_b", "a\\win_b")]
#[case::a_four_letter_token("a\\jpnx_b", "a\\jpnx_b")]
fn a_language_token_is_replaced(#[case] path: &str, #[case] expected: &str) {
    assert_eq!(language_path(path, "eng"), expected);
}

#[rstest]
#[case::each_platform_token("a_ps3\\b-360.wii_one", "a_win\\b-win.win_win")]
#[case::uppercase_platform_tokens("a_PS3\\b-PS4.WII_ONE", "a_win\\b-win.win_win")]
#[case::a_digit_is_no_separator("a\\ps41", "a\\ps41")]
#[case::a_language_is_no_platform("a\\jpn", "a\\jpn")]
fn a_platform_token_is_replaced(#[case] path: &str, #[case] expected: &str) {
    assert_eq!(platform_path(path, "win"), expected);
}

fn reference(edge: Edge, key: ResourceKey) -> Reference {
    Reference {
        edge,
        key,
        need: Need::Required,
    }
}

#[rstest]
#[case::a_texture(On::Texture { rtype: 0, path: Some("ui\\t") }, Some(reference(Edge::GuiTexture { id: 0 }, key("rTexture", "ui\\t"))))]
#[case::a_render_target(On::Texture { rtype: 1, path: Some("ui\\t") }, Some(reference(Edge::GuiTexture { id: 0 }, key("rRenderTargetTexture", "ui\\t"))))]
#[case::a_font(On::Font(Some("ui\\f")), Some(reference(Edge::GuiFont { id: 0 }, key("rGUIFont", "ui\\f"))))]
#[case::a_message(On::Message(Some("ui\\m")), Some(reference(Edge::GuiMessage { id: 0 }, key("rGUIMessage", "ui\\m"))))]
#[case::an_included_screen(On::Screen(Some("ui\\s")), Some(reference(Edge::GuiResource { id: 0 }, key("rGUI", "ui\\s"))))]
#[case::a_general_resource(On::General { dti: id("rTexture"), path: Some("ui\\g") }, Some(reference(Edge::GuiGeneral { id: 0, dti: id("rTexture") }, key("rTexture", "ui\\g"))))]
#[case::a_general_resource_of_an_unknown_class(On::General { dti: 0x0123_4567, path: Some("ui\\g") }, Some(reference(Edge::GuiGeneral { id: 0, dti: 0x0123_4567 }, ResourceKey::Path { type_id: 0x0123_4567, path: "ui\\g".to_owned() })))]
#[case::a_texture_without_a_path(On::Texture { rtype: 0, path: None }, None)]
#[case::a_font_without_a_path(On::Font(None), None)]
fn a_screen_names_each_record(#[case] named: On<'_>, #[case] expected: Option<Reference>) {
    let bytes = gui::screen(&[named]);
    let file = Named {
        type_id: id("rGUI"),
        path: SCREEN,
        bytes: &bytes,
    };
    let found = references(&file, &PC).expect("the screen reads");
    assert_eq!(found, expected.into_iter().collect::<Vec<_>>());
}

#[test]
fn a_font_names_its_pages() {
    let bytes = gui::font("ui\\00_font\\f", 2);
    let file = Named {
        type_id: id("rGUIFont"),
        path: "ui\\00_font\\f",
        bytes: &bytes,
    };
    let found = references(&file, &PC).expect("the font reads");
    assert_eq!(
        found,
        vec![
            reference(
                Edge::FontPage { index: 0 },
                key("rTexture", "ui\\00_font\\f_00_ID_HQ")
            ),
            reference(
                Edge::FontPage { index: 1 },
                key("rTexture", "ui\\00_font\\f_01_ID_HQ")
            ),
        ]
    );
}

/// Where a node was taken from, as a row states it.
fn taken(node: &Node) -> String {
    match &node.origin {
        Origin::Loose { .. } => "loose".to_owned(),
        Origin::OwnArchive {
            archive, differing, ..
        }
        | Origin::Indexed {
            archive, differing, ..
        } if differing.is_empty() => format!("{} {archive}", node.key),
        Origin::OwnArchive {
            archive, differing, ..
        }
        | Origin::Indexed {
            archive, differing, ..
        } => format!(
            "{} {archive} differs from {}",
            node.key,
            differing.join(" ")
        ),
        Origin::RunTimeOnly { holder } => format!("run time {holder}"),
        Origin::Absent { tried, .. } => format!("absent: {}", tried.join("; ")),
    }
}

/// An archive's entry: the archive, the entry's path, class and content.
#[derive(Clone, Debug)]
struct Held {
    archive: &'static str,
    path: &'static str,
    class: &'static str,
    bytes: Vec<u8>,
}

/// A texture entry of `archive` at `path` holding `content`.
fn held(archive: &'static str, path: &'static str, content: &str) -> Held {
    Held {
        archive,
        path,
        class: "rTexture",
        bytes: content.as_bytes().to_vec(),
    }
}

/// The tree of a screen in the own archive naming `named`, with the entries `held` (the own
/// archive's beside the screen), the archives `loaded` and the `loose` files.
fn tree(named: &[On<'_>], held: &[Held], loaded: &[&str], loose: &[&str]) -> Node {
    let mut client = SyntheticClient::pc(None);
    let mut archives: std::collections::BTreeMap<&str, Vec<ArchiveEntry<'_>>> =
        std::collections::BTreeMap::new();
    archives.entry(OWN).or_default().push(ArchiveEntry {
        path: SCREEN,
        class: "rGUI",
        bytes: gui::screen(named),
    });
    for entry in held {
        archives
            .entry(entry.archive)
            .or_default()
            .push(ArchiveEntry {
                path: entry.path,
                class: entry.class,
                bytes: entry.bytes.clone(),
            });
    }
    for (name, entries) in &archives {
        client = client.archive(name, entries);
    }
    let source = client.source();
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let index = ArchiveIndex::build(
        &source,
        &source.names().expect("the names list"),
        &cipher,
        client.build(),
    );
    let folder = MemorySource::new(
        client.build(),
        loose
            .iter()
            .map(|path| (SourceName::Loose((*path).to_owned()), b"loose".to_vec())),
    );
    let resolver = Resolver {
        roots: vec![Box::new(folder) as Box<dyn ByteSource>],
        archives: Some(ClientArchives {
            index: &index,
            source: &source,
            cipher: &cipher,
            own: Some(OWN),
        }),
        loaded: loaded.iter().map(|name| (*name).to_owned()).collect(),
        ..Resolver::default()
    };
    resolver.tree(&key("rGUI", SCREEN), &PC)
}

const TEXTURE: On<'static> = On::Texture {
    rtype: 0,
    path: Some("ui\\t"),
};

#[rstest]
#[case::the_own_archive(&[held(OWN, "ui\\t", "a"), held("ui/a.arc", "ui\\t", "a")], &[], &[], "ui\\t.tex ui/own.arc")]
#[case::a_loaded_archive(&[held("ui/a.arc", "ui\\t", "a"), held("ui/b.arc", "ui\\t", "a")], &["ui/b.arc"], &[], "ui\\t.tex ui/b.arc")]
#[case::the_fixed_order(&[held("ui/a.arc", "ui\\t", "a"), held("ui/b.arc", "ui\\t", "a")], &[], &[], "ui\\t.tex ui/a.arc")]
#[case::a_loose_file(&[held("ui/a.arc", "ui\\t", "a")], &[], &["ui/t.tex"], "loose")]
#[case::holders_that_differ(&[held("ui/a.arc", "ui\\t", "a"), held("ui/b.arc", "ui\\t", "b")], &["ui/b.arc"], &[], "ui\\t.tex ui/b.arc differs from ui/a.arc")]
#[case::nowhere(&[], &[], &[], "absent: loose files under 1 folders; the model's archive ui/own.arc; the index of 1 archives")]
#[case::nowhere_with_loaded_archives(&[], &["ui/b.arc"], &[], "absent: loose files under 1 folders; the model's archive ui/own.arc; the loaded archives ui/b.arc; the index of 1 archives")]
fn a_screens_texture_is_taken_in_the_loaders_order(
    #[case] held: &[Held],
    #[case] loaded: &[&str],
    #[case] loose: &[&str],
    #[case] expected: &str,
) {
    let tree = tree(&[TEXTURE], held, loaded, loose);
    assert_eq!(tree.children.len(), 1);
    assert_eq!(taken(&tree.children[0]), expected);
}

#[rstest]
#[case::the_variant_held(&[held(OWN, "ui\\t_win", "a"), held(OWN, "ui\\t_ps4", "a")], "ui\\t_win.tex ui/own.arc")]
#[case::the_path_as_written(&[held(OWN, "ui\\t_ps4", "a")], "ui\\t_ps4.tex ui/own.arc")]
#[case::neither(&[], "absent: the loaded variant ui\\t_win.tex; loose files under 1 folders; the model's archive ui/own.arc; the index of 1 archives")]
fn a_loaded_variant_is_taken_first(#[case] held: &[Held], #[case] expected: &str) {
    let named = On::Texture {
        rtype: 0,
        path: Some("ui\\t_ps4"),
    };
    let tree = tree(&[named], held, &[], &[]);
    assert_eq!(taken(&tree.children[0]), expected);
}

#[test]
fn a_render_target_is_drawn_at_run_time() {
    let named = On::Texture {
        rtype: 1,
        path: Some("ui\\rt"),
    };
    let tree = tree(
        &[named],
        &[Held {
            class: "rRenderTargetTexture",
            ..held(OWN, "ui\\rt", "rt")
        }],
        &[],
        &[],
    );
    assert_eq!(tree.children[0].status(), Status::RunTimeOnly);
}

#[test]
fn a_font_brings_its_pages_from_its_holders() {
    let font = gui::font("ui\\00_font\\f", 2);
    let tree = tree(
        &[On::Font(Some("ui\\00_font\\f"))],
        &[
            Held {
                class: "rGUIFont",
                bytes: font,
                ..held("ui/cmn.arc", "ui\\00_font\\f", "")
            },
            held("ui/cmn.arc", "ui\\00_font\\f_00_ID_HQ", "0"),
            held("ui/cmn.arc", "ui\\00_font\\f_01_ID_HQ", "1"),
        ],
        &["ui/cmn.arc"],
        &[],
    );
    let found: Vec<String> = tree
        .walk()
        .iter()
        .map(|placed| taken(placed.node))
        .collect();
    assert_eq!(
        found,
        [
            "ui\\01_hud\\screen.gui ui/own.arc",
            "ui\\00_font\\f.gfd ui/cmn.arc",
            "ui\\00_font\\f_00_ID_HQ.tex ui/cmn.arc",
            "ui\\00_font\\f_01_ID_HQ.tex ui/cmn.arc",
        ]
    );
    assert_eq!(tree.completeness().missing, 0);
}

#[test]
fn an_included_screen_that_includes_its_parent_is_a_cycle() {
    let back = gui::screen(&[On::Screen(Some(SCREEN))]);
    let tree = tree(
        &[On::Screen(Some("ui\\inner"))],
        &[Held {
            class: "rGUI",
            bytes: back,
            ..held(OWN, "ui\\inner", "")
        }],
        &[],
        &[],
    );
    let inner = &tree.children[0];
    assert_eq!(inner.status(), Status::Resolved);
    assert_eq!(inner.children[0].status(), Status::Unreadable);
    assert_eq!(inner.children[0].unreadable.as_deref(), Some("cycle"));
}
