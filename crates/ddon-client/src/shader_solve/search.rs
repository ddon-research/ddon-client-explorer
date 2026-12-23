//! Budget-capped GF(2) CRC-32 + FNV-1 per-shader search against a shader's exact
//! `Package::tables` request IDs, with full `request_words` + `shader_id` verification.

use super::constraints::{EffectGraph, within_depth};
use super::sm3_fingerprint::{
    PackageFingerprints, ProgramFingerprint, ProgramFlags, TexDecodeHint, encode_targets_order,
};
use super::{ShaderSolveOutcome, SolveConfig, SolvedHit, UnsolvedShader};
use crate::shader::{Effect, Pass};
use crate::shader_enum::crc_gf2::{CrcGf2, FNV_BASIS, fnv1_continue};
use crate::shader_package::key::{RequestHead, States, request_words, shader_id};
use crate::shader_package::{Package, Shader};
use crate::shader_reverse::ShaderReverseEntry;
use rustc_hash::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

const ID_BITS: u32 = 0xffff_f000;
const INDEX_BITS: usize = 0xfff;

/// One unproved target `request_id` belonging to a `SHADER`.
pub(super) struct TargetReq {
    pub(super) request_id: u64,
    pub(super) high: u32,
    pub(super) low: u32,
    pub(super) solved: bool,
}

/// Precomputed target metadata for one `SHADER` record.
pub(super) struct ShaderTarget {
    pub(super) shader_index: usize,
    pub(super) desc: u32,
    pub(super) pvs: Option<usize>,
    pub(super) pps: Option<usize>,
    pub(super) playout_layouts: [u32; 4],
    pub(super) total_request_count: usize,
    pub(super) requests: Vec<TargetReq>,
}

/// Shared read-only references needed during per-shader solving.
pub(super) struct ShaderInputs<'a> {
    pub(super) effect: &'a Effect,
    pub(super) package: &'a Package,
    pub(super) crc: CrcGf2,
    pub(super) by_id: FxHashMap<u32, usize>,
    pub(super) vertex_count: usize,
    pub(super) pixel_count: usize,
}

impl<'a> ShaderInputs<'a> {
    pub(super) fn new(effect: &'a Effect, package: &'a Package) -> Self {
        let mut by_id = FxHashMap::default();
        for (idx, obj_opt) in effect.objects.iter().enumerate() {
            if let Some(name) = obj_opt.as_ref().and_then(|o| o.name.as_ref()) {
                by_id
                    .entry(crate::shader::object_id(name.as_bytes()))
                    .or_insert(idx);
            }
        }
        Self {
            effect,
            package,
            crc: CrcGf2::new(),
            by_id,
            vertex_count: package.vertex.len(),
            pixel_count: package.pixel.len(),
        }
    }

    pub(super) fn shader_resource_set(&self, shader: &Shader) -> BTreeSet<usize> {
        let start = usize::try_from(shader.resources.0).unwrap_or(usize::MAX);
        let len = usize::try_from(shader.resource_num).unwrap_or(0);
        let end = start.saturating_add(len).min(self.package.resources.len());
        let mut set = BTreeSet::new();
        let Some(slice) = self.package.resources.get(start..end) else {
            return set;
        };
        for &raw in slice {
            if (raw >> 12) == 0 {
                let idx = usize::try_from(raw).unwrap_or(usize::MAX);
                if idx < self.effect.objects.len() {
                    set.insert(idx);
                }
            } else if let Some(&idx) = self.by_id.get(&(raw >> 12)) {
                set.insert(idx);
            }
        }
        set
    }
}

/// Reusable scratch buffers for one worker.
#[derive(Default)]
pub(super) struct SearchScratch {
    suffix: Vec<u32>,
    tex_slots: Vec<(usize, usize)>,
    tex_groups: Vec<(usize, Vec<usize>)>,
    tex_group_count: usize,
    fn_choices: Vec<(usize, u32)>,
    assigned_fn: Vec<Option<u32>>,
    slot_cache: FxHashMap<usize, Rc<[u32]>>,
}

