//! IDF-weighted Jaccard + `playout`/`desc` scoring, slot inference, program aggregation,
//! and Top-1/Top-3/MRR validation.

use super::features::{EffectIndex, PackageExtracted, PassFeatures, ShaderExtracted};
use super::{CandidateMatch, ProgramReverseEntry, ReverseValidation, ShaderReverseEntry};
use std::collections::{BTreeMap, BTreeSet, HashMap};

struct IndexedPass {
    res: Vec<u32>,
    ctab: Vec<u32>,
}

struct IndexedShader {
    res: Vec<u32>,
    non_injected_res: Vec<u32>,
    ctab: Vec<u32>,
}

fn count_f64(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

struct IdfTables {
    res_weights: Vec<f64>,
    ctab_weights: Vec<f64>,
    passes: Vec<IndexedPass>,
    shaders: Vec<IndexedShader>,
}

impl IdfTables {
    fn build(eff: &EffectIndex, pkg: &PackageExtracted) -> Self {
        let mut res_id: HashMap<usize, u32> = HashMap::new();
        let mut res_list: Vec<usize> = Vec::new();
        let mut ctab_id: HashMap<String, u32> = HashMap::new();

        let intern_res = |r: usize, map: &mut HashMap<usize, u32>, list: &mut Vec<usize>| -> u32 {
            if let Some(&id) = map.get(&r) {
                return id;
            }
            let id = u32::try_from(list.len()).unwrap_or(u32::MAX);
            map.insert(r, id);
            list.push(r);
            id
        };
        let intern_ctab = |s: &str, map: &mut HashMap<String, u32>| -> u32 {
            if let Some(&id) = map.get(s) {
                return id;
            }
            let id = u32::try_from(map.len()).unwrap_or(u32::MAX);
            map.insert(s.to_owned(), id);
            id
        };

        let mut passes = Vec::with_capacity(eff.passes.len());
        for p in &eff.passes {
            let mut res: Vec<u32> = p
                .max_res
                .iter()
                .map(|&r| intern_res(r, &mut res_id, &mut res_list))
                .collect();
            res.sort_unstable();
            let mut ctab: Vec<u32> = p
                .max_ctab
                .iter()
                .map(|s| intern_ctab(s, &mut ctab_id))
                .collect();
            ctab.sort_unstable();
            passes.push(IndexedPass { res, ctab });
        }

        let mut shaders = Vec::with_capacity(pkg.shaders.len());
        for s in &pkg.shaders {
            let mut res: Vec<u32> = s
                .res_set
                .iter()
                .map(|&r| intern_res(r, &mut res_id, &mut res_list))
                .collect();
            res.sort_unstable();
            let mut non_injected_res: Vec<u32> = s
                .res_set
                .iter()
                .filter(|r| !eff.injected_cbuffers.contains(r))
                .map(|&r| intern_res(r, &mut res_id, &mut res_list))
                .collect();
            non_injected_res.sort_unstable();
            let mut ctab: Vec<u32> = s
                .ctab_set
                .iter()
                .map(|sym| intern_ctab(sym, &mut ctab_id))
                .collect();
            ctab.sort_unstable();
            shaders.push(IndexedShader {
                res,
                non_injected_res,
                ctab,
            });
        }

        let (res_weights, ctab_weights) = compute_idf_weights(
            &passes,
            res_list.len(),
            ctab_id.len(),
            eff.passes.len().max(1),
        );

        Self {
            res_weights,
            ctab_weights,
            passes,
            shaders,
        }
    }
}

fn compute_idf_weights(
    passes: &[IndexedPass],
    res_len: usize,
    ctab_len: usize,
    total_passes: usize,
) -> (Vec<f64>, Vec<f64>) {
    let mut res_df = vec![0usize; res_len];
    let mut ctab_df = vec![0usize; ctab_len];
    for p in passes {
        for &r in &p.res {
            if let Some(slot) = res_df.get_mut(usize::try_from(r).unwrap_or(usize::MAX)) {
                *slot += 1;
            }
        }
        for &c in &p.ctab {
            if let Some(slot) = ctab_df.get_mut(usize::try_from(c).unwrap_or(usize::MAX)) {
                *slot += 1;
            }
        }
    }
    let n_passes = count_f64(total_passes);
    let to_weights = |df: Vec<usize>| -> Vec<f64> {
        df.into_iter()
            .map(|d| ((n_passes + 1.0) / (count_f64(d) + 1.0)).ln() + 1.0)
            .collect()
    };
    (to_weights(res_df), to_weights(ctab_df))
}

pub(super) fn score_shaders(
    eff: &EffectIndex,
    pkg: &PackageExtracted,
    top_k: usize,
) -> Vec<ShaderReverseEntry> {
    let idf = IdfTables::build(eff, pkg);
    pkg.shaders
        .iter()
        .enumerate()
        .map(|(si, sh)| {
            let candidates = rank_shader_candidates(sh, &idf.shaders[si], eff, &idf, top_k);
            ShaderReverseEntry {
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
            }
        })
        .collect()
}

fn rank_shader_candidates(
    sh: &ShaderExtracted,
    idx_sh: &IndexedShader,
    eff: &EffectIndex,
    idf: &IdfTables,
    top_k: usize,
) -> Vec<CandidateMatch> {
    if top_k == 0 || eff.passes.is_empty() {
        return Vec::new();
    }
    let mut strict = Vec::new();
    let mut soft = Vec::new();

    for (pi, (pass, idx_pass)) in eff.passes.iter().zip(&idf.passes).enumerate() {
        let (res_jacc, res_overlap, _) =
            weighted_jaccard(&idx_sh.res, &idx_pass.res, &idf.res_weights);
        let res_contained = is_sorted_subset(&idx_sh.non_injected_res, &idx_pass.res);
        let (ctab_jacc, ctab_overlap, _) =
            weighted_jaccard(&idx_sh.ctab, &idx_pass.ctab, &idf.ctab_weights);
        let playout_score = playout_compatibility(sh, pass);
        let desc_score = desc_compatibility(sh, pass);
        let stage_ok =
            sh.pvs.is_some() == pass.stages.has_vs && sh.pps.is_some() == pass.stages.has_ps;

        // Weighted blend emphasizing resources + CTAB + stage/playout/desc compatibility.
        let score = 0.45 * res_jacc + 0.35 * ctab_jacc + 0.10 * playout_score + 0.10 * desc_score;
        let strict_compatible = res_contained && stage_ok;
        let row = (
            pi,
            score,
            strict_compatible,
            res_overlap,
            ctab_overlap,
            playout_score,
            desc_score,
        );
        if strict_compatible {
            strict.push(row);
        } else {
            soft.push(row);
        }
    }

    let mut chosen = if strict.is_empty() { soft } else { strict };
    chosen.sort_by(|a, b| {
        b.1.total_cmp(&a.1)
            .then_with(|| eff.passes[a.0].technique.cmp(&eff.passes[b.0].technique))
            .then_with(|| eff.passes[a.0].pass.cmp(&eff.passes[b.0].pass))
    });
    chosen.truncate(top_k);

    chosen
        .into_iter()
        .map(
            |(
                pi,
                score,
                strict_compatible,
                res_overlap,
                ctab_overlap,
                playout_score,
                desc_score,
            )| {
                let pass = &eff.passes[pi];
                let inferred_slots = infer_pass_slots(sh, pass);
                CandidateMatch {
                    technique: pass.technique.clone(),
                    pass: pass.pass,
                    score,
                    strict_compatible,
                    resource_overlap: res_overlap,
                    ctab_overlap,
                    playout_score,
                    desc_score,
                    inferred_slots,
                }
            },
        )
        .collect()
}

fn weighted_jaccard(lhs: &[u32], rhs: &[u32], weights: &[f64]) -> (f64, usize, bool) {
    if lhs.is_empty() && rhs.is_empty() {
        return (0.0, 0, true);
    }
    let mut idx_l = 0usize;
    let mut idx_r = 0usize;
    let mut inter_w = 0.0f64;
    let mut union_w = 0.0f64;
    let mut inter_count = 0usize;
    let mut lhs_missing = false;

    let weight_of = |id: u32| -> f64 {
        usize::try_from(id)
            .ok()
            .and_then(|idx| weights.get(idx).copied())
            .unwrap_or(1.0)
    };

    while idx_l < lhs.len() && idx_r < rhs.len() {
        match lhs[idx_l].cmp(&rhs[idx_r]) {
            std::cmp::Ordering::Equal => {
                let weight = weight_of(lhs[idx_l]);
                inter_w += weight;
                union_w += weight;
                inter_count += 1;
                idx_l += 1;
                idx_r += 1;
            }
            std::cmp::Ordering::Less => {
                union_w += weight_of(lhs[idx_l]);
                lhs_missing = true;
                idx_l += 1;
            }
            std::cmp::Ordering::Greater => {
                union_w += weight_of(rhs[idx_r]);
                idx_r += 1;
            }
        }
    }
    while idx_l < lhs.len() {
        union_w += weight_of(lhs[idx_l]);
        lhs_missing = true;
        idx_l += 1;
    }
    while idx_r < rhs.len() {
        union_w += weight_of(rhs[idx_r]);
        idx_r += 1;
    }
    let jacc = if union_w > 0.0 {
        inter_w / union_w
    } else {
        0.0
    };
    (jacc, inter_count, !lhs_missing)
}

fn is_sorted_subset(needle: &[u32], haystack: &[u32]) -> bool {
    let mut i = 0usize;
    let mut j = 0usize;
    while i < needle.len() && j < haystack.len() {
        match needle[i].cmp(&haystack[j]) {
            std::cmp::Ordering::Less => return false,
            std::cmp::Ordering::Equal => {
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Greater => {
                j += 1;
            }
        }
    }
    i == needle.len()
}

fn playout_compatibility(sh: &ShaderExtracted, pass: &PassFeatures) -> f64 {
    if pass.vs_semantics.is_empty() && sh.playout_semantics.is_empty() {
        return 1.0;
    }
    if pass.vs_semantics.is_empty() || sh.playout_semantics.is_empty() {
        return 0.5;
    }
    let covered = pass
        .vs_semantics
        .iter()
        .filter(|sem| sh.playout_semantics.contains(*sem))
        .count();
    count_f64(covered) / count_f64(pass.vs_semantics.len())
}

fn desc_compatibility(sh: &ShaderExtracted, pass: &PassFeatures) -> f64 {
    let mut pts = 0.0f64;
    let mut total = 0.0f64;

    total += 1.0;
    if (sh.pvs.is_some() == pass.stages.has_vs) && (sh.pps.is_some() == pass.stages.has_ps) {
        pts += 1.0;
    }

    total += 1.0;
    if sh.desc.depth_out == pass.ps_depth_out {
        pts += 1.0;
    }

    if sh.desc.discard {
        total += 1.0;
        if pass.ps_can_discard {
            pts += 1.0;
        }
    }

    if let Some(expected_colors) = pass.ps_color_outs {
        total += 1.0;
        if sh.desc.color_outs >= expected_colors {
            if (sh.desc.color_outs > 1) == (expected_colors > 1) {
                pts += 1.0;
            } else if sh.desc.color_outs > 1 && expected_colors == 1 {
                pts += 0.3;
            }
        }
    }

    if total > 0.0 { pts / total } else { 1.0 }
}

fn infer_pass_slots(sh: &ShaderExtracted, pass: &PassFeatures) -> BTreeMap<String, String> {
    let mut inferred = BTreeMap::new();
    for hint in &pass.slot_hints {
        let Some(default_var) = hint.variants.first() else {
            continue;
        };
        let mut best_idx = 0usize;
        let mut best_score = 0usize;
        let mut tie = false;

        for (vi, var) in hint.variants.iter().enumerate() {
            let res_hits = var
                .resources
                .iter()
                .filter(|r| !pass.req_res.contains(*r) && sh.res_set.contains(*r))
                .count();
            let ctab_hits = var
                .ctab
                .iter()
                .filter(|c| !pass.req_ctab.contains(*c) && sh.ctab_set.contains(*c))
                .count();
            let score = res_hits * 2 + ctab_hits;
            if score > best_score {
                best_score = score;
                best_idx = vi;
                tie = false;
            } else if score == best_score && score > 0 {
                tie = true;
            }
        }

        if best_score > 0 && !tie && hint.variants[best_idx].name != default_var.name {
            inferred.insert(hint.slot_name.clone(), hint.variants[best_idx].name.clone());
        }
    }
    inferred
}

pub(super) fn score_programs(
    eff: &EffectIndex,
    pkg: &PackageExtracted,
    shaders: &[ShaderReverseEntry],
    top_k: usize,
) -> Vec<ProgramReverseEntry> {
    let mut ctab_id: HashMap<String, u32> = HashMap::new();
    let intern = |s: &str, map: &mut HashMap<String, u32>| -> u32 {
        if let Some(&id) = map.get(s) {
            return id;
        }
        let id = u32::try_from(map.len()).unwrap_or(u32::MAX);
        map.insert(s.to_owned(), id);
        id
    };
    let mut pass_ctabs: Vec<Vec<u32>> = Vec::with_capacity(eff.passes.len());
    for p in &eff.passes {
        let mut v: Vec<u32> = p.max_ctab.iter().map(|s| intern(s, &mut ctab_id)).collect();
        v.sort_unstable();
        pass_ctabs.push(v);
    }
    let mut df = vec![0usize; ctab_id.len()];
    for v in &pass_ctabs {
        for &id in v {
            if let Some(slot) = df.get_mut(usize::try_from(id).unwrap_or(usize::MAX)) {
                *slot += 1;
            }
        }
    }
    let n_passes = count_f64(eff.passes.len().max(1));
    let weights: Vec<f64> = df
        .into_iter()
        .map(|d| ((n_passes + 1.0) / (count_f64(d) + 1.0)).ln() + 1.0)
        .collect();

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
                candidates =
                    fallback_program_candidates(prog, eff, &ctab_id, &pass_ctabs, &weights, top_k);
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
    prog: &super::features::ProgramExtracted,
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
            let (jacc, overlap, _) = weighted_jaccard(&prog_vec, &pass_ctabs[idx], weights);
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
