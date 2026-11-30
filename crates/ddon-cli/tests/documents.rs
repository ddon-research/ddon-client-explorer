//! `export` and `import` through the CLI's `run`: synthetic files the schema writes, one of each
//! family, exported to JSON and YAML in a temporary folder of each test's own and imported back.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::verify::{self, Files};
use ddon_cli::{Context, Failure, run};
use ddon_explorer::{ClientFolder, Unavailable};
use ddon_schema::tbl2::{self, Table, Value};
use ddon_schema::texture::{Header, ShFactor, TYPE_CUBE, Texture, VERSIONS};
use ddon_schema::wave::{Chunk, Extension, Opaque, Wave, WaveFormat};
use ddon_schema::xfs::{Class, Xfs};
use ddon_schema::{Layout, Text};
use rstest::rstest;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
    let context = Context {
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: verify::walk,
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
    let class = tbl2::by_extension("ajp").expect("rAdjustParam");
    let payload = f32::from_bits(0xffc0_1234);
    let records = FLOATS.iter().chain([&payload]);
    let records = records.map(|value| vec![Value::F32(*value)]).collect();
    let table = Table {
        head: vec![],
        records,
    };
    class.write(&table, Layout::Pc).expect("the table writes")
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
    let class = tbl2::by_extension("tcm").expect("rTbl2ChatMacro");
    let texts = STRINGS.iter().map(|text| Text::from(*text));
    let texts = texts.chain([Text::from(&[0x94, 0xad][..])]);
    let records = texts
        .map(|text| vec![Value::String(text), Value::U32(7), Value::U32(u32::MAX)])
        .collect();
    let table = Table {
        head: vec![],
        records,
    };
    class.write(&table, Layout::Pc).expect("the table writes")
}

fn xfs() -> Xfs {
    Xfs {
        minor_version: 3,
        max_object_id: 0,
        reserved: 0,
        objects: vec![],
        root: Class::Null { inst: false, id: 0 },
    }
}

/// A cube map whose SH factors hold [`FLOATS`], one byte of pixels per subresource.
fn cube() -> Vec<u8> {
    let header = Header {
        version: VERSIONS[0],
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
    let texture = Texture {
        header,
        sh_factor: Some(ShFactor {
            r: factors,
            g: factors.map(|value| -value),
            b: [f32::from_bits(0x7f80_0001); 9],
        }),
        subresources: (0..6).map(|layer| vec![layer; 8]).collect(),
    };
    texture.write(Layout::Pc).expect("the texture writes")
}

/// A wave of two `data` chunks, one of an odd length, and a chunk after the RIFF form.
fn voice() -> Vec<u8> {
    let wave = Wave {
        format: WaveFormat {
            tag: 1,
            channels: 1,
            sample_rate: 8_000,
            byte_rate: 16_000,
            block_align: 2,
            bits_per_sample: 16,
            extension: Extension::None,
        },
        chunks: vec![Chunk::Data(vec![1, 2, 3]), Chunk::Data(vec![4, 5])],
        trailing: vec![Opaque {
            id: "ver.".to_owned(),
            bytes: vec![1, 0, 0, 0],
        }],
    };
    wave.write(Layout::Pc).expect("the wave writes")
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
        ("voice.xsew", voice()),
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
    let classes = "class\trAdjustParam\t1\nclass\trQuestList\t1\n\
                   class\trSoundSourceMSADPCM\t1\nclass\trTbl2ChatMacro\t1\n\
                   class\trTexture\t1\n";
    assert_eq!(output, format!("{classes}exported\t5\n"));
    let samples = std::fs::read(documents.join("voice.xsew.samples")).expect("the samples");
    assert_eq!(samples, [1, 2, 3, 4, 5]);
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
    let records = &document["data"]["tbl2"]["records"];
    let spelled: Vec<String> = (0..10)
        .map(|index| records[index][0]["f32"].to_string())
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
#[case::refused_by_its_class("bad.ajp", &[1, 0, 0, 0], "the version at byte 0x0 is 0x1, not 0x100")]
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
    edited_document(ddon_schema::catalog::Format::Texture, &cube(), edit)
}

/// The JSON document of [`voice`], edited by `edit`.
fn wave_document(edit: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    edited_document(ddon_schema::catalog::Format::Wave, &voice(), edit)
}

fn edited_document(
    format: ddon_schema::catalog::Format,
    bytes: &[u8],
    edit: impl FnOnce(&mut serde_json::Value),
) -> Vec<u8> {
    let exported = ddon_cli::document::export(
        format,
        bytes,
        Layout::Pc,
        ddon_cli::document::TextForm::Json,
        "t.tex.pixels",
    )
    .expect("the file exports");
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
    texture_document(|document| document["data"]["texture"]["pixels"]["file"] = "../t.pixels".into()),
    "the sidecar file `../t.pixels` is not a file name beside the document"
)]
#[case::no_pixels_file(
    "t.tex.json",
    texture_document(|document| document["data"]["texture"]["pixels"]["file"] = "none.pixels".into()),
    "the sidecar file `none.pixels`: "
)]
#[case::pixels_of_another_length(
    "t.tex.json",
    texture_document(|document| document["data"]["texture"]["pixels"]["lengths"][0] = 9.into()),
    "the sidecar file holds 48 bytes, not the 49 the lengths add up to"
)]
#[case::a_float_no_f32_holds(
    "t.tex.json",
    texture_document(|document| document["data"]["texture"]["sh_factor"]["r"][0] = "nan".into()),
    "`nan` is not an f32's spelling"
)]
#[case::lengths_not_the_data_chunks(
    "w.xsew.json",
    wave_document(|document| document["data"]["wave"]["samples"]["lengths"] = serde_json::json!([5])),
    "the document names 1 lengths for its 2 data chunks"
)]
#[case::data_bytes_in_the_document(
    "w.xsew.json",
    wave_document(|document| document["data"]["wave"]["chunks"][0]["data"] = serde_json::json!([1])),
    "its bytes are the sidecar's, so the document's must be empty"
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
