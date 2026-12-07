//! `check` through the CLI's `run`: a document of each family, exported from a synthetic file,
//! checks clean; each malformed one is a finding naming the place in the document and why, and
//! nothing is written. The class's JSON Schema refuses the same document wherever the mistake
//! is one of shape (a key, a type, a missing field) and accepts it where only the writer can
//! tell (an index past its list, a derived value that disagrees).
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::catalog::ResourceId;
use ddon_client::core::Resource;
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::tbl2::types::F32;
use ddon_client::tbl2::{AdjustParam, CAdjustParam, Tbl2Body};
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::xfs::{Class, QuestList, Xfs, XfsFile};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_export::document::{self, TextForm};
use rstest::rstest;
use serde_json::{Value, json};
use std::path::Path;
use tempfile::TempDir;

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

/// A family's synthetic file: its class and its bytes.
#[derive(Clone, Copy, Debug)]
enum Family {
    Tbl2,
    Xfs,
    Texture,
    Class,
}

impl Family {
    fn file(self) -> (ResourceId, Vec<u8>) {
        match self {
            Self::Tbl2 => (ResourceId::AdjustParam, adjust_param()),
            Self::Xfs => (ResourceId::QuestList, quest_list()),
            Self::Texture => (ResourceId::Texture, texture()),
            Self::Class => (ResourceId::GuiMessage, gui_message()),
        }
    }

    /// The document of the family's file, as `export` writes it, edited by `edit`.
    fn document(self, edit: fn(&mut Value)) -> Value {
        let (id, bytes) = self.file();
        let exported = document::export(&id.info(), &bytes, Layout::Pc, TextForm::Json, PIXELS)
            .expect("the file exports");
        let mut document = serde_json::from_slice(&exported.document).expect("JSON");
        edit(&mut document);
        document
    }
}

/// The texture's sidecar, beside the document.
const PIXELS: &str = "t.pixels";

fn adjust_param() -> Vec<u8> {
    AdjustParam::V256(Tbl2Body {
        head: (),
        records: vec![CAdjustParam { param: F32(1.5) }],
    })
    .write(Layout::Pc)
    .expect("the table writes")
}

fn quest_list() -> Vec<u8> {
    QuestList(XfsFile::V15(Xfs {
        minor_version: 3,
        max_object_id: 0,
        reserved: 0,
        objects: vec![],
        root: Class::Null { inst: false, id: 0 },
    }))
    .write(Layout::Pc)
    .expect("the XFS writes")
}

fn texture() -> Vec<u8> {
    let header = Header {
        attr: 0,
        prebias: 0,
        kind: 2,
        level_count: 1,
        width: 4,
        height: 4,
        array_count: 1,
        format: 19,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    };
    Texture::V209d(Image {
        header,
        sh_factor: None,
        subresources: vec![vec![7; 8]],
    })
    .write(Layout::Pc)
    .expect("the texture writes")
}

/// Two keys naming the two messages, the derived fields as the file holds them.
fn gui_message() -> Vec<u8> {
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
        package_name: Text::from("check"),
        indices: vec![key(0, "FIRST"), key(1, "SECOND")],
        hash_table: None,
        messages: vec![Text::from("one"), Text::from("two")],
    })
    .write(Layout::Pc)
    .expect("the package writes")
}

/// The place in a document that holds the family's values.
fn values(document: &mut Value, family: Family) -> &mut Value {
    match family {
        Family::Tbl2 => &mut document["data"]["tbl2"]["adjust_param"]["V256"]["records"][0],
        Family::Xfs => &mut document["data"]["xfs"]["quest_list"]["V15"],
        Family::Texture => &mut document["data"]["texture"]["V209d"]["header"],
        Family::Class => &mut document["data"]["class"]["gui_message"]["V10302"]["indices"][1],
    }
}

/// `key` renamed `to` in the object at `place`.
fn rename(place: &mut Value, key: &str, to: &str) {
    let object = place.as_object_mut().expect("an object");
    let value = object.remove(key).expect("the key");
    object.insert(to.to_owned(), value);
}

fn unchanged(_: &mut Value) {}

/// Whether the class's JSON Schema accepts the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Schema {
    Accepts,
    Refuses,
}

fn schema_verdict(class: &str, document: &Value) -> Schema {
    let schemas = document::json_schemas();
    let schema = schemas.get(class).expect("the class's schema");
    let validator = jsonschema::validator_for(schema).expect("the schema compiles");
    if validator.is_valid(document) {
        Schema::Accepts
    } else {
        Schema::Refuses
    }
}

