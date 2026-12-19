//! IDF table construction, per-slot best-variant selection, weighted Jaccard, and
//! `playout` / `SHADER::desc` / SM3 / `encode_target_hints` compatibility scoring.

use super::features::{EffectIndex, PackageExtracted, PassFeatures, ShaderExtracted};
use super::features_stage::TextureDims;
use std::collections::{BTreeMap, HashMap};

pub(super) struct IndexedVariant {
    extra_res: Vec<u32>,
    extra_non_injected_res: Vec<u32>,
    extra_vs_ctab: Vec<u32>,
    extra_ps_ctab: Vec<u32>,
    tex_dims: TextureDims,
    can_discard: bool,
    nested_slots: Vec<usize>,
}

pub(super) struct IndexedSlot {
    variants: Vec<IndexedVariant>,
}

pub(super) struct IndexedPass {
    pub(super) req_res: Vec<u32>,
    pub(super) max_res: Vec<u32>,
    pub(super) req_vs_ctab: Vec<u32>,
    pub(super) max_vs_ctab: Vec<u32>,
    pub(super) req_ps_ctab: Vec<u32>,
    pub(super) max_ps_ctab: Vec<u32>,
    pub(super) slots: Vec<IndexedSlot>,
}

pub(super) struct IndexedShader {
    pub(super) res: Vec<u32>,
    pub(super) non_injected_res: Vec<u32>,
    pub(super) vs_ctab: Vec<u32>,
    pub(super) ps_ctab: Vec<u32>,
}

pub(super) struct IdfTables {
    pub(super) res_weights: Vec<f64>,
    pub(super) vs_ctab_weights: Vec<f64>,
    pub(super) ps_ctab_weights: Vec<f64>,
    pub(super) passes: Vec<IndexedPass>,
    pub(super) shaders: Vec<IndexedShader>,
}

#[derive(Clone, Copy)]
pub(super) struct EffectivePassSummary {
    pub(super) tex_dims: TextureDims,
    pub(super) can_discard: bool,
}

#[derive(Default)]
pub(super) struct VariantScratch {
    memo: Vec<Option<SlotPick>>,
    visiting: Vec<bool>,
    visited: Vec<bool>,
    queue: Vec<usize>,
    scores: Vec<(f64, f64, f64)>,
    pub(super) chosen_slots: Vec<(usize, usize, bool)>,
    pub(super) eff_res: Vec<u32>,
    pub(super) eff_vs_ctab: Vec<u32>,
    pub(super) eff_ps_ctab: Vec<u32>,
}

impl VariantScratch {
    fn reset_slots(&mut self, slot_count: usize, direct_slots: &[usize]) {
        self.memo.clear();
        self.memo.resize(slot_count, None);
        self.visiting.clear();
        self.visiting.resize(slot_count, false);
        self.visited.clear();
        self.visited.resize(slot_count, false);
        self.queue.clear();
        self.queue.extend_from_slice(direct_slots);
        self.scores.clear();
    }

    fn reset_effective(&mut self, idx_pass: &IndexedPass) {
        self.chosen_slots.clear();
        self.eff_res.clear();
        self.eff_res.extend_from_slice(&idx_pass.req_res);
        self.eff_vs_ctab.clear();
        self.eff_vs_ctab.extend_from_slice(&idx_pass.req_vs_ctab);
        self.eff_ps_ctab.clear();
        self.eff_ps_ctab.extend_from_slice(&idx_pass.req_ps_ctab);
    }
}

