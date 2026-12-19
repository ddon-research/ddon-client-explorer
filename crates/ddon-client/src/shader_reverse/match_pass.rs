//! Candidate ranking (`req_res ∪ best_variant`, per-stage VS/PS `CTAB`, `playout`/`desc`/SM3),
//! program aggregation, and Top-1/Top-3/MRR validation.

use super::features::{EffectIndex, PackageExtracted, ProgramExtracted};
use super::match_score::{
    IdfTables, VariantScratch, count_f64, desc_compatibility, is_sorted_subset,
    materialize_inferred_slots, playout_compatibility, select_best_variants, weighted_jaccard,
    weighted_jaccard_parts,
};
use super::{CandidateMatch, ProgramReverseEntry, ReverseValidation, ShaderReverseEntry};
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Copy)]
struct RankedMeta {
    pass_idx: usize,
    score: f64,
    strict_compatible: bool,
    res_overlap: usize,
    ctab_overlap: usize,
    playout_score: f64,
    desc_score: f64,
}

struct RankedRow {
    meta: RankedMeta,
    chosen_slots: Vec<(usize, usize, bool)>,
}

fn cmp_ranked_meta(a: RankedMeta, b: RankedMeta, eff: &EffectIndex) -> std::cmp::Ordering {
    b.score
        .total_cmp(&a.score)
        .then_with(|| {
            eff.passes[a.pass_idx]
                .technique
                .cmp(&eff.passes[b.pass_idx].technique)
        })
        .then_with(|| {
            eff.passes[a.pass_idx]
                .pass
                .cmp(&eff.passes[b.pass_idx].pass)
        })
        .then_with(|| a.pass_idx.cmp(&b.pass_idx))
}

fn insert_top_k(
    top: &mut Vec<RankedRow>,
    meta: RankedMeta,
    chosen_slots: &[(usize, usize, bool)],
    eff: &EffectIndex,
    top_k: usize,
) {
    if top.len() == top_k
        && let Some(last) = top.last()
        && cmp_ranked_meta(meta, last.meta, eff) != std::cmp::Ordering::Less
    {
        return;
    }
    let pos = top
        .binary_search_by(|row| cmp_ranked_meta(row.meta, meta, eff))
        .unwrap_or_else(|idx| idx);
    top.insert(
        pos,
        RankedRow {
            meta,
            chosen_slots: chosen_slots.to_vec(),
        },
    );
    top.truncate(top_k);
}

pub(super) fn score_shader_entry(
    shader_pos: usize,
    eff: &EffectIndex,
    pkg: &PackageExtracted,
    idf: &IdfTables,
    top_k: usize,
    scratch: &mut VariantScratch,
) -> Option<ShaderReverseEntry> {
    let sh = pkg.shaders.get(shader_pos)?;
    let idx_sh = idf.shaders.get(shader_pos)?;
    let candidates = rank_shader_candidates(sh, idx_sh, eff, idf, top_k, scratch);
    Some(ShaderReverseEntry {
        shader_index: sh.shader_index,
        desc: sh.desc,
        pvs: sh.pvs,
        pps: sh.pps,
        playout: sh.playout,
        playout_semantics: sh.playout_semantics.iter().cloned().collect(),
        resources: sh.resources.clone(),
        ctab_symbols: sh.ctab_set.iter().cloned().collect(),
        encode_target_hints: sh.encode_target_hints.clone(),
        candidates,
    })
}

