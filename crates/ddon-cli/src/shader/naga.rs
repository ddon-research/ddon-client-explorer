//! `shader naga`: each vertex and pixel program of a shader package translated into a naga
//! module and checked by naga's validator; with `--out`, each validated module written as
//! WGSL. Prints how many programs validate and the refusals by cause.

use super::{file_name, programs_of, read_package};
use crate::Failure;
use crate::inputs;
use clap::Args;
use ddon_client::Layout;
use ddon_client::shader_package::program::{Listed, Stage};
use ddon_export::shader::{self, ShaderError};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The arguments of `shader naga`.
#[derive(Args, Debug)]
pub(super) struct NagaArgs {
    /// The `.spkg` file.
    package: PathBuf,
    /// The folder each validated program's WGSL goes to, as `<index>_<vs|ps>_<offset>.wgsl`.
    #[arg(short = 'o', long)]
    out: Option<PathBuf>,
    /// The layout the package is in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

pub(super) fn run(args: &NagaArgs, out: &mut impl Write) -> Result<(), Failure> {
    let package = read_package(&args.package, args.layout)?;
    let listed: Vec<Listed<'_>> = programs_of(&package)?
        .listed()
        .into_iter()
        .filter(|listed| listed.stage != Stage::Geometry)
        .collect();
    let verdicts: Vec<Result<(), ShaderError>> = listed
        .par_iter()
        .map(|listed| translate(listed, args.out.as_deref()))
        .collect::<Result<_, _>>()?;
    let validated = verdicts.iter().filter(|verdict| verdict.is_ok()).count();
    writeln!(
        out,
        "naga validates {} of {}",
        thousands(validated),
        thousands(verdicts.len())
    )?;
    let mut causes: BTreeMap<String, usize> = BTreeMap::new();
    for refusal in verdicts.iter().filter_map(|verdict| verdict.as_ref().err()) {
        *causes.entry(cause(refusal)).or_default() += 1;
    }
    let mut ranked: Vec<_> = causes.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (cause, count) in ranked {
        writeln!(out, "refused\t{count}\t{cause}")?;
    }
    if let Some(folder) = &args.out {
        writeln!(out, "wrote {}", folder.display())?;
    }
    Ok(())
}

/// One program translated and validated, and its WGSL written to `out`; the refusal is the
/// program's verdict, a failure to write the run's.
fn translate(listed: &Listed<'_>, out: Option<&Path>) -> Result<Result<(), ShaderError>, Failure> {
    let translation = match shader::translate(&listed.program.code) {
        Ok(translation) => translation,
        Err(refusal) => return Ok(Err(refusal)),
    };
    let Some(folder) = out else {
        return Ok(Ok(()));
    };
    let wgsl = match translation.wgsl() {
        Ok(wgsl) => wgsl,
        Err(refusal) => return Ok(Err(refusal)),
    };
    let stem = file_name(listed);
    let stem = stem
        .rsplit_once('.')
        .map_or(stem.as_str(), |(stem, _)| stem);
    let path = folder.join(format!("{stem}.wgsl"));
    inputs::write(&path, wgsl.as_bytes()).map_err(Failure::Output)?;
    Ok(Ok(()))
}

/// A refusal's cause, without the handles of naga's arenas (`[12]`), which differ from one
/// program to the next.
fn cause(refusal: &ShaderError) -> String {
    let text = refusal.cause();
    let mut cause = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(open) = rest.find('[') {
        let (before, after) = rest.split_at(open);
        cause.push_str(before);
        match after.find(']') {
            Some(close) if after[1..close].chars().all(|c| c.is_ascii_digit()) => {
                cause.push_str("[_]");
                rest = &after[close + 1..];
            }
            _ => {
                cause.push('[');
                rest = &after[1..];
            }
        }
    }
    cause.push_str(rest);
    cause
}

/// `count` with a comma between each three digits, such as `3,104`.
fn thousands(count: usize) -> String {
    let digits = count.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            text.push(',');
        }
        text.push(digit);
    }
    text
}
