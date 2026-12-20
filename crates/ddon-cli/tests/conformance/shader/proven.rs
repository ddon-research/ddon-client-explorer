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

fn assert_proven_slice_parity(
    effect_path: &std::path::Path,
    spkg_path: &std::path::Path,
    fxc_path: &std::path::Path,
    out_dir: &std::path::Path,
    technique: &str,
    passes: &str,
) -> usize {
    let (result, output) = run_cli(&[
        "shader",
        "programs",
        &effect_path.display().to_string(),
        "--package",
        &spkg_path.display().to_string(),
        "--proven",
        "--techniques",
        technique,
        "--passes",
        passes,
        "--ctab-align",
        "--fxc",
        &fxc_path.display().to_string(),
        "--out",
        &out_dir.display().to_string(),
    ]);
    assert!(result.is_ok(), "{technique}:{passes}: {result:?}: {output}");

    let json_bytes = std::fs::read(out_dir.join("proven.json")).expect("proven.json reads");
    let report: Value = serde_json::from_slice(&json_bytes).expect("proven.json parses");
    assert_eq!(
        report["hlsl_refused"].as_u64(),
        Some(0),
        "{technique}:{passes}: expected 0 HLSL refusals: {output}"
    );
    assert_eq!(
        report["invalid_program_refs"].as_u64(),
        Some(0),
        "{technique}:{passes}: expected 0 invalid program refs: {output}"
    );
    let targets = report["targets"].as_array().expect("targets array");
    assert!(
        !targets.is_empty(),
        "{technique}:{passes}: expected non-empty proven targets"
    );

    for target in targets {
        let file = target["file"].as_str().unwrap_or("<unknown>");
        let abi_diffs = target["canonical"]["abi_diffs"]
            .as_array()
            .expect("canonical.abi_diffs array");
        assert!(
            abi_diffs.is_empty(),
            "{technique}:{passes} {file}: expected 0 ABI diffs, got {abi_diffs:?}"
        );
        let status = target["semantic"]["status"]
            .as_str()
            .expect("semantic.status string");
        assert_eq!(
            status, "equivalent",
            "{technique}:{passes} {file}: expected L2 equivalent, got {}",
            target["semantic"]
        );
    }
    targets.len()
}

/// Runs `shader programs --proven --ctab-align` on `TDevelop:0` (`176_vs`, `1865_ps`, `2967_ps`),
/// asserting zero HLSL refusals, zero ABI diffs, and 100% L2 equivalence. Paired-VS PS interpolator
/// filtering for `TDDMaterialStdEstObj:1,2` is covered by fast unit tests in `ddon-schema`.
#[test]
fn shader_programs_proven_tdevelop_parity() {
    let Some(fxc) = find_fxc().expect("discover fxc") else {
        eprintln!(
            "conformance: shader programs --proven TDevelop:0 unavailable (DDON_FXC unset and no fxc on PATH)"
        );
        return;
    };
    let Some(inputs) = pc_shader_inputs() else {
        return;
    };

    let folder = tempfile::tempdir().expect("a temporary folder");
    let spkg_path = folder.path().join("root.spkg");
    std::fs::write(&spkg_path, &inputs.root_spkg_bytes).expect("root.spkg writes");

    let dev_targets = assert_proven_slice_parity(
        &inputs.effect_path,
        &spkg_path,
        &fxc,
        &folder.path().join("tdevelop_p0"),
        "TDevelop",
        "0",
    );
    eprintln!(
        "conformance: shader programs --proven --ctab-align: TDevelop:0 ({dev_targets} targets), 0 HLSL refusals, 0 ABI diffs, 100% L2 equivalent"
    );
}

fn decompile_single_hlsl(
    spkg_arg: &str,
    program_index: usize,
    effect_arg: &str,
    fxc_arg: &str,
    out_dir: &std::path::Path,
) -> std::path::PathBuf {
    let prog_arg = program_index.to_string();
    let (res, out) = run_cli(&[
        "shader",
        "hlsl",
        spkg_arg,
        "--program",
        &prog_arg,
        "--effect",
        effect_arg,
        "--fxc",
        fxc_arg,
        "--out",
        &out_dir.display().to_string(),
    ]);
    assert!(res.is_ok(), "program {program_index}: {res:?}: {out}");
    let hlsl_json: Vec<Value> = serde_json::from_slice(
        &std::fs::read(out_dir.join("hlsl.json")).expect("hlsl.json reads"),
    )
    .expect("hlsl.json parses");
    assert_eq!(hlsl_json.len(), 1);
    let rel = hlsl_json[0]["file"].as_str().expect("file path in hlsl.json");
    out_dir.join(rel)
}

struct TableFixture {
    target_id: u64,
    orig_target_idx: usize,
    vs_prog_idx: usize,
    ps_prog_idx: usize,
    playout_idx: usize,
    orig_vs_code: Vec<u8>,
    other_id: u64,
    orig_other_idx: usize,
    orig_other_shader: ddon_client::shader_package::Shader,
}

