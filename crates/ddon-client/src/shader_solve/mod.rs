//! Per-shader inverse constraint solver mapping compiled `.spkg` `SHADER` records and
//! `request_id`s back to their exact `.mfx` `(technique, pass, fn_choices, tex_choices,
//! encode_targets)` inputs.
//!
//! Unlike forward enumeration over an entire technique, `shader_solve` works backward from each
//! `SHADER`'s own `playout`, `SHADER::resources`, `CTAB`, `SHADER::desc`, and decoded SM3
//! instructions:
//!
//! 1. `playout` fixes the request head's input-layout words.
//! 2. `SHADER::resources` restricts active texture slots and prunes incompatible function-slot
//!    branches.
//! 3. SM3 instruction patterns prioritize `encode_targets` and per-sampler `texture_crc` modes.
//! 4. GF(2) CRC-32 and inline FNV-1 test candidates strictly against that `SHADER`'s own
//!    `request_id`s, and every match is confirmed via [`ddon_schema::shader_package::key::request_words`]
//!    and [`ddon_schema::shader_package::key::shader_id`].

mod constraints;
mod search;
mod sm3_fingerprint;

use crate::shader::Effect;
use crate::shader_package::Package;
use crate::shader_reverse::ShaderRanker;
use constraints::EffectGraph;
use search::{ShaderInputs, build_shader_targets, solve_one_shader};
use sm3_fingerprint::{PackageFingerprints, fingerprint_package};
use std::collections::{BTreeMap, BTreeSet};

/// Configuration for [`solve_package`] and [`Solver`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolveConfig {
    /// Maximum candidate suffixes tested per shader across all passes.
    pub max_candidates_per_shader: u64,
    /// Number of top-ranked `(technique, pass)` candidates from `shader_reverse` to try first.
    pub top_k_passes: usize,
    /// Maximum number of active texture slots permitted in one leaf's product search.
    pub max_texture_slots: usize,
    /// Request IDs already proved externally (for example by `shader_enum` or `shader_reach`).
    pub pre_solved_ids: BTreeSet<u64>,
}

impl Default for SolveConfig {
    fn default() -> Self {
        Self {
            max_candidates_per_shader: 250_000,
            top_k_passes: 12,
            max_texture_slots: 12,
            pre_solved_ids: BTreeSet::new(),
        }
    }
}

/// One cryptographically verified `(request_id -> .mfx inputs)` mapping.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolvedHit {
    /// Matched 64-bit request ID in `Package::tables`.
    pub request_id: u64,
    /// Index of the matched `SHADER` in `Package::shaders`.
    pub shader_index: usize,
    /// Technique name from the effect file.
    pub technique: String,
    /// Zero-based pass index within the technique.
    pub pass: usize,
    /// Input-layout handles from `Package::inputs[shader.playout]`.
    pub layouts: [u32; 4],
    /// `encode_targets` value in the request head.
    pub encode_targets: u32,
    /// Non-default function-slot assignments `(object_index, state_crc)`.
    pub fn_choices: Vec<(usize, u32)>,
    /// Active texture-slot assignments `(object_index, state_word)`.
    pub tex_choices: Vec<(usize, u32)>,
    /// Source that proved this entry (`"enum"`, `"reach"`, or `"solve"`).
    pub source: String,
}

/// Residual diagnostic for one shader with one or more still-unsolved `request_id`s.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsolvedShader {
    /// Index in `Package::shaders`.
    pub shader_index: usize,
    /// Remaining unsolved `request_id`s referencing this shader.
    pub remaining_requests: Vec<u64>,
    /// Number of candidate suffixes tested within the budget.
    pub candidates_tested: u64,
    /// Top reverse-map `(technique, pass)` candidate, if any.
    pub top_candidate: Option<String>,
    /// Number of `.mfx` texture objects present in `SHADER::resources`.
    pub bound_textures: usize,
    /// Primary reason the shader stayed unsolved.
    pub blocking_reason: String,
}

