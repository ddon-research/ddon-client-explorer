//! `shader hlsl`: each program of a shader package decompiled to HLSL, and, with an `fxc`,
//! compiled back with row-major packing and compared with the program it came from.

use super::disasm::{Compiled, Disassembler};
use super::{file_name, programs_of, read_package};
use crate::Failure;
use crate::inputs;
use clap::Args;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::{Effect, InputLayout, ObjectBody, Shader};
use ddon_client::shader_package::Package;
use ddon_client::shader_package::hlsl::{self, Comparison};
use ddon_client::shader_package::program::{self, Listed, Stage};
use ddon_client::shader_package::sm3::canonical::{CanonicalVerdict, compare_canonical};
use ddon_client::shader_package::sm3::eval::{
    BindingMode, SemanticResult, verify_equivalence_with_mode,
};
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
    /// Effect file (`.mfx`) used to annotate packed constants, samplers, and vertex inputs
    /// as comments.
    #[arg(long)]
    effect: Option<PathBuf>,
}

/// One program in `hlsl.json`.
#[derive(Debug, Serialize)]
struct HlslEntry {
    index: usize,
    /// The HLSL file, when the program decompiled.
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    creator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    flags: Option<u32>,
    verdict: Verdict,
    #[serde(skip_serializing_if = "Option::is_none")]
    semantic: Option<SemanticEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    canonical: Option<CanonicalEntry>,
}

/// L2 differential semantic evaluation summary for one program.
#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(super) enum SemanticEntry {
    Equivalent {
        cases_run: usize,
        max_abs_err: f32,
        max_rel_err: f32,
        max_ulp: u32,
    },
    Diverged {
        case_idx: usize,
        lane: usize,
        register: String,
        component: usize,
        original: f32,
        compiled: f32,
        abs_err: f32,
        ulp: u32,
        reason: String,
    },
    Error {
        message: String,
    },
}

/// L3 canonicalized multi-diff summary for one program.
#[derive(Debug, Serialize)]
pub(super) struct CanonicalEntry {
    pub(super) verdict: CanonicalKind,
    pub(super) original_body_len: usize,
    pub(super) compiled_body_len: usize,
    pub(super) instr_delta: isize,
    pub(super) abi_diffs: Vec<String>,
    pub(super) def_diff: bool,
    pub(super) body_diff_count: usize,
    pub(super) body_buckets: BTreeMap<String, usize>,
    pub(super) first_body_diffs: Vec<String>,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum CanonicalKind {
    ByteIdentical,
    InstructionIdentical,
    AbiDiff,
    DefLayoutOnly,
    CanonicalEquivalent,
    BodyDiffers,
}

impl CanonicalKind {
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::ByteIdentical => "byte-identical",
            Self::InstructionIdentical => "instruction-identical",
            Self::AbiDiff => "abi-diff",
            Self::DefLayoutOnly => "def-layout-only",
            Self::CanonicalEquivalent => "canonical-equivalent",
            Self::BodyDiffers => "body-differs",
        }
    }
}

impl From<CanonicalVerdict> for CanonicalKind {
    fn from(value: CanonicalVerdict) -> Self {
        match value {
            CanonicalVerdict::ByteIdentical => Self::ByteIdentical,
            CanonicalVerdict::InstructionIdentical => Self::InstructionIdentical,
            CanonicalVerdict::AbiDiff => Self::AbiDiff,
            CanonicalVerdict::DefLayoutOnly => Self::DefLayoutOnly,
            CanonicalVerdict::CanonicalEquivalent => Self::CanonicalEquivalent,
            CanonicalVerdict::BodyDiffers => Self::BodyDiffers,
        }
    }
}

/// What became of one program.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Verdict {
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
    pub(super) fn class(&self) -> (&'static str, Option<String>) {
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
    let pkg = programs_of(&package)?;
    let effect_file = args
        .effect
        .as_deref()
        .map(|path| read_effect_file(path, args.layout))
        .transpose()?;
    let effect = effect_file
        .as_ref()
        .zip(args.effect.as_deref())
        .map(|(shader, path)| {
            shader.effect().ok_or_else(|| {
                Failure::Refused(format!(
                    "{}: an effect file of this version is kept as bytes",
                    path.display()
                ))
            })
        })
        .transpose()?;
    let layouts_by_vs = effect.map_or_default(|effect| vertex_input_layouts(pkg, effect));
    let listed: Vec<Listed<'_>> = pkg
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
        .map(|listed| {
            let layouts: &[&InputLayout] = if listed.stage == Stage::Vertex {
                layouts_by_vs.get(&listed.index).map_or(&[], Vec::as_slice)
            } else {
                &[]
            };
            program_entry(
                listed,
                &args.out,
                &fxc,
                args.log.as_deref(),
                effect,
                layouts,
            )
        })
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
    write_layered_summary(out, &entries)?;
    writeln!(out, "wrote {}", path.display())?;
    Ok(())
}

