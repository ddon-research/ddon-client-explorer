//! Synthetic CLI tests for `shader solve` and `--solved <solved.json>` consumption.

use super::shader_reverse::{build_cli_effect, build_cli_package, run_args};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::Shader as EffectFile;
use serde_json::Value;
use tempfile::TempDir;

#[test]
fn shader_solve_writes_solved_json_and_feeds_reverse_and_proven() {
    let dir = TempDir::new().expect("tempdir");
    let (effect, pass, cb_idx) = build_cli_effect();
    let package = build_cli_package(&effect, &pass, cb_idx);
    let mfx_path = dir.path().join("test.mfx");
    let spkg_path = dir.path().join("test.spkg");
    std::fs::write(
        &mfx_path,
        EffectFile::V33(effect)
            .write(Layout::Pc)
            .expect("write mfx"),
    )
    .expect("save mfx");
    std::fs::write(&spkg_path, package.write(Layout::Pc).expect("write spkg")).expect("save spkg");

    let solve_out = dir.path().join("solve");
    let spkg_s = spkg_path.display().to_string();
    let mfx_s = mfx_path.display().to_string();
    let solve_s = solve_out.display().to_string();

    let (res, printed) = run_args(&[
        "shader", "solve", &spkg_s, "--effect", &mfx_s, "--tier", "small", "--budget", "5000",
        "-o", &solve_s,
    ]);
    assert!(res.is_ok(), "shader solve failed: {res:?}\n{printed}");
    assert!(printed.contains("requests:"), "missing summary: {printed}");

    let solved_path = solve_out.join("solved.json");
    let solved_bytes = std::fs::read(&solved_path).expect("solved.json exists");
    let solved: Value = serde_json::from_slice(&solved_bytes).expect("valid solved.json");
    assert_eq!(solved["summary"]["proven_requests"].as_u64(), Some(1));
    assert_eq!(
        solved["hits"].as_array().map(Vec::len),
        Some(1),
        "expected one proven hit"
    );
    let solved_s = solved_path.display().to_string();

    // Feed `solved.json` into `shader reverse --solved`.
    let rev_out = dir.path().join("reverse");
    let rev_s = rev_out.display().to_string();
    let (rev_res, rev_printed) = run_args(&[
        "shader", "reverse", &spkg_s, "--effect", &mfx_s, "--solved", &solved_s, "-o", &rev_s,
    ]);
    assert!(
        rev_res.is_ok(),
        "shader reverse --solved failed: {rev_res:?}\n{rev_printed}"
    );
    assert!(rev_out.join("reverse.json").exists());

    // Run `shader solve` without `--tier` so the solver itself exercises its search path.
    let solve_raw_out = dir.path().join("solve_raw");
    let solve_raw_s = solve_raw_out.display().to_string();
    let (raw_res, raw_printed) = run_args(&[
        "shader",
        "solve",
        &spkg_s,
        "--effect",
        &mfx_s,
        "--budget",
        "5000",
        "-o",
        &solve_raw_s,
    ]);
    assert!(
        raw_res.is_ok(),
        "shader solve (no tier) failed: {raw_res:?}\n{raw_printed}"
    );
    let raw_bytes = std::fs::read(solve_raw_out.join("solved.json")).expect("raw solved.json");
    let raw: Value = serde_json::from_slice(&raw_bytes).expect("valid raw solved.json");
    assert_eq!(raw["summary"]["total_requests"].as_u64(), Some(1));
}