pub(super) fn count_f64(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

fn intern_id<K: Eq + std::hash::Hash + Clone>(key: K, map: &mut HashMap<K, u32>) -> u32 {
    if let Some(&id) = map.get(&key) {
        return id;
    }
    let id = u32::try_from(map.len()).unwrap_or(u32::MAX);
    map.insert(key, id);
    id
}

fn sorted_interned<I, K>(iter: I, map: &mut HashMap<K, u32>) -> Vec<u32>
where
    I: IntoIterator<Item = K>,
    K: Eq + std::hash::Hash + Clone,
{
    let mut out: Vec<u32> = iter.into_iter().map(|k| intern_id(k, map)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

impl IdfTables {
    pub(super) fn build(eff: &EffectIndex, pkg: &PackageExtracted) -> Self {
        let mut res_id: HashMap<usize, u32> = HashMap::new();
        let mut vs_ctab_id: HashMap<String, u32> = HashMap::new();
        let mut ps_ctab_id: HashMap<String, u32> = HashMap::new();

        let mut passes = Vec::with_capacity(eff.passes.len());
        let mut res_df_inputs = Vec::with_capacity(eff.passes.len());
        let mut vs_df_inputs = Vec::with_capacity(eff.passes.len());
        let mut ps_df_inputs = Vec::with_capacity(eff.passes.len());

        for p in &eff.passes {
            let idx_pass = build_indexed_pass(
                p,
                &eff.injected_cbuffers,
                &mut res_id,
                &mut vs_ctab_id,
                &mut ps_ctab_id,
            );
            res_df_inputs.push(idx_pass.max_res.clone());
            vs_df_inputs.push(idx_pass.max_vs_ctab.clone());
            ps_df_inputs.push(idx_pass.max_ps_ctab.clone());
            passes.push(idx_pass);
        }

        let mut shaders = Vec::with_capacity(pkg.shaders.len());
        for s in &pkg.shaders {
            let res = sorted_interned(s.res_set.iter().copied(), &mut res_id);
            let non_injected_res = sorted_interned(
                s.res_set
                    .iter()
                    .filter(|r| !eff.injected_cbuffers.contains(r))
                    .copied(),
                &mut res_id,
            );
            let vs_ctab = sorted_interned(s.vs_ctab_set.iter().cloned(), &mut vs_ctab_id);
            let ps_ctab = sorted_interned(s.ps_ctab_set.iter().cloned(), &mut ps_ctab_id);
            shaders.push(IndexedShader {
                res,
                non_injected_res,
                vs_ctab,
                ps_ctab,
            });
        }

        let total_passes = eff.passes.len().max(1);
        let res_weights = compute_idf(&res_df_inputs, res_id.len(), total_passes);
        let vs_ctab_weights = compute_idf(&vs_df_inputs, vs_ctab_id.len(), total_passes);
        let ps_ctab_weights = compute_idf(&ps_df_inputs, ps_ctab_id.len(), total_passes);

        Self {
            res_weights,
            vs_ctab_weights,
            ps_ctab_weights,
            passes,
            shaders,
        }
    }
}

fn build_indexed_pass(
    p: &PassFeatures,
    injected_cbuffers: &std::collections::BTreeSet<usize>,
    res_id: &mut HashMap<usize, u32>,
    vs_ctab_id: &mut HashMap<String, u32>,
    ps_ctab_id: &mut HashMap<String, u32>,
) -> IndexedPass {
    let req_res = sorted_interned(p.req_res.iter().copied(), res_id);
    let max_res = sorted_interned(p.max_res.iter().copied(), res_id);
    let req_vs_ctab = sorted_interned(p.req_vs_ctab.iter().cloned(), vs_ctab_id);
    let max_vs_ctab = sorted_interned(p.max_vs_ctab.iter().cloned(), vs_ctab_id);
    let req_ps_ctab = sorted_interned(p.req_ps_ctab.iter().cloned(), ps_ctab_id);
    let max_ps_ctab = sorted_interned(p.max_ps_ctab.iter().cloned(), ps_ctab_id);

    let slots = p
        .slot_hints
        .iter()
        .map(|hint| IndexedSlot {
            variants: hint
                .variants
                .iter()
                .map(|var| {
                    let extra_res = sorted_interned(
                        var.resources
                            .iter()
                            .filter(|r| !p.req_res.contains(r))
                            .copied(),
                        res_id,
                    );
                    let extra_non_injected_res = sorted_interned(
                        var.resources
                            .iter()
                            .filter(|r| !p.req_res.contains(r) && !injected_cbuffers.contains(r))
                            .copied(),
                        res_id,
                    );
                    let extra_vs_ctab = if hint.in_vs {
                        sorted_interned(
                            var.ctab
                                .iter()
                                .filter(|c| !p.req_vs_ctab.contains(*c))
                                .cloned(),
                            vs_ctab_id,
                        )
                    } else {
                        Vec::new()
                    };
                    let extra_ps_ctab = if hint.in_ps {
                        sorted_interned(
                            var.ctab
                                .iter()
                                .filter(|c| !p.req_ps_ctab.contains(*c))
                                .cloned(),
                            ps_ctab_id,
                        )
                    } else {
                        Vec::new()
                    };
                    IndexedVariant {
                        extra_res,
                        extra_non_injected_res,
                        extra_vs_ctab,
                        extra_ps_ctab,
                        tex_dims: var.tex_dims,
                        can_discard: var.can_discard,
                        nested_slots: var.nested_slots.clone(),
                    }
                })
                .collect(),
        })
        .collect();

    IndexedPass {
        req_res,
        max_res,
        req_vs_ctab,
        max_vs_ctab,
        req_ps_ctab,
        max_ps_ctab,
        slots,
    }
}

fn compute_idf(pass_sets: &[Vec<u32>], len: usize, total_passes: usize) -> Vec<f64> {
    let mut df = vec![0usize; len];
    for set in pass_sets {
        for &id in set {
            if let Some(slot) = df.get_mut(usize::try_from(id).unwrap_or(usize::MAX)) {
                *slot += 1;
            }
        }
    }
    let n_passes = count_f64(total_passes);
    df.into_iter()
        .map(|d| ((n_passes + 1.0) / (count_f64(d) + 1.0)).ln() + 1.0)
        .collect()
}

#[derive(Clone, Copy)]
struct SlotPick {
    variant_idx: usize,
    emit: bool,
    score: (f64, f64, f64),
}

pub(super) fn select_best_variants(
    idx_sh: &IndexedShader,
    pass: &PassFeatures,
    idx_pass: &IndexedPass,
    idf: &IdfTables,
    scratch: &mut VariantScratch,
) -> EffectivePassSummary {
    scratch.reset_effective(idx_pass);
    if idx_pass.slots.is_empty() {
        return EffectivePassSummary {
            tex_dims: pass.req_tex_dims,
            can_discard: pass.req_can_discard,
        };
    }

    scratch.reset_slots(idx_pass.slots.len(), &pass.direct_slots);
    let mut tex_dims = pass.req_tex_dims;
    let mut can_discard = pass.req_can_discard;

    let mut cursor = 0usize;
    while cursor < scratch.queue.len() {
        let slot_pos = scratch.queue[cursor];
        cursor += 1;
        if scratch.visited.get(slot_pos).copied().unwrap_or(true) {
            continue;
        }
        scratch.visited[slot_pos] = true;

        let slot = &idx_pass.slots[slot_pos];
        if slot.variants.is_empty() {
            continue;
        }
        let pick = eval_slot_pick(slot_pos, idx_sh, pass, idx_pass, idf, scratch);
        scratch
            .chosen_slots
            .push((slot_pos, pick.variant_idx, pick.emit));

        let var = &slot.variants[pick.variant_idx];
        scratch.eff_res.extend_from_slice(&var.extra_res);
        scratch.eff_vs_ctab.extend_from_slice(&var.extra_vs_ctab);
        scratch.eff_ps_ctab.extend_from_slice(&var.extra_ps_ctab);
        tex_dims.merge(var.tex_dims);
        can_discard |= var.can_discard;

        for &ns in &var.nested_slots {
            if !scratch.visited.get(ns).copied().unwrap_or(true) {
                scratch.queue.push(ns);
            }
        }
    }

    scratch.eff_res.sort_unstable();
    scratch.eff_res.dedup();
    scratch.eff_vs_ctab.sort_unstable();
    scratch.eff_vs_ctab.dedup();
    scratch.eff_ps_ctab.sort_unstable();
    scratch.eff_ps_ctab.dedup();

    EffectivePassSummary {
        tex_dims,
        can_discard,
    }
}

fn eval_slot_pick(
    slot_pos: usize,
    idx_sh: &IndexedShader,
    pass: &PassFeatures,
    idx_pass: &IndexedPass,
    idf: &IdfTables,
    scratch: &mut VariantScratch,
) -> SlotPick {
    if let Some(Some(cached)) = scratch.memo.get(slot_pos) {
        return *cached;
    }
    if slot_pos >= idx_pass.slots.len() || scratch.visiting[slot_pos] {
        return SlotPick {
            variant_idx: 0,
            emit: false,
            score: (0.0, 0.0, 0.0),
        };
    }
    let slot = &idx_pass.slots[slot_pos];
    if slot.variants.is_empty() {
        return SlotPick {
            variant_idx: 0,
            emit: false,
            score: (0.0, 0.0, 0.0),
        };
    }
    scratch.visiting[slot_pos] = true;
    let scores_base = scratch.scores.len();
    for var in &slot.variants {
        let (rm, ru) = match_and_unmatched(
            &var.extra_non_injected_res,
            &idx_sh.non_injected_res,
            &idf.res_weights,
        );
        let (vm, vu) =
            match_and_unmatched(&var.extra_vs_ctab, &idx_sh.vs_ctab, &idf.vs_ctab_weights);
        let (pm, pu) =
            match_and_unmatched(&var.extra_ps_ctab, &idx_sh.ps_ctab, &idf.ps_ctab_weights);
        let own_matched = rm + vm + pm;
        let own_unmatched = ru + vu + pu;
        let mut child_net = 0.0f64;
        let mut child_matched = 0.0f64;
        for &ns in &var.nested_slots {
            if ns < idx_pass.slots.len() && !scratch.visiting[ns] {
                let child = eval_slot_pick(ns, idx_sh, pass, idx_pass, idf, scratch);
                if child.score.0 > 0.0 {
                    child_net += child.score.0;
                    child_matched += child.score.1;
                }
            }
        }
        // Prefer variants with strong positive matches; unused CTAB symbols are lightly
        // penalized while missing resources carry a firmer penalty so noise-dominated
        // resource-heavy variants still fall back to empty defaults.
        let net = own_matched - (0.15 * ru + 0.05 * (vu + pu)) + child_net;
        scratch
            .scores
            .push((net, own_matched + child_matched, own_unmatched));
    }
    scratch.visiting[slot_pos] = false;

    let pick = pick_slot_variant(
        &scratch.scores[scores_base..],
        &pass.slot_hints[slot_pos].variants,
    );
    scratch.scores.truncate(scores_base);
    scratch.memo[slot_pos] = Some(pick);
    pick
}

fn pick_slot_variant(
    scores: &[(f64, f64, f64)],
    raw_variants: &[super::features::SlotVariant],
) -> SlotPick {
    if !scores.iter().any(|s| s.1 > 0.0) {
        return SlotPick {
            variant_idx: 0,
            emit: false,
            score: (0.0, 0.0, 0.0),
        };
    }

    let default_empty = scores.first().is_none_or(|s| s.1 <= 0.0);
    let mut best_idx = if default_empty { Some(0) } else { None };
    let mut best = if default_empty {
        (0.0f64, 0.0f64, 0.0f64)
    } else {
        (f64::NEG_INFINITY, 0.0f64, 0.0f64)
    };
    let mut tie = false;

    for (vi, &cand) in scores.iter().enumerate() {
        if cand.1 <= 0.0 {
            continue;
        }
        if default_empty && cand.0 < 0.0 {
            continue;
        }
        if best_idx.is_none()
            || cand.0 > best.0 + 1e-9
            || ((cand.0 - best.0).abs() <= 1e-9 && cand.1 > best.1 + 1e-9)
        {
            best_idx = Some(vi);
            best = cand;
            tie = false;
        } else if (cand.0 - best.0).abs() <= 1e-9
            && (cand.1 - best.1).abs() <= 1e-9
            && (cand.2 - best.2).abs() <= 1e-9
        {
            tie = true;
        }
    }

    let chosen = best_idx.unwrap_or(0);
    let emit =
        best.1 > 0.0 && !tie && chosen != 0 && raw_variants[chosen].name != raw_variants[0].name;
    SlotPick {
        variant_idx: chosen,
        emit,
        score: best,
    }
}

pub(super) fn materialize_inferred_slots(
    pass: &PassFeatures,
    chosen_slots: &[(usize, usize, bool)],
) -> BTreeMap<String, String> {
    let mut inferred = BTreeMap::new();
    for &(slot_pos, best_idx, emit) in chosen_slots {
        if emit
            && let Some(hint) = pass.slot_hints.get(slot_pos)
            && let Some(var) = hint.variants.get(best_idx)
        {
            inferred.insert(hint.slot_name.clone(), var.name.clone());
        }
    }
    inferred
}

fn weight_of(id: u32, weights: &[f64]) -> f64 {
    usize::try_from(id)
        .ok()
        .and_then(|idx| weights.get(idx).copied())
        .unwrap_or(1.0)
}

fn match_and_unmatched(variant_items: &[u32], shader_items: &[u32], weights: &[f64]) -> (f64, f64) {
    let mut iv = 0usize;
    let mut is = 0usize;
    let mut matched = 0.0f64;
    let mut unmatched = 0.0f64;
    while iv < variant_items.len() && is < shader_items.len() {
        match variant_items[iv].cmp(&shader_items[is]) {
            std::cmp::Ordering::Equal => {
                matched += weight_of(variant_items[iv], weights);
                iv += 1;
                is += 1;
            }
            std::cmp::Ordering::Less => {
                unmatched += weight_of(variant_items[iv], weights);
                iv += 1;
            }
            std::cmp::Ordering::Greater => {
                is += 1;
            }
        }
    }
    while iv < variant_items.len() {
        unmatched += weight_of(variant_items[iv], weights);
        iv += 1;
    }
    (matched, unmatched)
}

pub(super) fn weighted_jaccard_parts(
    lhs: &[u32],
    rhs: &[u32],
    weights: &[f64],
) -> (f64, f64, usize) {
    if lhs.is_empty() && rhs.is_empty() {
        return (0.0, 0.0, 0);
    }
    let mut idx_l = 0usize;
    let mut idx_r = 0usize;
    let mut inter_w = 0.0f64;
    let mut union_w = 0.0f64;
    let mut inter_count = 0usize;

    while idx_l < lhs.len() && idx_r < rhs.len() {
        match lhs[idx_l].cmp(&rhs[idx_r]) {
            std::cmp::Ordering::Equal => {
                let w = weight_of(lhs[idx_l], weights);
                inter_w += w;
                union_w += w;
                inter_count += 1;
                idx_l += 1;
                idx_r += 1;
            }
            std::cmp::Ordering::Less => {
                union_w += weight_of(lhs[idx_l], weights);
                idx_l += 1;
            }
            std::cmp::Ordering::Greater => {
                union_w += weight_of(rhs[idx_r], weights);
                idx_r += 1;
            }
        }
    }
    while idx_l < lhs.len() {
        union_w += weight_of(lhs[idx_l], weights);
        idx_l += 1;
    }
    while idx_r < rhs.len() {
        union_w += weight_of(rhs[idx_r], weights);
        idx_r += 1;
    }
    (inter_w, union_w, inter_count)
}

pub(super) fn weighted_jaccard(lhs: &[u32], rhs: &[u32], weights: &[f64]) -> (f64, usize) {
    let (inter_w, union_w, inter_count) = weighted_jaccard_parts(lhs, rhs, weights);
    let jacc = if union_w > 0.0 {
        inter_w / union_w
    } else {
        0.0
    };
    (jacc, inter_count)
}

pub(super) fn is_sorted_subset(needle: &[u32], haystack: &[u32]) -> bool {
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

pub(super) fn playout_compatibility(sh: &ShaderExtracted, pass: &PassFeatures) -> f64 {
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

fn has_encode_hint(sh: &ShaderExtracted, prefix: &str) -> bool {
    sh.encode_target_hints.iter().any(|h| h.starts_with(prefix))
}

pub(super) fn desc_compatibility(
    sh: &ShaderExtracted,
    pass: &PassFeatures,
    eff_tex_dims: TextureDims,
    eff_can_discard: bool,
) -> f64 {
    let mut pts = 0.0f64;
    let mut total = 0.0f64;

    total += 1.5;
    if (sh.pvs.is_some() == pass.stages.has_vs) && (sh.pps.is_some() == pass.stages.has_ps) {
        pts += 1.5;
    }
    total += 1.5;
    if (sh.desc.depth_out || sh.sm3.ps_writes_depth) == pass.ps_sig.depth_out {
        pts += 1.5;
    }
    if sh.desc.discard || sh.sm3.ps_has_texkill {
        total += 1.5;
        if eff_can_discard {
            pts += 1.5;
        } else if pass.ps_can_discard {
            pts += 1.0;
        }
    }

    score_color_and_encode(sh, pass, &mut pts, &mut total);
    score_ps_inputs(sh, pass, &mut pts, &mut total);
    score_sampler_dims(
        sh.sm3.sampler_dims,
        eff_tex_dims,
        pass.max_tex_dims,
        &mut pts,
        &mut total,
    );

    if total > 0.0 { pts / total } else { 1.0 }
}

fn score_color_and_encode(
    sh: &ShaderExtracted,
    pass: &PassFeatures,
    pts: &mut f64,
    total: &mut f64,
) {
    let has_depth24_hint = has_encode_hint(sh, "0xa");
    let sh_colors = sh.desc.color_outs.max(sh.sm3.ps_color_out_count);
    if let Some(expected_colors) = pass.ps_sig.color_outs {
        *total += 1.5;
        if has_depth24_hint {
            if expected_colors >= 1 {
                *pts += 1.5;
            }
        } else if sh_colors == expected_colors {
            *pts += 1.5;
        } else if sh_colors > expected_colors {
            *pts += if (sh_colors > 1) == (expected_colors > 1) {
                1.1
            } else {
                0.3
            };
        }
    }
    if has_encode_hint(sh, "0x6") || has_encode_hint(sh, "0x5") {
        *total += 1.0;
        if pass.ps_sig.color_outs.is_some() && !pass.ps_sig.depth_out {
            *pts += 1.0;
        }
    }
    if has_encode_hint(sh, "0xc") {
        *total += 1.5;
        if !pass.ps_sig.depth_out && pass.max_ps_ctab.iter().any(|c| c.contains("Variance")) {
            *pts += 1.5;
        }
    }
}

fn score_ps_inputs(sh: &ShaderExtracted, pass: &PassFeatures, pts: &mut f64, total: &mut f64) {
    if sh.sm3.ps_inputs.has_vface() {
        *total += 2.0;
        if pass.ps_sig.inputs.has_vface() {
            *pts += 2.0;
        }
    }
    if sh.sm3.ps_inputs.has_vpos() {
        *total += 1.0;
        if pass.ps_sig.inputs.has_vpos() {
            *pts += 1.0;
        }
    }
    if sh.sm3.ps_inputs.has_color0() && !has_encode_hint(sh, "0xa") {
        *total += 1.0;
        if pass.ps_sig.inputs.has_color0() || pass.ps_sig.inputs.has_vpos() {
            *pts += 1.0;
        }
    }
}

fn score_sampler_dims(
    sh_dims: TextureDims,
    eff_dims: TextureDims,
    max_dims: TextureDims,
    pts: &mut f64,
    total: &mut f64,
) {
    for (req, eff, max, weight, fallback) in [
        (
            sh_dims.has_cube(),
            eff_dims.has_cube(),
            max_dims.has_cube(),
            1.5,
            0.6,
        ),
        (
            sh_dims.has_volume(),
            eff_dims.has_volume(),
            max_dims.has_volume(),
            1.5,
            0.6,
        ),
        (
            sh_dims.has_1d(),
            eff_dims.has_1d(),
            max_dims.has_1d(),
            1.0,
            0.4,
        ),
    ] {
        if req {
            *total += weight;
            if eff {
                *pts += weight;
            } else if max {
                *pts += fallback;
            }
        }
    }
}