fn write_layered_summary(out: &mut impl Write, entries: &[HlslEntry]) -> Result<(), Failure> {
    let mut sem_counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut canon_counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut body_buckets: BTreeMap<String, usize> = BTreeMap::new();
    let mut abi_diff_programs = 0usize;
    let mut total_instr_delta = 0isize;
    let mut evaluated = 0usize;

    for entry in entries {
        if let Some(sem) = &entry.semantic {
            evaluated += 1;
            let key = match sem {
                SemanticEntry::Equivalent { .. } => "semantic-equivalent",
                SemanticEntry::Diverged { .. } => "semantic-diverged",
                SemanticEntry::Error { .. } => "semantic-error",
            };
            *sem_counts.entry(key).or_default() += 1;
        }
        if let Some(canon) = &entry.canonical {
            *canon_counts.entry(canon.verdict.label()).or_default() += 1;
            total_instr_delta += canon.instr_delta;
            if !canon.abi_diffs.is_empty() {
                abi_diff_programs += 1;
            }
            for (bucket, count) in &canon.body_buckets {
                *body_buckets.entry(bucket.clone()).or_default() += count;
            }
        }
    }
    if evaluated == 0 {
        return Ok(());
    }
    for (k, v) in sem_counts {
        writeln!(out, "l2\t{k}\t{v}")?;
    }
    writeln!(out, "l1\tabi-diff\t{abi_diff_programs}")?;
    for (k, v) in canon_counts {
        writeln!(out, "l3\t{k}\t{v}")?;
    }
    writeln!(out, "l3\ttotal-instr-delta\t{total_instr_delta}")?;
    let mut ranked_buckets: Vec<_> = body_buckets.into_iter().collect();
    ranked_buckets.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (bucket, count) in ranked_buckets.into_iter().take(12) {
        writeln!(out, "l3-body: {bucket}\t{count}")?;
    }
    Ok(())
}

fn read_effect_file(path: &Path, layout: Layout) -> Result<Shader, Failure> {
    let bytes = std::fs::read(path).map_err(Failure::Input)?;
    Shader::read(&bytes, layout)
        .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))
}