#[rstest]
#[case::tbl2(Family::Tbl2)]
#[case::xfs(Family::Xfs)]
#[case::texture(Family::Texture)]
#[case::class(Family::Class)]
fn an_exported_document_checks_clean(#[case] family: Family) {
    let root = TempDir::new().expect("a temporary folder");
    let (id, bytes) = family.file();
    let exported = document::export(&id.info(), &bytes, Layout::Pc, TextForm::Yaml, PIXELS)
        .expect("the file exports");
    let input = root.path().join("doc.yaml");
    std::fs::write(&input, exported.document).expect("a file");
    if let Some(pixels) = exported.pixels {
        std::fs::write(root.path().join(PIXELS), pixels).expect("a file");
    }
    let (result, output) = run_args(&["check", input.to_str().expect("UTF-8")]);
    assert!(result.is_ok(), "{output}");
    assert_eq!(output, "checked\t1\n");
    let document = family.document(unchanged);
    let class = id.info().class;
    assert_eq!(schema_verdict(class, &document), Schema::Accepts);
}

#[rstest]
#[case::tbl2_a_misspelled_key(
    Family::Tbl2,
    |document: &mut Value| rename(values(document, Family::Tbl2), "param", "parm"),
    "data.tbl2.adjust_param.V256.records[0].parm: unknown field `parm`, expected `param`",
    Schema::Refuses
)]
#[case::tbl2_a_wrong_type(
    Family::Tbl2,
    |document: &mut Value| values(document, Family::Tbl2)["param"] = json!([1]),
    "data.tbl2.adjust_param.V256.records[0].param: invalid type: sequence, expected an f32",
    Schema::Refuses
)]
#[case::tbl2_a_missing_field(
    Family::Tbl2,
    |document: &mut Value| _ = values(document, Family::Tbl2).as_object_mut().expect("an object").remove("param"),
    "data.tbl2.adjust_param.V256.records[0]: missing field `param`",
    Schema::Refuses
)]
#[case::xfs_a_misspelled_key(
    Family::Xfs,
    |document: &mut Value| rename(values(document, Family::Xfs), "reserved", "reserve"),
    "data.xfs: quest_list.V15.reserve: unknown field `reserve`",
    Schema::Refuses
)]
#[case::xfs_a_wrong_type(
    Family::Xfs,
    |document: &mut Value| values(document, Family::Xfs)["minor_version"] = json!("3"),
    "data.xfs: quest_list.V15.minor_version: invalid type: string \"3\", expected u16",
    Schema::Refuses
)]
#[case::xfs_a_missing_field(
    Family::Xfs,
    |document: &mut Value| _ = values(document, Family::Xfs).as_object_mut().expect("an object").remove("root"),
    "data.xfs: quest_list.V15: missing field `root`",
    Schema::Refuses
)]
#[case::texture_a_misspelled_key(
    Family::Texture,
    |document: &mut Value| rename(values(document, Family::Texture), "width", "widht"),
    "data.texture.V209d.header.widht: unknown field `widht`",
    Schema::Refuses
)]
#[case::texture_a_wrong_type(
    Family::Texture,
    |document: &mut Value| values(document, Family::Texture)["width"] = json!(-4),
    "data.texture.V209d.header.width: invalid value: integer `-4`",
    Schema::Refuses
)]
#[case::texture_a_missing_field(
    Family::Texture,
    |document: &mut Value| _ = values(document, Family::Texture).as_object_mut().expect("an object").remove("format"),
    "data.texture.V209d.header: missing field `format`",
    Schema::Refuses
)]
#[case::class_a_misspelled_key(
    Family::Class,
    |document: &mut Value| rename(values(document, Family::Class), "name", "nmae"),
    "data.class.gui_message.V10302.indices[1].nmae: unknown field `nmae`",
    Schema::Refuses
)]
#[case::class_a_wrong_type(
    Family::Class,
    |document: &mut Value| values(document, Family::Class)["index"] = json!("one"),
    "data.class.gui_message.V10302.indices[1].index: invalid type: string \"one\", expected u32",
    Schema::Refuses
)]
#[case::class_a_missing_field(
    Family::Class,
    |document: &mut Value| _ = values(document, Family::Class).as_object_mut().expect("an object").remove("index"),
    "data.class.gui_message.V10302.indices[1]: missing field `index`",
    Schema::Refuses
)]
#[case::class_an_index_past_its_list(
    Family::Class,
    |document: &mut Value| values(document, Family::Class)["index"] = json!(2),
    "the key SECOND: index is 2, past the package's 2 messages",
    Schema::Accepts
)]
#[case::class_a_derived_value_that_disagrees(
    Family::Class,
    |document: &mut Value| values(document, Family::Class)["hash_a"] = json!(7),
    "the key SECOND: hashA is 7, not the computed",
    Schema::Accepts
)]
fn a_malformed_document_is_a_finding(
    #[case] family: Family,
    #[case] edit: fn(&mut Value),
    #[case] why: &str,
    #[case] schema: Schema,
) {
    let root = TempDir::new().expect("a temporary folder");
    let document = family.document(edit);
    let input = root.path().join("doc.json");
    std::fs::write(&input, serde_json::to_vec(&document).expect("JSON")).expect("a file");
    let (id, _) = family.file();
    if id == ResourceId::Texture {
        std::fs::write(root.path().join(PIXELS), [7; 8]).expect("a file");
    }
    let (result, output) = run_args(&["check", input.to_str().expect("UTF-8")]);
    assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
    assert!(output.starts_with("checked\t0\nfinding\t"), "{output}");
    assert!(output.contains(why), "{output}");
    assert_eq!(schema_verdict(id.info().class, &document), schema);
    let left: Vec<_> = std::fs::read_dir(root.path())
        .expect("the folder lists")
        .map(|entry| entry.expect("an entry").file_name())
        .collect();
    let expected = if id == ResourceId::Texture { 2 } else { 1 };
    assert_eq!(left.len(), expected, "check wrote nothing: {left:?}");
}

