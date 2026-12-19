//! The command palette through its API: a query's mode, the actions' shortcuts, their
//! refusals and command lines over a selection, the recent items first; and in the window, an
//! object chosen by its name, a command line copied, Ctrl+F and a refused action.

use crate::common::{ROM, at_once, client_of, no_repaint, stage_client};
use crate::drawn::{type_into, window};
use ddon_client_fs::VersionList;
use ddon_client_test::fixture::stage::STAGE;
use ddon_gui::objects::Kind;
use ddon_gui::palette::{
    self, Action, Cli, ClientShown, FileShown, Item, Line, Mode, Recent, Searched, Selection,
    StageShown,
};
use ddon_gui::ui::{Explorer, Pane};
use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers, OutputCommand};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;
use std::sync::Arc;

#[rstest]
#[case::everything("sky", Mode::Everything, "sky")]
#[case::the_empty_query("", Mode::Everything, "")]
#[case::actions("> show", Mode::Actions, "show")]
#[case::actions_alone(">", Mode::Actions, "")]
#[case::objects_wide("＠ cave", Mode::Objects, "cave")]
#[case::objects_ascii("@cave", Mode::Objects, "cave")]
#[case::a_prefix_after_spaces("  >hex", Mode::Actions, "hex")]
#[case::a_prefix_inside("st>01", Mode::Everything, "st>01")]
fn a_query_s_prefix_names_its_mode(#[case] query: &str, #[case] mode: Mode, #[case] text: &str) {
    assert_eq!(palette::mode(query), (mode, text));
}

#[rstest]
#[case::a_folder(Action::OpenFolder, Some("Ctrl+O"))]
#[case::an_archive(Action::OpenArchive, Some("Ctrl+Shift+O"))]
#[case::rescan(Action::Rescan, Some("F5"))]
#[case::find_a_path(Action::FindPath, Some("Ctrl+F"))]
#[case::copy_text(Action::CopyText, Some("Ctrl+Shift+C"))]
#[case::the_first_pane(Action::Show(Pane::Tree), Some("Alt+1"))]
#[case::the_3d_pane(Action::Show(Pane::Model), Some("Alt+5"))]
#[case::the_last_pane(Action::Show(Pane::Dependencies), Some("Alt+9"))]
#[case::none(Action::ClearFilters, None)]
#[case::a_command_line(Action::Copy(Cli::StageExport), None)]
fn an_action_s_shortcut_is_written_out(#[case] action: Action, #[case] text: Option<&str>) {
    assert_eq!(
        action.shortcut().map(palette::Shortcut::text).as_deref(),
        text
    );
}

#[test]
fn every_shortcut_is_one_action_s() {
    let mut texts: Vec<String> = Action::all()
        .into_iter()
        .filter_map(|action| Some(action.shortcut()?.text()))
        .collect();
    let all = texts.len();
    texts.sort();
    texts.dedup();
    assert_eq!(texts.len(), all);
}

const FOLDER: ClientShown<'static> = ClientShown { rom: Some(ROM) };
const ARCHIVE: ClientShown<'static> = ClientShown { rom: None };
const MATERIAL: FileShown<'static> = FileShown {
    class: "rMaterial",
    path: "obj\\m01\\m01",
    archive: "obj/m01.arc",
};
const SCREEN: FileShown<'static> = FileShown {
    class: "rGUI",
    path: "ui\\menu",
    archive: "ui/menu.arc",
};

/// A selection of `client`, `file` and the object `object`.
fn selected(
    client: Option<ClientShown<'static>>,
    file: Option<FileShown<'static>>,
    object: Option<(Kind, &'static str)>,
) -> Selection<'static> {
    Selection {
        client,
        file,
        object,
        ..Selection::default()
    }
}

