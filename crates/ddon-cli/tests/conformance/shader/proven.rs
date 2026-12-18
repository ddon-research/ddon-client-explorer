//! Fast non-milestone `shader programs --proven` Tier-1 parity and `shader replace --hlsl`
//! round-trip conformance rows.

use super::hlsl_verify::find_fxc;
use super::pc_shader_inputs;
use crate::support::run_cli;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader_package::ShaderPackage;
use ddon_client::shader_package::program::read_token_stream;
use serde_json::Value;

/// Runs `shader programs --proven --tier tier1 --ctab-align` against `DDOShaderPackage.mfx`
/// and `root.spkg`, asserting zero HLSL refusals, zero ABI diffs, and 100% L2 equivalence.
#[test]
fn shader_programs_proven_tier1_ctab_align_parity() {
    let Some(fxc) = find_fxc().expect("discover fxc") else {
        eprintln!("conformance: shader programs --proven unavailable (DDON_FXC unset and no fxc on PATH)");
        return;
    };
    let Some(inputs) = pc_shader_inputs() else {
        return;
    };

    let folder = tempfile::tempdir().expect("a temporary folder");
    let spkg_path = folder.path().join("root.spkg");
    std::fs::write(&spkg_path, &inputs.root_spkg_bytes).expect("root.spkg writes");
    let out_dir = folder.path().join("proven");

    let (result, output) = run_cli(&[
        "shader",
        "programs",
        &inputs.effect_path.display().to_string(),
        "--package",
        &spkg_path.display().to_string(),
        "--proven",
        "--tier",
        "tier1",
        "--ctab-align",
        "--fxc",
        &fxc.display().to_string(),
        "--out",
        &out_dir.display().to_string(),
    ]);
    assert!(result.is_ok(), "{result:?}: {output}");

    let json_bytes = std::fs::read(out_dir.join("proven.json")).expect("proven.json reads");
    let report: Value = serde_json::from_slice(&json_bytes).expect("proven.json parses");
    assert_eq!(
        report["hlsl_refused"].as_u64(),
        Some(0),
        "expected 0 HLSL refusals: {output}"
    );
    assert_eq!(
        report["invalid_program_refs"].as_u64(),
        Some(0),
        "expected 0 invalid program refs: {output}"
    );
    let targets = report["targets"].as_array().expect("targets array");
    assert!(!targets.is_empty(), "expected non-empty Tier-1 targets");

    for target in targets {
        let file = target["file"].as_str().unwrap_or("<unknown>");
        let abi_diffs = target["canonical"]["abi_diffs"]
            .as_array()
            .expect("canonical.abi_diffs array");
        assert!(
            abi_diffs.is_empty(),
            "{file}: expected 0 ABI diffs, got {abi_diffs:?}"
        );
        let status = target["semantic"]["status"]
            .as_str()
            .expect("semantic.status string");
        assert_eq!(
            status, "equivalent",
            "{file}: expected L2 equivalent, got {}",
            target["semantic"]
        );
    }
    eprintln!(
        "conformance: shader programs --proven tier1 --ctab-align: {} targets, 0 HLSL refusals, 0 ABI diffs, {} L2 equivalent",
        targets.len(),
        targets.len()
    );
}

/// Decompiles a real `root.spkg` program with `DDOShaderPackage.mfx`, then compiles and patches
/// it back via `shader replace --hlsl`, verifying exit 0 and valid round-tripping `.spkg` output.
#[test]
fn shader_replace_hlsl_round_trip_patches_root_spkg() {
    let Some(fxc) = find_fxc().expect("discover fxc") else {
        eprintln!("conformance: shader replace --hlsl unavailable (DDON_FXC unset and no fxc on PATH)");
        return;
    };
    let Some(inputs) = pc_shader_inputs() else {
        return;
    };

    let program_index = 4usize;
    let folder = tempfile::tempdir().expect("a temporary folder");
    let spkg_path = folder.path().join("root.spkg");
    std::fs::write(&spkg_path, &inputs.root_spkg_bytes).expect("root.spkg writes");
    let hlsl_dir = folder.path().join("hlsl");
    let spkg_arg = spkg_path.display().to_string();
    let fxc_arg = fxc.display().to_string();
    let prog_arg = program_index.to_string();

    let (decompile_res, decompile_out) = run_cli(&[
        "shader",
        "hlsl",
        &spkg_arg,
        "--program",
        &prog_arg,
        "--effect",
        &inputs.effect_path.display().to_string(),
        "--fxc",
        &fxc_arg,
        "--out",
        &hlsl_dir.display().to_string(),
    ]);
    assert!(decompile_res.is_ok(), "{decompile_res:?}: {decompile_out}");

    let hlsl_json: Vec<Value> = serde_json::from_slice(
        &std::fs::read(hlsl_dir.join("hlsl.json")).expect("hlsl.json reads"),
    )
    .expect("hlsl.json parses");
    assert_eq!(hlsl_json.len(), 1);
    let hlsl_rel = hlsl_json[0]["file"].as_str().expect("file path in hlsl.json");
    let hlsl_path = hlsl_dir.join(hlsl_rel);
    let patched_path = folder.path().join("patched.spkg");

    let (replace_res, replace_out) = run_cli(&[
        "shader",
        "replace",
        &spkg_arg,
        &prog_arg,
        &hlsl_path.display().to_string(),
        "--hlsl",
        "--fxc",
        &fxc_arg,
        "--out",
        &patched_path.display().to_string(),
    ]);
    assert!(replace_res.is_ok(), "{replace_res:?}: {replace_out}");
    assert!(
        replace_out.contains("l1\tabi\tpass"),
        "expected L1 ABI pass in output: {replace_out}"
    );
    assert!(
        replace_out.contains("l2\tsemantic\tequivalent"),
        "expected L2 equivalent in output: {replace_out}"
    );

    let patched_bytes = std::fs::read(&patched_path).expect("patched.spkg reads");
    let patched_spkg =
        ShaderPackage::read(&patched_bytes, Layout::Pc).expect("patched.spkg parses");
    assert_eq!(
        patched_spkg.write(Layout::Pc).expect("patched.spkg writes"),
        patched_bytes
    );
    let patched_pkg = patched_spkg.package().expect("v36 package");
    assert_eq!(patched_pkg.vertex.len(), inputs.package.vertex.len());
    assert_eq!(patched_pkg.pixel.len(), inputs.package.pixel.len());
    let orig_stage = read_token_stream(&inputs.package.listed()[program_index].program.code)
        .expect("original token stream")
        .version
        .stage;
    let patched_stream = read_token_stream(&patched_pkg.listed()[program_index].program.code)
        .expect("patched token stream");
    assert_eq!(patched_stream.version.stage, orig_stage);
    eprintln!(
        "conformance: shader replace --hlsl: program {program_index} ({orig_stage:?}) patched and round-tripped ({} bytes)",
        patched_bytes.len()
    );
}
