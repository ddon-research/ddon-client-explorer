//! `mod build` and `mod diff` through the CLI's `run`, over a client folder of one archive the
//! schema and the container crate write in a temporary folder of each test's own: each edit a
//! modder makes builds into the archive or is refused by name, and a mod `mod diff` writes
//! rebuilds the edited archive byte for byte.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::catalog::ResourceId;
use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::Resource;
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::tbl2::types::F32;
use ddon_client::tbl2::{AdjustParam, CAdjustParam, Tbl2Body};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_export::document::{self, TextForm};
use rstest::rstest;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;
use tempfile::TempDir;

const GUI_MESSAGE: u32 = 0x242b_b29a;
const ADJUST_PARAM: u32 = 0x4046_f1e1;
/// The archive, under the client folder.
const ARCHIVE: &str = "stage/st0100.arc";
/// The entries, as `extract` names their files.
const MESSAGES: &str = "ui/msg.gmd";
const TABLE: &str = "param/adjust.ajp";

fn cipher() -> Cipher {
    Cipher::pc().expect("the PC key suits Blowfish")
}

fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut out = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, &context, &mut out);
    (result, String::from_utf8(out).expect("UTF-8"))
}

fn text(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 temporary path")
}

fn adjust_param(param: f32) -> Vec<u8> {
    AdjustParam::V256(Tbl2Body {
        head: (),
        records: vec![CAdjustParam { param: F32(param) }],
    })
    .write(Layout::Pc)
    .expect("the table writes")
}

/// Two keys naming two messages, the derived fields left for the writer.
fn gui_message(second: &str, message: &str) -> Vec<u8> {
    let key = |index: u32, name: &str| Index {
        index,
        same_hash_different_name: None,
        hash_a: None,
        hash_b: None,
        name: Text::from(name),
        link: None,
    };
    GuiMessage::V10302(Package {
        language_id: 1,
        update_time: 2,
        package_name: Text::from("mod"),
        indices: vec![key(0, "FIRST"), key(1, second)],
        hash_table: None,
        messages: vec![Text::from("one"), Text::from(message)],
    })
    .write(Layout::Pc)
    .expect("the package writes")
}

/// The client folder: `stage/st0100.arc` with the messages and the table.
fn client() -> TempDir {
    let root = tempfile::tempdir().expect("a temporary folder");
    let mut archive = ResourceArchive::new(Ciphering::Blowfish);
    for (path, type_id, data) in [
        ("ui\\msg", GUI_MESSAGE, gui_message("SECOND", "two")),
        ("param\\adjust", ADJUST_PARAM, adjust_param(1.5)),
    ] {
        let name = EntryName {
            path,
            type_id,
            quality: 2,
        };
        archive
            .entries
            .push(Entry::new(name, &data).expect("a short path"));
    }
    archive.relayout().expect("it fits");
    let bytes = Archive::Resources(archive)
        .write(&cipher())
        .expect("it writes");
    std::fs::create_dir(root.path().join("stage")).expect("a folder");
    std::fs::write(root.path().join(ARCHIVE), bytes).expect("a file");
    root
}

/// A mod being written: its documents and its manifest, as values to edit.
struct Mod {
    documents: Vec<(String, TextForm, Value)>,
    manifest: Value,
}

impl Mod {
    /// A mod replacing the messages (JSON) and the table (YAML) with their own content.
    fn unedited() -> Self {
        let export = |id: ResourceId, bytes: &[u8]| -> Value {
            let exported = document::export(&id.info(), bytes, Layout::Pc, TextForm::Json, "p")
                .expect("the file exports");
            serde_json::from_slice(&exported.document).expect("JSON")
        };
        let messages = gui_message("SECOND", "two");
        let table = adjust_param(1.5);
        let file = |document: &str, entry: &str, base: &[u8]| {
            json!({
                "document": document,
                "archive": ARCHIVE,
                "entry": entry,
                "base_sha256": base16ct::lower::encode_string(&Sha256::digest(base)),
            })
        };
        Self {
            documents: vec![
                (
                    "msg.gmd.json".to_owned(),
                    TextForm::Json,
                    export(ResourceId::GuiMessage, &messages),
                ),
                (
                    "adjust.ajp.yaml".to_owned(),
                    TextForm::Yaml,
                    export(ResourceId::AdjustParam, &table),
                ),
            ],
            manifest: json!({
                "client": "02030004",
                "files": [
                    file("msg.gmd.json", MESSAGES, &messages),
                    file("adjust.ajp.yaml", TABLE, &table),
                ],
            }),
        }
    }

