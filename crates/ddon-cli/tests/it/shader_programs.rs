//! `shader extract`, `shader pack`, `shader replace`, `shader hlsl`, `shader naga` and
//! `shader programs` through the CLI's `run`: a synthetic package of Direct3D 9 token streams
//! the schema writes, in a temporary folder of each test's own.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::{CBUFFER, Shader as EffectFile};
use ddon_client::shader_package::{self, Package, PackageData, Program, Shader, ShaderPackage};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_client_test::fixture::model::{effect, extra};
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
            buckets: vec![0; shader_package::TABLE_SIZE],
            shaders: vec![Shader::default()],
            params: vec![0x0606_0606],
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

/// `ps_3_0`: `mov oC0, v0` from `TEXCOORD0`, as fxc 9.29 compiles it with `/Zpr`.
const PASS_THROUGH_PIXEL: [u32; 31] = [
    0xffff_0300,
    0x0016_fffe,
    0x4241_5443,
    0x0000_001c,
    0x0000_0023,
    0xffff_0300,
    0x0000_0000,
    0x0000_0000,
    0x0000_0108,
    0x0000_001c,
    0x335f_7370,
    0x4d00_305f,
    0x6f72_6369,
    0x7466_6f73,
    0x2952_2820,
    0x534c_4820,
    0x6853_204c,
    0x7265_6461,
    0x6d6f_4320,
    0x656c_6970,
    0x2e39_2072,
    0x392e_3932,
    0x332e_3235,
    0x0031_3131,
    0x0200_001f,
    0x8000_0005,
    0x900f_0000,
    0x0200_0001,
    0x800f_0800,
    0x90e4_0000,
    0x0000_ffff,
];

/// `vs_3_0`: the position offset by `fScreenHalfPixelOffset` at `c8`, as fxc 9.29 compiles it
/// with `/Zpr`.
const OFFSET_VERTEX: [u32; 54] = [
    0xfffe_0300,
    0x0025_fffe,
    0x4241_5443,
    0x0000_001c,
    0x0000_005f,
    0xfffe_0300,
    0x0000_0001,
    0x0000_001c,
    0x0000_0108,
    0x0000_0058,
    0x0000_0030,
    0x0008_0002,
    0x0022_0001,
    0x0000_0048,
    0x0000_0000,
    0x7263_5366,
    0x486e_6565,
    0x5066_6c61,
    0x6c65_7869,
    0x7366_664f,
    0xab00_7465,
    0x0003_0001,
    0x0002_0001,
    0x0000_0001,
    0x0000_0000,
    0x335f_7376,
    0x4d00_305f,
    0x6f72_6369,
    0x7466_6f73,
    0x2952_2820,
    0x534c_4820,
    0x6853_204c,
    0x7265_6461,
    0x6d6f_4320,
    0x656c_6970,
    0x2e39_2072,
    0x392e_3932,
    0x332e_3235,
    0x0031_3131,
    0x0200_001f,
    0x8000_0000,
    0x900f_0000,
    0x0200_001f,
    0x8000_0000,
    0xe00f_0000,
    0x0400_0004,
    0xe001_0000,
    0xa000_0008,
    0x91ff_0000,
    0x9000_0000,
    0x0200_0001,
    0xe00e_0000,
    0x90e4_0000,
    0x0000_ffff,
];

