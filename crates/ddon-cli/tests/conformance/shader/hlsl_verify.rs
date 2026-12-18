//! Fast non-milestone HLSL decompilation/verification and reverse-mapping conformance rows.

use super::{archive_package, pc_shader_inputs};
use crate::support::run_cli;
use ddon_client::Layout;
use ddon_client::shader_enum::{EnumConfig, FilterMode, enumerate_package};
use ddon_client::shader_reverse::reverse_map_validated;
use ddon_client_fs::{ClientDirs, ClientFolder};
use rayon::prelude::*;
use serde_json::Value;
use std::path::PathBuf;

const ROOT_SAMPLE: [usize; 24] = [
    0, 1, 4, 29, 43, 54, 80, 140, 176, 394, 489, 1477, 1500, 1682, 1692, 1721, 1747, 1773, 1833,
    2136, 2141, 2161, 2856, 3091,
];

pub(super) fn find_fxc() -> Result<Option<PathBuf>, ddon_client_fs::fxc::FxcError> {
    match ddon_client_fs::FxcRunner::discover() {
        Ok(runner) => Ok(Some(runner.into_path())),
        Err(ddon_client_fs::fxc::FxcError::NotFound) => Ok(None),
        Err(err) => Err(err),
    }
}

fn assert_entry_l1_l2_ok(entry: &Value, label: &str) {
    let verdict = &entry["verdict"];
    let compiled_ok = matches!(
        verdict.as_str(),
        Some("byte_identical" | "instruction_identical")
    ) || verdict.get("differs").is_some();
    assert!(
        compiled_ok,
        "{label}: expected L1 compile success, got verdict {verdict}"
    );
    let abi_diffs = entry["canonical"]["abi_diffs"]
        .as_array()
        .expect("canonical.abi_diffs array");
    assert!(
        abi_diffs.is_empty(),
        "{label}: expected 0 ABI diffs, got {abi_diffs:?}"
    );
    let status = entry["semantic"]["status"]
        .as_str()
        .expect("semantic.status string");
    assert_eq!(
        status, "equivalent",
        "{label}: expected L2 equivalent, got {}",
        entry["semantic"]
    );
}

