//! `export` and `import` through the CLI's `run`: synthetic files the schema writes, one of each
//! family, exported to JSON and YAML in a temporary folder of each test's own and imported back.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::core::Resource;
use ddon_client::sound_bank::SoundBank;
use ddon_client::tbl2::types::F32;
use ddon_client::tbl2::{AdjustParam, CAdjustParam, CTbl2ChatMacro, Tbl2Body, Tbl2ChatMacro};
use ddon_client::texture::{Header, Image, ShFactor, TYPE_CUBE, Texture};
use ddon_client::xfs::{Class, QuestList, Xfs, XfsFile};
use ddon_client::{Layout, Text};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use rstest::rstest;
use std::path::{Path, PathBuf};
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

fn text(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 temporary path")
}

/// Floats a text number holds only with care, and those it cannot hold at all.
const FLOATS: [f32; 9] = [
    0.0,
    -0.0,
    0.1,
    1.0e-45,
    f32::MAX,
    f32::INFINITY,
    f32::NEG_INFINITY,
    f32::NAN,
    -1.5,
];

/// rAdjustParam: one `f32` a record, each of [`FLOATS`] and a NaN with a payload.
fn floats() -> Vec<u8> {
    let payload = f32::from_bits(0xffc0_1234);
    let records = FLOATS.iter().chain([&payload]);
    let records = records.map(|value| CAdjustParam { param: F32(*value) });
    AdjustParam::V256(Tbl2Body {
        head: (),
        records: records.collect(),
    })
    .write(Layout::Pc)
    .expect("the table writes")
}

/// Strings YAML reads as another type or folds unless they are quoted.
const STRINGS: [&str; 16] = [
    "",
    "123",
    "1.5",
    "true",
    "null",
    "~",
    " lead",
    "trail ",
    "a: b",
    "#c",
    "- x",
    "日本語",
    "line\nbreak",
    "tab\t",
    "'q'",
    "\"dq\"",
];

/// rTbl2ChatMacro: a string and two `u32` a record, each of [`STRINGS`] and code page 932.
fn strings() -> Vec<u8> {
    let texts = STRINGS.iter().map(|text| Text::from(*text));
    let texts = texts.chain([Text::from(&[0x94, 0xad][..])]);
    let records = texts.map(|text| CTbl2ChatMacro {
        macro_: text,
        cmd_id: 7,
        help_msg_id: u32::MAX,
    });
    Tbl2ChatMacro::V256(Tbl2Body {
        head: (),
        records: records.collect(),
    })
    .write(Layout::Pc)
    .expect("the table writes")
}

fn xfs() -> QuestList {
    QuestList(XfsFile::V15(Xfs {
        minor_version: 3,
        max_object_id: 0,
        reserved: 0,
        objects: vec![],
        root: Class::Null { inst: false, id: 0 },
    }))
}

/// A cube map whose SH factors hold [`FLOATS`], one byte of pixels per subresource.
fn cube() -> Vec<u8> {
    let header = Header {
        attr: 0,
        prebias: 0,
        kind: TYPE_CUBE,
        level_count: 1,
        width: 4,
        height: 4,
        array_count: 6,
        format: 19,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    };
    let mut factors = [0.0; 9];
    factors.copy_from_slice(&FLOATS);
    let texture = Texture::V209d(Image {
        header,
        sh_factor: Some(ShFactor {
            r: factors,
            g: factors.map(|value| -value),
            b: [f32::from_bits(0x7f80_0001); 9],
        }),
        subresources: (0..6).map(|layer| vec![layer; 8]).collect(),
    });
    texture.write(Layout::Pc).expect("the texture writes")
}

/// A sound bank, a class with a module of its own: an element's bytes and a bus's float.
fn bank() -> Vec<u8> {
    let mut bytes = Vec::new();
    for word in [0x524b_4253_u32, 4, 0, 1, 1] {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    bytes.extend_from_slice(b"sound\\wave\0");
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&[0xab; 0x4c]);
    bytes.extend_from_slice(&0xffc0_1234_u32.to_le_bytes());
    bytes.extend_from_slice(&[1, 0, 0xff, 0xff]);
    let bank = SoundBank::read(&bytes, Layout::Pc).expect("the bank reads");
    assert!(matches!(bank, SoundBank::V4(_)));
    bytes
}

