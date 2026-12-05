//! `shader source`: each structure and function of an effect file (`.mfx`) written as HLSL,
//! the functions from their statement trees, all in one file in the effect's order; then the
//! counts and each refusal.

use crate::Failure;
use crate::inputs;
use clap::{Args, ValueEnum};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::{Dialect, Effect, Shader, TECHNIQUE};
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

/// Each stage a pass's program is written for, with its shader model 3 target.
const TARGETS: [(&str, &str); 2] = [("vs", "vs_3_0"), ("ps", "ps_3_0")];

/// The name of the object at `index`, `object<index>` where it has none.
fn object_name(effect: &Effect, index: usize) -> String {
    effect
        .object(index)
        .and_then(|object| object.name.as_ref())
        .map_or_else(
            || format!("object{index}"),
            |name| String::from_utf8_lossy(name.as_bytes()).into_owned(),
        )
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
    for (index, object) in effect.objects.iter().enumerate() {
        let Some(object) = object.as_ref().filter(|object| object.kind == TECHNIQUE) else {
            continue;
        };
        let technique = object_name(effect, index);
        let passes = object
            .passes()
            .map_err(|error| refused(error.to_string()))?;
        for (number, pass) in passes.iter().enumerate() {
            let handles = [pass.vs_handle, pass.ps_handle];
            for ((stage, target), handle) in TARGETS.into_iter().zip(handles) {
                if handle == 0 {
                    continue;
                }
                let entry = effect
                    .object_index_by_handle(handle)
                    .map_err(|error| refused(error.to_string()))?;
                let name = object_name(effect, entry);
                let file = format!("{entry:04}_{stage}.hlsl");
                let _ = writeln!(listing, "{file}\t{name}\t{target}\t{technique}\t{number}");
                if !files.insert(file.clone()) {
                    continue;
                }
                match writer.program(entry, &states) {
                    Ok(program) => inputs::write(&args.out.join(&file), program.text.as_bytes())
                        .map_err(|error| refused(format!("{file}: {error}")))?,
                    Err(error) => refusals.push(format!("{file} ({name}): {error}")),
                }
            }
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
