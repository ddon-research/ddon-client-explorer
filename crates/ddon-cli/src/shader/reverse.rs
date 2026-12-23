//! `shader reverse`: reverse-maps a shader package's `SHADER` records and programs back to
//! `.mfx` `(technique, pass)` candidates via `SHADER::resources`, `CTAB`, `playout`, and
//! `SHADER::desc`, with optional validation against `shader_enum` / `shader_reach` hits.

use super::source::TierArg;
use super::{open_client_index, programs_of, read_package};
use crate::inputs;
use crate::{Context, Failure};
use clap::Args;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::{Effect, Shader};
use ddon_client::shader_enum::{EnumConfig, FilterMode, enumerate_package};
use ddon_client::shader_package::Package;
use ddon_client::shader_reach::reach_package;
use ddon_client::shader_reverse::{ReverseReport, ShaderRanker};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::PathBuf;

/// The arguments of `shader reverse`.
#[derive(Args, Debug)]
pub(super) struct ReverseArgs {
    /// The `.spkg` shader package file.
    package: PathBuf,
    /// The effect file (`.mfx`).
    #[arg(long)]
    effect: PathBuf,
    /// The output folder where `reverse.json` is written.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// The layout the effect file and package are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// Maximum ranked `(technique, pass)` candidates per shader or program.
    #[arg(long, default_value_t = 3)]
    top_k: usize,
    /// Validate rankings against `shader_enum` hits for a technique tier.
    #[arg(long, value_enum)]
    validate_tier: Option<TierArg>,
    #[command(flatten)]
    client: crate::ClientFlag,
    /// Keep only shaders/programs not covered by ground-truth hits (or package table entries
    /// when no validation source is given).
    #[arg(long)]
    unhashed_only: bool,
    /// Filter output entries to a single global program index (`0..vertex.len() + pixel.len()`).
    #[arg(long)]
    program: Option<usize>,
    /// Load additional ground-truth hits from a `solved.json` report written by `shader solve`.
    #[arg(long)]
    solved: Option<PathBuf>,
}

pub(super) fn run(
    args: &ReverseArgs,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let effect_bytes = std::fs::read(&args.effect).map_err(Failure::Input)?;
    let refused = |why: String| Failure::Refused(format!("{}: {why}", args.effect.display()));
    let shader = Shader::read(&effect_bytes, args.layout).map_err(|e| refused(e.to_string()))?;
    let effect = shader
        .effect()
        .ok_or_else(|| refused("an effect file of this version is kept as bytes".to_owned()))?;
    let shader_package = read_package(&args.package, args.layout)?;
    let package = programs_of(&shader_package)?;

    let known_hits = collect_known_hits(args, context, effect, package)?;
    let ranker = ShaderRanker::build(effect, package);
    let shaders: Vec<_> = (0..ranker.shader_count())
        .into_par_iter()
        .map_init(
            || ranker.new_scratch(),
            |scratch, si| ranker.rank_shader(si, args.top_k, scratch),
        )
        .filter_map(|entry| entry)
        .collect();
    let mut report = ranker.finish(shaders, args.top_k, known_hits.as_deref());

    filter_report(&mut report, args, package, known_hits.as_deref());

    let json = serde_json::to_vec_pretty(&report).map_err(|e| Failure::Output(e.into()))?;
    let json_path = args.out.join("reverse.json");
    inputs::write(&json_path, &json).map_err(Failure::Output)?;

    write_summary(out, &report, &json_path)
}

type KnownHit = (usize, String, usize);

fn collect_known_hits(
    args: &ReverseArgs,
    context: &Context,
    effect: &Effect,
    package: &Package,
) -> Result<Option<Vec<KnownHit>>, Failure> {
    if args.validate_tier.is_none() && args.client.is_none() && args.solved.is_none() {
        return Ok(None);
    }
    let mut hits = Vec::new();
    if let Some(solved_path) = &args.solved {
        let solved = super::solve::read_solved(solved_path)?;
        for hit in solved.hits {
            hits.push((hit.shader_index, hit.technique, hit.pass));
        }
    }
    if let Some(tier) = args.validate_tier {
        let config = EnumConfig {
            mode: FilterMode::PlayoutBloom,
            tier: Some(tier.into()),
            techniques: Vec::new(),
            passes: None,
        };
        let enum_report = enumerate_package(effect, package, &config)
            .map_err(|e| Failure::Refused(e.to_string()))?;
        for hit in enum_report.hits {
            hits.push((hit.shader_index, hit.technique, hit.pass));
        }
    }
    if let Some(client_arg) = args.client.as_ref() {
        let (_, cipher, source, index) = open_client_index(client_arg.as_ref(), context)?;
        let reach = reach_package(effect, package, &index, &source, &cipher)
            .map_err(|e| Failure::Refused(e.to_string()))?;
        for hit in reach.hits {
            hits.push((hit.shader_index, hit.technique, hit.pass));
        }
    }
    Ok(Some(hits))
}

fn filter_report(
    report: &mut ReverseReport,
    args: &ReverseArgs,
    package: &Package,
    known_hits: Option<&[KnownHit]>,
) {
    if args.unhashed_only {
        let hashed_shaders: BTreeSet<usize> = match known_hits {
            Some(hits) => hits.iter().map(|&(si, _, _)| si).collect(),
            None => package
                .tables
                .iter()
                .filter(|t| t.id != 0)
                .filter_map(|t| usize::try_from(t.index).ok())
                .collect(),
        };
        report
            .shaders
            .retain(|s| !hashed_shaders.contains(&s.shader_index));
        let keep_shaders: BTreeSet<usize> = report.shaders.iter().map(|s| s.shader_index).collect();
        report
            .programs
            .retain(|p| p.shader_indices.iter().any(|si| keep_shaders.contains(si)));
    }
    if let Some(prog_idx) = args.program {
        report.programs.retain(|p| p.program_index == prog_idx);
        let vs_count = package.vertex.len();
        report
            .shaders
            .retain(|s| s.pvs == Some(prog_idx) || s.pps.map(|ps| vs_count + ps) == Some(prog_idx));
    }
}

fn write_summary(
    out: &mut impl Write,
    report: &ReverseReport,
    json_path: &std::path::Path,
) -> Result<(), Failure> {
    let s = &report.summary;
    writeln!(out, "total shaders\t{}", s.total_shaders)?;
    writeln!(out, "total programs\t{}", s.total_programs)?;
    writeln!(
        out,
        "resources resolved\t{}/{}",
        s.resources_resolved, s.resources_total
    )?;
    writeln!(out, "ctab parsed\t{}", s.ctab_parsed)?;
    writeln!(out, "top1 mapped\t{}", s.top1_mapped)?;
    writeln!(out, "unmatched\t{}", s.unmatched)?;
    if let Some(v) = &report.validation {
        writeln!(out, "ground-truth hits\t{}", v.ground_truth_hits)?;
        writeln!(
            out,
            "Top-1\t{:.4} ({}/{})",
            v.top1_rate, v.top1_hits, v.ground_truth_hits
        )?;
        writeln!(
            out,
            "Top-3\t{:.4} ({}/{})",
            v.top3_rate, v.top3_hits, v.ground_truth_hits
        )?;
        writeln!(out, "MRR\t{:.4}", v.mrr)?;
    }
    writeln!(out, "wrote {}", json_path.display())?;
    Ok(())
}