/// The input folder: a file of each family, and one no class reads.
fn inputs(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let files = [
        ("floats.ajp", floats()),
        ("deep/strings.tcm", strings()),
        (
            "quest.qst",
            xfs().write(Layout::Pc).expect("the XFS writes"),
        ),
        ("deep/cube.tex", cube()),
        ("bank.sbkr", bank()),
    ];
    let files: Vec<_> = files
        .into_iter()
        .map(|(name, bytes)| (root.join("in").join(name), bytes))
        .collect();
    for (path, bytes) in &files {
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        std::fs::write(path, bytes).expect("the file writes");
    }
    std::fs::write(root.join("in/notes.txt"), b"no class").expect("a file");
    files
}

#[rstest]
#[case::json("json")]
#[case::yaml("yaml")]
fn a_file_of_each_family_imports_back_byte_for_byte(#[case] form: &str) {
    let root = TempDir::new().expect("a temporary folder");
    let files = inputs(root.path());
    let (input, documents, back) = (
        root.path().join("in"),
        root.path().join("documents"),
        root.path().join("back"),
    );
    let args = [
        "export",
        text(&input),
        "--to",
        form,
        "--out",
        text(&documents),
    ];
    let (result, output) = run_args(&args);
    assert!(result.is_ok(), "{output}");
    let classes = "class\trAdjustParam\t1\nclass\trQuestList\t1\nclass\trSoundBank\t1\n\
                   class\trTbl2ChatMacro\t1\nclass\trTexture\t1\n";
    assert_eq!(output, format!("{classes}exported\t5\n"));
    assert!(documents.join(format!("deep/strings.tcm.{form}")).is_file());
    let pixels = std::fs::read(documents.join("deep/cube.tex.pixels")).expect("the pixels");
    assert_eq!(
        pixels,
        (0..6).flat_map(|layer| [layer; 8]).collect::<Vec<u8>>()
    );
    let (result, output) = run_args(&["import", text(&documents), "--out", text(&back)]);
    assert!(result.is_ok(), "{output}");
    assert_eq!(output, format!("{classes}imported\t5\n"));
    for (path, bytes) in files {
        let relative = path.strip_prefix(&input).expect("under the input");
        let imported = std::fs::read(back.join(relative)).expect("the file is written");
        assert!(imported == bytes, "{} differs", relative.display());
    }
}

#[test]
fn a_document_names_its_class_and_layout() {
    let root = TempDir::new().expect("a temporary folder");
    let input = root.path().join("floats.ajp");
    std::fs::write(&input, floats()).expect("a file");
    let out = root.path().join("out");
    let args = [
        "export",
        text(&input),
        "--to",
        "json",
        "--layout",
        "ps4",
        "--out",
        text(&out),
    ];
    let (result, output) = run_args(&args);
    assert!(result.is_ok(), "{output}");
    let document = std::fs::read(out.join("floats.ajp.json")).expect("the document");
    let document: serde_json::Value = serde_json::from_slice(&document).expect("JSON");
    assert_eq!(document["class"], "rAdjustParam");
    assert_eq!(document["layout"], "ps4");
    let records = &document["data"]["tbl2"]["adjust_param"]["V256"]["records"];
    let spelled: Vec<String> = (0..10)
        .map(|index| records[index]["param"].to_string())
        .collect();
    let expected = [
        "0.0",
        "-0.0",
        "0.1",
        "1e-45",
        "3.4028235e+38",
        "\"inf\"",
        "\"-inf\"",
        "\"nan:0x7fc00000\"",
        "-1.5",
        "\"nan:0xffc01234\"",
    ];
    assert_eq!(spelled, expected);
}

#[test]
fn import_writes_the_layout_it_is_given() {
    let root = TempDir::new().expect("a temporary folder");
    let input = root.path().join("quest.qst");
    std::fs::write(&input, xfs().write(Layout::Pc).expect("writes")).expect("a file");
    let (documents, back) = (root.path().join("documents"), root.path().join("back"));
    let args = [
        "export",
        text(&input),
        "--to",
        "yaml",
        "--out",
        text(&documents),
    ];
    assert!(run_args(&args).0.is_ok());
    let document = documents.join("quest.qst.yaml");
    let args = [
        "import",
        text(&document),
        "--layout",
        "ps4",
        "--out",
        text(&back),
    ];
    let (result, output) = run_args(&args);
    assert!(result.is_ok(), "{output}");
    let ps4 = std::fs::read(back.join("quest.qst")).expect("the file is written");
    assert_eq!(ps4, xfs().write(Layout::Ps4).expect("writes"));
}