/// Groups all valid `Package::tables` request IDs by their `SHADER` index, filtering out any IDs
/// already in `pre_solved`.
pub(super) fn build_shader_targets(
    package: &Package,
    pre_solved: &BTreeSet<u64>,
) -> Vec<ShaderTarget> {
    let mut by_shader: Vec<BTreeSet<u64>> = vec![BTreeSet::new(); package.shaders.len()];
    for entry in &package.tables {
        if let Ok(shader) = package.shader(entry.id) {
            let hint = usize::try_from(entry.index).unwrap_or(usize::MAX);
            let idx = if package
                .shaders
                .get(hint)
                .is_some_and(|c| std::ptr::eq(c, shader))
            {
                Some(hint)
            } else {
                package.shaders.iter().position(|c| std::ptr::eq(c, shader))
            };
            if let Some(si) = idx {
                by_shader[si].insert(entry.id);
            }
        }
    }
    package
        .shaders
        .iter()
        .enumerate()
        .map(|(si, shader)| {
            let ids = &by_shader[si];
            let layouts = usize::try_from(shader.playout.0)
                .ok()
                .and_then(|i| package.inputs.get(i))
                .map_or([0; 4], |input| input.layouts);
            let requests = ids
                .iter()
                .filter(|id| !pre_solved.contains(id))
                .map(|&id| TargetReq {
                    request_id: id,
                    high: u32::try_from(id >> 32).unwrap_or(0),
                    low: u32::try_from(id & 0xffff_ffff).unwrap_or(0),
                    solved: false,
                })
                .collect();
            ShaderTarget {
                shader_index: si,
                desc: shader.desc,
                pvs: usize::try_from(shader.pvs.0)
                    .ok()
                    .filter(|&i| i < package.vertex.len()),
                pps: usize::try_from(shader.pps.0)
                    .ok()
                    .filter(|&i| i < package.pixel.len()),
                playout_layouts: layouts,
                total_request_count: ids.len(),
                requests,
            }
        })
        .collect()
}

struct ActiveSearch<'a, 'b> {
    inputs: &'a ShaderInputs<'a>,
    graph: &'a EffectGraph,
    target: &'a ShaderTarget,
    ps_fp: Option<&'a ProgramFingerprint>,
    ps_flags: ProgramFlags,
    shader_res: &'a BTreeSet<usize>,
    shader_ctab: &'a BTreeSet<String>,
    heads: &'a [(u32, u32, u32)],
    reqs: Vec<TargetReq>,
    technique: &'a str,
    pass_idx: usize,
    pass: Pass,
    budget: u64,
    tested: u64,
    max_tex: usize,
    strict_res: bool,
    tight_tex: bool,
    hits: Vec<SolvedHit>,
    scratch: &'b mut SearchScratch,
}

impl ActiveSearch<'_, '_> {
    fn all_solved(&self) -> bool {
        self.reqs.iter().all(|r| r.solved)
    }

    fn exhausted(&self) -> bool {
        self.tested >= self.budget || self.all_solved()
    }

    fn run_pass(&mut self) {
        let stages = EffectGraph::stage_words(self.inputs.effect, &self.pass);
        if stages.is_empty() {
            return;
        }
        let n = self.inputs.effect.objects.len();
        if self.scratch.assigned_fn.len() == n {
            self.scratch.assigned_fn.fill(None);
        } else {
            self.scratch.assigned_fn.resize(n, None);
        }
        self.scratch.suffix.clear();
        self.scratch.tex_slots.clear();
        self.scratch.tex_group_count = 0;
        self.scratch.fn_choices.clear();
        self.walk_stages(&stages, 0);
    }