fn find_clean_table_entry(
    pkg: &ddon_client::shader_package::Package,
    exclude_id: Option<u64>,
) -> (u64, usize) {
    let entry = pkg
        .tables
        .iter()
        .find(|entry| {
            entry.id != 0
                && Some(entry.id) != exclude_id
                && !entry.conflict
                && pkg
                    .shader_index(entry.id)
                    .is_ok_and(|idx| idx == usize::try_from(entry.index).unwrap_or(usize::MAX))
        })
        .expect("non-zero non-conflicting table entry");
    let idx = pkg.shader_index(entry.id).expect("shader index");
    (entry.id, idx)
}

fn pick_table_fixture(orig_pkg: &ddon_client::shader_package::Package) -> TableFixture {
    let vs_count = orig_pkg.vertex.len();
    let (target_id, orig_target_idx) = find_clean_table_entry(orig_pkg, None);
    let orig_target_shader = &orig_pkg.shaders[orig_target_idx];
    let vs_prog_idx = usize::try_from(orig_target_shader.pvs.0).expect("vs index");
    let ps_prog_idx = vs_count + usize::try_from(orig_target_shader.pps.0).expect("ps index");
    let playout_idx = usize::try_from(orig_target_shader.playout.0).expect("playout index");
    let orig_vs_code = orig_pkg.vertex[vs_prog_idx].code.clone();
    let (other_id, orig_other_idx) = find_clean_table_entry(orig_pkg, Some(target_id));
    let orig_other_shader = orig_pkg.shaders[orig_other_idx];
    TableFixture {
        target_id,
        orig_target_idx,
        vs_prog_idx,
        ps_prog_idx,
        playout_idx,
        orig_vs_code,
        other_id,
        orig_other_idx,
        orig_other_shader,
    }
}

fn read_and_round_trip_pc_spkg(path: &std::path::Path) -> ddon_client::shader_package::Package {
    let bytes = std::fs::read(path).expect("spkg reads");
    let spkg = ShaderPackage::read(&bytes, Layout::Pc).expect("spkg parses");
    assert_eq!(spkg.write(Layout::Pc).expect("spkg writes"), bytes);
    spkg.package().expect("v36 package").clone()
}

struct ForkAddContext<'a> {
    effect_arg: &'a str,
    fxc_arg: &'a str,
    vs_hlsl: &'a std::path::Path,
    ps_hlsl: &'a std::path::Path,
    fixture: &'a TableFixture,
}

fn run_and_check_fork(
    spkg_arg: &str,
    ctx: &ForkAddContext<'_>,
    forked_path: &std::path::Path,
    orig_shader_count: usize,
) -> (usize, ddon_client::shader_package::Package) {
    let (fork_res, fork_out) = run_cli(&[
        "shader",
        "replace",
        spkg_arg,
        &ctx.fixture.vs_prog_idx.to_string(),
        &ctx.vs_hlsl.display().to_string(),
        "--hlsl",
        "--fork",
        "--request-id",
        &format!("{:#x}", ctx.fixture.target_id),
        "--effect",
        ctx.effect_arg,
        "--fxc",
        ctx.fxc_arg,
        "--out",
        &forked_path.display().to_string(),
    ]);
    assert!(fork_res.is_ok(), "{fork_res:?}: {fork_out}");
    assert!(
        fork_out.contains("l1\tabi\tpass") && fork_out.contains("l2\tsemantic\tequivalent"),
        "expected L1 pass and L2 equivalent in fork output: {fork_out}"
    );
    assert!(
        fork_out.contains("fork\tshader_index="),
        "expected fork summary line: {fork_out}"
    );

    let forked_pkg = read_and_round_trip_pc_spkg(forked_path);
    assert_eq!(
        forked_pkg.tables[0].id, 0,
        "fork must keep tables[0] sentinel"
    );
    let forked_target_idx = forked_pkg
        .shader_index(ctx.fixture.target_id)
        .expect("forked target resolves");
    assert!(
        forked_target_idx >= orig_shader_count,
        "expected forked shader index >= {orig_shader_count}, got {forked_target_idx}"
    );
    assert_eq!(
        forked_pkg
            .shader_index(ctx.fixture.other_id)
            .expect("other resolves"),
        ctx.fixture.orig_other_idx,
        "unrelated request_id must stay mapped to original shader"
    );
    assert_eq!(
        forked_pkg.shaders[ctx.fixture.orig_other_idx], ctx.fixture.orig_other_shader,
        "unrelated shader entry must remain unchanged"
    );
    assert_eq!(
        forked_pkg.vertex[ctx.fixture.vs_prog_idx].code, ctx.fixture.orig_vs_code,
        "original shared VS bytecode must remain untouched after --fork"
    );
    (forked_target_idx, forked_pkg)
}