#[rstest]
#[case::no_class_reads_it("notes.txt", b"text", "no class the schema reads has `.txt` files")]
#[case::no_extension("notes", b"text", "a file with no extension is no class's")]
#[case::refused_by_its_class("bad.ajp", &[0, 1], "rAdjustParam at byte 0x0 runs past the end")]
fn a_file_that_does_not_export_is_a_finding(
    #[case] name: &str,
    #[case] bytes: &[u8],
    #[case] why: &str,
) {
    let root = TempDir::new().expect("a temporary folder");
    let input = root.path().join(name);
    std::fs::write(&input, bytes).expect("a file");
    let out = root.path().join("out");
    let (result, output) = run_args(&["export", text(&input), "--to", "json", "--out", text(&out)]);
    assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
    assert!(output.starts_with("exported\t0\nfinding\t"), "{output}");
    assert!(output.contains(why), "{output}");
    assert!(!out.exists());
}

/// The JSON document of [`cube`], edited by `edit`.
fn texture_document(edit: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let exported = ddon_export::document::export(
        &ddon_client::catalog::ResourceId::Texture.info(),
        &cube(),
        Layout::Pc,
        ddon_export::document::TextForm::Json,
        "t.tex.pixels",
    )
    .expect("the cube exports");
    let mut document: serde_json::Value = serde_json::from_slice(&exported.document).expect("JSON");
    edit(&mut document);
    serde_json::to_vec(&document).expect("serializes")
}

#[rstest]
#[case::malformed_json("t.tex.json", b"{".to_vec(), "the JSON: ")]
#[case::malformed_yaml("t.tex.yml", b"class: [".to_vec(), "the YAML: ")]
#[case::an_unknown_field(
    "t.tex.json",
    texture_document(|document| document["extra"] = 1.into()),
    "unknown field `extra`"
)]
#[case::an_unknown_class(
    "t.tex.json",
    texture_document(|document| document["class"] = "rNone".into()),
    "no class `rNone` is one the schema reads"
)]
#[case::another_family(
    "t.tex.json",
    texture_document(|document| document["class"] = "rQuestList".into()),
    "class rQuestList is XFS, not the document's `texture`"
)]
#[case::pixels_outside_the_folder(
    "t.tex.json",
    texture_document(|document| document["data"]["texture"]["V209d"]["pixels"]["file"] = "../t.pixels".into()),
    "the pixels' file `../t.pixels` is not a file name beside the document"
)]
#[case::no_pixels_file(
    "t.tex.json",
    texture_document(|document| document["data"]["texture"]["V209d"]["pixels"]["file"] = "none.pixels".into()),
    "the pixels' file `none.pixels`: "
)]
#[case::pixels_of_another_length(
    "t.tex.json",
    texture_document(|document| document["data"]["texture"]["V209d"]["pixels"]["lengths"][0] = 9.into()),
    "the pixels' file holds 48 bytes, not the 49 the lengths add up to"
)]
#[case::a_float_no_f32_holds(
    "t.tex.json",
    texture_document(|document| document["data"]["texture"]["V209d"]["sh_factor"]["r"][0] = "nan".into()),
    "`nan` is not an f32's spelling"
)]
#[case::not_a_document("t.tex.txt", b"{}".to_vec(), "a document is a `.json`, `.yaml` or `.yml` file")]
fn a_document_that_does_not_import_is_a_finding(
    #[case] name: &str,
    #[case] document: Vec<u8>,
    #[case] why: &str,
) {
    let root = TempDir::new().expect("a temporary folder");
    let input = root.path().join(name);
    std::fs::write(&input, document).expect("a file");
    let pixels: Vec<u8> = (0..6).flat_map(|layer| [layer; 8]).collect();
    std::fs::write(root.path().join("t.tex.pixels"), pixels).expect("a file");
    let out = root.path().join("out");
    let (result, output) = run_args(&["import", text(&input), "--out", text(&out)]);
    assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
    assert!(output.starts_with("imported\t0\nfinding\t"), "{output}");
    assert!(output.contains(why), "{output}");
    assert!(!out.exists());
}
