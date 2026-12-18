//! Discovery precedence, HLSL compilation, and DXBC disassembly tests for [`FxcRunner`].
#![expect(
    clippy::expect_used,
    reason = "test assertions and fixture setup use expect"
)]

use ddon_client_fs::fxc::{FxcError, FxcRunner};
use rstest::rstest;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

#[derive(Clone, Copy)]
enum DiscoveryCase {
    EnvFileWins,
    EnvMissingFails,
    EmptyEnvUsesPath,
    SdkPicksHighestVersionAndX64,
    DxSdkFallback,
    NothingFound,
}

#[rstest]
#[case::env_file_wins(DiscoveryCase::EnvFileWins)]
#[case::env_missing_fails(DiscoveryCase::EnvMissingFails)]
#[case::empty_env_uses_path(DiscoveryCase::EmptyEnvUsesPath)]
#[case::sdk_picks_highest_version_and_x64(DiscoveryCase::SdkPicksHighestVersionAndX64)]
#[case::dxsdk_fallback(DiscoveryCase::DxSdkFallback)]
#[case::nothing_found(DiscoveryCase::NothingFound)]
fn discovery_precedence_and_validation(#[case] case: DiscoveryCase) {
    let dir = TempDir::new().expect("tempdir");
    let env_fxc = dir.path().join("env_fxc.exe");
    let path_fxc = dir.path().join("path_fxc.exe");
    let kits_bin = dir.path().join("kits");
    let dxsdk_bin = dir.path().join("dxsdk");
    let sdk_old = kits_bin.join("10.0.19041.0").join("x64").join("fxc.exe");
    let sdk_new_x86 = kits_bin.join("10.0.22621.0").join("x86").join("fxc.exe");
    let sdk_new_x64 = kits_bin.join("10.0.22621.0").join("x64").join("fxc.exe");
    let dxsdk_x64 = dxsdk_bin.join("x64").join("fxc.exe");

    for file in [
        &env_fxc,
        &path_fxc,
        &sdk_old,
        &sdk_new_x86,
        &sdk_new_x64,
        &dxsdk_x64,
    ] {
        std::fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
        std::fs::write(file, b"stub").expect("write");
    }

    match case {
        DiscoveryCase::EnvFileWins => {
            let runner = FxcRunner::discover_with(
                Some(env_fxc.as_os_str().to_os_string()),
                |_| Some(path_fxc.clone()),
                &kits_bin,
                &dxsdk_bin,
            )
            .expect("env file wins");
            assert_eq!(runner.path(), std::path::absolute(&env_fxc).expect("abs"));
        }
        DiscoveryCase::EnvMissingFails => {
            let missing = dir.path().join("does_not_exist.exe");
            let err = FxcRunner::discover_with(
                Some(missing.as_os_str().to_os_string()),
                |_| Some(path_fxc.clone()),
                &kits_bin,
                &dxsdk_bin,
            )
            .expect_err("missing DDON_FXC must fail");
            assert!(matches!(err, FxcError::InvalidEnvPath(p) if p == missing));
        }
        DiscoveryCase::EmptyEnvUsesPath => {
            let runner = FxcRunner::discover_with(
                Some(OsString::new()),
                |bin| (bin == "fxc.exe").then(|| path_fxc.clone()),
                &kits_bin,
                &dxsdk_bin,
            )
            .expect("empty env falls back to PATH");
            assert_eq!(runner.path(), path_fxc);
        }
        DiscoveryCase::SdkPicksHighestVersionAndX64 => {
            let runner = FxcRunner::discover_with(None, |_| None, &kits_bin, &dxsdk_bin)
                .expect("Windows Kits fallback");
            assert_eq!(runner.path(), sdk_new_x64);
        }
        DiscoveryCase::DxSdkFallback => {
            let empty_kits = dir.path().join("empty_kits");
            let runner = FxcRunner::discover_with(None, |_| None, &empty_kits, &dxsdk_bin)
                .expect("DirectX SDK fallback");
            assert_eq!(runner.path(), dxsdk_x64);
        }
        DiscoveryCase::NothingFound => {
            let missing_kits = dir.path().join("no_kits");
            let missing_dx = dir.path().join("no_dx");
            let err = FxcRunner::discover_with(None, |_| None, &missing_kits, &missing_dx)
                .expect_err("nothing found");
            assert!(matches!(err, FxcError::NotFound));
        }
    }
}

