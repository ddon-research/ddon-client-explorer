//! `shader hlsl`: each program of a shader package decompiled to HLSL, and, with an `fxc`,
//! compiled back with row-major packing and compared with the program it came from.

use super::disasm::{Compiled, Disassembler};
use super::{file_name, programs_of, read_package};
use crate::Failure;
use crate::inputs;
use clap::Args;
use ddon_client::Layout;
use ddon_client::shader_package::hlsl::{self, Comparison};
use ddon_client::shader_package::program::{self, Listed};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The arguments of `shader hlsl`.
#[derive(Args, Debug)]
pub(super) struct HlslArgs {
    /// The `.spkg` file.
    package: PathBuf,
    /// Only this program, by its index.
    #[arg(long)]
    program: Option<usize>,
    /// The folder the `.hlsl` files and `hlsl.json` go to.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// The `fxc` that compiles each program back; without it, the one on PATH.
    #[arg(long)]
    fxc: Option<PathBuf>,
    /// The folder compiler error logs (`.hlsl.err`) go to.
    #[arg(long)]
    log: Option<PathBuf>,
    /// The layout the package is in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

/// One program in `hlsl.json`.
#[derive(Debug, Serialize)]
struct HlslEntry {
    index: usize,
    /// The HLSL file, when the program decompiled.
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    verdict: Verdict,
}

/// What became of one program.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Verdict {
    /// The decompiler refused it, and why.
    Refused(String),
    /// Decompiled, and not compiled back: why.
    Unavailable(String),
    /// fxc refused the HLSL with this error.
    CompileFailed(String),
    /// The compiled program is the original's bytes.
    ByteIdentical,
    /// The same instructions, with another constant table.
    InstructionIdentical,
    /// The instructions differ, first at this instruction.
    Differs { instruction: usize, class: String },
}

impl Verdict {
    /// The verdict's count line and its class of difference.
    fn class(&self) -> (&'static str, Option<String>) {
        match self {
            Self::Refused(why) => ("refused", Some(refusal_class(why))),
            Self::Unavailable(_) => ("decompiled", None),
            Self::CompileFailed(error) => (
                "compile failed",
                Some(error.split(':').next().unwrap_or(error).to_owned()),
            ),
            Self::ByteIdentical => ("byte-identical", None),
            Self::InstructionIdentical => ("instruction-identical", None),
            Self::Differs { class, .. } => ("differs", Some(class.clone())),
        }
    }
}

/// A refusal's kind: what it names, without where.
fn refusal_class(why: &str) -> String {
    let what = why.split_once(" is ").map_or(why, |(_, what)| what);
    let what = what
        .strip_suffix(", which the decompiler does not write")
        .unwrap_or(what);
    what.split(|c: char| c.is_ascii_digit())
        .next()
        .unwrap_or(what)
        .trim()
        .to_owned()
}

pub(super) fn run(args: &HlslArgs, out: &mut impl Write) -> Result<(), Failure> {
    if let Some(dir) = &args.log {
        super::disasm::prepare_log_dir(dir).map_err(Failure::Output)?;
    }
    let package = read_package(&args.package, args.layout)?;
    let listed: Vec<Listed<'_>> = programs_of(&package)?
        .listed()
        .into_iter()
        .filter(|listed| args.program.is_none_or(|index| index == listed.index))
        .collect();
    if listed.is_empty() {
        return Err(Failure::Refused(format!(
            "{}: no program {}",
            args.package.display(),
            args.program.unwrap_or_default()
        )));
    }
    let fxc = Disassembler::find(args.fxc.as_deref());
    let entries: Vec<HlslEntry> = listed
        .par_iter()
        .map(|listed| program_entry(listed, &args.out, &fxc, args.log.as_deref()))
        .collect::<Result<_, _>>()?;
    let json =
        serde_json::to_vec_pretty(&entries).map_err(|error| Failure::Output(error.into()))?;
    let path = args.out.join("hlsl.json");
    inputs::write(&path, &json).map_err(Failure::Output)?;
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut classes: BTreeMap<(&str, String), usize> = BTreeMap::new();
    for entry in &entries {
        let (count, class) = entry.verdict.class();
        *counts.entry(count).or_default() += 1;
        if let Some(class) = class {
            *classes.entry((count, class)).or_default() += 1;
        }
    }
    writeln!(out, "programs\t{}", entries.len())?;
    for (count, number) in &counts {
        writeln!(out, "{count}\t{number}")?;
    }
    if let Disassembler::Unavailable(why) = &fxc {
        writeln!(out, "compile unavailable: {why}")?;
    }
    let mut ranked: Vec<_> = classes.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for ((count, class), number) in ranked {
        writeln!(out, "{count}: {class}\t{number}")?;
    }
    writeln!(out, "wrote {}", path.display())?;
    Ok(())
}

/// One program decompiled, written, compiled back and compared.
fn program_entry(
    listed: &Listed<'_>,
    out: &Path,
    fxc: &Disassembler,
    log_dir: Option<&Path>,
) -> Result<HlslEntry, Failure> {
    let code = &listed.program.code;
    let refused = |why: String| HlslEntry {
        index: listed.index,
        file: None,
        verdict: Verdict::Refused(why),
    };
    let text = match hlsl::decompile(code) {
        Ok(text) => text,
        Err(why) => return Ok(refused(why.to_string())),
    };
    let target = match program::read_token_stream(code) {
        Ok(stream) => stream.version.to_string(),
        Err(why) => return Ok(refused(why.to_string())),
    };
    let file = format!(
        "{}.hlsl",
        file_name(listed)
            .rsplit_once('.')
            .map_or("", |(stem, _)| stem)
    );
    let path = out.join(&file);
    inputs::write(&path, text.as_bytes()).map_err(Failure::Output)?;
    let verdict = match fxc.compile(&path, &target, log_dir) {
        Compiled::Unavailable(why) => Verdict::Unavailable(why),
        Compiled::Failed(error) => Verdict::CompileFailed(error),
        Compiled::Bytes(compiled) => match hlsl::compare(code, &compiled) {
            Ok(Comparison::ByteIdentical) => Verdict::ByteIdentical,
            Ok(Comparison::InstructionIdentical) => Verdict::InstructionIdentical,
            Ok(Comparison::Differs { instruction, class }) => {
                Verdict::Differs { instruction, class }
            }
            Err(why) => Verdict::CompileFailed(why.to_string()),
        },
    };
    Ok(HlslEntry {
        index: listed.index,
        file: Some(file),
        verdict,
    })
}
