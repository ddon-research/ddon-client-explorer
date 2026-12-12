//! `export --enrich` through the CLI's `run`: a document whose message file is named after its
//! own file is named when its file is in the client folder, and left unnamed when it is not.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, run};
use ddon_client::core::Resource;
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::quest_text::{QuestText, TextData, Texts};
use ddon_client::{Layout, Text};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use rstest::rstest;
use serde_json::Value;
use std::path::Path;
use tempfile::TempDir;

const TEXTS: &str = "quest/q00000015/ui/00_param/quest_text/q00000015_00.qtd";
const MESSAGES: &str = "quest/q00000015/ui/00_message/quest_info/q00000015_00.gmd";

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("the folder");
    std::fs::write(path, bytes).expect("the file");
}

fn text(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 temporary path")
}

/// Where the exported file is: in the client folder, in a folder of its own, or in a folder
/// of its own whose place in the client folder `--place` names.
#[derive(Clone, Copy, Debug)]
enum Input {
    InTheFolder,
    Elsewhere,
    ElsewherePlaced,
}

#[rstest]
#[case::a_file_in_the_client_folder(Input::InTheFolder, Some("Go to the gate"), "enriched\t2\n")]
#[case::a_file_outside_it(Input::Elsewhere, None, "enriched\t1\nunnamed\tmessage\t1\t1\t")]
#[case::a_folder_outside_it_placed(Input::ElsewherePlaced, Some("Go to the gate"), "enriched\t2\n")]
fn a_quest_s_texts_are_named_by_its_own_message_file(
    #[case] input: Input,
    #[case] expected: Option<&str>,
    #[case] report: &str,
) {
    let root = TempDir::new().expect("a temporary folder");
    let rom = root.path().join("rom");
    let texts = QuestText::V2(Texts {
        texts: vec![TextData {
            kind: 0,
            msg_gmd_idx: 1,
        }],
    })
    .write(Layout::Pc)
    .expect("writes");
    let messages = GuiMessage::V10302(Package {
        language_id: 1,
        update_time: 0,
        package_name: Text::from("q00000015_00"),
        indices: vec![],
        hash_table: None,
        messages: vec![Text::from("The Arisen"), Text::from("Go to the gate")],
    })
    .write(Layout::Pc)
    .expect("writes");
    write(&rom.join(MESSAGES), &messages);
    let exported = match input {
        Input::InTheFolder => rom.join(TEXTS),
        Input::Elsewhere | Input::ElsewherePlaced => root.path().join("copy").join(TEXTS),
    };
    write(&exported, &texts);
    // A placed input is the extracted folder of `quest/q00000015`, its files under it.
    let (argument, place, document) = match input {
        Input::ElsewherePlaced => (
            root.path().join("copy/quest/q00000015"),
            vec!["--place", "quest/q00000015"],
            "ui/00_param/quest_text/q00000015_00.qtd.json",
        ),
        Input::InTheFolder | Input::Elsewhere => {
            (exported.clone(), vec![], "q00000015_00.qtd.json")
        }
    };
    let out = root.path().join("out");
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut printed = Vec::new();
    let mut args = vec![
        "ddon-client-explorer",
        "export",
        text(&argument),
        "--to",
        "json",
        "--out",
        text(&out),
        "--enrich",
        text(&rom),
    ];
    args.extend(place);
    let result = run(args.into_iter(), &context, &mut printed);
    let printed = String::from_utf8(printed).expect("UTF-8");
    assert!(result.is_ok(), "{printed}");
    assert!(printed.starts_with(report), "{printed}");
    let document: Value =
        serde_json::from_slice(&std::fs::read(out.join(document)).expect("the document"))
            .expect("JSON");
    let record = &document["data"]["class"]["quest_text"]["V2"]["texts"][0];
    assert_eq!(record["msg_gmd_idx_text"].as_str(), expected, "{record}");
}