#[rstest]
#[case::the_vertex_program(
    0,
    "0000_vs_00000000.hlsl",
    "float2 fScreenHalfPixelOffset : register(c8);\n\nvoid main(in float4 v0 : POSITION0, out float4 o0 : POSITION0)\n{\n    o0.x = fScreenHalfPixelOffset.x * -v0.w + v0.x;\n    o0.yzw = v0.yzw;\n}\n"
)]
#[case::the_pixel_program(
    1,
    "0001_ps_000000d8.hlsl",
    "void main(in float4 v0 : TEXCOORD0, out float4 oC0 : COLOR0)\n{\n    oC0 = v0;\n}\n"
)]
fn a_program_decompiles_and_compiles_back_byte_for_byte(
    #[case] index: usize,
    #[case] file: &str,
    #[case] hlsl: &str,
) {
    let program = package(
        vec![tokens(&OFFSET_VERTEX)],
        vec![tokens(&PASS_THROUGH_PIXEL)],
    );
    let (folder, input) = written(&program, Layout::Pc);
    let out = folder.path().join("hlsl");
    // The compile runs with the fxc `DDON_FXC` names; without it, through a path that is no
    // file, and each program's proof is `unavailable`.
    let fxc = std::env::var_os("DDON_FXC")
        .map(PathBuf::from)
        .filter(|path| path.is_file());
    let named = fxc
        .clone()
        .unwrap_or_else(|| folder.path().join("no-fxc.exe"));
    let (result, report) = run_args(&[
        "shader",
        "hlsl",
        text(&input),
        "--out",
        text(&out),
        "--fxc",
        text(&named),
    ]);
    assert!(result.is_ok(), "{result:?}");
    assert!(report.starts_with("programs\t2\n"), "{report}");
    let listing: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("hlsl.json")).expect("hlsl.json"))
            .expect("JSON");
    let entry = &listing[index];
    assert_eq!(entry["file"], file);
    assert_eq!(
        std::fs::read_to_string(out.join(file)).ok().as_deref(),
        Some(hlsl)
    );
    let verdict = &entry["verdict"];
    if fxc.is_some() {
        assert_eq!(verdict, "byte_identical");
    } else {
        assert!(verdict.get("unavailable").is_some(), "{verdict}");
    }
}

#[test]
fn hlsl_of_a_program_the_package_does_not_have_is_refused() {
    let (folder, input) = written(
        &package(vec![vertex_program()], vec![pixel_program()]),
        Layout::Pc,
    );
    let out = folder.path().join("hlsl");
    let (result, _) = run_args(&[
        "shader",
        "hlsl",
        text(&input),
        "--program",
        "7",
        "--out",
        text(&out),
    ]);
    assert!(
        matches!(&result, Err(Failure::Refused(why)) if why.ends_with("no program 7")),
        "{result:?}"
    );
}

/// A `vs_3_0` program that `shader naga` validates: `v0` and `o0` the positions, `mov o0, v0`.
fn positioned_vertex_program() -> Vec<u8> {
    tokens(&[
        0xfffe_0300,
        0x0200_001f,
        0x8000_0000,
        0x900f_0000,
        0x0200_001f,
        0x8000_0000,
        0xe00f_0000,
        MOV,
        0xe00f_0000,
        0x90e4_0000,
        END,
    ])
}

/// A `vs_3_0` program that calls the subroutine `l0`, which `shader naga` refuses.
fn calling_vertex_program() -> Vec<u8> {
    tokens(&[0xfffe_0300, 0x0100_0019, 0xa000_1000, END])
}

#[rstest]
#[case::every_program_validates(positioned_vertex_program(), "naga validates 2 of 2\n")]
#[case::a_refusal_by_its_cause(
    calling_vertex_program(),
    "naga validates 1 of 2\nrefused\t1\tcall: a subroutine\n"
)]
fn naga_prints_how_many_programs_validate_and_the_refusals_by_cause(
    #[case] vertex: Vec<u8>,
    #[case] printed: &str,
) {
    let (_folder, input) = written(&package(vec![vertex], vec![pixel_program()]), Layout::Pc);
    let (result, out) = run_args(&["shader", "naga", text(&input)]);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(out, printed);
}

#[test]
fn naga_writes_each_validated_program_as_wgsl() {
    let (folder, input) = written(
        &package(vec![calling_vertex_program()], vec![pixel_program()]),
        Layout::Pc,
    );
    let out = folder.path().join("wgsl");
    let (result, printed) = run_args(&["shader", "naga", text(&input), "--out", text(&out)]);
    assert!(result.is_ok(), "{result:?}");
    assert!(
        printed.ends_with(&format!("wrote {}\n", out.display())),
        "{printed}"
    );
    let offset = calling_vertex_program().len();
    let wgsl = std::fs::read_to_string(out.join(format!("0001_ps_{offset:08x}.wgsl")))
        .expect("the pixel program's WGSL");
    assert!(wgsl.contains("@fragment"), "{wgsl}");
    assert!(!out.join("0000_vs_00000000.wgsl").exists());
}