/// Decompiles and verifies all 36 programs of `launcher.spkg` through `shader hlsl` with `fxc`.
#[test]
fn shader_hlsl_launcher_l1_l2_equivalent() {
    let Some(fxc) = find_fxc().expect("discover fxc") else {
        eprintln!("conformance: shader hlsl launcher unavailable (DDON_FXC unset and no fxc on PATH)");
        return;
    };
    let ClientFolder::Available(ClientDirs { native, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: shader hlsl launcher unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let launcher = archive_package(&native.join("sa/DX9/launcher.arc"), "launcher", Layout::Pc);
    let folder = tempfile::tempdir().expect("a temporary folder");
    let spkg_path = folder.path().join("launcher.spkg");
    std::fs::write(&spkg_path, &launcher.bytes).expect("launcher.spkg writes");
    let out_dir = folder.path().join("hlsl");

    let (result, output) = run_cli(&[
        "shader",
        "hlsl",
        &spkg_path.display().to_string(),
        "--out",
        &out_dir.display().to_string(),
        "--fxc",
        &fxc.display().to_string(),
    ]);
    assert!(result.is_ok(), "{result:?}: {output}");

    let json_bytes = std::fs::read(out_dir.join("hlsl.json")).expect("hlsl.json reads");
    let entries: Vec<Value> = serde_json::from_slice(&json_bytes).expect("hlsl.json parses");
    assert_eq!(entries.len(), 36);
    for entry in &entries {
        let index = entry["index"].as_u64().expect("entry.index");
        assert_entry_l1_l2_ok(entry, &format!("launcher[{index}]"));
    }
    eprintln!(
        "conformance: shader hlsl launcher: {} programs, 0 ABI diffs, {} L2 equivalent",
        entries.len(),
        entries.len()
    );
}

fn run_hlsl_single(
    spkg_path: &std::path::Path,
    prog_idx: usize,
    out_dir: &std::path::Path,
    fxc_path: &std::path::Path,
    effect_path: Option<&std::path::Path>,
) -> Value {
    let spkg_arg = spkg_path.display().to_string();
    let prog_arg = prog_idx.to_string();
    let out_arg = out_dir.display().to_string();
    let fxc_arg = fxc_path.display().to_string();
    let effect_arg = effect_path.map(|path| path.display().to_string());
    let mut args = vec![
        "shader",
        "hlsl",
        spkg_arg.as_str(),
        "--program",
        prog_arg.as_str(),
        "--out",
        out_arg.as_str(),
        "--fxc",
        fxc_arg.as_str(),
    ];
    if let Some(effect) = effect_arg.as_deref() {
        args.extend(["--effect", effect]);
    }
    let (result, output) = run_cli(&args);
    assert!(result.is_ok(), "program {prog_idx}: {result:?}: {output}");
    let json_bytes = std::fs::read(out_dir.join("hlsl.json")).expect("hlsl.json reads");
    let mut entries: Vec<Value> = serde_json::from_slice(&json_bytes).expect("hlsl.json parses");
    assert_eq!(entries.len(), 1, "program {prog_idx} entry count");
    entries.pop().expect("single entry")
}

/// Verifies L1 compile+ABI and L2 semantic equivalence on a 24-program sample of `root.spkg`,
/// and checks that `--effect DDOShaderPackage.mfx` enriches comments without altering `hlsl.json`.
#[test]
fn shader_hlsl_root_sample_l1_l2_and_effect_invariant() {
    let Some(fxc) = find_fxc().expect("discover fxc") else {
        eprintln!(
            "conformance: shader hlsl root sample unavailable (DDON_FXC unset and no fxc on PATH)"
        );
        return;
    };
    let Some(inputs) = pc_shader_inputs() else {
        return;
    };

    let folder = tempfile::tempdir().expect("a temporary folder");
    let spkg_path = folder.path().join("root.spkg");
    std::fs::write(&spkg_path, &inputs.root_spkg_bytes).expect("root.spkg writes");

    let results: Vec<(usize, Value)> = ROOT_SAMPLE
        .par_iter()
        .map(|&prog_idx| {
            let out_dir = folder.path().join(format!("p_{prog_idx}"));
            let entry = run_hlsl_single(&spkg_path, prog_idx, &out_dir, &fxc, None);
            assert_entry_l1_l2_ok(&entry, &format!("root[{prog_idx}]"));
            (prog_idx, entry)
        })
        .collect();

    let plain_prog4 = results
        .iter()
        .find(|(idx, _)| *idx == 4)
        .map(|(_, entry)| entry)
        .expect("program 4 in sample");

    let effect_out = folder.path().join("p_4_effect");
    let effect_entry = run_hlsl_single(&spkg_path, 4, &effect_out, &fxc, Some(&inputs.effect_path));
    assert_eq!(
        &effect_entry, plain_prog4,
        "--effect must leave hlsl.json verdicts, semantic, and canonical entries unchanged"
    );

    let hlsl_rel = effect_entry["file"].as_str().expect("program 4 file name");
    let effect_hlsl =
        std::fs::read_to_string(effect_out.join(hlsl_rel)).expect("program 4 hlsl reads");
    assert!(
        effect_hlsl.contains("CBSkinning__packed0"),
        "missing CBSkinning__packed0 in {hlsl_rel}"
    );
    assert!(
        effect_hlsl.contains("SSPoint__tMatrixMap"),
        "missing SSPoint__tMatrixMap in {hlsl_rel}"
    );
    assert!(
        effect_hlsl.contains("// inputs:"),
        "missing // inputs: layout comment in {hlsl_rel}"
    );

    eprintln!(
        "conformance: shader hlsl root sample: {} programs, 0 ABI diffs, {} L2 equivalent, --effect invariant",
        results.len(),
        results.len()
    );
}

/// Reverse-maps all 6,738 `SHADER` records of `root.spkg` against `DDOShaderPackage.mfx`
/// and validates Top-3 ranking accuracy against Tier-1 `shader_enum` ground truth.
#[test]
fn shader_reverse_root_maps_all_and_validates_tier1() {
    let Some(inputs) = pc_shader_inputs() else {
        return;
    };

    let enum_report = enumerate_package(
        &inputs.effect,
        &inputs.package,
        &EnumConfig {
            mode: FilterMode::PlayoutBloom,
            tier: None,
            techniques: vec![
                "TMaterialVelocity".to_owned(),
                "TMaterialNull".to_owned(),
            ],
            passes: None,
        },
    )
    .expect("enumerate");
    let known_hits: Vec<(usize, String, usize)> = enum_report
        .hits
        .into_iter()
        .map(|hit| (hit.shader_index, hit.technique, hit.pass))
        .collect();

    let report = reverse_map_validated(&inputs.effect, &inputs.package, 3, &known_hits);
    assert_eq!(report.summary.total_shaders, 6_738);
    assert_eq!(report.summary.top1_mapped, 6_738);
    assert_eq!(report.summary.unmatched, 0);
    assert_eq!(report.summary.resources_total, 134_552);
    assert_eq!(report.summary.resources_resolved, 134_552);

    let validation = report.validation.expect("validation metrics");
    assert_ne!(validation.ground_truth_hits, 0);
    assert!(
        validation.top3_rate >= 0.80,
        "expected Top-3 >= 0.80, got {:.4}",
        validation.top3_rate
    );

    eprintln!(
        "conformance: shader reverse root: {}/{} mapped, {}/{} resources, Top-1 {:.4}, Top-3 {:.4}, MRR {:.4}",
        report.summary.top1_mapped,
        report.summary.total_shaders,
        report.summary.resources_resolved,
        report.summary.resources_total,
        validation.top1_rate,
        validation.top3_rate,
        validation.mrr
    );
}
