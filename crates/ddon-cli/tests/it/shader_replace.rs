//! Integration tests for `ddon-cli shader compile` and `ddon-cli shader replace [--hlsl]`.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader_package::{self, Package, PackageData, Program, Shader, ShaderPackage};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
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
    path.to_str().expect("UTF-8 path")
}

fn tokens(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

const MOV: u32 = 0x0200_0001;
const ADD: u32 = 0x0300_0002;
const SUB: u32 = 0x0300_0003;
const DCL: u32 = 0x0200_001f;
const END: u32 = 0x0000_ffff;

fn vs_with_flags(flags: u32) -> Vec<u8> {
    let mut ctab = Vec::new();
    for word in [28u32, 35, 0xfffe_0300, 0, 28, flags, 28] {
        ctab.extend(word.to_le_bytes());
    }
    ctab.extend_from_slice(b"vs_3_0\0fxc\0\0");
    let len = u32::try_from(1 + ctab.len() / 4).expect("fits");
    let mut code = tokens(&[0xfffe_0300, 0xfffe | (len << 16)]);
    code.extend_from_slice(b"CTAB");
    code.extend(ctab);
    code.extend(tokens(&[
        DCL,
        0x8000_0000,
        0x900f_0000,
        DCL,
        0x8000_0000,
        0xe00f_0000,
        ADD,
        0xe00f_0000,
        0x90e4_0000,
        0xa0e4_0000,
        END,
    ]));
    code
}

fn vs_equiv_code() -> Vec<u8> {
    tokens(&[
        0xfffe_0300,
        DCL,
        0x8000_0000,
        0x900f_0000,
        DCL,
        0x8000_0000,
        0xe00f_0000,
        ADD,
        0xe00f_0000,
        0xa0e4_0000,
        0x90e4_0000,
        END,
    ])
}

fn vs_abi_mismatch_code() -> Vec<u8> {
    tokens(&[
        0xfffe_0300,
        DCL,
        0x8000_0000,
        0x900f_0000,
        // Missing output dcl o0 -> ABI diff
        SUB,
        0xe00f_0000,
        0x90e4_0000,
        0xa0e4_0000,
        END,
    ])
}

fn write_pkg(folder: &Path, vs: Vec<u8>) -> PathBuf {
    let pkg = ShaderPackage {
        shader_version: 0x4363_cdf4,
        data: PackageData::V36(Package {
            buckets: vec![0; shader_package::TABLE_SIZE],
            shaders: vec![Shader::default()],
            params: Vec::new(),
            resources: Vec::new(),
            inputs: Vec::new(),
            vertex: vec![Program {
                reserved: false,
                compiled: true,
                regcount: 2,
                crc: 0,
                code: vs,
            }],
            pixel: Vec::new(),
            geometry: Vec::new(),
            tables: Vec::new(),
        }),
    };
    let path = folder.join("in.spkg");
    std::fs::write(&path, pkg.write(Layout::Pc).expect("writes")).expect("spkg writes");
    path
}

fn write_fo_mock_fxc(folder: &Path, name: &str, compiled_file: &Path, args_log: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let path = folder.join(format!("{name}.cmd"));
        let body = format!(
            "@echo off\r\nsetlocal enabledelayedexpansion\r\n>\"{}\" echo %*\r\nset \"OUT=\"\r\n:loop\r\nif \"%~1\"==\"\" goto done\r\nif /i \"%~1\"==\"/Fo\" (\r\n  set \"OUT=%~2\"\r\n  shift\r\n)\r\nshift\r\ngoto loop\r\n:done\r\ncopy /y \"{}\" \"%OUT%\" >nul\r\n",
            args_log.display(),
            compiled_file.display()
        );
        std::fs::write(&path, body).expect("mock fxc writes");
        path
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = folder.join(format!("{name}.sh"));
        let body = format!(
            "#!/bin/sh\necho \"$*\" > \"{}\"\nOUT=\"\"\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"/Fo\" ]; then OUT=\"$2\"; shift 2; continue; fi\n  shift\ndone\ncp \"{}\" \"$OUT\"\n",
            args_log.display(),
            compiled_file.display()
        );
        std::fs::write(&path, body).expect("mock fxc writes");
        let mut perms = std::fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod");
        path
    }
}

