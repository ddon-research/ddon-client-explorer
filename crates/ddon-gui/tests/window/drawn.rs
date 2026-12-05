//! The window driven by its accessible labels, with no GPU: open, filter, select, the four
//! tabs, the palette and the status bar.

use crate::common::{BUILD, at_once, client_of, no_repaint, synthetic};
use ddon_client::BuildNumber;
use ddon_client_fs::VersionList;
use ddon_gui::state::Translating;
use ddon_gui::ui::Explorer;
use eframe::egui::OutputCommand;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;
use std::sync::Arc;

pub(crate) fn window(version: VersionList) -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("the cipher keys");
    explorer
        .state
        .open(client_of(Arc::new(synthetic().source()), version, None));
    // egui_dock 0.23 gives its splitters no name: `every_input_widget_has_a_name` checks the
    // rest.
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1200.0, 800.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run();
    harness
}

/// Focuses the text input named `label` and types `text` into it.
pub(crate) fn type_into(harness: &mut Harness<'_, Explorer>, label: &str, text: &str) {
    harness
        .get_by_role_and_label(Role::TextInput, label)
        .focus();
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, label)
        .type_text(text);
    harness.run();
}

#[test]
fn a_record_is_filtered_selected_and_shown_in_each_tab() {
    let mut harness = window(VersionList::Absent);
    type_into(&mut harness, "Search", "m01_bm");
    harness.run();
    harness.get_by_label_contains("m01_BM.tex").click();
    harness.run();
    assert!(harness.state().state.selected.is_some());
    harness.get_by_label("Text").click();
    harness.run();
    harness.get_by_label_contains("\"header\"");
    harness.get_by_label("Fields").click();
    harness.run();
    harness.get_by_label("record");
    harness.get_by_label("Hex").click();
    harness.run();
    harness.get_by_label_contains("decoded bytes in obj/m01.arc");
    harness.get_by_label_contains("00000000  54 45 58 00");
    harness.get_by_label("Dependencies").click();
    harness.run();
    harness.get_by_label_contains("[Resolved]");
}

/// The input widgets with no accessible name, the dock's splitters aside.
fn unnamed(harness: &Harness<'_, Explorer>) -> Vec<String> {
    harness
        .unnamed_widgets()
        .into_iter()
        .filter(|widget| !widget.starts_with("Splitter"))
        .collect()
}

#[test]
fn every_input_widget_has_a_name() {
    let mut harness = window(VersionList::Absent);
    assert_eq!(unnamed(&harness), Vec::<String>::new());
    type_into(&mut harness, "Search", "m01");
    harness.run();
    harness.get_by_label_contains("m01_BM.tex").click();
    harness.run();
    for tab in ["Text", "Fields", "Hex", "Dependencies", "Notes"] {
        harness.get_by_role_and_label(Role::Tab, tab).click();
        harness.run();
        assert_eq!(unnamed(&harness), Vec::<String>::new(), "{tab}");
    }
    harness.get_by_label("Command palette").click();
    harness.run();
    assert_eq!(unnamed(&harness), Vec::<String>::new(), "the palette");
}

#[test]
fn the_palette_jumps_to_a_path() {
    let mut harness = window(VersionList::Absent);
    harness.get_by_label("Command palette").click();
    harness.run();
    type_into(&mut harness, "Palette query", "sky");
    harness.run();
    harness.get_by_label("stage/st01/sky.tex").click();
    harness.run();
    let selected = harness
        .state()
        .state
        .selected
        .as_ref()
        .map(|selected| selected.entry.slashed());
    assert_eq!(selected.as_deref(), Some("stage/st01/sky.tex"));
}

#[rstest]
#[case::recorded(VersionList::Recorded(BuildNumber::new(BUILD).expect("a build number")), "build 02030004")]
#[case::absent(VersionList::Absent, "build absent")]
#[case::malformed(VersionList::Malformed("not eight digits".to_owned()), "build malformed: not eight digits")]
fn the_status_bar_names_the_build(#[case] version: VersionList, #[case] shown: &str) {
    let harness = window(version);
    harness.get_by_label(shown);
    harness.get_by_label_contains("5 records in 2 archives");
}

#[test]
fn a_build_without_a_version_list_is_named_in_the_status_bar() {
    let mut harness = window(VersionList::Absent);
    type_into(&mut harness, "Build name", "pc-benchmark");
    harness.run();
    harness.get_by_label("build absent, named pc-benchmark");
}

#[test]
fn the_text_tab_copies_its_text() {
    let mut harness = window(VersionList::Absent);
    type_into(&mut harness, "Search", "sky");
    harness.get_by_label_contains("sky.tex").click();
    harness.run();
    harness.get_by_label("Text").click();
    harness.run();
    let shown = harness
        .state()
        .state
        .text
        .clone()
        .expect("the text is shown")
        .expect("the texture exports");
    harness.get_by_label("Copy text").click();
    harness.step();
    let copied: Vec<&OutputCommand> = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter(|command| matches!(command, OutputCommand::CopyText(_)))
        .collect();
    assert_eq!(copied, [&OutputCommand::CopyText(shown)]);
}

#[test]
fn the_status_bar_names_the_translation() {
    let mut harness = window(VersionList::Absent);
    let opener = harness.state().state.opener();
    opener.translate(Translating::read("stages.csv", b"Index,Key\n0,A\n"));
    harness.run();
    harness.get_by_label(
        "translation stages.csv refused: the translation's CSV has no column `MsgJp`",
    );
}