#[test]
fn a_folder_of_documents_checks_each() {
    let root = TempDir::new().expect("a temporary folder");
    let clean = Family::Tbl2.document(unchanged);
    let spoiled = Family::Xfs.document(|document| {
        rename(values(document, Family::Xfs), "reserved", "reserve");
    });
    std::fs::write(root.path().join("a.json"), clean.to_string()).expect("a file");
    std::fs::write(root.path().join("b.json"), spoiled.to_string()).expect("a file");
    std::fs::write(root.path().join("notes.txt"), "not a document").expect("a file");
    let (result, output) = run_args(&["check", root.path().to_str().expect("UTF-8")]);
    assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
    assert!(output.starts_with("checked\t1\nfinding\t"), "{output}");
    assert!(output.contains("b.json"), "{output}");
}

/// A layout of `doors` `cSetInfoOmDoor` records (slot 7) with `reserved` reserved for them, and
/// `blocks` `cSetInfoOmBlock` records, a kind the load creates one at a time.
fn layout(doors: usize, reserved: u32, blocks: usize) -> Vec<u8> {
    use ddon_client::stage_layout::set_info::{OmBlock, OmDoor};
    use ddon_client::stage_layout::{Info, NEED_NUMS, SetInfo, SetInfos, StageLayout};
    let mut need_nums = [0; NEED_NUMS];
    need_nums[7] = reserved;
    let doors = (0..doors).map(|_| Info::OmDoor(OmDoor::default()));
    let blocks = (0..blocks).map(|_| Info::OmBlock(OmBlock::default()));
    let records = doors
        .chain(blocks)
        .zip(0..)
        .map(|(info, id)| SetInfo { id, info })
        .collect();
    StageLayout::V117(SetInfos { need_nums, records })
        .write(Layout::Pc)
        .expect("the layout writes")
}

#[rstest]
#[case::none_reserved_and_none_held(0, 0, 0, None)]
#[case::within_the_reservation(1, 2, 0, None)]
#[case::at_the_reservation(2, 2, 0, None)]
#[case::one_past_the_reservation(
    3,
    2,
    0,
    Some(
        "records[2]: 3 cSetInfoOmDoor records, past the 2 mSetInfoNeedNums[7] reserves; raise \
          mSetInfoNeedNums[7] to 3"
    )
)]
#[case::a_kind_with_no_slot(0, 0, 3, None)]
fn a_layout_record_past_its_reservation_is_a_finding(
    #[case] doors: usize,
    #[case] reserved: u32,
    #[case] blocks: usize,
    #[case] finding: Option<&str>,
) {
    let root = TempDir::new().expect("a temporary folder");
    let bytes = layout(doors, reserved, blocks);
    let exported = document::export(
        &ResourceId::StageLayout.info(),
        &bytes,
        Layout::Pc,
        TextForm::Json,
        PIXELS,
    )
    .expect("the layout exports");
    let input = root.path().join("st0001_s00.lot.json");
    std::fs::write(&input, exported.document).expect("a file");
    let (result, output) = run_args(&["check", input.to_str().expect("UTF-8")]);
    match finding {
        None => {
            assert!(result.is_ok(), "{output}");
            assert_eq!(output, "checked\t1\n");
        }
        Some(finding) => {
            assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
            assert!(output.contains(finding), "{output}");
        }
    }
}
