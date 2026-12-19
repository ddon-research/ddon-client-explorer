//! Pure reverse-mapping from compiled `.spkg` shaders and programs back to `.mfx`
//! `(technique, pass)` candidates using `SHADER::resources`, `CTAB` symbols, `playout`
//! vertex semantics, and `SHADER::desc`.

mod features;
mod features_stage;
mod match_pass;
mod match_score;
mod package;

use crate::shader::Effect;
use crate::shader_package::Package;
use features::{EffectIndex, PackageExtracted, build_effect_index};
use match_pass::{compute_validation, score_programs, score_shader_entry};
use match_score::{IdfTables, VariantScratch};
use package::extract_packages;
use serde::Serialize;
use std::collections::BTreeMap;

/// Decoded `SHADER::desc` output flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ShaderDescInfo {
    /// Number of color render targets written (`desc & 0xff`).
    pub color_outs: u8,
    /// Whether the pixel shader writes depth (`(desc >> 8) & 1 != 0`).
    pub depth_out: bool,
    /// Whether the pixel shader executes `discard`/`texkill` (`(desc >> 9) & 1 != 0`).
    pub discard: bool,
}

/// One resolved entry from a shader's `Package::resources` slice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ResolvedResource {
    /// Raw 32-bit word from `Package::resources`.
    pub raw: u32,
    /// Resolved object index in `Effect::objects`.
    pub object_index: Option<usize>,
    /// Resolved object kind name (`CBUFFER`, `TEXTURE`, `SAMPLER`, ...).
    pub kind: Option<String>,
    /// Resolved object name in `Effect::objects`.
    pub name: Option<String>,
}

/// Ranked `.mfx` `(technique, pass)` match for a shader or program.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CandidateMatch {
    /// Technique name from the effect file.
    pub technique: String,
    /// Zero-based pass index within the technique.
    pub pass: usize,
    /// Combined IDF-weighted similarity and compatibility score.
    pub score: f64,
    /// True when strict resource containment held without falling back to soft matching.
    pub strict_compatible: bool,
    /// Number of overlapping resolved effect resources.
    pub resource_overlap: usize,
    /// Number of overlapping `CTAB` symbols.
    pub ctab_overlap: usize,
    /// Vertex input semantics compatibility ratio (`0.0..=1.0`).
    pub playout_score: f64,
    /// `SHADER::desc` and stage presence compatibility score (`0.0..=1.0`).
    pub desc_score: f64,
    /// Function slot assignments (`slot -> variant`) inferred from discriminating features.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub inferred_slots: BTreeMap<String, String>,
}

/// Reverse-mapping entry for one `nDraw::SHADER` record in `Package::shaders`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShaderReverseEntry {
    /// Index in `Package::shaders`.
    pub shader_index: usize,
    /// Decoded `SHADER::desc`.
    pub desc: ShaderDescInfo,
    /// Resolved vertex program index in `Package::vertex`, `None` for sentinel/out-of-range.
    pub pvs: Option<usize>,
    /// Resolved pixel program index in `Package::pixel`, `None` for sentinel/out-of-range.
    pub pps: Option<usize>,
    /// Resolved input layout index in `Package::inputs`, `None` for sentinel/out-of-range.
    pub playout: Option<usize>,
    /// Canonical vertex input semantics from `playout`.
    pub playout_semantics: Vec<String>,
    /// Resolved entries from `Package::resources`.
    pub resources: Vec<ResolvedResource>,
    /// Combined `CTAB` symbol names from the shader's vertex and pixel programs.
    pub ctab_symbols: Vec<String>,
    /// `encode_targets` hints inferred from `SHADER::desc`, `CTAB`, and instructions.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub encode_target_hints: Vec<String>,
    /// Top-K ranked `.mfx` `(technique, pass)` candidates.
    pub candidates: Vec<CandidateMatch>,
}

/// Reverse-mapping entry for one compiled program (`0..vertex.len() + pixel.len()`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ProgramReverseEntry {
    /// Global program index (`vertex` first, then `pixel`).
    pub program_index: usize,
    /// `"vs"` or `"ps"`.
    pub stage: &'static str,
    /// Whether the program's Direct3D 9 `CTAB` parsed cleanly.
    pub ctab_parsed: bool,
    /// Extracted `CTAB` symbol names.
    pub ctab_symbols: Vec<String>,
    /// `encode_targets` hints inferred for this program and its referencing shaders.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub encode_target_hints: Vec<String>,
    /// Indices of `Package::shaders` referencing this program.
    pub shader_indices: Vec<usize>,
    /// Top-K ranked `.mfx` `(technique, pass)` candidates.
    pub candidates: Vec<CandidateMatch>,
}

/// Aggregate summary counts for [`ReverseReport`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ReverseSummary {
    /// Total `SHADER` records in `Package::shaders`.
    pub total_shaders: usize,
    /// Total vertex and pixel programs (`vertex.len() + pixel.len()`).
    pub total_programs: usize,
    /// Total entries across all shaders' `Package::resources` slices.
    pub resources_total: usize,
    /// Entries in `Package::resources` that resolved to an `Effect` object.
    pub resources_resolved: usize,
    /// Programs whose `CTAB` parsed cleanly.
    pub ctab_parsed: usize,
    /// Shaders with at least one ranked `.mfx` candidate.
    pub top1_mapped: usize,
    /// Shaders with zero ranked candidates.
    pub unmatched: usize,
    /// Programs with at least one ranked `.mfx` candidate.
    pub programs_top1_mapped: usize,
    /// Programs with zero ranked candidates.
    pub programs_unmatched: usize,
}