    fn messages(&mut self) -> &mut Value {
        &mut self.documents[0].2["data"]["class"]["gui_message"]["V10302"]
    }

    fn table(&mut self) -> &mut Value {
        &mut self.documents[1].2["data"]["tbl2"]["adjust_param"]["V256"]["records"][0]
    }

    /// The mod's folder.
    fn write(&self) -> TempDir {
        let folder = tempfile::tempdir().expect("a temporary folder");
        for (name, form, value) in &self.documents {
            let text = match form {
                TextForm::Json => serde_json::to_string_pretty(value).expect("JSON"),
                TextForm::Yaml => serde_saphyr::to_string(value).expect("YAML"),
            };
            std::fs::write(folder.path().join(name), text).expect("a file");
        }
        let manifest = serde_json::to_string_pretty(&self.manifest).expect("JSON");
        std::fs::write(folder.path().join("mod.json"), manifest).expect("a file");
        folder
    }
}

/// What a build gives.
#[derive(Debug)]
enum Built {
    /// The archive, its messages and its table as these files.
    Archive { messages: Vec<u8>, table: Vec<u8> },
    /// One finding, holding this text.
    Finding(&'static str),
    /// The mod refused before any document is read, holding this text.
    Refused(&'static str),
}

/// The entry `name` of the built archive at `path`, inflated.
fn content(path: &Path, name: &str) -> Vec<u8> {
    let bytes = std::fs::read(path).expect("the archive is written");
    let Ok(Archive::Resources(archive)) = Archive::read(&bytes, &cipher()) else {
        return Vec::new();
    };
    let wanted = name.trim_end_matches(".gmd").trim_end_matches(".ajp");
    archive
        .entries
        .iter()
        .find(|entry| entry.info().path_text().replace('\\', "/") == wanted)
        .map_or_default(|entry| entry.inflate().expect("it inflates").data)
}

#[rstest]
#[case::nothing_edited(
    |_: &mut Mod| {},
    Built::Archive { messages: gui_message("SECOND", "two"), table: adjust_param(1.5) }
)]
#[case::a_field_in_a_json_document(
    |m: &mut Mod| m.messages()["messages"][1] = json!("zwei"),
    Built::Archive { messages: gui_message("SECOND", "zwei"), table: adjust_param(1.5) }
)]
#[case::a_field_in_a_yaml_document(
    |m: &mut Mod| m.table()["param"] = json!(2.5),
    Built::Archive { messages: gui_message("SECOND", "two"), table: adjust_param(2.5) }
)]
#[case::a_key_renamed_its_hashes_left_for_the_writer(
    |m: &mut Mod| {
        m.messages()["indices"][1]["name"] = json!("RENAMED");
        for index in 0..2 {
            let key = m.messages()["indices"][index].as_object_mut().expect("an object");
            for derived in ["hash_a", "hash_b", "same_hash_different_name", "link"] {
                key.remove(derived);
            }
        }
        m.messages()["hash_table"] = Value::Null;
    },
    Built::Archive { messages: gui_message("RENAMED", "two"), table: adjust_param(1.5) }
)]
#[case::a_base_hash_that_does_not_match(
    |m: &mut Mod| m.manifest["files"][1]["base_sha256"] = json!("00"),
    Built::Finding("param/adjust.ajp in stage/st0100.arc: the client's entry is not the one the mod was made from")
)]
#[case::an_entry_the_archive_lacks(
    |m: &mut Mod| m.manifest["files"][0]["entry"] = json!("ui/none.gmd"),
    Built::Finding("ui/none.gmd in stage/st0100.arc: no single entry is `ui/none.gmd`")
)]
#[case::two_documents_for_one_entry(
    |m: &mut Mod| m.manifest["files"][1]["entry"] = json!(MESSAGES),
    Built::Finding("another document also replaces `ui/msg.gmd`")
)]
#[case::a_document_of_another_class(
    |m: &mut Mod| {
        m.manifest["files"][0]["entry"] = json!(TABLE);
        m.manifest["files"].as_array_mut().expect("a list").pop();
    },
    Built::Finding("the entry is rAdjustParam, the document rGUIMessage")
)]
#[case::a_derived_value_that_disagrees(
    |m: &mut Mod| m.messages()["indices"][1]["hash_a"] = json!(7),
    Built::Finding("msg.gmd.json\t")
)]
#[case::a_misspelled_manifest_key(
    |m: &mut Mod| {
        let file = m.manifest["files"][0].as_object_mut().expect("an object");
        let hash = file.remove("base_sha256").expect("the key");
        file.insert("base_sha265".to_owned(), hash);
    },
    Built::Refused("unknown field `base_sha265`")
)]
fn mod_build_puts_each_edit_into_its_archive_or_names_the_problem(
    #[case] edit: fn(&mut Mod),
    #[case] expected: Built,
) {
    let client = client();
    let mut edited = Mod::unedited();
    edit(&mut edited);
    let folder = edited.write();
    let out = tempfile::tempdir().expect("a temporary folder");
    let (result, output) = run_args(&[
        "mod",
        "build",
        text(folder.path()),
        "--client",
        text(client.path()),
        "--out",
        text(out.path()),
    ]);
    let built = out.path().join(ARCHIVE);
    match expected {
        Built::Archive { messages, table } => {
            assert!(result.is_ok(), "{output}");
            assert_eq!(output, "built\t1 archives\t2 files\n");
            assert_eq!(content(&built, MESSAGES), messages);
            assert_eq!(content(&built, TABLE), table);
        }
        Built::Finding(what) => {
            assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
            assert!(output.replace('\\', "/").contains(what), "{output}");
            assert!(!built.exists());
        }
        Built::Refused(what) => {
            let failure = result.expect_err("refused");
            assert!(matches!(failure, Failure::Refused(_)), "{failure:?}");
            assert!(failure.to_string().contains(what), "{failure}");
            assert!(!built.exists());
        }
    }
}