#[test]
fn from_path_validates_file_existence() {
    let dir = TempDir::new().expect("tempdir");
    assert!(matches!(
        FxcRunner::from_path(dir.path()),
        Err(FxcError::NotAFile(_))
    ));
    let missing = dir.path().join("missing_fxc.exe");
    assert!(matches!(
        FxcRunner::from_path(&missing),
        Err(FxcError::NotAFile(_))
    ));
    let file = dir.path().join("fxc.exe");
    std::fs::write(&file, b"stub").expect("write");
    let runner = FxcRunner::from_path(&file).expect("valid file");
    assert_eq!(runner.path(), std::path::absolute(&file).expect("abs"));
}

fn write_fake_fxc(dir: &Path, name: &str, fail: bool) -> PathBuf {
    #[cfg(windows)]
    {
        let path = dir.join(format!("{name}.cmd"));
        let body = if fail {
            "@echo off\r\n>&2 echo shader.hlsl(1,1): error X3000: syntax error\r\nexit /b 1\r\n"
        } else {
            "@echo off\r\n\
             set \"fo=\"\r\n\
             set \"fc=\"\r\n\
             set \"mode=compile\"\r\n\
             :loop\r\n\
             if \"%~1\"==\"\" goto done\r\n\
             if /i \"%~1\"==\"/dumpbin\" set \"mode=disasm\"\r\n\
             if /i \"%~1\"==\"/Fo\" (set \"fo=%~2\" & shift & shift & goto loop)\r\n\
             if /i \"%~1\"==\"/Fc\" (set \"fc=%~2\" & shift & shift & goto loop)\r\n\
             shift\r\n\
             goto loop\r\n\
             :done\r\n\
             if \"%mode%\"==\"disasm\" (\r\n\
             > \"%fc%\" echo // fake disasm output\r\n\
             exit /b 0\r\n\
             )\r\n\
             if not \"%fo%\"==\"\" (\r\n\
             > \"%fo%\" echo FAKE_DXBC\r\n\
             exit /b 0\r\n\
             )\r\n\
             exit /b 1\r\n"
        };
        std::fs::write(&path, body).expect("write fake cmd");
        path
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(format!("{name}.sh"));
        let body = if fail {
            "#!/bin/sh\necho 'shader.hlsl(1,1): error X3000: syntax error' >&2\nexit 1\n"
        } else {
            "#!/bin/sh\n\
             mode=compile\nfo=\nfc=\n\
             while [ $# -gt 0 ]; do\n\
               case \"$1\" in\n\
                 /dumpbin) mode=disasm ;;\n\
                 /Fo) fo=\"$2\"; shift ;;\n\
                 /Fc) fc=\"$2\"; shift ;;\n\
               esac\n\
               shift\n\
             done\n\
             if [ \"$mode\" = disasm ]; then\n\
               echo '// fake disasm output' > \"$fc\"\n\
               exit 0\n\
             fi\n\
             echo 'FAKE_DXBC' > \"$fo\"\n"
        };
        std::fs::write(&path, body).expect("write fake sh");
        let mut perms = std::fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod");
        path
    }
}