#[test]
fn shader_compile_passes_ctab_flags_prints_l1_l3_and_optionally_writes_bytecode() {
    let dir = TempDir::new().expect("temp");
    let spkg = write_pkg(dir.path(), vs_with_flags(0x0110)); // PACKMATRIX_COLUMNMAJOR | NO_PRESHADER -> /Zpc (no /Op)
    let hlsl = dir.path().join("edit.hlsl");
    std::fs::write(&hlsl, "float4 main() : POSITION { return 0; }\n").expect("hlsl");
    let compiled_src = dir.path().join("compiled.vso");
    let equiv = vs_equiv_code();
    std::fs::write(&compiled_src, &equiv).expect("vso");
    let args_log = dir.path().join("fxc_args.txt");
    let fxc = write_fo_mock_fxc(dir.path(), "mock_fxc", &compiled_src, &args_log);
    let out_vso = dir.path().join("out.vso");

    let (res, stdout) = run_args(&[
        "shader",
        "compile",
        text(&spkg),
        "0",
        text(&hlsl),
        "--entry",
        "vs_main",
        "--fxc",
        text(&fxc),
        "-o",
        text(&out_vso),
    ]);
    assert!(res.is_ok(), "{res:?}");
    assert!(stdout.contains("target\tvs_3_0"), "{stdout}");
    assert!(stdout.contains("flags\t/Zpc\n"), "{stdout}");
    assert!(!stdout.contains("/Op"), "{stdout}");
    assert!(stdout.contains("l1\tabi\tpass"), "{stdout}");
    assert!(stdout.contains("l2\tsemantic\tequivalent"), "{stdout}");
    assert!(
        stdout.contains("l3\tcanonical\tcanonical-equivalent\t1 -> 1\tinstr_delta=+0"),
        "{stdout}"
    );
    assert_eq!(std::fs::read(&out_vso).ok(), Some(equiv));

    let recorded_args = std::fs::read_to_string(&args_log).expect("args log");
    assert!(recorded_args.contains("/T vs_3_0"), "{recorded_args}");
    assert!(recorded_args.contains("/E vs_main"), "{recorded_args}");
    assert!(recorded_args.contains("/Zpc"), "{recorded_args}");
    assert!(!recorded_args.contains("/Op"), "{recorded_args}");
}

#[test]
fn shader_replace_without_hlsl_suggests_flag_for_hlsl_extension_and_text_input() {
    let dir = TempDir::new().expect("temp");
    let spkg = write_pkg(dir.path(), vs_with_flags(0x108));
    let out_spkg = dir.path().join("out.spkg");

    let hlsl = dir.path().join("shader.hlsl");
    std::fs::write(&hlsl, "float4 main() : POSITION { return 0; }\n").expect("hlsl");
    let (res_ext, _) = run_args(&[
        "shader",
        "replace",
        text(&spkg),
        "0",
        text(&hlsl),
        "-o",
        text(&out_spkg),
    ]);
    assert!(
        matches!(&res_ext, Err(Failure::Refused(msg)) if msg.contains("--hlsl")),
        "{res_ext:?}"
    );

    let txt_no_ext = dir.path().join("shader_src.bin");
    std::fs::write(
        &txt_no_ext,
        "float4 main(float4 p : POSITION) : POSITION { return p; }\n",
    )
    .expect("txt");
    let (res_text, _) = run_args(&[
        "shader",
        "replace",
        text(&spkg),
        "0",
        text(&txt_no_ext),
        "-o",
        text(&out_spkg),
    ]);
    assert!(
        matches!(&res_text, Err(Failure::Refused(msg)) if msg.contains("--hlsl")),
        "{res_text:?}"
    );
    assert!(!out_spkg.exists());
}

#[test]
fn shader_replace_hlsl_refuses_abi_mismatch_without_force_and_patches_with_force() {
    let dir = TempDir::new().expect("temp");
    let spkg = write_pkg(dir.path(), vs_with_flags(0x108));
    let hlsl = dir.path().join("edit.hlsl");
    std::fs::write(&hlsl, "float4 main() : POSITION { return 0; }\n").expect("hlsl");
    let bad_src = dir.path().join("bad.vso");
    let bad_bytes = vs_abi_mismatch_code();
    std::fs::write(&bad_src, &bad_bytes).expect("bad vso");
    let args_log = dir.path().join("args.txt");
    let fxc = write_fo_mock_fxc(dir.path(), "mock_fxc", &bad_src, &args_log);
    let out_spkg = dir.path().join("out.spkg");

    let (refused, _) = run_args(&[
        "shader",
        "replace",
        text(&spkg),
        "0",
        text(&hlsl),
        "--hlsl",
        "--fxc",
        text(&fxc),
        "-o",
        text(&out_spkg),
    ]);
    assert!(
        matches!(&refused, Err(Failure::Refused(msg)) if msg.contains("L1 ABI verification failed") && msg.contains("missing dcl") && msg.contains("--force")),
        "{refused:?}"
    );
    assert!(!out_spkg.exists());

    let (forced, stdout) = run_args(&[
        "shader",
        "replace",
        text(&spkg),
        "0",
        text(&hlsl),
        "--hlsl",
        "--force",
        "--fxc",
        text(&fxc),
        "-o",
        text(&out_spkg),
    ]);
    assert!(forced.is_ok(), "{forced:?}");
    assert!(stdout.contains("l1\tabi\tfail"), "{stdout}");
    let read = ShaderPackage::read(&std::fs::read(&out_spkg).expect("out"), Layout::Pc)
        .expect("valid spkg");
    assert_eq!(read.package().expect("v36").vertex[0].code, bad_bytes);
}

