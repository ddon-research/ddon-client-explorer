//! `shader source`: each structure and function of an effect file (`.mfx`) written as HLSL,
//! the functions from their statement trees, all in one file in the effect's order; then the
//! counts and each refusal.
//!
//! `shader programs` writes each pass stage's program; with an `fxc` it compiles each with its
//! entry and row-major packing, and with a package matches each against the package's
//! programs, on whole bytes and on instructions alone.

mod proven;
mod specialize;

use super::disasm::{Compiled, Disassembler};
use super::{programs_of, read_package};
use crate::inputs;
use crate::{Context, Failure};
use clap::{Args, ValueEnum};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::{Dialect, Effect, PassStage, ProgramWriter, Shader, Stage};
use ddon_client::shader_enum::Tier;
use ddon_client::shader_package::key::States;
use ddon_client::shader_package::{Package, ShaderPackage};
use rayon::prelude::*;
use specialize::{EffectSpecializer, PackageIndex, specialize_program};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write;
use std::path::PathBuf;

/// The arguments of `shader source`.
#[derive(Args, Debug)]
pub(super) struct SourceArgs {
    /// The effect file (`.mfx`).
    effect: PathBuf,
    /// The `.hlsl` file the functions go to.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// The layout the effect file is in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// The HLSL the functions are written in.
    #[arg(long, value_enum, default_value = "tree")]
    dialect: DialectArg,
}

/// `--dialect`: the HLSL the functions are written in.
#[derive(Clone, Copy, Debug, ValueEnum)]
enum DialectArg {
    /// The tree as it reads: constant buffers' variables by name, textures sampled through
    /// their methods.
    Tree,
    /// Shader model 3 for Direct3D 9: packed constants, combined samplers, `tex*` sampling,
    /// and before each function the globals it reads as `// global` lines.
    D3d9,
}

impl From<DialectArg> for Dialect {
    fn from(dialect: DialectArg) -> Self {
        match dialect {
            DialectArg::Tree => Self::Tree,
            DialectArg::D3d9 => Self::Direct3D9,
        }
    }
}

pub(super) fn run(args: &SourceArgs, out: &mut impl Write) -> Result<(), Failure> {
    let bytes = std::fs::read(&args.effect).map_err(Failure::Input)?;
    let refused = |why: String| Failure::Refused(format!("{}: {why}", args.effect.display()));
    let shader = Shader::read(&bytes, args.layout).map_err(|error| refused(error.to_string()))?;
    let effect = shader
        .effect()
        .ok_or_else(|| refused("an effect file of this version is kept as bytes".to_owned()))?;
    let source = effect.effect_source(args.dialect.into());
    inputs::write(&args.out, source.text.as_bytes())
        .map_err(|error| refused(format!("{}: {error}", args.out.display())))?;
    writeln!(
        out,
        "{} functions: {} written ({} naming what the tree does not resolve), {} refused",
        source.functions,
        source.functions - source.refusals.len(),
        source.unresolved,
        source.refusals.len()
    )
    .map_err(Failure::Output)?;
    for refusal in source.refusals {
        writeln!(out, "refused: {refusal}").map_err(Failure::Output)?;
    }
    Ok(())
}

/// `--tier`: technique tier selection for `shader programs --proven`.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub(super) enum TierArg {
    /// Techniques whose union census space is at most `10^12`.
    Small,
    /// The seven tractable techniques above `10^12` with under `4e7` suffixes.
    Tier1,
    /// The five large-suffix tractable techniques.
    Tier2,
    /// `small`, `tier1`, `tier2`, and `TSoftBody` passes excluding pass 20.
    AllTractable,
}

impl From<TierArg> for Tier {
    fn from(tier: TierArg) -> Self {
        match tier {
            TierArg::Small => Self::Small,
            TierArg::Tier1 => Self::Tier1,
            TierArg::Tier2 => Self::Tier2,
            TierArg::AllTractable => Self::AllTractable,
        }
    }
}