#[rstest]
#[case::fields(
    Cli::Fields,
    selected(None, Some(MATERIAL), None),
    Ok("ddon-client-explorer fields rMaterial")
)]
#[case::fields_with_no_file(
    Cli::Fields,
    selected(Some(FOLDER), None, None),
    Err("no file is selected")
)]
#[case::gui_deps(
    Cli::GuiDeps,
    selected(Some(FOLDER), Some(SCREEN), None),
    Ok(r#"ddon-client-explorer gui deps "ui\menu" --archive "ui/menu.arc" --client "D:/client/nativePC/rom""#)
)]
#[case::gui_deps_of_another_class(
    Cli::GuiDeps,
    selected(Some(FOLDER), Some(MATERIAL), None),
    Err("gui deps reads a screen (rGUI), not rMaterial")
)]
#[case::stage_deps(
    Cli::StageDeps,
    selected(Some(FOLDER), None, Some((Kind::Stage, "7"))),
    Ok(r#"ddon-client-explorer stage deps 7 --client "D:/client/nativePC/rom""#)
)]
#[case::stage_export(
    Cli::StageExport,
    selected(Some(FOLDER), None, Some((Kind::Stage, "7"))),
    Ok(r#"ddon-client-explorer stage export 7 --client "D:/client/nativePC/rom" --out stage7"#)
)]
#[case::enemy_export(
    Cli::EnemyExport,
    selected(Some(FOLDER), None, Some((Kind::Enemy, "0x010100"))),
    Ok(r#"ddon-client-explorer enemy export 0x010100 --client "D:/client/nativePC/rom" --out enemy0x010100"#)
)]
#[case::npc_export(
    Cli::NpcExport,
    selected(Some(FOLDER), None, Some((Kind::Npc, "12"))),
    Ok(r#"ddon-client-explorer npc export 12 --client "D:/client/nativePC/rom" --out npc12"#)
)]
#[case::another_kind(
    Cli::EnemyExport,
    selected(Some(FOLDER), None, Some((Kind::Stage, "7"))),
    Err("the command takes one of the Enemies, and the object chosen is one of the Stages")
)]
#[case::nothing_chosen(
    Cli::StageExport,
    selected(Some(FOLDER), None, None),
    Err("no stage is chosen in the Objects pane")
)]
#[case::one_archive(
    Cli::StageDeps,
    selected(Some(ARCHIVE), None, Some((Kind::Stage, "7"))),
    Err("one archive is open: the command reads a client folder")
)]
#[case::no_client(Cli::StageDeps, selected(None, None, None), Err("no client is open"))]
fn a_command_line_acts_on_the_selection(
    #[case] cli: Cli,
    #[case] selection: Selection<'static>,
    #[case] line: Result<&str, &str>,
) {
    assert_eq!(
        cli.line(&selection),
        line.map(str::to_owned).map_err(str::to_owned)
    );
}

#[rstest]
#[case::open_with_nothing(Action::OpenFolder, Selection::default(), None)]
#[case::rescan_a_folder(Action::Rescan, selected(Some(FOLDER), None, None), None)]
#[case::rescan_one_archive(
    Action::Rescan,
    selected(Some(ARCHIVE), None, None),
    Some("one archive is open: there is no folder to rescan")
)]
#[case::rescan_nothing(Action::Rescan, Selection::default(), Some("no client is open"))]
#[case::clear_no_filter(Action::ClearFilters, Selection::default(), Some("no filter is set"))]
#[case::clear_a_filter(Action::ClearFilters, Selection { filtered: true, ..Selection::default() }, None)]
#[case::find_with_no_client(Action::FindPath, Selection::default(), Some("no client is open"))]
#[case::the_tree_always(Action::Show(Pane::Tree), Selection::default(), None)]
#[case::a_content_tab_with_no_file(
    Action::Show(Pane::Hex),
    Selection::default(),
    Some("no file is selected")
)]
#[case::the_3d_tab_of_a_material(
    Action::Show(Pane::Model),
    selected(Some(FOLDER), Some(MATERIAL), None),
    Some("the 3D tab shows models, collisions and stages, not rMaterial")
)]
#[case::the_3d_tab_of_a_stage_shown(
    Action::Show(Pane::Model),
    Selection { stage: StageShown::Shown, ..selected(Some(FOLDER), Some(MATERIAL), None) },
    None
)]
#[case::the_hex_tab_of_a_file(
    Action::Show(Pane::Hex),
    selected(Some(FOLDER), Some(MATERIAL), None),
    None
)]
#[case::no_stage(Action::ShowStage, Selection::default(), Some("no stage is chosen"))]
#[case::a_stage(Action::ShowStage, Selection { stage: StageShown::Chosen, ..Selection::default() }, None)]
#[case::text_not_read(
    Action::CopyText,
    selected(None, Some(MATERIAL), None),
    Some("the file's text is not read yet")
)]
#[case::text_read(Action::CopyText, Selection { text_read: true, ..selected(None, Some(MATERIAL), None) }, None)]
#[case::a_command_refused(
    Action::Copy(Cli::Fields),
    Selection::default(),
    Some("no file is selected")
)]
fn an_action_that_does_not_apply_says_why(
    #[case] action: Action,
    #[case] selection: Selection<'static>,
    #[case] refused: Option<&str>,
) {
    assert_eq!(action.refusal(&selection).as_deref(), refused);
}

/// The palette's lines for `query` over two objects and two paths.
fn lines(query: &str, recent: &Recent) -> Vec<Line> {
    let objects = [
        (0, "Stages: Cave (7)".to_owned()),
        (1, "Enemies: Goblin (0x010100)".to_owned()),
    ];
    let paths = [
        (0, "stage/st01/cave.tex".to_owned()),
        (1, "obj/m01/m01.mrl".to_owned()),
    ];
    let searched = Searched {
        objects: objects.into_iter(),
        paths: paths.into_iter(),
    };
    palette::matches(query, &Selection::default(), searched, recent, 50)
}

#[rstest]
#[case::everything("cave", &[Item::Object(0), Item::Path(0)])]
#[case::actions_alone("> cave", &[])]
#[case::objects_alone("＠cave", &[Item::Object(0)])]
#[case::every_object("@", &[Item::Object(0), Item::Object(1)])]
#[case::nothing("dragon", &[])]
fn a_query_lists_what_its_mode_names(#[case] query: &str, #[case] items: &[Item]) {
    let found: Vec<Item> = lines(query, &Recent::default())
        .into_iter()
        .map(|line| line.item)
        .collect();
    assert_eq!(found, items);
}