/// An effect file with no technique: its fixture's texture object holds a constant buffer's
/// body, written as one.
fn effect_file(folder: &Path) -> PathBuf {
    let mut effect = effect(&extra(vec![], &[]));
    if let Some(Some(object)) = effect.objects.get_mut(2) {
        object.kind = CBUFFER;
    }
    let path = folder.join("effect.mfx");
    let bytes = EffectFile::V33(effect)
        .write(Layout::Pc)
        .expect("the effect file writes");
    std::fs::write(&path, bytes).expect("the effect file writes");
    path
}

/// What `--package` names.
enum PackageInput {
    /// A package of one vertex and one pixel program.
    Package,
    /// Bytes that are no package.
    Garbage,
    /// No file.
    Absent,
}

/// `shader programs` with `--package`: with an fxc each program compiles and the counts match
/// it against the package's programs; without one the compile is unavailable; a package that
/// does not read is refused and nothing is compiled.
#[rstest]
#[case::with_or_without_an_fxc(PackageInput::Package, true)]
#[case::not_a_package(PackageInput::Garbage, false)]
#[case::no_package(PackageInput::Absent, false)]
fn programs_compile_and_match_against_the_package(
    #[case] input: PackageInput,
    #[case] reads: bool,
) {
    let folder = TempDir::new().expect("a temporary folder");
    let effect = effect_file(folder.path());
    let package_path = folder.path().join("in.spkg");
    match input {
        PackageInput::Package => {
            let bytes = package(vec![vertex_program()], vec![pixel_program()])
                .write(Layout::Pc)
                .expect("writes");
            std::fs::write(&package_path, bytes).expect("the package writes");
        }
        PackageInput::Garbage => std::fs::write(&package_path, b"no package").expect("a file"),
        PackageInput::Absent => {}
    }
    let out = folder.path().join("programs");
    let fxc = std::env::var_os("DDON_FXC")
        .map(PathBuf::from)
        .filter(|path| path.is_file());
    let named = fxc
        .clone()
        .unwrap_or_else(|| folder.path().join("no-fxc.exe"));
    let (result, report) = run_args(&[
        "shader",
        "programs",
        text(&effect),
        "--out",
        text(&out),
        "--fxc",
        text(&named),
        "--package",
        text(&package_path),
    ]);
    if !reads {
        assert!(result.is_err(), "{report}");
        assert!(!out.join("compiled.tsv").exists());
        return;
    }
    assert!(result.is_ok(), "{result:?}");
    let mut lines = report.lines();
    assert_eq!(
        lines.next(),
        Some("0 pass stages: 0 programs written, 0 refused")
    );
    if fxc.is_some() {
        assert_eq!(lines.next(), Some("compiled\t0 of 0"));
        assert_eq!(
            lines.next(),
            Some("byte-identical\t0 programs, 0 of 2 package programs")
        );
        assert_eq!(
            lines.next(),
            Some("instruction-identical\t0 programs, 0 of 2 package programs")
        );
        assert_eq!(
            std::fs::read_to_string(out.join("compiled.tsv"))
                .ok()
                .as_deref(),
            Some("")
        );
    } else {
        let line = lines.next().unwrap_or_default();
        assert!(
            line.starts_with("compile unavailable: ") && line.ends_with("is not a file"),
            "{report}"
        );
    }
}