fn run_and_check_add(
    forked_path: &std::path::Path,
    ctx: &ForkAddContext<'_>,
    added_path: &std::path::Path,
    forked_target_idx: usize,
    forked_pkg: &ddon_client::shader_package::Package,
) -> (u64, usize) {
    let new_request_id = (0x0000_5eed_0045_0001u64..0x0000_5eed_0046_0000u64)
        .find(|&id| forked_pkg.shader_index(id).is_err())
        .expect("unused synthetic request id");
    let (add_res, add_out) = run_cli(&[
        "shader",
        "add",
        &forked_path.display().to_string(),
        "--vs",
        &ctx.vs_hlsl.display().to_string(),
        "--ps",
        &ctx.ps_hlsl.display().to_string(),
        "--effect",
        ctx.effect_arg,
        "--playout",
        &ctx.fixture.playout_idx.to_string(),
        "--hlsl",
        "--request-id",
        &format!("{new_request_id:#x}"),
        "--fxc",
        ctx.fxc_arg,
        "--out",
        &added_path.display().to_string(),
    ]);
    assert!(add_res.is_ok(), "{add_res:?}: {add_out}");

    let added_pkg = read_and_round_trip_pc_spkg(added_path);
    assert_eq!(
        added_pkg.tables[0].id, 0,
        "add must keep tables[0] sentinel"
    );
    assert_eq!(
        added_pkg.shaders.len(),
        forked_pkg.shaders.len() + 1,
        "add must append one shader entry"
    );
    let added_shader_idx = added_pkg
        .shader_index(new_request_id)
        .expect("new request_id resolves");
    assert_eq!(added_shader_idx, forked_pkg.shaders.len());
    assert_eq!(
        added_pkg
            .shader_index(ctx.fixture.target_id)
            .expect("forked target resolves"),
        forked_target_idx
    );
    assert_eq!(
        added_pkg
            .shader_index(ctx.fixture.other_id)
            .expect("other resolves"),
        ctx.fixture.orig_other_idx
    );
    assert_eq!(
        added_pkg.shaders[ctx.fixture.orig_other_idx],
        ctx.fixture.orig_other_shader
    );
    (new_request_id, added_shader_idx)
}

/// Forks a real `root.spkg` request via `shader replace --hlsl --fork`, then appends a new shader
/// entry via `shader add --hlsl`, verifying table sentinel/lookup integrity and leaving unrelated
/// `request_id`s untouched.
#[test]
fn shader_replace_hlsl_fork_and_add_round_trip_root_spkg() {
    let Some(fxc) = find_fxc().expect("discover fxc") else {
        eprintln!(
            "conformance: shader replace --hlsl --fork + add unavailable (DDON_FXC unset and no fxc on PATH)"
        );
        return;
    };
    let Some(inputs) = pc_shader_inputs() else {
        return;
    };

    assert_eq!(
        inputs.package.tables[0].id, 0,
        "tables[0] sentinel must hold"
    );
    let orig_shader_count = inputs.package.shaders.len();
    let fixture = pick_table_fixture(&inputs.package);

    let folder = tempfile::tempdir().expect("a temporary folder");
    let spkg_path = folder.path().join("root.spkg");
    std::fs::write(&spkg_path, &inputs.root_spkg_bytes).expect("root.spkg writes");
    let spkg_arg = spkg_path.display().to_string();
    let effect_arg = inputs.effect_path.display().to_string();
    let fxc_arg = fxc.display().to_string();

    let vs_hlsl = decompile_single_hlsl(
        &spkg_arg,
        fixture.vs_prog_idx,
        &effect_arg,
        &fxc_arg,
        &folder.path().join("vs_hlsl"),
    );
    let ps_hlsl = decompile_single_hlsl(
        &spkg_arg,
        fixture.ps_prog_idx,
        &effect_arg,
        &fxc_arg,
        &folder.path().join("ps_hlsl"),
    );

    let ctx = ForkAddContext {
        effect_arg: &effect_arg,
        fxc_arg: &fxc_arg,
        vs_hlsl: &vs_hlsl,
        ps_hlsl: &ps_hlsl,
        fixture: &fixture,
    };
    let forked_path = folder.path().join("forked.spkg");
    let (forked_target_idx, forked_pkg) =
        run_and_check_fork(&spkg_arg, &ctx, &forked_path, orig_shader_count);
    let added_path = folder.path().join("added.spkg");
    let (new_request_id, added_shader_idx) =
        run_and_check_add(&forked_path, &ctx, &added_path, forked_target_idx, &forked_pkg);
    eprintln!(
        "conformance: shader replace --hlsl --fork + add: target={:#018x} ({}->{forked_target_idx}), added={new_request_id:#018x} ({added_shader_idx}), other={:#018x} unchanged ({})",
        fixture.target_id, fixture.orig_target_idx, fixture.other_id, fixture.orig_other_idx
    );
}