    fn walk_stages(&mut self, stages: &[(usize, u32)], pos: usize) {
        if self.exhausted() {
            return;
        }
        if pos == stages.len() {
            let mut count = 0usize;
            for &(tex_obj, word_pos) in &self.scratch.tex_slots {
                if let Some((_, positions)) = self.scratch.tex_groups[..count]
                    .iter_mut()
                    .find(|(obj, _)| *obj == tex_obj)
                {
                    positions.push(word_pos);
                } else {
                    if count == self.scratch.tex_groups.len() {
                        self.scratch.tex_groups.push((tex_obj, vec![word_pos]));
                    } else {
                        let slot = &mut self.scratch.tex_groups[count];
                        slot.0 = tex_obj;
                        slot.1.clear();
                        slot.1.push(word_pos);
                    }
                    count += 1;
                }
            }
            self.scratch.tex_group_count = count;
            self.test_tex_product(0);
            return;
        }
        let (idx, word) = stages[pos];
        let suf_len = self.scratch.suffix.len();
        let tex_len = self.scratch.tex_slots.len();
        if (word & ID_BITS) != 0 {
            self.scratch.suffix.push(word & ID_BITS);
        }
        let next_pos = pos + 1;
        let saved_fn = self.scratch.fn_choices.len();
        self.walk_fn_body(idx, 0, &|this| this.walk_stages(stages, next_pos));
        self.scratch.fn_choices.truncate(saved_fn);
        self.scratch.tex_slots.truncate(tex_len);
        self.scratch.suffix.truncate(suf_len);
    }

    fn walk_fn_body(&mut self, fn_idx: usize, depth: usize, cont: &dyn Fn(&mut Self)) {
        if self.exhausted() || !within_depth(depth) {
            return;
        }
        if !self.graph.is_fn.get(fn_idx).copied().unwrap_or(false) {
            cont(self);
            return;
        }
        let fdeps = &self.graph.fdeps[fn_idx];
        let odeps = &self.graph.odeps[fn_idx];
        self.walk_fdeps(fdeps, 0, depth, &|this| {
            this.walk_odeps(odeps, 0, cont);
        });
    }

    fn walk_fdeps(&mut self, fdeps: &[usize], pos: usize, depth: usize, cont: &dyn Fn(&mut Self)) {
        if self.exhausted() {
            return;
        }
        if pos == fdeps.len() {
            cont(self);
            return;
        }
        let slot = fdeps[pos];
        let default_crc = u32::try_from(slot).unwrap_or(0);
        if let Some(Some(existing)) = self.scratch.assigned_fn.get(slot).copied() {
            let suf_len = self.scratch.suffix.len();
            let tex_len = self.scratch.tex_slots.len();
            if (existing & ID_BITS) != 0 {
                self.scratch.suffix.push(existing & ID_BITS);
            }
            let target_fn = usize::try_from(existing).unwrap_or(0) & INDEX_BITS;
            self.walk_fn_body(target_fn, depth + 1, &|this| {
                this.walk_fdeps(fdeps, pos + 1, depth, cont);
            });
            self.scratch.tex_slots.truncate(tex_len);
            self.scratch.suffix.truncate(suf_len);
            return;
        }
        let cands = if let Some(cached) = self.scratch.slot_cache.get(&slot) {
            Rc::clone(cached)
        } else {
            let built: Rc<[u32]> = self
                .graph
                .slot_candidates(
                    slot,
                    self.shader_res,
                    self.shader_ctab,
                    self.ps_flags,
                    self.strict_res,
                )
                .into();
            self.scratch.slot_cache.insert(slot, Rc::clone(&built));
            built
        };
        for &crc in cands.iter() {
            if self.exhausted() {
                break;
            }
            let suf_len = self.scratch.suffix.len();
            let tex_len = self.scratch.tex_slots.len();
            let fn_len = self.scratch.fn_choices.len();
            if let Some(cell) = self.scratch.assigned_fn.get_mut(slot) {
                *cell = Some(crc);
            }
            if (crc & ID_BITS) != 0 {
                self.scratch.suffix.push(crc & ID_BITS);
            }
            if crc != default_crc {
                self.scratch.fn_choices.push((slot, crc));
            }
            let target_fn = usize::try_from(crc).unwrap_or(0) & INDEX_BITS;
            self.walk_fn_body(target_fn, depth + 1, &|this| {
                this.walk_fdeps(fdeps, pos + 1, depth, cont);
            });
            if let Some(cell) = self.scratch.assigned_fn.get_mut(slot) {
                *cell = None;
            }
            self.scratch.fn_choices.truncate(fn_len);
            self.scratch.tex_slots.truncate(tex_len);
            self.scratch.suffix.truncate(suf_len);
        }
    }