fn vertex_input_layouts<'e>(
    package: &Package,
    effect: &'e Effect,
) -> BTreeMap<usize, Vec<&'e InputLayout>> {
    let mut resolved: BTreeMap<u32, Option<(usize, &'e InputLayout)>> = BTreeMap::new();
    let mut by_vs: BTreeMap<usize, Vec<(usize, &'e InputLayout)>> = BTreeMap::new();
    for shader in &package.shaders {
        let Ok(vs_idx) = usize::try_from(shader.pvs.0) else {
            continue;
        };
        if vs_idx >= package.vertex.len() {
            continue;
        }
        let Ok(playout_idx) = usize::try_from(shader.playout.0) else {
            continue;
        };
        let Some(shader_input) = package.inputs.get(playout_idx) else {
            continue;
        };
        for handle in shader_input.layouts {
            if handle == 0 {
                continue;
            }
            let entry = resolved.entry(handle).or_insert_with(|| {
                let obj_idx = effect.object_index_by_handle(handle).ok()?;
                let obj = effect.object_by_handle(handle).ok()?;
                match &obj.body {
                    ObjectBody::InputLayout(layout) => Some((obj_idx, layout)),
                    _ => None,
                }
            });
            if let Some((obj_idx, layout)) = *entry {
                let list = by_vs.entry(vs_idx).or_default();
                if !list.iter().any(|(existing, _)| *existing == obj_idx) {
                    list.push((obj_idx, layout));
                }
            }
        }
    }
    by_vs
        .into_iter()
        .map(|(vs_idx, layouts)| {
            (
                vs_idx,
                layouts.into_iter().map(|(_, layout)| layout).collect(),
            )
        })
        .collect()
}

/// One program decompiled, written, compiled back and compared.
fn program_entry(
    listed: &Listed<'_>,
    out: &Path,
    fxc: &Disassembler,
    log_dir: Option<&Path>,
    effect: Option<&Effect>,
    input_layouts: &[&InputLayout],
) -> Result<HlslEntry, Failure> {
    let code = &listed.program.code;
    let stream = program::read_token_stream(code);
    let (creator, flags) = match &stream {
        Ok(s) => (
            s.constants.as_ref().map(|c| c.creator.clone()),
            s.constants.as_ref().map(|c| c.flags),
        ),
        Err(_) => (None, None),
    };
    let refused = |why: String| HlslEntry {
        index: listed.index,
        file: None,
        creator: creator.clone(),
        flags,
        verdict: Verdict::Refused(why),
        semantic: None,
        canonical: None,
    };
    let text = match effect {
        Some(effect) => hlsl::decompile_with_effect(code, effect, input_layouts),
        None => hlsl::decompile(code),
    };
    let text = match text {
        Ok(text) => text,
        Err(why) => return Ok(refused(why.to_string())),
    };
    let target = match &stream {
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
    let compiled = fxc.compile(&path, &target, log_dir);
    let Compared {
        verdict,
        semantic,
        canonical,
    } = evaluate_compiled(code, compiled);
    Ok(HlslEntry {
        index: listed.index,
        file: Some(file),
        creator,
        flags,
        verdict,
        semantic,
        canonical,
    })
}

/// Combined L1–L4 comparison result from a compilation outcome against an original SM3 program.
pub(super) struct Compared {
    pub(super) verdict: Verdict,
    pub(super) semantic: Option<SemanticEntry>,
    pub(super) canonical: Option<CanonicalEntry>,
}

/// Evaluates `compiled` against `original` across L1–L4 checks with exact register matching.
pub(super) fn evaluate_compiled(original: &[u8], compiled: Compiled) -> Compared {
    evaluate_compiled_with_mode(original, compiled, BindingMode::ExactRegister)
}

/// Evaluates `compiled` against `original` across L1–L4 checks under `mode`.
pub(super) fn evaluate_compiled_with_mode(
    original: &[u8],
    compiled: Compiled,
    mode: BindingMode,
) -> Compared {
    match compiled {
        Compiled::Unavailable(why) => Compared {
            verdict: Verdict::Unavailable(why),
            semantic: None,
            canonical: None,
        },
        Compiled::Failed(error) => Compared {
            verdict: Verdict::CompileFailed(error),
            semantic: None,
            canonical: None,
        },
        Compiled::Bytes(bytes) => {
            let semantic = Some(evaluate_semantic(original, &bytes, mode));
            let canonical = evaluate_canonical(original, &bytes);
            let verdict = match hlsl::compare(original, &bytes) {
                Ok(Comparison::ByteIdentical) => Verdict::ByteIdentical,
                Ok(Comparison::InstructionIdentical) => Verdict::InstructionIdentical,
                Ok(Comparison::Differs { instruction, class }) => {
                    Verdict::Differs { instruction, class }
                }
                Err(why) => Verdict::CompileFailed(why.to_string()),
            };
            Compared {
                verdict,
                semantic,
                canonical,
            }
        }
    }
}

pub(super) fn evaluate_canonical(original: &[u8], compiled: &[u8]) -> Option<CanonicalEntry> {
    compare_canonical(original, compiled)
        .ok()
        .map(|rep| CanonicalEntry {
            verdict: rep.verdict.into(),
            original_body_len: rep.original_body_len,
            compiled_body_len: rep.compiled_body_len,
            instr_delta: rep.instr_delta,
            abi_diffs: rep.abi_diffs,
            def_diff: rep.def_diff,
            body_diff_count: rep.body_diff_count,
            body_buckets: rep.body_buckets,
            first_body_diffs: rep.first_body_diffs,
        })
}

pub(super) fn evaluate_semantic(
    original: &[u8],
    compiled: &[u8],
    mode: BindingMode,
) -> SemanticEntry {
    match verify_equivalence_with_mode(original, compiled, mode) {
        Ok(SemanticResult::Equivalent {
            cases_run,
            max_abs_err,
            max_rel_err,
            max_ulp,
        }) => SemanticEntry::Equivalent {
            cases_run,
            max_abs_err,
            max_rel_err,
            max_ulp,
        },
        Ok(SemanticResult::Diverged {
            case_idx,
            lane,
            register,
            component,
            original,
            compiled,
            abs_err,
            ulp,
            reason,
        }) => SemanticEntry::Diverged {
            case_idx,
            lane,
            register,
            component,
            original,
            compiled,
            abs_err,
            ulp,
            reason,
        },
        Err(why) => SemanticEntry::Error {
            message: why.to_string(),
        },
    }
}
