//! `shader extract`, `shader pack` and `shader replace` through the CLI's `run`: a synthetic
//! package of Direct3D 9 token streams the schema writes, in a temporary folder of each test's
//! own.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::verify::{self, Files};
use ddon_cli::{Context, Failure, run};
use ddon_explorer::{ClientFolder, Unavailable};
use ddon_schema::Layout;
use ddon_schema::core::Resource;
use ddon_schema::shader_package::{self, Package, PackageData, Program, ShaderPackage};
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

fn tokens(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// `mov`, with two operands.
const MOV: u32 = 0x0200_0001;
const END: u32 = 0x0000_ffff;

/// A `vs_3_0` program with a constant table of one `float4` constant, `fWorld`, at `c4`-`c6`.
fn vertex_program() -> Vec<u8> {
    let mut table = Vec::new();
    // D3DXSHADER_CONSTANTTABLE: Size, Creator, Version, Constants, ConstantInfo, Flags, Target.
    for word in [28u32, 62, 0xfffe_0300, 1, 28, 0x108, 55] {
        table.extend(word.to_le_bytes());
    }
    // D3DXSHADER_CONSTANTINFO: Name, then RegisterSet 2, RegisterIndex 4, RegisterCount 3,
    // Reserved, then TypeInfo and DefaultValue.
    table.extend(48u32.to_le_bytes());
    for half in [2u16, 4, 3, 0] {
        table.extend(half.to_le_bytes());
    }
    table.extend([0; 8]);
    table.extend(b"fWorld\0vs_3_0\0a compiler\0\0\0\0");
    let length = u32::try_from(table.len() / 4 + 1).expect("small");
    let mut code = tokens(&[0xfffe_0300, 0xfffe | (length << 16)]);
    code.extend(b"CTAB");
    code.extend(table);
    code.extend(tokens(&[MOV, 0xe00f_0000, 0xa0e4_0004, END]));
    code
}

/// A `ps_3_0` program with no constant table.
fn pixel_program() -> Vec<u8> {
    tokens(&[0xffff_0300, MOV, 0x800f_0800, 0x90e4_0000, END])
}

fn program(code: Vec<u8>) -> Program {
    Program {
        reserved: false,
        compiled: true,
        regcount: 2,
        crc: 0,
        code,
    }
}

fn package(vertex: Vec<Vec<u8>>, pixel: Vec<Vec<u8>>) -> ShaderPackage {
    ShaderPackage {
        shader_version: 0x4363_cdf4,
        data: PackageData::V36(Package {
            shader_num: 1,
            buckets: vec![0; shader_package::TABLE_SIZE],
            shaders: vec![5; 8],
            params: vec![6; 4],
            resources: vec![0x170],
            inputs: Vec::new(),
            vertex: vertex.into_iter().map(program).collect(),
            pixel: pixel.into_iter().map(program).collect(),
            geometry: Vec::new(),
            tables: Vec::new(),
        }),
    }
}

/// A folder of the test's own holding `package` in `layout` as `in.spkg`.
fn written(package: &ShaderPackage, layout: Layout) -> (TempDir, PathBuf) {
    let folder = TempDir::new().expect("a temporary folder");
    let path = folder.path().join("in.spkg");
    std::fs::write(&path, package.write(layout).expect("writes")).expect("the package writes");
    (folder, path)
}

fn programs_json(folder: &Path) -> serde_json::Value {
    let text = std::fs::read(folder.join("programs.json")).expect("programs.json");
    serde_json::from_slice(&text).expect("JSON")
}

#[rstest]
#[case::pc_token_streams(Layout::Pc, package(vec![vertex_program()], vec![pixel_program()]))]
#[case::ps4_other_programs(
    Layout::Ps4,
    package(vec![b"OrbShdr\0vertex".to_vec()], vec![b"OrbShdr\0pixel!".to_vec()])
)]
fn extract_then_pack_writes_the_package_byte_for_byte(
    #[case] layout: Layout,
    #[case] package: ShaderPackage,
) {
    let (folder, input) = written(&package, layout);
    let out = folder.path().join("programs");
    let packed = folder.path().join("out.spkg");
    let layout = layout.to_string();
    let (result, printed) = run_args(&[
        "shader",
        "extract",
        text(&input),
        "--out",
        text(&out),
        "--layout",
        &layout,
    ]);
    assert!(result.is_ok(), "{result:?}");
    assert!(printed.starts_with("vs\t1\nps\t1\n"), "{printed}");
    let (result, _) = run_args(&[
        "shader",
        "pack",
        text(&input),
        text(&out),
        "--out",
        text(&packed),
        "--layout",
        &layout,
    ]);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(std::fs::read(&packed).ok(), std::fs::read(&input).ok());
}