    fn walk_odeps(&mut self, odeps: &[usize], pos: usize, cont: &dyn Fn(&mut Self)) {
        if self.exhausted() {
            return;
        }
        if pos == odeps.len() {
            cont(self);
            return;
        }
        let dep = odeps[pos];
        if self.graph.is_tex.get(dep).copied().unwrap_or(false)
            && (!self.strict_res || self.shader_res.contains(&dep))
            && self.scratch.tex_slots.len() < self.max_tex
        {
            let word_pos = self.scratch.suffix.len();
            self.scratch.suffix.push(self.graph.idbits[dep]);
            self.scratch.tex_slots.push((dep, word_pos));
            self.walk_odeps(odeps, pos + 1, cont);
            self.scratch.tex_slots.pop();
            self.scratch.suffix.pop();
        } else {
            self.walk_odeps(odeps, pos + 1, cont);
        }
    }

    fn test_tex_product(&mut self, idx: usize) {
        if self.exhausted() {
            return;
        }
        if idx == self.scratch.tex_group_count {
            self.check_suffix();
            return;
        }
        let tex_obj = self.scratch.tex_groups[idx].0;
        let hint = self
            .ps_fp
            .and_then(|fp| {
                fp.tex_hints_by_name
                    .get(&self.graph.names[tex_obj])
                    .copied()
            })
            .unwrap_or(TexDecodeHint::Unknown);
        let crcs = self.graph.tex_orders.get(hint, self.tight_tex);
        let idbits = self.graph.idbits[tex_obj];
        for &val in crcs {
            if self.exhausted() {
                break;
            }
            let word = idbits | val;
            for &word_pos in &self.scratch.tex_groups[idx].1 {
                self.scratch.suffix[word_pos] = word;
            }
            self.test_tex_product(idx + 1);
        }
    }

    fn check_suffix(&mut self) {
        self.tested += 1;
        let len = self.scratch.suffix.len();
        let crc0 = self.inputs.crc.run(0, &self.scratch.suffix);
        let mut matched: Vec<(usize, u32)> = Vec::new();
        for &(et, h_crc, h_fnv) in self.heads {
            let full_high = self.inputs.crc.carry_zeros(h_crc, len) ^ crc0;
            for (ri, req) in self.reqs.iter().enumerate() {
                if !req.solved && full_high == req.high {
                    let full_low = fnv1_continue(h_fnv, &self.scratch.suffix);
                    if full_low == req.low {
                        matched.push((ri, et));
                    }
                }
            }
        }
        for (ri, et) in matched {
            self.confirm_match(ri, et);
        }
    }

    fn confirm_match(&mut self, ri: usize, et: u32) {
        let mut states = States::defaults(self.inputs.effect);
        for &(slot, crc) in &self.scratch.fn_choices {
            let _ = states.set(slot, crc);
        }
        let mut tex_choices = Vec::with_capacity(self.scratch.tex_slots.len());
        for &(tex_obj, word_pos) in &self.scratch.tex_slots {
            let word = self.scratch.suffix[word_pos];
            let _ = states.set(tex_obj, word);
            tex_choices.push((tex_obj, word));
        }
        let head = RequestHead {
            layouts: self.target.playout_layouts,
            encode_targets: et,
        };
        let Ok(words) = request_words(self.inputs.effect, &self.pass, &states, &head) else {
            return;
        };
        let computed = shader_id(&words);
        let Some(req) = self.reqs.get_mut(ri) else {
            return;
        };
        if computed != req.request_id {
            return;
        }
        req.solved = true;
        let mut fn_map: BTreeMap<usize, u32> = BTreeMap::new();
        for &(slot, crc) in &self.scratch.fn_choices {
            fn_map.insert(slot, crc);
        }
        let mut tex_map: BTreeMap<usize, u32> = BTreeMap::new();
        for (obj, word) in tex_choices {
            tex_map.insert(obj, word);
        }
        self.hits.push(SolvedHit {
            request_id: computed,
            shader_index: self.target.shader_index,
            technique: self.technique.to_owned(),
            pass: self.pass_idx,
            layouts: self.target.playout_layouts,
            encode_targets: et,
            fn_choices: fn_map.into_iter().collect(),
            tex_choices: tex_map.into_iter().collect(),
            source: "solve".to_owned(),
        });
    }
}