#[test]
fn a_mod_folder_with_no_manifest_is_refused() {
    let client = client();
    let folder = tempfile::tempdir().expect("a temporary folder");
    let (result, _) = run_args(&[
        "mod",
        "build",
        text(folder.path()),
        "--client",
        text(client.path()),
        "--out",
        text(folder.path()),
    ]);
    let failure = result.expect_err("refused");
    assert!(
        failure.to_string().contains("holds one manifest"),
        "{failure}"
    );
}

/// `mod diff` of `edited` against the client into a new mod folder.
fn diff(edited: &Path, client: &Path, to: &str) -> (TempDir, String) {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let (result, output) = run_args(&[
        "mod",
        "diff",
        text(edited),
        "--base",
        text(client),
        "--out",
        text(folder.path()),
        "--client-build",
        "02030004",
        "--to",
        to,
    ]);
    assert!(result.is_ok(), "{output}");
    (folder, output)
}

#[rstest]
#[case::json("json")]
#[case::yaml("yaml")]
fn mod_diff_then_mod_build_gives_the_edited_archive_back(#[case] to: &str) {
    let client = client();
    let mut edited = Mod::unedited();
    edited.messages()["messages"][1] = json!("zwei");
    let folder = edited.write();
    let first = tempfile::tempdir().expect("a temporary folder");
    let built = |folder: &Path, out: &Path| {
        let (result, output) = run_args(&[
            "mod",
            "build",
            text(folder),
            "--client",
            text(client.path()),
            "--out",
            text(out),
        ]);
        assert!(result.is_ok(), "{output}");
        std::fs::read(out.join(ARCHIVE)).expect("the archive is written")
    };
    let edited_archive = built(folder.path(), first.path());
    let (rediffed, output) = diff(first.path(), client.path(), to);
    assert_eq!(output, "documents\t1\n");
    let second = tempfile::tempdir().expect("a temporary folder");
    assert_eq!(built(rediffed.path(), second.path()), edited_archive);
}

#[test]
fn mod_diff_of_the_client_itself_writes_no_document() {
    let client = client();
    let (folder, output) = diff(client.path(), client.path(), "json");
    assert_eq!(output, "documents\t0\n");
    let manifest = std::fs::read(folder.path().join("mod.json")).expect("the manifest");
    let manifest: Value = serde_json::from_slice(&manifest).expect("JSON");
    assert_eq!(manifest, json!({ "client": "02030004", "files": [] }));
}