#[rstest]
#[case::cjk_suffix("龍の剣", "の剣", true)]
#[case::mixed_ascii_suffix("テスト.arc", ".arc", true)]
#[case::accented_suffix("café", "fé", true)]
#[case::digit_prefix("boss_100_hp", "100_hp", true)]
#[case::zero_prefix("item_00_a", "00_a", true)]
#[case::combining_exact("a\u{301}", "a\u{301}", true)]
#[case::combining_mismatch("e\u{301}é", "eé", false)]
#[case::full_fold_dotted_i("İ", "i\u{307}", true)]
#[case::lone_combining_mark_inside_fold("İ", "\u{307}", false)]
fn palette_matches_unicode_digits_and_combining_marks(
    #[case] name: &str,
    #[case] query: &str,
    #[case] expected: bool,
) {
    let searched = Searched {
        objects: [(0, name.to_owned())].into_iter(),
        paths: std::iter::empty(),
    };
    let found = palette::matches(
        &format!("@{query}"),
        &Selection::default(),
        searched,
        &Recent::default(),
        10,
    );
    assert_eq!(
        found.iter().any(|line| line.item == Item::Object(0)),
        expected,
        "{name:?} vs {query:?}"
    );
}

#[test]
fn the_actions_list_their_shortcut_and_refusal() {
    let found = lines("> rescan", &Recent::default());
    assert_eq!(
        found,
        [Line {
            item: Item::Action(Action::Rescan),
            name: "Rescan the client folder".to_owned(),
            shortcut: Some("F5".to_owned()),
            refused: Some("no client is open".to_owned()),
        }]
    );
}

#[rstest]
#[case::none_run(&[], Item::Action(Action::CopyText))]
#[case::one_run(&[Item::Path(0)], Item::Path(0))]
#[case::the_latest_first(&[Item::Path(1), Item::Object(0)], Item::Object(0))]
#[case::run_again(&[Item::Object(0), Item::Path(1), Item::Object(0)], Item::Object(0))]
fn the_items_run_lately_come_first(#[case] ran: &[Item], #[case] first: Item) {
    let mut recent = Recent::default();
    for item in ran {
        recent.ran(*item);
    }
    let found = lines("t", &recent);
    assert_eq!(found.first().map(|line| line.item), Some(first));
}

#[test]
fn the_recent_keep_their_latest_and_forget_a_client_s_places() {
    let first = |recent: &Recent| lines("cave", recent).first().map(|line| line.item);
    let mut recent = Recent::default();
    recent.ran(Item::Path(0));
    assert_eq!(first(&recent), Some(Item::Path(0)));
    for action in Action::all().into_iter().take(Recent::KEPT) {
        recent.ran(Item::Action(action));
    }
    assert_eq!(
        first(&recent),
        Some(Item::Object(0)),
        "the oldest is forgotten"
    );
    recent.ran(Item::Path(0));
    recent.forget_client();
    assert_eq!(
        first(&recent),
        Some(Item::Object(0)),
        "a client's places are forgotten"
    );
}

fn stage_window() -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("the cipher keys");
    explorer.state.open(client_of(
        Arc::new(stage_client().source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1200.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run_steps(8);
    harness
}

/// Opens the palette, types `query` and holds Enter down; the frame that takes the key is the
/// last, and the key is let go in the next.
fn run_query(harness: &mut Harness<'static, Explorer>, query: &str) {
    harness.key_combination_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, &[Key::P]);
    harness.run_steps(4);
    type_into(harness, "Palette query", query);
    harness.key_down(Key::Enter);
    harness.step();
    harness.key_up(Key::Enter);
}

fn copied(harness: &Harness<'static, Explorer>) -> Vec<String> {
    harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn an_object_chosen_by_its_name_gives_its_command_line() {
    let mut harness = stage_window();
    run_query(&mut harness, "@ test");
    harness.run_steps(8);
    let chosen = harness.state().state.game.chosen;
    assert!(chosen.is_some(), "a stage is chosen");
    harness.get_by_label_contains("completeness:");
    run_query(&mut harness, "> stage export");
    assert_eq!(
        copied(&harness),
        [format!(
            r#"ddon-client-explorer stage export {STAGE} --client "{ROM}" --out stage{STAGE}"#
        )]
    );
}

#[test]
fn ctrl_f_puts_the_cursor_in_the_tree_s_search() {
    let mut harness = window(VersionList::Absent);
    harness.key_combination_modifiers(Modifiers::COMMAND, &[Key::F]);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, "Search")
            .is_focused()
    );
}

#[test]
fn a_refused_action_lists_its_reason_and_does_not_run() {
    let mut harness = window(VersionList::Absent);
    run_query(&mut harness, "> show the stage");
    harness.run();
    harness.get_by_label_contains("no stage is chosen");
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, "Palette query")
            .is_some(),
        "the palette stays open"
    );
    assert_eq!(harness.state().state.game.chosen, None);
}