#[test]
fn extract_lists_each_program_with_its_constant_table() {
    let (folder, input) = written(
        &package(vec![vertex_program()], vec![pixel_program()]),
        Layout::Pc,
    );
    let out = folder.path().join("programs");
    let (result, _) = run_args(&["shader", "extract", text(&input), "--out", text(&out)]);
    assert!(result.is_ok(), "{result:?}");
    let listing = programs_json(&out);
    let vertex = &listing["programs"][0];
    assert_eq!(vertex["file"], "0000_vs_00000000.vso");
    let stream = &vertex["stream"]["token_stream"];
    assert_eq!(stream["target"], "vs_3_0");
    let table = &stream["constant_table"];
    assert_eq!(table["creator"], "a compiler");
    assert_eq!(table["target"], "vs_3_0");
    assert_eq!(table["flags"], 0x108);
    assert_eq!(
        table["constants"],
        serde_json::json!([{"name": "fWorld", "register_set": "float4", "index": 4, "count": 3}])
    );
    let pixel = &listing["programs"][1];
    let offset = vertex_program().len();
    assert_eq!(pixel["file"], format!("0001_ps_{offset:08x}.pso"));
    assert_eq!(pixel["offset"], offset);
    assert_eq!(pixel["stream"]["token_stream"]["target"], "ps_3_0");
    assert_eq!(pixel["stream"]["token_stream"].get("constant_table"), None);
    assert_eq!(
        std::fs::read(out.join(format!("0001_ps_{offset:08x}.pso"))).ok(),
        Some(pixel_program())
    );
}

#[rstest]
#[case::not_asked(&[], "not asked for (--disasm)", None)]
#[case::no_such_fxc(
    &["--disasm", "--fxc", "no/fxc.exe"],
    "no/fxc.exe is not a file",
    Some("disassembly unavailable: no/fxc.exe is not a file")
)]
fn without_an_fxc_each_disassembly_is_unavailable(
    #[case] options: &[&str],
    #[case] why: &str,
    #[case] printed: Option<&str>,
) {
    let (folder, input) = written(
        &package(vec![vertex_program()], vec![pixel_program()]),
        Layout::Pc,
    );
    let out = folder.path().join("programs");
    let mut args = vec!["shader", "extract", text(&input), "--out", text(&out)];
    args.extend(options);
    let (result, report) = run_args(&args);
    assert!(result.is_ok(), "{result:?}");
    let listing = programs_json(&out);
    for index in 0..2 {
        assert_eq!(
            listing["programs"][index]["disassembly"],
            serde_json::json!({"unavailable": why})
        );
    }
    assert_eq!(
        report.lines().find(|line| line.starts_with("disassembly")),
        printed
    );
}

#[test]
fn a_replaced_program_reads_back_and_the_others_are_unchanged() {
    let original = package(
        vec![vertex_program(), vertex_program()],
        vec![pixel_program()],
    );
    let (folder, input) = written(&original, Layout::Pc);
    let new = tokens(&[0xfffe_0300, MOV, 0xe00f_0000, 0xa0e4_0001, MOV, 0, 0, END]);
    let file = folder.path().join("new.vso");
    std::fs::write(&file, &new).expect("the program writes");
    let out = folder.path().join("out.spkg");
    let (result, _) = run_args(&[
        "shader",
        "replace",
        text(&input),
        "1",
        text(&file),
        "--out",
        text(&out),
    ]);
    assert!(result.is_ok(), "{result:?}");
    let read = ShaderPackage::read(&std::fs::read(&out).expect("written"), Layout::Pc)
        .expect("the package reads");
    let codes: Vec<Vec<u8>> = read
        .package()
        .expect("version 36")
        .programs()
        .map(|program| program.code.clone())
        .collect();
    assert_eq!(codes, vec![vertex_program(), new, pixel_program()]);
}

#[rstest]
#[case::not_whole_tokens("0", vec![0; 5], "5 bytes are not a whole number of 32-bit tokens")]
#[case::no_version_token(
    "0",
    tokens(&[0x0000_0300, END]),
    "the version token 0x00000300 names neither a vertex nor a pixel program"
)]
#[case::no_end_token(
    "0",
    tokens(&[0xfffe_0300, MOV, 0, 0]),
    "the stream does not end with the end token 0x0000ffff"
)]
#[case::operands_past_the_end(
    "0",
    tokens(&[0xfffe_0300, MOV, 0, END]),
    "the token at byte 0x10 is an instruction whose operands run past the end token"
)]
#[case::a_comment_past_the_end(
    "0",
    tokens(&[0xfffe_0300, 0x0005_fffe, 0, END]),
    "the token at byte 0x4 is a comment that runs past the end token"
)]
#[case::another_stage(
    "0",
    pixel_program(),
    "program 0 is a vertex program; the file is a pixel program"
)]
#[case::no_such_program("2", pixel_program(), "the package has no program 2; it has 2")]
fn a_replacement_that_is_not_a_program_of_its_stage_is_refused(
    #[case] index: &str,
    #[case] bytes: Vec<u8>,
    #[case] why: &str,
) {
    let (folder, input) = written(
        &package(vec![vertex_program()], vec![pixel_program()]),
        Layout::Pc,
    );
    let file = folder.path().join("new.vso");
    std::fs::write(&file, bytes).expect("the file writes");
    let out = folder.path().join("out.spkg");
    let (result, _) = run_args(&[
        "shader",
        "replace",
        text(&input),
        index,
        text(&file),
        "--out",
        text(&out),
    ]);
    assert!(
        matches!(&result, Err(Failure::Refused(message))
            if message.starts_with(text(&file)) && message.ends_with(why)),
        "{result:?}"
    );
    assert!(!out.exists());
}
