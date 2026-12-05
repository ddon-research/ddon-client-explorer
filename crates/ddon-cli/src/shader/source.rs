//! `shader source`: each structure and function of an effect file (`.mfx`) written as HLSL,
//! the functions from their statement trees, all in one file in the effect's order; then the
//! counts and each refusal.

use crate::Failure;
use crate::inputs;
use clap::Args;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::Shader;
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
}

pub(super) fn run(args: &SourceArgs, out: &mut impl Write) -> Result<(), Failure> {
    let bytes = std::fs::read(&args.effect).map_err(Failure::Input)?;
    let refused = |why: String| Failure::Refused(format!("{}: {why}", args.effect.display()));
    let shader = Shader::read(&bytes, args.layout).map_err(|error| refused(error.to_string()))?;
    let effect = shader
        .effect()
        .ok_or_else(|| refused("an effect file of this version is kept as bytes".to_owned()))?;
    let sources = effect.function_sources();
    let mut text = String::new();
    for (slot, structure) in effect.struct_sources() {
        let _ = writeln!(text, "// structure {slot}\n{structure}");
    }
    let mut refusals = Vec::new();
    let mut unresolved = 0;
    for (slot, source) in &sources {
        match source {
            Ok(source) => {
                unresolved += usize::from(!source.unresolved.is_empty());
                let _ = writeln!(text, "// object {slot}\n{}", source.text);
            }
            Err(error) => refusals.push(format!("object {slot}: {error}")),
        }
    }
    inputs::write(&args.out, text.as_bytes())
        .map_err(|error| refused(format!("{}: {error}", args.out.display())))?;
    let written = sources.len() - refusals.len();
    writeln!(
        out,
        "{} functions: {written} written ({unresolved} naming what the tree does not resolve), \
         {} refused",
        sources.len(),
        refusals.len()
    )
    .map_err(Failure::Output)?;
    for refusal in refusals {
        writeln!(out, "refused: {refusal}").map_err(Failure::Output)?;
    }
    Ok(())
}