/// Validation accuracy metrics against ground-truth `(shader_index, technique, pass)` hits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct ReverseValidation {
    /// Distinct ground-truth `(shader_index, technique, pass)` hits evaluated.
    pub ground_truth_hits: usize,
    /// Hits where the ground truth appeared at rank 1.
    pub top1_hits: usize,
    /// Hits where the ground truth appeared in the top 3.
    pub top3_hits: usize,
    /// `top1_hits / ground_truth_hits`.
    pub top1_rate: f64,
    /// `top3_hits / ground_truth_hits`.
    pub top3_rate: f64,
    /// Mean reciprocal rank across `ground_truth_hits`.
    pub mrr: f64,
}

/// Complete reverse-mapping report for a shader package against an effect file.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ReverseReport {
    /// Aggregate coverage and resolution counts.
    pub summary: ReverseSummary,
    /// Ground-truth ranking metrics when `known_hits` is supplied.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub validation: Option<ReverseValidation>,
    /// Per-`SHADER` reverse-mapping entries.
    pub shaders: Vec<ShaderReverseEntry>,
    /// Per-program (`0..vertex.len() + pixel.len()`) reverse-mapping entries.
    pub programs: Vec<ProgramReverseEntry>,
}

/// Reverse-maps all `SHADER` records and programs in `package` against `effect`, keeping up to
/// `top_k` ranked `(technique, pass)` candidates per entry.
pub fn reverse_map(effect: &Effect, package: &Package, top_k: usize) -> ReverseReport {
    build_report(effect, package, top_k, None)
}

/// Reverse-maps `package` against `effect` and evaluates Top-1 / Top-3 / MRR against
/// ground-truth `(shader_index, technique, pass)` hits.
pub fn reverse_map_validated(
    effect: &Effect,
    package: &Package,
    top_k: usize,
    known_hits: &[(usize, String, usize)],
) -> ReverseReport {
    build_report(effect, package, top_k, Some(known_hits))
}

/// Pre-indexed effect and shader package ready for per-shader ranking (safe to share across threads).
pub struct ShaderRanker {
    eff: EffectIndex,
    pkg: PackageExtracted,
    idf: IdfTables,
}

/// Reusable per-worker scratch buffers for [`ShaderRanker::rank_shader`].
#[derive(Default)]
pub struct ShaderRankScratch(VariantScratch);

impl ShaderRanker {
    /// Builds the effect, package, and IDF indices once.
    pub fn build(effect: &Effect, package: &Package) -> Self {
        let eff = build_effect_index(effect);
        let pkg = extract_packages(effect, package, &eff);
        let idf = IdfTables::build(&eff, &pkg);
        Self { eff, pkg, idf }
    }

    /// Number of shader records to rank (`0..self.shader_count()`).
    pub fn shader_count(&self) -> usize {
        self.pkg.shaders.len()
    }

    /// Allocates reusable scratch storage for one ranking worker.
    pub fn new_scratch(&self) -> ShaderRankScratch {
        ShaderRankScratch::default()
    }

    /// Ranks the shader at `shader_pos`, reusing `scratch` buffers across calls.
    pub fn rank_shader(
        &self,
        shader_pos: usize,
        top_k: usize,
        scratch: &mut ShaderRankScratch,
    ) -> Option<ShaderReverseEntry> {
        score_shader_entry(
            shader_pos,
            &self.eff,
            &self.pkg,
            &self.idf,
            top_k,
            &mut scratch.0,
        )
    }

    /// Aggregates ranked shader entries into program entries, summary counts, and optional validation.
    pub fn finish(
        self,
        shaders: Vec<ShaderReverseEntry>,
        top_k: usize,
        known_hits: Option<&[(usize, String, usize)]>,
    ) -> ReverseReport {
        let programs = score_programs(&self.eff, &self.pkg, &shaders, top_k);

        let top1_mapped = shaders.iter().filter(|s| !s.candidates.is_empty()).count();
        let unmatched = shaders.len().saturating_sub(top1_mapped);
        let programs_top1_mapped = programs.iter().filter(|p| !p.candidates.is_empty()).count();
        let programs_unmatched = programs.len().saturating_sub(programs_top1_mapped);

        let validation = known_hits.map(|hits| compute_validation(&shaders, hits));

        ReverseReport {
            summary: ReverseSummary {
                total_shaders: shaders.len(),
                total_programs: programs.len(),
                resources_total: self.pkg.resources_total,
                resources_resolved: self.pkg.resources_resolved,
                ctab_parsed: self.pkg.ctab_parsed,
                top1_mapped,
                unmatched,
                programs_top1_mapped,
                programs_unmatched,
            },
            validation,
            shaders,
            programs,
        }
    }
}

fn build_report(
    effect: &Effect,
    package: &Package,
    top_k: usize,
    known_hits: Option<&[(usize, String, usize)]>,
) -> ReverseReport {
    let ranker = ShaderRanker::build(effect, package);
    let mut scratch = ranker.new_scratch();
    let shaders: Vec<ShaderReverseEntry> = (0..ranker.shader_count())
        .filter_map(|si| ranker.rank_shader(si, top_k, &mut scratch))
        .collect();
    ranker.finish(shaders, top_k, known_hits)
}