#[test]
fn shader_replace_hlsl_patches_package_when_l1_passes() {
    let dir = TempDir::new().expect("temp");
    let spkg = write_pkg(dir.path(), vs_with_flags(0x108));
    let hlsl = dir.path().join("edit.hlsl");
    std::fs::write(&hlsl, "float4 main() : POSITION { return 0; }\n").expect("hlsl");
    let equiv_src = dir.path().join("equiv.vso");
    let equiv_bytes = vs_equiv_code();
    std::fs::write(&equiv_src, &equiv_bytes).expect("equiv vso");
    let args_log = dir.path().join("args.txt");
    let fxc = write_fo_mock_fxc(dir.path(), "mock_fxc", &equiv_src, &args_log);
    let out_spkg = dir.path().join("out.spkg");

    let (ok, stdout) = run_args(&[
        "shader",
        "replace",
        text(&spkg),
        "0",
        text(&hlsl),
        "--hlsl",
        "--fxc",
        text(&fxc),
        "-o",
        text(&out_spkg),
    ]);
    assert!(ok.is_ok(), "{ok:?}");
    assert!(stdout.contains("l1\tabi\tpass"), "{stdout}");
    assert!(stdout.contains("wrote "), "{stdout}");
    let read = ShaderPackage::read(&std::fs::read(&out_spkg).expect("out"), Layout::Pc)
        .expect("valid spkg");
    assert_eq!(read.package().expect("v36").vertex[0].code, equiv_bytes);
    // Unused MOV constant sanity check keeps clippy happy if referenced
    let _ = MOV;
}

fn write_failing_mock_fxc(
    folder: &Path,
    name: &str,
    stderr_msg: &str,
    stdout_msg: &str,
) -> PathBuf {
    use std::fmt::Write as _;
    #[cfg(windows)]
    {
        let path = folder.join(format!("{name}.cmd"));
        let mut body = String::from("@echo off\r\n");
        if !stdout_msg.is_empty() {
            let _ = write!(body, "echo {stdout_msg}\r\n");
        }
        if !stderr_msg.is_empty() {
            let _ = write!(body, "1>&2 echo {stderr_msg}\r\n");
        }
        body.push_str("exit /b 1\r\n");
        std::fs::write(&path, body).expect("mock failing fxc writes");
        path
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = folder.join(format!("{name}.sh"));
        let mut body = String::from("#!/bin/sh\n");
        if !stdout_msg.is_empty() {
            let _ = writeln!(body, "echo \"{stdout_msg}\"");
        }
        if !stderr_msg.is_empty() {
            let _ = writeln!(body, "echo \"{stderr_msg}\" >&2");
        }
        body.push_str("exit 1\n");
        std::fs::write(&path, body).expect("mock failing fxc writes");
        let mut perms = std::fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod");
        path
    }
}

#[test]
fn shader_compile_surfaces_non_error_x_stderr_and_stdout_lines_on_fxc_failure() {
    let dir = TempDir::new().expect("temp");
    let spkg = write_pkg(dir.path(), vs_with_flags(0x108));
    let hlsl = dir.path().join("edit.hlsl");
    std::fs::write(&hlsl, "float4 main() : POSITION { return 0; }\n").expect("hlsl");

    let stderr_fxc = write_failing_mock_fxc(
        dir.path(),
        "fail_stderr",
        "D3DCompile: Invalid flags specified",
        "",
    );
    let (res_stderr, _) = run_args(&[
        "shader",
        "compile",
        text(&spkg),
        "0",
        text(&hlsl),
        "--fxc",
        text(&stderr_fxc),
    ]);
    assert!(
        matches!(&res_stderr, Err(Failure::Refused(msg)) if msg.contains("D3DCompile: Invalid flags specified")),
        "{res_stderr:?}"
    );

    let stdout_fxc = write_failing_mock_fxc(
        dir.path(),
        "fail_stdout",
        "",
        "fatal fxc flag error on stdout",
    );
    let (res_stdout, _) = run_args(&[
        "shader",
        "compile",
        text(&spkg),
        "0",
        text(&hlsl),
        "--fxc",
        text(&stdout_fxc),
    ]);
    assert!(
        matches!(&res_stdout, Err(Failure::Refused(msg)) if msg.contains("fatal fxc flag error on stdout")),
        "{res_stdout:?}"
    );
}
