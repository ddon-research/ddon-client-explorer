//! `shader enumerate <mfx> <spkg>`: enumerates shader request keys from an effect file
//! against a shader package hash table and prints discovered hits and per-technique summaries.

use super::{programs_of, read_package};
use crate::Failure;
use clap::{Args, ValueEnum};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::Shader;
use ddon_client::shader_enum::{EnumConfig, FilterMode, Tier, enumerate_package};
use std::io::Write;
use std::path::PathBuf;

/// CLI tier selector for `shader enumerate`.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub(super) enum CliTier {
    /// Techniques with union census space at most `10^12`.
    Small,
    /// Seven tractable techniques above `10^12` census (`< 4e7` suffixes total).
    Tier1,
    /// Five large-suffix tractable techniques.
    Tier2,
    /// All tractable techniques (`small`, `tier1`, `tier2`, and `TSoftBody` except pass 20).
    AllTractable,
}

impl From<CliTier> for Tier {
    fn from(tier: CliTier) -> Self {
        match tier {
            CliTier::Small => Self::Small,
            CliTier::Tier1 => Self::Tier1,
            CliTier::Tier2 => Self::Tier2,
            CliTier::AllTractable => Self::AllTractable,
        }
    }
}

/// CLI filter mode selector for `shader enumerate`.
#[derive(Clone, Copy, Debug, Default, ValueEnum)]
pub(super) enum CliFilterMode {
    /// Pair each table entry only with input-layout heads matching its shader's `playout`.
    #[default]
    PlayoutBloom,
    /// Pair every table entry with every input-layout head using a 512 MiB bitset.
    UnfilteredBitset,
}

impl From<CliFilterMode> for FilterMode {
    fn from(mode: CliFilterMode) -> Self {
        match mode {
            CliFilterMode::PlayoutBloom => Self::PlayoutBloom,
            CliFilterMode::UnfilteredBitset => Self::UnfilteredBitset,
        }
    }
}

/// The arguments of `shader enumerate`.
#[derive(Args, Debug)]
pub(super) struct EnumerateArgs {
    /// The effect file (`.mfx`).
    mfx: PathBuf,
    /// The shader package (`.spkg`).
    spkg: PathBuf,
    /// The layout both files are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// Technique name to enumerate (repeatable); defaults to `--tier`.
    #[arg(long = "technique")]
    technique: Vec<String>,
    /// Predefined tier to enumerate (`small`, `tier1`, `tier2`, `all-tractable`).
    #[arg(long, value_enum)]
    tier: Option<CliTier>,
    /// Candidate filter mode (`playout-bloom` or `unfiltered-bitset`).
    #[arg(long, value_enum, default_value = "playout-bloom")]
    mode: CliFilterMode,
    /// Restrict enumeration to specific pass indices (repeatable).
    #[arg(long = "pass")]
    pass: Vec<usize>,
}

pub(super) fn run(args: &EnumerateArgs, out: &mut impl Write) -> Result<(), Failure> {
    let mfx_bytes = std::fs::read(&args.mfx).map_err(Failure::Input)?;
    let shader = Shader::read(&mfx_bytes, args.layout)
        .map_err(|error| Failure::Refused(format!("{}: {error}", args.mfx.display())))?;
    let effect = shader.effect().ok_or_else(|| {
        Failure::Refused(format!(
            "{}: not a version 33 effect file",
            args.mfx.display()
        ))
    })?;

    let spkg = read_package(&args.spkg, args.layout)?;
    let package = programs_of(&spkg)?;

    let config = EnumConfig {
        mode: args.mode.into(),
        tier: args.tier.map(Into::into),
        techniques: args.technique.clone(),
        passes: (!args.pass.is_empty()).then(|| args.pass.clone()),
    };
    let report = enumerate_package(effect, package, &config)
        .map_err(|error| Failure::Refused(error.to_string()))?;

    for hit in &report.hits {
        writeln!(
            out,
            "hit\t{:016x}\t{}\t{}\t{}\t{}",
            hit.request_id,
            hit.technique,
            hit.pass,
            format_words(&hit.head_words),
            format_words(&hit.suffix_words),
        )?;
    }

    let mut total_suffixes = 0u64;
    let mut total_candidates = 0u64;
    for (name, summary) in &report.by_technique {
        total_suffixes += summary.suffixes_tested;
        total_candidates += summary.dn_candidates;
        writeln!(
            out,
            "technique\t{name}\t{}\t{}\tpasses\t{}\tsuffixes\t{}\tcandidates\t{}",
            summary.reached_requests.len(),
            report.total_requests,
            summary.passes_run,
            summary.suffixes_tested,
            summary.dn_candidates,
        )?;
    }

    writeln!(
        out,
        "total\t{}\t{}\ttechniques\t{}\tsuffixes\t{total_suffixes}\tcandidates\t{total_candidates}",
        report.reached_requests.len(),
        report.total_requests,
        report.by_technique.len(),
    )?;
    Ok(())
}

fn format_words(words: &[u32]) -> String {
    words
        .iter()
        .map(|w| format!("{w:08x}"))
        .collect::<Vec<_>>()
        .join(",")
}