pub(super) fn write_mock_fxc(folder: &Path, name: &str, bytes_file: Option<&Path>) -> PathBuf {
    #[cfg(windows)]
    {
        let path = folder.join(format!("{name}.cmd"));
        let body = match bytes_file {
            Some(src) => format!(
                "@echo off\r\ncopy /y \"{}\" \"%~8\" >nul\r\n",
                src.display()
            ),
            None => {
                "@echo off\r\n>&2 echo mock.hlsl(1,1): error X3000: mock failure\r\nexit /b 1\r\n"
                    .to_owned()
            }
        };
        std::fs::write(&path, body).expect("mock fxc writes");
        path
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = folder.join(format!("{name}.sh"));
        let body = match bytes_file {
            Some(src) => format!("#!/bin/sh\ncp \"{}\" \"$8\"\n", src.display()),
            None => "#!/bin/sh\necho \"mock.hlsl(1,1): error X3000: mock failure\" >&2\nexit 1\n"
                .to_owned(),
        };
        std::fs::write(&path, body).expect("mock fxc writes");
        let mut perms = std::fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod");
        path
    }
}

pub(super) fn dir_filenames(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("read_dir")
        .map(|entry| {
            entry
                .expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

#[rstest]
#[case::succeeds_with_log(true, true)]
#[case::fails_without_log(false, false)]
#[case::fails_with_log(false, true)]
fn hlsl_keeps_out_clean_and_writes_errors_only_to_log_dir(
    #[case] succeeds: bool,
    #[case] use_log: bool,
) {
    let pkg = package(vec![], vec![tokens(&PASS_THROUGH_PIXEL)]);
    let (folder, input) = written(&pkg, Layout::Pc);
    let out = folder.path().join("hlsl");
    let log_dir = folder.path().join("logs");
    let bytes_path = folder.path().join("ok.pso");
    std::fs::write(&bytes_path, tokens(&PASS_THROUGH_PIXEL)).expect("bytes write");
    let fxc = write_mock_fxc(
        folder.path(),
        "fxc_mock",
        succeeds.then_some(bytes_path.as_path()),
    );
    let mut args = vec![
        "shader",
        "hlsl",
        text(&input),
        "--out",
        text(&out),
        "--fxc",
        text(&fxc),
    ];
    if use_log {
        args.extend(["--log", text(&log_dir)]);
    }
    let (result, _) = run_args(&args);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(
        dir_filenames(&out),
        vec!["0000_ps_00000000.hlsl", "hlsl.json"]
    );
    let listing: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("hlsl.json")).expect("hlsl.json"))
            .expect("JSON");
    if succeeds {
        assert_eq!(listing[0]["verdict"], "byte_identical");
        if use_log {
            assert_eq!(dir_filenames(&log_dir), Vec::<String>::new());
        }
    } else {
        assert_eq!(
            listing[0]["verdict"]["compile_failed"],
            "error X3000: mock failure"
        );
        if use_log {
            assert_eq!(dir_filenames(&log_dir), vec!["0000_ps_00000000.hlsl.err"]);
            let err = std::fs::read_to_string(log_dir.join("0000_ps_00000000.hlsl.err"))
                .expect("err log");
            assert!(err.contains("error X3000: mock failure"), "{err}");
        } else {
            assert!(!log_dir.exists());
        }
    }
}

#[rstest]
#[case::hlsl("hlsl")]
#[case::programs("programs")]
fn log_pointing_to_a_regular_file_fails_with_output_error(#[case] subcommand: &str) {
    let pkg = package(vec![], vec![tokens(&PASS_THROUGH_PIXEL)]);
    let (folder, pkg_path) = written(&pkg, Layout::Pc);
    let effect_path = effect_file(folder.path());
    let input = if subcommand == "hlsl" {
        &pkg_path
    } else {
        &effect_path
    };
    let not_a_dir = folder.path().join("regular_file");
    std::fs::write(&not_a_dir, b"occupied").expect("file writes");
    let out = folder.path().join("out");
    let (result, _) = run_args(&[
        "shader",
        subcommand,
        text(input),
        "--out",
        text(&out),
        "--log",
        text(&not_a_dir),
    ]);
    assert!(matches!(result, Err(Failure::Output(_))), "{result:?}");
}
