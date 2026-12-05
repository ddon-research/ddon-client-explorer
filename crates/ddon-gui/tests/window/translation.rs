//! A translation's CSV names the Text tab's messages: a stage list's stage names carry the
//! translation's Japanese and English once one is loaded, a CSV that does not read is refused
//! and named, and a translation loaded after the text was shown asks for it again.

use crate::common::{BUILD, at_once, client_of, no_repaint};
use ddon_client::core::Resource;
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::stage_list::{Info, StageList, Stages};
use ddon_client::tbl2::types::List;
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_gui::state::{State, Translating};
use rstest::rstest;
use std::sync::Arc;

/// A stage list of stages 200 and 1, named by messages 1 and 2.
fn stage_list() -> Vec<u8> {
    let stages = [200, 1]
        .into_iter()
        .zip(1..)
        .map(|(stage_no, message_id)| Info {
            stage_no,
            message_id,
            ..Info::default()
        })
        .collect();
    StageList::V34(Stages {
        stages: List(stages),
    })
    .write(Layout::Pc)
    .expect("writes")
}

/// The stage names: message 0 unused, then one name per stage.
fn stage_names() -> Vec<u8> {
    let messages = ["", "Lestania", "The White Dragon Temple"];
    GuiMessage::V10302(Package {
        language_id: 1,
        update_time: 0,
        package_name: Text::from("stage_list"),
        indices: vec![],
        hash_table: None,
        messages: messages.into_iter().map(Text::from).collect(),
    })
    .write(Layout::Pc)
    .expect("writes")
}

/// A client whose `base.arc` holds the stage list and `ui/gui_cmn.arc` its names, both where
/// the enricher looks for them (`base/scr/stage_list.slt`, `ui/gui_cmn/ui/00_message/common/
/// stage_list.gmd`).
fn client() -> SyntheticClient {
    SyntheticClient::pc(BuildNumber::new(BUILD))
        .archive(
            "base.arc",
            &[ArchiveEntry {
                path: "scr\\stage_list",
                class: "rStageList",
                bytes: stage_list(),
            }],
        )
        .archive(
            "ui/gui_cmn.arc",
            &[ArchiveEntry {
                path: "ui\\00_message\\common\\stage_list",
                class: "rGUIMessage",
                bytes: stage_names(),
            }],
        )
}

/// A translation of message 1 of the stage names.
const CSV: &str = "#Index,Key,MsgJp,MsgEn,GmdPath,ArcPath,ArcName,ReadIndex\n\
    0,STAGE_NAME_1,\"レスタニア\",Lestania (en),ui\\00_message\\common\\stage_list.gmd,\\ui\\gui_cmn.arc,gui_cmn.arc,1\n";

/// The stage list's text, shown with `translating` loaded before or after it was first shown.
fn text_of(translating: Option<Translating>, after: bool) -> State {
    let mut state = State::new(at_once(), no_repaint()).expect("the cipher keys");
    let opener = state.opener();
    state.open(client_of(
        Arc::new(client().source()),
        VersionList::Absent,
        None,
    ));
    state.receive();
    let list = state
        .tree
        .entries
        .iter()
        .position(|entry| entry.slashed() == "scr/stage_list.slt")
        .expect("the tree holds the stage list");
    state.select(list);
    state.receive();
    if !after && let Some(translating) = translating.clone() {
        opener.translate(translating);
        state.receive();
    }
    state.want_text();
    state.receive();
    if after && let Some(translating) = translating {
        opener.translate(translating);
        state.receive();
        assert!(
            state.text.is_none(),
            "a new translation asks for the text again"
        );
        state.want_text();
        state.receive();
    }
    state
}

fn shown(state: &State) -> &str {
    state
        .text
        .as_ref()
        .expect("the text is shown")
        .as_deref()
        .expect("the stage list exports")
}

#[rstest]
#[case::no_translation(None, false, false)]
#[case::loaded_before_the_text(Some(CSV), false, true)]
#[case::loaded_after_the_text(Some(CSV), true, true)]
#[case::a_csv_without_its_columns(Some("Index,Key\n0,A\n"), false, false)]
fn a_translation_names_the_text_s_messages(
    #[case] csv: Option<&str>,
    #[case] after: bool,
    #[case] translated: bool,
) {
    let translating = csv.map(|csv| Translating::read("stages.csv", csv.as_bytes()));
    let state = text_of(translating, after);
    let text = shown(&state);
    assert!(
        text.contains("\"Lestania\""),
        "named from the client:\n{text}"
    );
    assert_eq!(text.contains("Lestania (en)"), translated, "{text}");
    assert_eq!(text.contains("レスタニア"), translated, "{text}");
    let status = state.translating.to_string();
    let expected = match csv {
        None => "no translation",
        Some(CSV) => "translation stages.csv: 1 messages",
        Some(_) => "translation stages.csv refused: the translation's CSV has no column `MsgJp`",
    };
    assert_eq!(status, expected);
}