/// The arguments of `shader programs`.
#[derive(Args, Debug)]
pub(super) struct ProgramsArgs {
    /// The effect file (`.mfx`).
    pub(super) effect: PathBuf,
    /// The folder the programs, `programs.tsv` and `compiled.tsv` (or `proven.json`) go to.
    #[arg(short = 'o', long)]
    pub(super) out: PathBuf,
    /// The layout the effect file and the package are in.
    #[arg(long, default_value = "pc")]
    pub(super) layout: Layout,
    /// The `fxc` that compiles each program with row-major packing; with `--package` and
    /// without it, the one on PATH.
    #[arg(long)]
    pub(super) fxc: Option<PathBuf>,
    /// The shader package (`.spkg`) each compiled program is matched against, on its whole
    /// bytes and on its instructions alone.
    #[arg(long)]
    pub(super) package: Option<PathBuf>,
    /// The folder compiler error logs (`.hlsl.err`) go to.
    #[arg(long)]
    pub(super) log: Option<PathBuf>,
    /// Enumerate table-proven requests from the effect against `--package`, compile and verify
    /// each unique `(stage, program_index, hlsl_sha256)` target once, and write `proven.json`.
    #[arg(long)]
    pub(super) proven: bool,
    /// Technique tier for `--proven` (defaults to `tier1` when `--techniques` is empty).
    #[arg(long, value_enum)]
    pub(super) tier: Option<TierArg>,
    /// Explicit technique names for `--proven`, comma-separated.
    #[arg(long, value_delimiter = ',')]
    pub(super) techniques: Vec<String>,
    /// Pass indices for `--proven`, comma-separated.
    #[arg(long, value_delimiter = ',')]
    pub(super) passes: Option<Vec<usize>>,
    /// Client folder (`nativePC` or `rom`), or `DDON_CLIENT_DIR` with no value, to tag
    /// `reached_by_materials` and include extra material-reached targets under `--proven`.
    #[arg(long, num_args = 0..=1)]
    #[expect(
        clippy::option_option,
        reason = "clap's form of a flag with an optional value: absent, bare, or a folder"
    )]
    pub(super) client: Option<Option<PathBuf>>,
    /// Align constant, sampler, and vertex input bindings by CTAB name and usage semantic during
    /// semantic evaluation under `--proven`.
    #[arg(long)]
    pub(super) ctab_align: bool,
}

/// A program written to its file, to compile.
struct Written {
    file: String,
    entry: String,
    entry_index: usize,
    stage: Stage,
    target: &'static str,
    functions: Vec<usize>,
    text: String,
}

/// What compiling a written program and matching it against the package gave.
enum Outcome {
    /// fxc's first error line.
    Failed(String),
    /// Compiled, and no package was named.
    Compiled,
    /// The bytes of the package's program at this index.
    ByteIdentical(usize),
    /// The instructions of the package's program at this index, with another constant table.
    InstructionIdentical(usize),
    /// Compiled, and no program of the package has its instructions.
    Unmatched,
}

impl Outcome {
    /// The `compiled.tsv` columns: the verdict and its detail.
    fn columns(&self) -> (&'static str, String) {
        match self {
            Self::Failed(error) => ("compile failed", error.clone()),
            Self::Compiled => ("compiled", String::new()),
            Self::ByteIdentical(index) => ("byte-identical", index.to_string()),
            Self::InstructionIdentical(index) => ("instruction-identical", index.to_string()),
            Self::Unmatched => ("unmatched", String::new()),
        }
    }
}

