//! `shader solve`: unifies `shader_enum`, optional `shader_reach`, and per-shader inverse
//! constraint solving (`ddon_client::shader_solve`) into a cryptographically verified
//! `solved.json` report.

use super::source::TierArg;
use super::{open_client_index, programs_of, read_package};
use crate::inputs;
use crate::{Context, Failure};
use clap::Args;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::Shader;
use ddon_client::shader_enum::{EnumConfig, FilterMode, enumerate_package};
use ddon_client::shader_reach::reach_package;
use ddon_client::shader_solve::{
    SolveConfig, SolveReport, SolveSummary, SolvedHit, Solver, UnsolvedShader,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The arguments of `shader solve`.
#[derive(Args, Debug)]
pub(super) struct SolveArgs {
    /// The `.spkg` shader package file.
    package: PathBuf,
    /// The effect file (`.mfx`).
    #[arg(long)]
    effect: PathBuf,
    /// The output folder where `solved.json` is written.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// The layout the effect file and package are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// Optional `shader_enum` tier(s) to seed `solved.json` before per-shader inversion.
    #[arg(long, value_enum)]
    tier: Vec<TierArg>,
    #[command(flatten)]
    client: crate::ClientFlag,
    /// Maximum candidate suffixes tested per shader across all passes.
    #[arg(long, default_value_t = 250_000)]
    budget: u64,
    /// Number of top-ranked `(technique, pass)` candidates from `shader_reverse` to try per shader.
    #[arg(long, default_value_t = 12)]
    top_k: usize,
    /// Maximum number of active texture slots expanded per leaf.
    #[arg(long, default_value_t = 12)]
    max_tex: usize,
}

pub(super) fn run(
    args: &SolveArgs,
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

    let mut seeded_hits: Vec<SolvedHit> = Vec::new();
    let mut pre_solved_ids: BTreeSet<u64> = BTreeSet::new();

    for &tier in &args.tier {
        let config = EnumConfig {
            mode: FilterMode::PlayoutBloom,
            tier: Some(tier.into()),
            techniques: Vec::new(),
            passes: None,
        };
        let enum_report = enumerate_package(effect, package, &config)
            .map_err(|e| Failure::Refused(e.to_string()))?;
        for hit in enum_report.hits {
            if !pre_solved_ids.insert(hit.request_id) {
                continue;
            }
            seeded_hits.push(SolvedHit {
                request_id: hit.request_id,
                shader_index: hit.shader_index,
                technique: hit.technique,
                pass: hit.pass,
                layouts: hit.layouts,
                encode_targets: hit.encode_targets,
                fn_choices: hit.fn_choices,
                tex_choices: hit.tex_choices,
                source: "enum".to_owned(),
            });
        }
    }

    if let Some(client_arg) = args.client.as_ref() {
        let (_, cipher, source, index) = open_client_index(client_arg.as_ref(), context)?;
        let reach = reach_package(effect, package, &index, &source, &cipher)
            .map_err(|e| Failure::Refused(e.to_string()))?;
        for hit in reach.hits {
            if !pre_solved_ids.insert(hit.request_id) {
                continue;
            }
            let fn_choices = resolve_reach_fn_choices(effect, &hit).map_err(|detail| {
                Failure::Refused(format!("{}:{}: {detail}", hit.technique, hit.pass))
            })?;
            seeded_hits.push(SolvedHit {
                request_id: hit.request_id,
                shader_index: hit.shader_index,
                technique: hit.technique,
                pass: hit.pass,
                layouts: hit.layouts,
                encode_targets: hit.encode_targets,
                fn_choices,
                tex_choices: hit.tex_choices,
                source: "reach".to_owned(),
            });
        }
    }

    let config = SolveConfig {
        max_candidates_per_shader: args.budget,
        top_k_passes: args.top_k,
        max_texture_slots: args.max_tex,
        pre_solved_ids,
    };
    let solver = Solver::build(effect, package, config);
    let outcomes: Vec<_> = (0..solver.shader_count())
        .into_par_iter()
        .map_init(
            || solver.new_scratch(),
            |scratch, si| solver.solve_shader(si, scratch),
        )
        .collect();
    let mut report = solver.finish(outcomes);
    merge_seeded_hits(&mut report, seeded_hits);

    let doc = SolveReportDoc::from(&report);
    let json = serde_json::to_vec_pretty(&doc).map_err(|e| Failure::Output(e.into()))?;
    let json_path = args.out.join("solved.json");
    inputs::write(&json_path, &json).map_err(Failure::Output)?;
    write_summary(out, &report, &json_path)
}

/// Reads a `solved.json` file written by `shader solve`.
pub(super) fn read_solved(path: &Path) -> Result<SolveReport, Failure> {
    let bytes = std::fs::read(path).map_err(Failure::Input)?;
    let doc: SolveReportDoc = serde_json::from_slice(&bytes)
        .map_err(|e| Failure::Refused(format!("{}: {e}", path.display())))?;
    Ok(doc.into())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SolvedHitDoc {
    request_id: u64,
    shader_index: usize,
    technique: String,
    pass: usize,
    layouts: [u32; 4],
    encode_targets: u32,
    fn_choices: Vec<(usize, u32)>,
    tex_choices: Vec<(usize, u32)>,
    source: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct UnsolvedShaderDoc {
    shader_index: usize,
    remaining_requests: Vec<u64>,
    candidates_tested: u64,
    top_candidate: Option<String>,
    bound_textures: usize,
    blocking_reason: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SolveSummaryDoc {
    total_requests: usize,
    proven_requests: usize,
    total_shaders: usize,
    fully_proven_shaders: usize,
    partially_proven_shaders: usize,
    total_vertex: usize,
    proven_vertex: usize,
    total_pixel: usize,
    proven_pixel: usize,
    candidates_tested: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SolveReportDoc {
    summary: SolveSummaryDoc,
    by_technique: BTreeMap<String, usize>,
    hits: Vec<SolvedHitDoc>,
    residuals: Vec<UnsolvedShaderDoc>,
}

impl From<&SolveReport> for SolveReportDoc {
    fn from(report: &SolveReport) -> Self {
        let s = report.summary;
        Self {
            summary: SolveSummaryDoc {
                total_requests: s.total_requests,
                proven_requests: s.proven_requests,
                total_shaders: s.total_shaders,
                fully_proven_shaders: s.fully_proven_shaders,
                partially_proven_shaders: s.partially_proven_shaders,
                total_vertex: s.total_vertex,
                proven_vertex: s.proven_vertex,
                total_pixel: s.total_pixel,
                proven_pixel: s.proven_pixel,
                candidates_tested: s.candidates_tested,
            },
            by_technique: report.by_technique.clone(),
            hits: report
                .hits
                .iter()
                .map(|h| SolvedHitDoc {
                    request_id: h.request_id,
                    shader_index: h.shader_index,
                    technique: h.technique.clone(),
                    pass: h.pass,
                    layouts: h.layouts,
                    encode_targets: h.encode_targets,
                    fn_choices: h.fn_choices.clone(),
                    tex_choices: h.tex_choices.clone(),
                    source: h.source.clone(),
                })
                .collect(),
            residuals: report
                .residuals
                .iter()
                .map(|r| UnsolvedShaderDoc {
                    shader_index: r.shader_index,
                    remaining_requests: r.remaining_requests.clone(),
                    candidates_tested: r.candidates_tested,
                    top_candidate: r.top_candidate.clone(),
                    bound_textures: r.bound_textures,
                    blocking_reason: r.blocking_reason.clone(),
                })
                .collect(),
        }
    }
}

impl From<SolveReportDoc> for SolveReport {
    fn from(doc: SolveReportDoc) -> Self {
        let s = doc.summary;
        Self {
            summary: SolveSummary {
                total_requests: s.total_requests,
                proven_requests: s.proven_requests,
                total_shaders: s.total_shaders,
                fully_proven_shaders: s.fully_proven_shaders,
                partially_proven_shaders: s.partially_proven_shaders,
                total_vertex: s.total_vertex,
                proven_vertex: s.proven_vertex,
                total_pixel: s.total_pixel,
                proven_pixel: s.proven_pixel,
                candidates_tested: s.candidates_tested,
            },
            by_technique: doc.by_technique,
            hits: doc
                .hits
                .into_iter()
                .map(|h| SolvedHit {
                    request_id: h.request_id,
                    shader_index: h.shader_index,
                    technique: h.technique,
                    pass: h.pass,
                    layouts: h.layouts,
                    encode_targets: h.encode_targets,
                    fn_choices: h.fn_choices,
                    tex_choices: h.tex_choices,
                    source: h.source,
                })
                .collect(),
            residuals: doc
                .residuals
                .into_iter()
                .map(|r| UnsolvedShader {
                    shader_index: r.shader_index,
                    remaining_requests: r.remaining_requests,
                    candidates_tested: r.candidates_tested,
                    top_candidate: r.top_candidate,
                    bound_textures: r.bound_textures,
                    blocking_reason: r.blocking_reason,
                })
                .collect(),
        }
    }
}

/// Rebuilds a [`ddon_client::shader_reach::MaterialHit`]'s complete non-default function-slot
/// assignments, verifying `request_words` + `shader_id == hit.request_id` across both
/// `function_slots -> draw.apply` and `draw.apply -> function_slots` precedences.
pub(super) fn resolve_reach_fn_choices(
    effect: &ddon_client::shader::Effect,
    hit: &ddon_client::shader_reach::MaterialHit,
) -> Result<Vec<(usize, u32)>, String> {
    use ddon_client::shader::{FUNCTION, HANDLE_ID_SHIFT, TECHNIQUE, object_id};
    use ddon_client::shader_package::key::{RequestHead, States, request_words, shader_id};

    let defaults = States::defaults(effect);
    let head = RequestHead {
        layouts: hit.layouts,
        encode_targets: hit.encode_targets,
    };
    let pass = effect
        .objects
        .iter()
        .enumerate()
        .find_map(|(i, obj)| {
            let obj = obj.as_ref()?;
            (obj.kind == TECHNIQUE && effect.name_of(i) == hit.technique).then_some(obj)
        })
        .and_then(|obj| obj.passes().ok())
        .and_then(|passes| passes.get(hit.pass).copied());

    let apply_named = |states: &mut States| -> Result<(), String> {
        for (slot_name, fn_name) in &hit.function_slots {
            let slot_h = object_id(slot_name.as_bytes()) << HANDLE_ID_SHIFT;
            let fn_h = object_id(fn_name.as_bytes()) << HANDLE_ID_SHIFT;
            states
                .set_function(effect, slot_h, fn_h)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    };
    let apply_tex = |states: &mut States| {
        for &(slot, word) in &hit.tex_choices {
            let _ = states.set(slot, word);
        }
    };
    let build = |draw_first: bool| -> Result<(States, bool), String> {
        let mut states = defaults.clone();
        if draw_first {
            hit.draw
                .apply(effect, &mut states)
                .map_err(|e| e.to_string())?;
            apply_named(&mut states)?;
        } else {
            apply_named(&mut states)?;
            hit.draw
                .apply(effect, &mut states)
                .map_err(|e| e.to_string())?;
        }
        apply_tex(&mut states);
        let matched = pass
            .as_ref()
            .and_then(|p| request_words(effect, p, &states, &head).ok())
            .is_some_and(|w| shader_id(&w) == hit.request_id);
        Ok((states, matched))
    };

    let (states_a, matched_a) = build(false)?;
    let chosen = if matched_a {
        states_a
    } else {
        let (states_b, matched_b) = build(true)?;
        if matched_b { states_b } else { states_a }
    };

    let mut out = Vec::new();
    for (slot, obj) in effect.objects.iter().enumerate() {
        if obj.as_ref().is_some_and(|o| o.kind == FUNCTION)
            && let (Ok(crc), Ok(def)) = (chosen.crc(slot), defaults.crc(slot))
            && crc != def
        {
            out.push((slot, crc));
        }
    }
    Ok(out)
}

fn merge_seeded_hits(report: &mut SolveReport, seeded: Vec<SolvedHit>) {
    if seeded.is_empty() {
        return;
    }
    report.hits.extend(seeded);
    report.hits.sort_by_key(|h| (h.request_id, h.shader_index));
    report.hits.dedup_by_key(|h| (h.request_id, h.shader_index));
    let mut by_tech_ids: std::collections::BTreeMap<String, BTreeSet<u64>> =
        std::collections::BTreeMap::new();
    for hit in &report.hits {
        by_tech_ids
            .entry(hit.technique.clone())
            .or_default()
            .insert(hit.request_id);
    }
    report.by_technique = by_tech_ids.into_iter().map(|(k, v)| (k, v.len())).collect();
}

fn write_summary(
    out: &mut impl Write,
    report: &SolveReport,
    json_path: &Path,
) -> Result<(), Failure> {
    let s = &report.summary;
    writeln!(
        out,
        "requests: {} / {} proven; shaders: {} full, {} partial of {}; vs: {} / {}; ps: {} / {}; tested: {}; residuals: {}",
        s.proven_requests,
        s.total_requests,
        s.fully_proven_shaders,
        s.partially_proven_shaders,
        s.total_shaders,
        s.proven_vertex,
        s.total_vertex,
        s.proven_pixel,
        s.total_pixel,
        s.candidates_tested,
        report.residuals.len(),
    )
    .map_err(Failure::Output)?;
    writeln!(out, "wrote {}", json_path.display()).map_err(Failure::Output)
}
