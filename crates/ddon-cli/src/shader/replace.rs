//! `shader compile` and `shader replace [--hlsl]`: compile edited HLSL against an existing
//! `.spkg` program's target and `CTAB` flags, verify L1 ABI / L2 semantics / L3 canonical
//! equivalence, and optionally patch the package.

use super::disasm::{Compiled, Disassembler};
use super::hlsl::CanonicalKind;
use super::{parse_u64_id, programs_of, read_effect_file, read_package, write_package};
use crate::{Failure, inputs};
use clap::Args;
use ddon_client::Layout;
use ddon_client::shader::Effect;
use ddon_client::shader_package::program::{ProgramError, Stage, read_token_stream};
use ddon_client::shader_package::sm3::eval::SemanticResult;
use ddon_client::shader_package::sm3::replace::{
    CompileTarget, ReplacementReport, compile_target_of, verify_replacement,
};
use ddon_client::shader_package::synth::{ForkResult, SynthError, UpsertOutcome};
use ddon_client::shader_package::{Package, ShaderPackage};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The arguments of `shader replace`.
#[derive(Args, Debug)]
pub(super) struct ReplaceArgs {
    /// The `.spkg` file.
    package: PathBuf,
    /// The program's index, as `programs.json` lists it.
    index: usize,
    /// The program's new bytes (`.vso`/`.pso`/`.gso`) or HLSL source (with `--hlsl`).
    file: PathBuf,
    /// The package to write.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// Compile `file` as Direct3D 9 HLSL against program `index`'s target and `CTAB` flags.
    #[arg(long)]
    hlsl: bool,
    /// HLSL entry point function name (used with `--hlsl`).
    #[arg(long, default_value = "main")]
    entry: String,
    /// The `fxc` to run when `--hlsl` is set; without it, PATH or Windows SDK is searched.
    #[arg(long)]
    fxc: Option<PathBuf>,
    /// Allow replacement even when L1 ABI verification reports stage or `dcl` differences.
    #[arg(long)]
    force: bool,
    /// Fork the replacement onto a target shader or request instead of overwriting `index` in place.
    #[arg(long)]
    fork: bool,
    /// Target `Package::shaders` index to rebind when `--fork` is set.
    #[arg(long, requires = "fork", conflicts_with = "request_id")]
    shader: Option<usize>,
    /// Target 64-bit request id (decimal or `0x...`) to isolate when `--fork` is set.
    #[arg(long, value_parser = parse_u64_id, requires = "fork", conflicts_with = "shader")]
    request_id: Option<u64>,
    /// Effect file (`.mfx`) used to rebuild PC shader parameters and resources when `--fork` is set.
    #[arg(long, requires = "fork")]
    effect: Option<PathBuf>,
    /// The layout the package is in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

/// The arguments of `shader compile`.
#[derive(Args, Debug)]
pub(super) struct CompileArgs {
    /// The `.spkg` file whose program `index` supplies target and `CTAB` flags.
    package: PathBuf,
    /// The program's index, as `programs.json` lists it.
    index: usize,
    /// The `.hlsl` source file to compile and verify.
    hlsl_file: PathBuf,
    /// Optional path to write the compiled `.vso`/`.pso` bytecode.
    #[arg(short = 'o', long)]
    out: Option<PathBuf>,
    /// HLSL entry point function name.
    #[arg(long, default_value = "main")]
    entry: String,
    /// The `fxc` to run; without it, PATH or Windows SDK is searched.
    #[arg(long)]
    fxc: Option<PathBuf>,
    /// The layout the package is in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

pub(super) fn run_replace(args: &ReplaceArgs, out: &mut impl Write) -> Result<(), Failure> {
    if args.fork {
        return run_replace_fork(args, out);
    }
    if !args.hlsl {
        return replace_binary(args, out);
    }
    let (mut package, target, compiled, report) = compile_and_verify(
        &args.package,
        args.layout,
        args.index,
        &args.file,
        &args.entry,
        args.fxc.as_deref(),
    )?;
    if !report.l1_passed() && !args.force {
        return Err(Failure::Refused(format_l1_refusal(args.index, &report)));
    }
    let (stage, stage_index, share_count) = {
        let pkg = programs_of(&package)?;
        let (stage, stage_index) = stage_and_index(pkg, args.index, &args.package)?;
        (
            stage,
            stage_index,
            pkg.program_share_count(stage, stage_index),
        )
    };
    write_summary(out, args.index, &target, &report)?;
    package
        .package_mut()
        .ok_or_else(|| Failure::Refused("the package's version is kept as bytes".into()))?
        .replace(args.index, compiled)
        .map_err(|error| Failure::Refused(format!("{}: {error}", args.file.display())))?;
    write_share_note(out, args.index, stage, stage_index, share_count)?;
    write_package(&package, args.layout, &args.out, out)
}

fn run_replace_fork(args: &ReplaceArgs, out: &mut impl Write) -> Result<(), Failure> {
    if args.layout != Layout::Pc {
        return Err(Failure::Refused(format!(
            "--fork only supports pc layout (got {})",
            args.layout
        )));
    }
    if args.shader.is_none() && args.request_id.is_none() {
        return Err(Failure::Refused(
            "--fork requires either --shader <INDEX> or --request-id <ID>".into(),
        ));
    }
    let effect_shader = match &args.effect {
        Some(path) => Some(read_effect_file(path, args.layout)?),
        None => None,
    };
    let effect = effect_shader.as_ref().and_then(|s| s.effect());

    if !args.hlsl {
        return run_replace_binary_fork(args, effect, out);
    }

    let precheck = read_package(&args.package, args.layout)?;
    let (stage, _) = validate_fork_target(programs_of(&precheck)?, args)?;
    let (mut package, target, compiled, report) = compile_and_verify(
        &args.package,
        args.layout,
        args.index,
        &args.file,
        &args.entry,
        args.fxc.as_deref(),
    )?;
    if !report.l1_passed() && !args.force {
        return Err(Failure::Refused(format_l1_refusal(args.index, &report)));
    }
    write_summary(out, args.index, &target, &report)?;
    let result = apply_fork(&mut package, args, stage, compiled, effect)
        .map_err(|error| Failure::Refused(format!("{}: {error}", args.file.display())))?;
    write_fork_summary(out, &result)?;
    write_package(&package, args.layout, &args.out, out)
}

fn run_replace_binary_fork(
    args: &ReplaceArgs,
    effect: Option<&Effect>,
    out: &mut impl Write,
) -> Result<(), Failure> {
    if is_hlsl_extension(&args.file) {
        return Err(Failure::Refused(format!(
            "{}: looks like an HLSL source file; pass --hlsl to compile it before replacing",
            args.file.display()
        )));
    }
    let mut package = read_package(&args.package, args.layout)?;
    let (stage, orig_code) = {
        let pkg = programs_of(&package)?;
        let (stage, stage_index) = validate_fork_target(pkg, args)?;
        let orig = match stage {
            Stage::Vertex => pkg.vertex[stage_index].code.clone(),
            Stage::Pixel => pkg.pixel[stage_index].code.clone(),
            Stage::Geometry => {
                return Err(Failure::Refused(
                    "geometry programs cannot be forked on PC shader entries".into(),
                ));
            }
        };
        (stage, orig)
    };
    let code = std::fs::read(&args.file).map_err(Failure::Input)?;
    let probable_text = is_probable_text(&code);
    let comp_stream = match read_token_stream(&code) {
        Ok(stream) => stream,
        Err(err) => {
            if probable_text {
                return Err(Failure::Refused(format!(
                    "{}: input looks like HLSL text rather than compiled bytecode; pass --hlsl to compile it ({err})",
                    args.file.display()
                )));
            }
            return Err(Failure::Refused(format!("{}: {err}", args.file.display())));
        }
    };
    if comp_stream.version.stage != stage {
        return Err(Failure::Refused(format!(
            "{}: {}",
            args.file.display(),
            SynthError::StageMismatch {
                expected: stage,
                found: comp_stream.version.stage,
            }
        )));
    }
    let target = compile_target_of(&orig_code).map_err(|error| {
        Failure::Refused(format!(
            "{}: program {} is not a Direct3D 9 token stream: {error}",
            args.package.display(),
            args.index
        ))
    })?;
    let report = verify_replacement(&orig_code, &code)
        .map_err(|error| Failure::Refused(format!("verification failed: {error}")))?;
    if !report.l1_passed() && !args.force {
        return Err(Failure::Refused(format_l1_refusal(args.index, &report)));
    }
    write_summary(out, args.index, &target, &report)?;
    let result = apply_fork(&mut package, args, stage, code, effect)
        .map_err(|err| Failure::Refused(format!("{}: {err}", args.file.display())))?;
    write_fork_summary(out, &result)?;
    write_package(&package, args.layout, &args.out, out)
}

fn stage_and_index(
    pkg: &Package,
    global_index: usize,
    pkg_path: &Path,
) -> Result<(Stage, usize), Failure> {
    let vs_len = pkg.vertex.len();
    let ps_len = pkg.pixel.len();
    let gs_len = pkg.geometry.len();
    let total = vs_len + ps_len + gs_len;
    if global_index < vs_len {
        Ok((Stage::Vertex, global_index))
    } else if global_index < vs_len + ps_len {
        Ok((Stage::Pixel, global_index - vs_len))
    } else if global_index < total {
        Ok((Stage::Geometry, global_index - vs_len - ps_len))
    } else {
        Err(Failure::Refused(format!(
            "{}: {}",
            pkg_path.display(),
            ProgramError::NoProgram {
                index: global_index,
                count: total,
            }
        )))
    }
}

fn validate_fork_target(pkg: &Package, args: &ReplaceArgs) -> Result<(Stage, usize), Failure> {
    let (stage, stage_index) = stage_and_index(pkg, args.index, &args.package)?;
    if stage == Stage::Geometry {
        return Err(Failure::Refused(
            "geometry programs cannot be forked on PC shader entries".into(),
        ));
    }
    let stage_u64 = u64::try_from(stage_index)
        .map_err(|_| Failure::Refused("program stage index overflows u64".into()))?;
    if let Some(shader_idx) = args.shader {
        let shader = pkg.shaders.get(shader_idx).ok_or_else(|| {
            Failure::Refused(format!(
                "shader index {shader_idx} is out of bounds for {} shaders",
                pkg.shaders.len()
            ))
        })?;
        let actual = match stage {
            Stage::Vertex => shader.pvs.0,
            Stage::Pixel => shader.pps.0,
            Stage::Geometry => unreachable_stage_err(),
        };
        if actual != stage_u64 {
            return Err(Failure::Refused(format!(
                "shader {shader_idx} references {stage} program {actual}, not program {} ({stage} {stage_index})",
                args.index
            )));
        }
    } else if let Some(request_id) = args.request_id {
        let shader_idx = pkg
            .shader_index(request_id)
            .map_err(|error| Failure::Refused(format!("request id {request_id:#018x}: {error}")))?;
        let shader = &pkg.shaders[shader_idx];
        let actual = match stage {
            Stage::Vertex => shader.pvs.0,
            Stage::Pixel => shader.pps.0,
            Stage::Geometry => unreachable_stage_err(),
        };
        if actual != stage_u64 {
            return Err(Failure::Refused(format!(
                "request id {request_id:#018x} resolves to shader {shader_idx}, which references {stage} program {actual}, not program {} ({stage} {stage_index})",
                args.index
            )));
        }
    }
    Ok((stage, stage_index))
}

const fn unreachable_stage_err() -> u64 {
    u64::MAX
}

fn apply_fork(
    package: &mut ShaderPackage,
    args: &ReplaceArgs,
    stage: Stage,
    code: Vec<u8>,
    effect: Option<&Effect>,
) -> Result<ForkResult, SynthError> {
    let Some(pkg) = package.package_mut() else {
        return Err(SynthError::Package(
            ddon_client::shader_package::UNKNOWN_SHADER_ID,
        ));
    };
    if let Some(shader_idx) = args.shader {
        pkg.fork_program_for_shader(shader_idx, stage, code, effect)
    } else if let Some(request_id) = args.request_id {
        pkg.fork_shader_for_request(request_id, stage, code, effect)
    } else {
        Err(SynthError::ZeroRequestId)
    }
}

fn write_fork_summary(out: &mut impl Write, result: &ForkResult) -> Result<(), Failure> {
    let table_desc = match result.table_outcome {
        Some(UpsertOutcome::Updated { table_index }) => format!("updated({table_index})"),
        Some(UpsertOutcome::Inserted { table_index }) => format!("inserted({table_index})"),
        None => "none".to_owned(),
    };
    writeln!(
        out,
        "fork\tshader_index={}\tprogram_index={}\tstage={}\tparams_rebuilt={}\ttable={table_desc}",
        result.shader_index,
        result.program_index,
        result.stage.short(),
        result.params_rebuilt
    )?;
    Ok(())
}

fn write_share_note(
    out: &mut impl Write,
    index: usize,
    stage: Stage,
    stage_index: usize,
    share_count: usize,
) -> Result<(), Failure> {
    if share_count > 1 {
        writeln!(
            out,
            "note: program {index} ({} {stage_index}) is shared by {share_count} shaders (use --fork to isolate)",
            stage.short()
        )?;
    }
    Ok(())
}

pub(super) fn run_compile(args: &CompileArgs, out: &mut impl Write) -> Result<(), Failure> {
    let (_, target, compiled, report) = compile_and_verify(
        &args.package,
        args.layout,
        args.index,
        &args.hlsl_file,
        &args.entry,
        args.fxc.as_deref(),
    )?;
    write_summary(out, args.index, &target, &report)?;
    if let Some(out_path) = &args.out {
        inputs::write(out_path, &compiled).map_err(Failure::Output)?;
        writeln!(
            out,
            "wrote {} ({} bytes)",
            out_path.display(),
            compiled.len()
        )?;
    }
    Ok(())
}

fn replace_binary(args: &ReplaceArgs, out: &mut impl Write) -> Result<(), Failure> {
    if is_hlsl_extension(&args.file) {
        return Err(Failure::Refused(format!(
            "{}: looks like an HLSL source file; pass --hlsl to compile it before replacing",
            args.file.display()
        )));
    }
    let mut package = read_package(&args.package, args.layout)?;
    let code = std::fs::read(&args.file).map_err(Failure::Input)?;
    let probable_text = is_probable_text(&code);
    package
        .package_mut()
        .ok_or_else(|| Failure::Refused("the package's version is kept as bytes".into()))?
        .replace(args.index, code)
        .map_err(|error| {
            if matches!(error, ProgramError::NotTokenStream { .. }) && probable_text {
                Failure::Refused(format!(
                    "{}: input looks like HLSL text rather than compiled bytecode; pass --hlsl to compile it ({error})",
                    args.file.display()
                ))
            } else {
                Failure::Refused(format!("{}: {error}", args.file.display()))
            }
        })?;
    let (stage, stage_index, share_count) = {
        let pkg = programs_of(&package)?;
        let (stage, stage_index) = stage_and_index(pkg, args.index, &args.package)?;
        (
            stage,
            stage_index,
            pkg.program_share_count(stage, stage_index),
        )
    };
    write_share_note(out, args.index, stage, stage_index, share_count)?;
    write_package(&package, args.layout, &args.out, out)
}

pub(super) fn is_hlsl_extension(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("hlsl") || ext.eq_ignore_ascii_case("fx"))
}

pub(super) fn is_probable_text(bytes: &[u8]) -> bool {
    !bytes.is_empty()
        && std::str::from_utf8(bytes).is_ok()
        && bytes
            .iter()
            .all(|&b| !b.is_ascii_control() || matches!(b, b'\n' | b'\r' | b'\t'))
}

fn compile_and_verify(
    pkg_path: &Path,
    layout: Layout,
    index: usize,
    hlsl_file: &Path,
    entry: &str,
    fxc_arg: Option<&Path>,
) -> Result<(ShaderPackage, CompileTarget, Vec<u8>, ReplacementReport), Failure> {
    let package = read_package(pkg_path, layout)?;
    let pkg = programs_of(&package)?;
    let listed = pkg.listed();
    let count = listed.len();
    let target_prog = listed.into_iter().nth(index).ok_or_else(|| {
        Failure::Refused(format!(
            "{}: {}",
            pkg_path.display(),
            ProgramError::NoProgram { index, count }
        ))
    })?;
    let target_info = compile_target_of(&target_prog.program.code).map_err(|error| {
        Failure::Refused(format!(
            "{}: program {index} is not a Direct3D 9 token stream: {error}",
            pkg_path.display()
        ))
    })?;
    let _ = std::fs::read(hlsl_file).map_err(Failure::Input)?;
    let fxc = Disassembler::find_for_compile(fxc_arg);
    if let Disassembler::Unavailable(why) = &fxc {
        return Err(Failure::Refused(why.clone()));
    }
    let compiled = match fxc.compile_with_flags(
        hlsl_file,
        &target_info.target,
        entry,
        &target_info.fxc_flags,
        None,
    ) {
        Compiled::Bytes(bytes) => bytes,
        Compiled::Failed(err) | Compiled::Unavailable(err) => {
            return Err(Failure::Refused(format!("{}: {err}", hlsl_file.display())));
        }
    };
    let report = verify_replacement(&target_prog.program.code, &compiled)
        .map_err(|error| Failure::Refused(format!("verification failed: {error}")))?;
    Ok((package, target_info, compiled, report))
}

fn format_l1_refusal(index: usize, report: &ReplacementReport) -> String {
    let mut lines = Vec::new();
    if !report.stage_match && report.abi_diffs.is_empty() {
        lines.push("  - shader stage mismatch".to_owned());
    }
    for diff in &report.abi_diffs {
        lines.push(format!("  - {diff}"));
    }
    format!(
        "L1 ABI verification failed for program {index} (pass --force to override):\n{}",
        lines.join("\n")
    )
}

fn write_summary(
    out: &mut impl Write,
    index: usize,
    target: &CompileTarget,
    report: &ReplacementReport,
) -> Result<(), Failure> {
    writeln!(out, "program\t{index}")?;
    writeln!(out, "target\t{}", target.target)?;
    writeln!(out, "flags\t{}", target.fxc_flags.join(" "))?;
    if report.l1_passed() {
        writeln!(out, "l1\tabi\tpass")?;
    } else {
        writeln!(out, "l1\tabi\tfail ({} diff(s))", report.abi_diffs.len())?;
        for diff in &report.abi_diffs {
            writeln!(out, "l1\t{diff}")?;
        }
    }
    write_semantic_summary(out, &report.semantic)?;
    let canon_label = CanonicalKind::from(report.canonical.verdict).label();
    writeln!(
        out,
        "l3\tcanonical\t{canon_label}\t{} -> {}\tinstr_delta={:+}",
        report.canonical.original_body_len,
        report.canonical.compiled_body_len,
        report.canonical.instr_delta
    )?;
    Ok(())
}

fn write_semantic_summary(out: &mut impl Write, semantic: &SemanticResult) -> Result<(), Failure> {
    match semantic {
        SemanticResult::Equivalent {
            cases_run,
            max_abs_err,
            max_rel_err,
            max_ulp,
        } => writeln!(
            out,
            "l2\tsemantic\tequivalent\tcases={cases_run}\tmax_abs={max_abs_err:.6}\tmax_rel={max_rel_err:.6}\tmax_ulp={max_ulp}"
        )?,
        SemanticResult::Diverged {
            case_idx,
            lane,
            register,
            component,
            original,
            compiled,
            abs_err,
            ulp,
            reason,
        } => writeln!(
            out,
            "l2\tsemantic\tdiverged\tcase={case_idx}\tlane={lane}\treg={register}.{component}\torig={original}\tcomp={compiled}\tabs_err={abs_err}\tulp={ulp}\treason={reason}"
        )?,
    }
    Ok(())
}