pub(super) fn run_programs(
    args: &ProgramsArgs,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    if args.proven {
        return proven::run(args, context, out);
    }
    if let Some(dir) = &args.log {
        super::disasm::prepare_log_dir(dir).map_err(Failure::Output)?;
    }
    let bytes = std::fs::read(&args.effect).map_err(Failure::Input)?;
    let refused = |why: String| Failure::Refused(format!("{}: {why}", args.effect.display()));
    let shader = Shader::read(&bytes, args.layout).map_err(|error| refused(error.to_string()))?;
    let effect = shader
        .effect()
        .ok_or_else(|| refused("an effect file of this version is kept as bytes".to_owned()))?;
    let package = args
        .package
        .as_deref()
        .map(|path| read_package(path, args.layout))
        .transpose()?;
    let writer = effect.program_writer();
    let states = States::defaults(effect);
    let mut listing = String::new();
    let mut files = BTreeSet::new();
    let mut written = Vec::new();
    let mut refusals = Vec::new();
    let stages = effect
        .pass_stages()
        .map_err(|error| refused(error.to_string()))?;
    for PassStage {
        technique,
        pass,
        stage,
        entry,
    } in stages
    {
        let name = effect.name_of(entry);
        let file = format!("{entry:04}_{}.hlsl", stage.short());
        let _ = writeln!(
            listing,
            "{file}\t{name}\t{}\t{}\t{pass}",
            stage.target(),
            effect.name_of(technique)
        );
        if !files.insert(file.clone()) {
            continue;
        }
        match writer.program_for_stage(entry, stage, &states) {
            Ok(program) => {
                inputs::write(&args.out.join(&file), program.text.as_bytes())
                    .map_err(|error| refused(format!("{file}: {error}")))?;
                written.push(Written {
                    file,
                    entry: name,
                    entry_index: entry,
                    stage,
                    target: stage.target(),
                    functions: program.functions,
                    text: program.text,
                });
            }
            Err(error) => refusals.push(format!("{file} ({name}): {error}")),
        }
    }
    inputs::write(&args.out.join("programs.tsv"), listing.as_bytes())
        .map_err(|error| refused(format!("programs.tsv: {error}")))?;
    writeln!(
        out,
        "{} pass stages: {} programs written, {} refused",
        listing.lines().count(),
        files.len() - refusals.len(),
        refusals.len()
    )
    .map_err(Failure::Output)?;
    for refusal in refusals {
        writeln!(out, "refused: {refusal}").map_err(Failure::Output)?;
    }
    if args.fxc.is_none() && package.is_none() {
        return Ok(());
    }
    compile(args, effect, &writer, &written, package.as_ref(), out)
}

/// Compiles each written program with the `fxc` `--fxc` names or the one on PATH, matches
/// it against `package`'s programs when there is one (trying draw-state and slot
/// specializations for unmatched or `X4579` programs), and reports.
fn compile(
    args: &ProgramsArgs,
    effect: &Effect,
    writer: &ProgramWriter<'_>,
    written: &[Written],
    package: Option<&ShaderPackage>,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let fxc = Disassembler::find(args.fxc.as_deref());
    if let Disassembler::Unavailable(why) = &fxc {
        writeln!(out, "compile unavailable: {why}")?;
        return Ok(());
    }
    let programs = package.map(programs_of).transpose()?;
    let listed = programs.map_or_default(Package::listed);
    let pkg_index = programs.map(|_| PackageIndex::build(&listed));
    let initial: Vec<Outcome> = written
        .par_iter()
        .map(|program| {
            match fxc.compile_entry(
                &args.out.join(&program.file),
                program.target,
                &program.entry,
                args.log.as_deref(),
            ) {
                Compiled::Bytes(compiled) => match &pkg_index {
                    Some(index) => index.match_compiled(&compiled),
                    None => Outcome::Compiled,
                },
                Compiled::Failed(error) | Compiled::Unavailable(error) => Outcome::Failed(error),
            }
        })
        .collect();

    let needs_specialize = initial.iter().any(|o| {
        matches!(o, Outcome::Unmatched)
            || matches!(o, Outcome::Failed(err) if err.contains("X4579"))
    });
    let outcomes: Vec<Outcome> = if needs_specialize {
        let specializer = EffectSpecializer::new(effect);
        let results: Vec<(Outcome, Option<String>)> = written
            .par_iter()
            .zip(initial)
            .map(|(program, outcome)| {
                let try_spec = matches!(outcome, Outcome::Unmatched)
                    || matches!(&outcome, Outcome::Failed(err) if err.contains("X4579"));
                if !try_spec {
                    return (outcome, None);
                }
                let variants = specializer.variants(
                    writer,
                    program.entry_index,
                    program.stage,
                    &program.functions,
                    &program.text,
                );
                specialize_program(
                    &fxc,
                    pkg_index.as_ref(),
                    program.target,
                    &program.entry,
                    outcome,
                    &variants,
                )
            })
            .collect();
        let mut final_outcomes = Vec::with_capacity(results.len());
        for (program, (outcome, text)) in written.iter().zip(results) {
            if let Some(specialized) = text {
                let path = args.out.join(&program.file);
                inputs::write(&path, specialized.as_bytes())
                    .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))?;
                if let Some(dir) = &args.log {
                    let err_log = dir.join(format!("{}.err", program.file));
                    if err_log.exists() {
                        let _ = std::fs::remove_file(err_log);
                    }
                }
            }
            final_outcomes.push(outcome);
        }
        final_outcomes
    } else {
        initial
    };
    report(args, written, &outcomes, listed.len(), out)
}