#[test]
fn compile_and_disassemble_succeed_with_fake_fxc() {
    let dir = TempDir::new().expect("tempdir");
    let script = write_fake_fxc(dir.path(), "ok_fxc", false);
    let runner = FxcRunner::from_path(&script).expect("runner");

    let compiled = runner
        .compile_source(
            "float4 main() : POSITION { return 0; }",
            "vs_3_0",
            "main",
            &["/Zpr"],
        )
        .expect("compile_source");
    let text = String::from_utf8_lossy(&compiled);
    assert!(text.contains("FAKE_DXBC"), "unexpected output: {text}");

    let hlsl_path = dir.path().join("test.hlsl");
    std::fs::write(&hlsl_path, "float4 main() : COLOR { return 0; }").expect("write hlsl");
    let compiled_file = runner
        .compile_file(&hlsl_path, "ps_3_0", "main", &["/Zpr"], None)
        .expect("compile_file");
    assert!(
        String::from_utf8_lossy(&compiled_file).contains("FAKE_DXBC"),
        "unexpected file compile output"
    );

    let disasm = runner
        .disassemble_bytes(&compiled)
        .expect("disassemble_bytes");
    assert!(
        disasm.contains("// fake disasm output"),
        "unexpected disasm: {disasm}"
    );
}

#[test]
fn compile_failure_captures_stderr_and_writes_log() {
    let dir = TempDir::new().expect("tempdir");
    let script = write_fake_fxc(dir.path(), "fail_fxc", true);
    let runner = FxcRunner::from_path(&script).expect("runner");

    let hlsl_path = dir.path().join("broken.hlsl");
    std::fs::write(&hlsl_path, "bad syntax").expect("write hlsl");
    let log_dir = dir.path().join("logs");
    std::fs::create_dir_all(&log_dir).expect("mkdir logs");

    let err = runner
        .compile_file(&hlsl_path, "ps_3_0", "main", &["/Zpr"], Some(&log_dir))
        .expect_err("expected failure");
    assert!(
        matches!(&err, FxcError::Failed { summary, log } if summary.contains("error X3000") && log.contains("error X3000")),
        "expected Failed with X3000, got {err:?}"
    );
    let log_text = std::fs::read_to_string(log_dir.join("broken.hlsl.err")).expect("log file");
    assert!(log_text.contains("error X3000"), "{log_text}");
}

#[test]
fn compile_source_in_with_relative_scratch_succeeds() {
    let script_dir = TempDir::new().expect("tempdir");
    let script = write_fake_fxc(script_dir.path(), "rel_fxc", false);
    let runner = FxcRunner::from_path(&script).expect("runner");

    let target_root = Path::new("..").join("..").join("target");
    let base = if target_root.is_dir() {
        target_root.as_path()
    } else {
        Path::new(".")
    };
    let rel_dir = tempfile::Builder::new()
        .prefix("ddon-fxc-rel-")
        .tempdir_in(base)
        .expect("relative tempdir");
    let rel_path = base.join(rel_dir.path().file_name().expect("tempdir name"));
    assert!(
        rel_path.is_relative(),
        "expected relative path: {rel_path:?}"
    );

    let compiled = runner
        .compile_source_in(
            &rel_path,
            "float4 main() : POSITION { return 0; }",
            "vs_3_0",
            "main",
            &["/Zpr"],
        )
        .expect("compile_source_in with relative scratch");
    let text = String::from_utf8_lossy(&compiled);
    assert!(text.contains("FAKE_DXBC"), "unexpected output: {text}");
}

#[test]
fn disassemble_failure_captures_stdout() {
    let dir = TempDir::new().expect("tempdir");
    #[cfg(windows)]
    let script = {
        let path = dir.path().join("stdout_fail.cmd");
        std::fs::write(
            &path,
            "@echo off\r\necho error X9999: stdout-only disassembly error\r\nexit /b 1\r\n",
        )
        .expect("write cmd");
        path
    };
    #[cfg(not(windows))]
    let script = {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.path().join("stdout_fail.sh");
        std::fs::write(
            &path,
            "#!/bin/sh\necho 'error X9999: stdout-only disassembly error'\nexit 1\n",
        )
        .expect("write sh");
        let mut perms = std::fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod");
        path
    };
    let runner = FxcRunner::from_path(&script).expect("runner");
    let err = runner
        .disassemble_bytes(b"DXBC")
        .expect_err("expected failure");
    assert!(
        matches!(
            &err,
            FxcError::Failed { summary, log }
                if summary.contains("error X9999") && log.contains("stdout-only disassembly error")
        ),
        "expected Failed with stdout text, got {err:?}"
    );
}