fn build_head_prefixes(
    inputs: &ShaderInputs<'_>,
    layouts: [u32; 4],
    ps_fp: Option<&ProgramFingerprint>,
    desc: u32,
) -> Vec<(u32, u32, u32)> {
    encode_targets_order(ps_fp, desc)
        .into_iter()
        .map(|et| {
            let mut prefix = [0u32; 5];
            let mut plen = 0usize;
            for (slot, &h) in layouts.iter().enumerate() {
                if h != 0 {
                    prefix[plen] = (h & ID_BITS) | u32::try_from(slot).unwrap_or(0);
                    plen += 1;
                }
            }
            prefix[plen] = et;
            let words = &prefix[..=plen];
            (
                et,
                inputs.crc.run(u32::MAX, words),
                fnv1_continue(FNV_BASIS, words),
            )
        })
        .collect()
}

fn build_residual(
    effect: &Effect,
    graph: &EffectGraph,
    shader_index: usize,
    shader_res: &BTreeSet<usize>,
    candidates: &[(String, usize)],
    remaining: Vec<u64>,
    counts: (u64, u64),
) -> UnsolvedShader {
    let (tested, budget) = counts;
    let top_candidate = candidates.first().map(|(t, p)| format!("{t}:{p}"));
    let bound_textures = shader_res
        .iter()
        .filter(|&&i| graph.is_tex.get(i).copied().unwrap_or(false))
        .count();
    let blocking_reason = if candidates.is_empty() {
        "no reverse-map pass candidates".to_owned()
    } else if tested >= budget {
        let est = candidates
            .first()
            .and_then(|(t, p)| graph.pass_of(t, *p))
            .map_or(0, |pass| {
                graph.pass_branch_estimate(effect, &pass, shader_res)
            });
        format!("budget exhausted (top pass branch estimate: {est})")
    } else {
        "candidate space exhausted without matching request_id".to_owned()
    };
    UnsolvedShader {
        shader_index,
        remaining_requests: remaining,
        candidates_tested: tested,
        top_candidate,
        bound_textures,
        blocking_reason,
    }
}

/// Solves all remaining target `request_id`s for one `SHADER` record.
pub(super) fn solve_one_shader(
    inputs: &ShaderInputs<'_>,
    graph: &EffectGraph,
    fps: &PackageFingerprints,
    target: &ShaderTarget,
    ranked: Option<&ShaderReverseEntry>,
    config: &SolveConfig,
    scratch: &mut SearchScratch,
) -> ShaderSolveOutcome {
    let shader = &inputs.package.shaders[target.shader_index];
    let shader_res = inputs.shader_resource_set(shader);
    let (vs_fp, ps_fp) = (
        target.pvs.and_then(|i| fps.vertex.get(i)),
        target.pps.and_then(|i| fps.pixel.get(i)),
    );
    let ps_flags = ps_fp.map_or(ProgramFlags::empty(), |fp| fp.flags);
    let shader_ctab = collect_shader_ctab(vs_fp, ps_fp);
    let heads = build_head_prefixes(inputs, target.playout_layouts, ps_fp, target.desc);
    let candidates: Vec<(String, usize)> = ranked
        .map(|r| {
            r.candidates
                .iter()
                .map(|c| (c.technique.clone(), c.pass))
                .collect()
        })
        .unwrap_or_default();
    let mut reqs: Vec<TargetReq> = target
        .requests
        .iter()
        .map(|r| TargetReq {
            request_id: r.request_id,
            high: r.high,
            low: r.low,
            solved: false,
        })
        .collect();
    let mut hits = Vec::new();
    let mut tested = 0u64;
    let ctx = ShaderRunCtx {
        inputs,
        graph,
        target,
        ps_fp,
        ps_flags,
        shader_res: &shader_res,
        shader_ctab: &shader_ctab,
        heads: &heads,
        candidates: &candidates,
        max_tex: config.max_texture_slots,
    };
    run_phase_ladder(
        &ctx,
        config.max_candidates_per_shader,
        &mut reqs,
        &mut hits,
        &mut tested,
        scratch,
    );

    let remaining: Vec<u64> = reqs
        .iter()
        .filter(|r| !r.solved)
        .map(|r| r.request_id)
        .collect();
    let residual = (!remaining.is_empty()).then(|| {
        build_residual(
            inputs.effect,
            graph,
            target.shader_index,
            &shader_res,
            &candidates,
            remaining,
            (tested, config.max_candidates_per_shader),
        )
    });

    ShaderSolveOutcome {
        hits,
        residual,
        candidates_tested: tested,
    }
}