fn score_candidate_row(
    pi: usize,
    eff: &EffectIndex,
    sh: &super::features::ShaderExtracted,
    idx_sh: &super::match_score::IndexedShader,
    idf: &IdfTables,
    strict_compatible: bool,
    scratch: &mut VariantScratch,
) -> RankedMeta {
    let pass = &eff.passes[pi];
    let idx_pass = &idf.passes[pi];
    let eff_summary = select_best_variants(idx_sh, pass, idx_pass, idf, scratch);
    let (eff_res_jacc, res_overlap) =
        weighted_jaccard(&idx_sh.res, &scratch.eff_res, &idf.res_weights);
    let (max_res_jacc, _) = weighted_jaccard(&idx_sh.res, &idx_pass.max_res, &idf.res_weights);
    let res_jacc = 0.20 * eff_res_jacc + 0.80 * max_res_jacc;

    let (vs_inter, vs_union, vs_overlap) =
        weighted_jaccard_parts(&idx_sh.vs_ctab, &scratch.eff_vs_ctab, &idf.vs_ctab_weights);
    let (ps_inter, ps_union, ps_overlap) =
        weighted_jaccard_parts(&idx_sh.ps_ctab, &scratch.eff_ps_ctab, &idf.ps_ctab_weights);
    let ctab_overlap = vs_overlap + ps_overlap;
    let ctab_union = vs_union + ps_union;
    let eff_ctab_jacc = if ctab_union > 0.0 {
        (vs_inter + ps_inter) / ctab_union
    } else {
        0.0
    };
    let (mvs_i, mvs_u, _) =
        weighted_jaccard_parts(&idx_sh.vs_ctab, &idx_pass.max_vs_ctab, &idf.vs_ctab_weights);
    let (mps_i, mps_u, _) =
        weighted_jaccard_parts(&idx_sh.ps_ctab, &idx_pass.max_ps_ctab, &idf.ps_ctab_weights);
    let max_ctab_jacc = if mvs_u + mps_u > 0.0 {
        (mvs_i + mps_i) / (mvs_u + mps_u)
    } else {
        0.0
    };
    let ctab_jacc = 0.20 * eff_ctab_jacc + 0.80 * max_ctab_jacc;

    let playout_score = playout_compatibility(sh, pass);
    let desc_score = desc_compatibility(sh, pass, eff_summary.tex_dims, eff_summary.can_discard);

    // Weighted blend: per-variant resources + stage-split CTAB + playout + desc/SM3.
    let score = 0.42 * res_jacc + 0.33 * ctab_jacc + 0.10 * playout_score + 0.15 * desc_score;
    RankedMeta {
        pass_idx: pi,
        score,
        strict_compatible,
        res_overlap,
        ctab_overlap,
        playout_score,
        desc_score,
    }
}

fn rank_shader_candidates(
    sh: &super::features::ShaderExtracted,
    idx_sh: &super::match_score::IndexedShader,
    eff: &EffectIndex,
    idf: &IdfTables,
    top_k: usize,
    scratch: &mut VariantScratch,
) -> Vec<CandidateMatch> {
    if top_k == 0 || eff.passes.is_empty() {
        return Vec::new();
    }
    let mut chosen = Vec::with_capacity(top_k.min(eff.passes.len()));

    // Pass 1: score only strict-compatible passes (zero-alloc stage & subset pre-filter).
    for (pi, (pass, idx_pass)) in eff.passes.iter().zip(&idf.passes).enumerate() {
        let stage_ok =
            sh.pvs.is_some() == pass.stages.has_vs && sh.pps.is_some() == pass.stages.has_ps;
        if !stage_ok || !is_sorted_subset(&idx_sh.non_injected_res, &idx_pass.max_res) {
            continue;
        }
        let meta = score_candidate_row(pi, eff, sh, idx_sh, idf, true, scratch);
        insert_top_k(&mut chosen, meta, &scratch.chosen_slots, eff, top_k);
    }

    // Pass 2: score soft passes only when zero strict passes matched.
    if chosen.is_empty() {
        for pi in 0..eff.passes.len() {
            let meta = score_candidate_row(pi, eff, sh, idx_sh, idf, false, scratch);
            insert_top_k(&mut chosen, meta, &scratch.chosen_slots, eff, top_k);
        }
    }

    chosen
        .into_iter()
        .map(|row| {
            let pass = &eff.passes[row.meta.pass_idx];
            let inferred_slots = materialize_inferred_slots(pass, &row.chosen_slots);
            CandidateMatch {
                technique: pass.technique.clone(),
                pass: pass.pass,
                score: row.meta.score,
                strict_compatible: row.meta.strict_compatible,
                resource_overlap: row.meta.res_overlap,
                ctab_overlap: row.meta.ctab_overlap,
                playout_score: row.meta.playout_score,
                desc_score: row.meta.desc_score,
                inferred_slots,
            }
        })
        .collect()
}