/// Writes `compiled.tsv` and prints the counts and the first errors grouped by cause.
fn report(
    args: &ProgramsArgs,
    written: &[Written],
    outcomes: &[Outcome],
    package_programs: usize,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let mut table = String::new();
    let mut compiled = 0;
    let mut bytes = BTreeSet::new();
    let mut instructions = BTreeSet::new();
    let (mut byte_programs, mut instruction_programs) = (0, 0);
    let mut causes: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for (program, outcome) in written.iter().zip(outcomes) {
        let (verdict, detail) = outcome.columns();
        let _ = writeln!(table, "{}\t{verdict}\t{detail}", program.file);
        match outcome {
            Outcome::Failed(error) => {
                let cause = causes.entry(cause_of(error)).or_default();
                cause.0 += 1;
                if cause.1.is_empty() {
                    cause.1 = format!("{} ({}): {error}", program.file, program.entry);
                }
                continue;
            }
            Outcome::ByteIdentical(index) => {
                byte_programs += 1;
                bytes.insert(*index);
            }
            Outcome::InstructionIdentical(index) => {
                instruction_programs += 1;
                instructions.insert(*index);
            }
            Outcome::Compiled | Outcome::Unmatched => {}
        }
        compiled += 1;
    }
    let path = args.out.join("compiled.tsv");
    inputs::write(&path, table.as_bytes()).map_err(Failure::Output)?;
    writeln!(out, "compiled\t{compiled} of {}", written.len())?;
    if args.package.is_some() {
        writeln!(
            out,
            "byte-identical\t{byte_programs} programs, {} of {package_programs} package programs",
            bytes.len()
        )?;
        writeln!(
            out,
            "instruction-identical\t{instruction_programs} programs, {} of {package_programs} \
             package programs",
            instructions.len()
        )?;
    }
    let mut ranked: Vec<_> = causes.into_iter().collect();
    ranked.sort_by(|a, b| b.1.0.cmp(&a.1.0).then_with(|| a.0.cmp(&b.0)));
    for (cause, (count, first)) in ranked {
        writeln!(out, "compile failed: {cause}\t{count}\t{first}")?;
    }
    writeln!(out, "wrote {}", path.display())?;
    Ok(())
}

/// An error line's cause: its text with each quoted name as `'…'`.
pub(super) fn cause_of(error: &str) -> String {
    error
        .split('\'')
        .enumerate()
        .map(|(at, part)| if at % 2 == 1 { "…" } else { part })
        .collect::<Vec<_>>()
        .join("'")
}