struct ShaderRunCtx<'a> {
    inputs: &'a ShaderInputs<'a>,
    graph: &'a EffectGraph,
    target: &'a ShaderTarget,
    ps_fp: Option<&'a ProgramFingerprint>,
    ps_flags: ProgramFlags,
    shader_res: &'a BTreeSet<usize>,
    shader_ctab: &'a BTreeSet<String>,
    heads: &'a [(u32, u32, u32)],
    candidates: &'a [(String, usize)],
    max_tex: usize,
}

fn collect_shader_ctab(
    vs_fp: Option<&ProgramFingerprint>,
    ps_fp: Option<&ProgramFingerprint>,
) -> BTreeSet<String> {
    let mut shader_ctab = BTreeSet::new();
    for fp in [vs_fp, ps_fp].into_iter().flatten() {
        shader_ctab.extend(fp.ctab_names.iter().cloned());
    }
    shader_ctab
}

fn run_phase_ladder(
    ctx: &ShaderRunCtx<'_>,
    max_budget: u64,
    reqs: &mut Vec<TargetReq>,
    hits: &mut Vec<SolvedHit>,
    tested: &mut u64,
    scratch: &mut SearchScratch,
) {
    // Budget-partitioned 3-phase ladder per shader:
    // 1. Strict resources + tight SM3 texture CRCs (40%).
    // 2. Relaxed resources (recovers DCE'd CBUFFER branches like TShadowCast:0) + tight CRCs (75%).
    // 3. Strict resources + full texture CRC domain (100%).
    let phases = [
        (true, true, max_budget.saturating_mul(40) / 100),
        (false, true, max_budget.saturating_mul(75) / 100),
        (true, false, max_budget),
    ];
    let mut last_strict: Option<bool> = None;
    for (strict_res, tight_tex, phase_cap) in phases {
        if *tested >= phase_cap || reqs.iter().all(|r| r.solved) {
            continue;
        }
        if last_strict != Some(strict_res) {
            scratch.slot_cache.clear();
            last_strict = Some(strict_res);
        }
        for (tech, pass_idx) in ctx.candidates {
            if *tested >= phase_cap || reqs.iter().all(|r| r.solved) {
                break;
            }
            let Some(pass) = ctx.graph.pass_of(tech, *pass_idx) else {
                continue;
            };
            let mut active = ActiveSearch {
                inputs: ctx.inputs,
                graph: ctx.graph,
                target: ctx.target,
                ps_fp: ctx.ps_fp,
                ps_flags: ctx.ps_flags,
                shader_res: ctx.shader_res,
                shader_ctab: ctx.shader_ctab,
                heads: ctx.heads,
                reqs: std::mem::take(reqs),
                technique: tech,
                pass_idx: *pass_idx,
                pass,
                budget: phase_cap,
                tested: *tested,
                max_tex: ctx.max_tex,
                strict_res,
                tight_tex,
                hits: std::mem::take(hits),
                scratch: &mut *scratch,
            };
            active.run_pass();
            *reqs = active.reqs;
            *hits = active.hits;
            *tested = active.tested;
        }
    }
}