struct ProgramCtabIndex {
    ctab_id: HashMap<String, u32>,
    pass_vs_ctabs: Vec<Vec<u32>>,
    pass_ps_ctabs: Vec<Vec<u32>>,
    weights: Vec<f64>,
}

fn build_program_ctab_index(eff: &EffectIndex) -> ProgramCtabIndex {
    let mut ctab_id: HashMap<String, u32> = HashMap::new();
    let intern = |s: &str, map: &mut HashMap<String, u32>| -> u32 {
        if let Some(&id) = map.get(s) {
            return id;
        }
        let id = u32::try_from(map.len()).unwrap_or(u32::MAX);
        map.insert(s.to_owned(), id);
        id
    };
    let mut pass_vs_ctabs: Vec<Vec<u32>> = Vec::with_capacity(eff.passes.len());
    let mut pass_ps_ctabs: Vec<Vec<u32>> = Vec::with_capacity(eff.passes.len());
    for p in &eff.passes {
        let mut vs: Vec<u32> = p
            .max_vs_ctab
            .iter()
            .map(|s| intern(s, &mut ctab_id))
            .collect();
        vs.sort_unstable();
        pass_vs_ctabs.push(vs);
        let mut ps: Vec<u32> = p
            .max_ps_ctab
            .iter()
            .map(|s| intern(s, &mut ctab_id))
            .collect();
        ps.sort_unstable();
        pass_ps_ctabs.push(ps);
    }
    let mut df = vec![0usize; ctab_id.len()];
    for p in &eff.passes {
        for s in &p.max_ctab {
            if let Some(&id) = ctab_id.get(s)
                && let Some(slot) = df.get_mut(usize::try_from(id).unwrap_or(usize::MAX))
            {
                *slot += 1;
            }
        }
    }
    let n_passes = count_f64(eff.passes.len().max(1));
    let weights: Vec<f64> = df
        .into_iter()
        .map(|d| ((n_passes + 1.0) / (count_f64(d) + 1.0)).ln() + 1.0)
        .collect();
    ProgramCtabIndex {
        ctab_id,
        pass_vs_ctabs,
        pass_ps_ctabs,
        weights,
    }
}

pub(super) fn score_programs(
    eff: &EffectIndex,
    pkg: &PackageExtracted,
    shaders: &[ShaderReverseEntry],
    top_k: usize,
) -> Vec<ProgramReverseEntry> {
    let idx = build_program_ctab_index(eff);

    pkg.programs
        .iter()
        .enumerate()
        .map(|(pi, prog)| {
            let shader_indices = pkg.by_program.get(pi).cloned().unwrap_or_default();
            let mut hints: BTreeSet<String> = prog.encode_target_hints.iter().cloned().collect();
            let mut aggregated: BTreeMap<(String, usize), CandidateMatch> = BTreeMap::new();
            for &si in &shader_indices {
                if let Some(sh) = shaders.get(si) {
                    hints.extend(sh.encode_target_hints.iter().cloned());
                    for cand in &sh.candidates {
                        let key = (cand.technique.clone(), cand.pass);
                        aggregated
                            .entry(key)
                            .and_modify(|cur| {
                                if cand.score > cur.score {
                                    *cur = cand.clone();
                                }
                            })
                            .or_insert_with(|| cand.clone());
                    }
                }
            }
            let mut candidates: Vec<CandidateMatch> = aggregated.into_values().collect();
            if candidates.is_empty() && !prog.ctab_set.is_empty() && top_k > 0 {
                let stage_ctabs = if prog.stage == "vs" {
                    &idx.pass_vs_ctabs
                } else {
                    &idx.pass_ps_ctabs
                };
                candidates = fallback_program_candidates(
                    prog,
                    eff,
                    &idx.ctab_id,
                    stage_ctabs,
                    &idx.weights,
                    top_k,
                );
            } else {
                candidates.sort_by(|lhs, rhs| {
                    rhs.score
                        .total_cmp(&lhs.score)
                        .then_with(|| lhs.technique.cmp(&rhs.technique))
                        .then_with(|| lhs.pass.cmp(&rhs.pass))
                });
                candidates.truncate(top_k);
            }

            ProgramReverseEntry {
                program_index: prog.program_index,
                stage: prog.stage,
                ctab_parsed: prog.ctab_parsed,
                ctab_symbols: prog.ctab_symbols.clone(),
                encode_target_hints: hints.into_iter().collect(),
                shader_indices,
                candidates,
            }
        })
        .collect()
}

