//! `shader source`: each structure and function of an effect file (`.mfx`) written as HLSL,
//! the functions from their statement trees, all in one file in the effect's order; then the
//! counts and each refusal.

use crate::Failure;
use crate::inputs;
use clap::{Args, ValueEnum};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::{Dialect, PassStage, Shader};
use ddon_client::shader_package::key::States;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::io::Write;
use std::path::PathBuf;

/// The arguments of `shader source`.
#[derive(Args, Debug)]
pub(super) struct SourceArgs {
    /// The effect file (`.mfx`).
    effect: PathBuf,
    /// The `.hlsl` file the functions go to.
    #[arg(long)]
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

/// The arguments of `shader programs`.
#[derive(Args, Debug)]
pub(super) struct ProgramsArgs {
    /// The effect file (`.mfx`).
    effect: PathBuf,
    /// The folder the programs and `programs.tsv` go to.
    #[arg(long)]
    out: PathBuf,
    /// The layout the effect file is in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

pub(super) fn run_programs(args: &ProgramsArgs, out: &mut impl Write) -> Result<(), Failure> {
    let bytes = std::fs::read(&args.effect).map_err(Failure::Input)?;
    let refused = |why: String| Failure::Refused(format!("{}: {why}", args.effect.display()));
    let shader = Shader::read(&bytes, args.layout).map_err(|error| refused(error.to_string()))?;
    let effect = shader
        .effect()
        .ok_or_else(|| refused("an effect file of this version is kept as bytes".to_owned()))?;
    let writer = effect.program_writer();
    let states = States::defaults(effect);
    let mut listing = String::new();
    let mut files = BTreeSet::new();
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
        match writer.program(entry, &states) {
            Ok(program) => inputs::write(&args.out.join(&file), program.text.as_bytes())
                .map_err(|error| refused(format!("{file}: {error}")))?,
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
    Ok(())
}