/// Aggregate summary counts for [`SolveReport`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SolveSummary {
    /// Distinct valid non-zero request IDs in `Package::tables`.
    pub total_requests: usize,
    /// Distinct request IDs with a verified mapping.
    pub proven_requests: usize,
    /// Total `SHADER` records in `Package::shaders`.
    pub total_shaders: usize,
    /// Distinct `SHADER` records with every referencing request ID proved.
    pub fully_proven_shaders: usize,
    /// Distinct `SHADER` records with at least one proved request ID.
    pub partially_proven_shaders: usize,
    /// Total vertex programs in `Package::vertex`.
    pub total_vertex: usize,
    /// Distinct vertex programs referenced by at least one proved shader.
    pub proven_vertex: usize,
    /// Total pixel programs in `Package::pixel`.
    pub total_pixel: usize,
    /// Distinct pixel programs referenced by at least one proved shader.
    pub proven_pixel: usize,
    /// Total candidate suffixes evaluated across all shaders.
    pub candidates_tested: u64,
}

/// Full result of running [`solve_package`] or [`Solver::finish`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolveReport {
    /// Aggregate coverage counts.
    pub summary: SolveSummary,
    /// Per-technique count of distinct proved request IDs.
    pub by_technique: BTreeMap<String, usize>,
    /// Cryptographically verified mappings, sorted by `(request_id, shader_index)`.
    pub hits: Vec<SolvedHit>,
    /// Diagnostics for shaders with remaining unsolved request IDs.
    pub residuals: Vec<UnsolvedShader>,
}

/// Outcome of solving a single shader record.
pub struct ShaderSolveOutcome {
    /// Newly proved hits for this shader.
    pub hits: Vec<SolvedHit>,
    /// Residual diagnostic when one or more request IDs remained unsolved.
    pub residual: Option<UnsolvedShader>,
    /// Number of candidate suffixes tested for this shader.
    pub candidates_tested: u64,
}

/// Reusable per-worker scratch buffers for [`Solver::solve_shader`].
#[derive(Default)]
pub struct SolverScratch {
    rank: crate::shader_reverse::ShaderRankScratch,
    search: search::SearchScratch,
}

/// Pre-indexed effect, package, fingerprints, and target lookup ready for sequential or parallel
/// per-shader solving.
pub struct Solver<'a> {
    graph: EffectGraph,
    ranker: ShaderRanker,
    fps: PackageFingerprints,
    targets: Vec<search::ShaderTarget>,
    inputs: ShaderInputs<'a>,
    config: SolveConfig,
}

impl<'a> Solver<'a> {
    /// Builds all read-only indices once for `effect` and `package`.
    pub fn build(effect: &'a Effect, package: &'a Package, config: SolveConfig) -> Self {
        let graph = EffectGraph::build(effect);
        let ranker = ShaderRanker::build(effect, package);
        let fps = fingerprint_package(package);
        let targets = build_shader_targets(package, &config.pre_solved_ids);
        let inputs = ShaderInputs::new(effect, package);
        Self {
            graph,
            ranker,
            fps,
            targets,
            inputs,
            config,
        }
    }

    /// Number of `SHADER` records to process (`0..self.shader_count()`).
    pub fn shader_count(&self) -> usize {
        self.targets.len()
    }

    /// Allocates reusable scratch storage for one worker.
    pub fn new_scratch(&self) -> SolverScratch {
        SolverScratch {
            rank: self.ranker.new_scratch(),
            search: search::SearchScratch::default(),
        }
    }