fn fallback_program_candidates(
    prog: &ProgramExtracted,
    eff: &EffectIndex,
    ctab_id: &HashMap<String, u32>,
    pass_ctabs: &[Vec<u32>],
    weights: &[f64],
    top_k: usize,
) -> Vec<CandidateMatch> {
    let mut prog_vec: Vec<u32> = prog
        .ctab_set
        .iter()
        .filter_map(|s| ctab_id.get(s).copied())
        .collect();
    prog_vec.sort_unstable();
    let mut scored: Vec<(usize, f64, usize)> = eff
        .passes
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            (prog.stage == "vs" && p.stages.has_vs) || (prog.stage == "ps" && p.stages.has_ps)
        })
        .map(|(idx, _)| {
            let (jacc, overlap) = weighted_jaccard(&prog_vec, &pass_ctabs[idx], weights);
            (idx, jacc, overlap)
        })
        .filter(|(_, jacc, _)| *jacc > 0.0)
        .collect();
    scored.sort_by(|lhs, rhs| rhs.1.total_cmp(&lhs.1));
    scored.truncate(top_k);
    scored
        .into_iter()
        .map(|(idx, score, overlap)| {
            let p = &eff.passes[idx];
            CandidateMatch {
                technique: p.technique.clone(),
                pass: p.pass,
                score,
                strict_compatible: false,
                resource_overlap: 0,
                ctab_overlap: overlap,
                playout_score: 0.0,
                desc_score: 0.0,
                inferred_slots: BTreeMap::new(),
            }
        })
        .collect()
}

pub(super) fn compute_validation(
    shaders: &[ShaderReverseEntry],
    known_hits: &[(usize, String, usize)],
) -> ReverseValidation {
    let unique_hits: BTreeSet<(usize, String, usize)> = known_hits.iter().cloned().collect();
    let by_shader: BTreeMap<usize, &ShaderReverseEntry> =
        shaders.iter().map(|s| (s.shader_index, s)).collect();
    let total = unique_hits.len();
    if total == 0 {
        return ReverseValidation::default();
    }
    let mut top1 = 0usize;
    let mut top3 = 0usize;
    let mut rr_sum = 0.0f64;

    for (shader_index, technique, pass) in unique_hits {
        let Some(entry) = by_shader.get(&shader_index) else {
            continue;
        };
        if let Some(rank0) = entry
            .candidates
            .iter()
            .position(|c| c.technique == technique && c.pass == pass)
        {
            let rank = rank0 + 1;
            if rank == 1 {
                top1 += 1;
            }
            if rank <= 3 {
                top3 += 1;
            }
            rr_sum += 1.0 / count_f64(rank);
        }
    }

    let total_f = count_f64(total);
    ReverseValidation {
        ground_truth_hits: total,
        top1_hits: top1,
        top3_hits: top3,
        top1_rate: count_f64(top1) / total_f,
        top3_rate: count_f64(top3) / total_f,
        mrr: rr_sum / total_f,
    }
}