    /// Solves one `SHADER` record at `shader_index`, reusing `scratch`.
    pub fn solve_shader(
        &self,
        shader_index: usize,
        scratch: &mut SolverScratch,
    ) -> ShaderSolveOutcome {
        let Some(target) = self.targets.get(shader_index) else {
            return ShaderSolveOutcome {
                hits: Vec::new(),
                residual: None,
                candidates_tested: 0,
            };
        };
        if target.requests.is_empty() {
            return ShaderSolveOutcome {
                hits: Vec::new(),
                residual: None,
                candidates_tested: 0,
            };
        }
        let ranked =
            self.ranker
                .rank_shader(shader_index, self.config.top_k_passes, &mut scratch.rank);
        solve_one_shader(
            &self.inputs,
            &self.graph,
            &self.fps,
            target,
            ranked.as_ref(),
            &self.config,
            &mut scratch.search,
        )
    }

    /// Aggregates per-shader outcomes into a deterministic [`SolveReport`].
    pub fn finish(self, outcomes: Vec<ShaderSolveOutcome>) -> SolveReport {
        let mut hits: Vec<SolvedHit> = Vec::new();
        let mut residuals: Vec<UnsolvedShader> = Vec::new();
        let mut candidates_tested = 0u64;
        for out in outcomes {
            hits.extend(out.hits);
            if let Some(res) = out.residual {
                residuals.push(res);
            }
            candidates_tested += out.candidates_tested;
        }
        hits.sort_by_key(|h| (h.request_id, h.shader_index));
        hits.dedup_by_key(|h| (h.request_id, h.shader_index));
        residuals.sort_by_key(|r| r.shader_index);

        let mut by_tech_ids: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
        let mut proven_requests: BTreeSet<u64> = self.config.pre_solved_ids.clone();
        let mut proven_by_shader: BTreeMap<usize, BTreeSet<u64>> = BTreeMap::new();
        for hit in &hits {
            proven_requests.insert(hit.request_id);
            proven_by_shader
                .entry(hit.shader_index)
                .or_default()
                .insert(hit.request_id);
            by_tech_ids
                .entry(hit.technique.clone())
                .or_default()
                .insert(hit.request_id);
        }

        let mut total_requests = 0usize;
        let mut fully_proven_shaders = 0usize;
        let mut partially_proven_shaders = 0usize;
        let mut proven_vertex = BTreeSet::new();
        let mut proven_pixel = BTreeSet::new();
        for target in &self.targets {
            total_requests += target.total_request_count;
            let got_pre = target
                .total_request_count
                .saturating_sub(target.requests.len());
            let got_new = proven_by_shader
                .get(&target.shader_index)
                .map_or(0, BTreeSet::len);
            let got = got_pre + got_new;
            if got > 0 {
                partially_proven_shaders += 1;
                if let Some(vs) = target.pvs {
                    proven_vertex.insert(vs);
                }
                if let Some(ps) = target.pps {
                    proven_pixel.insert(ps);
                }
            }
            if target.total_request_count > 0 && got >= target.total_request_count {
                fully_proven_shaders += 1;
            }
        }

        let by_technique = by_tech_ids.into_iter().map(|(k, v)| (k, v.len())).collect();

        SolveReport {
            summary: SolveSummary {
                total_requests,
                proven_requests: proven_requests.len(),
                total_shaders: self.targets.len(),
                fully_proven_shaders,
                partially_proven_shaders,
                total_vertex: self.inputs.vertex_count,
                proven_vertex: proven_vertex.len(),
                total_pixel: self.inputs.pixel_count,
                proven_pixel: proven_pixel.len(),
                candidates_tested,
            },
            by_technique,
            hits,
            residuals,
        }
    }
}

/// Solves all unproved `SHADER` records in `package` against `effect` sequentially using
/// `config`.
pub fn solve_package(effect: &Effect, package: &Package, config: &SolveConfig) -> SolveReport {
    let solver = Solver::build(effect, package, config.clone());
    let mut scratch = solver.new_scratch();
    let outcomes: Vec<ShaderSolveOutcome> = (0..solver.shader_count())
        .map(|si| solver.solve_shader(si, &mut scratch))
        .collect();
    solver.finish(outcomes)
}
