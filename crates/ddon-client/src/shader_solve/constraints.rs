//! Effect dependency graph, `SHADER::resources`-based branch pruning, and active texture slot
//! extraction for `shader_solve`.

use super::sm3_fingerprint::{ProgramFlags, TexCrcOrders};
use crate::shader::{
    CBUFFER, Effect, FUNCTION, HANDLE_ID_SHIFT, Pass, SAMPLER, SAMPLERCMP, Sequence, Statement,
    TECHNIQUE, TEXTURE, object_id,
};
use crate::shader_package::key::{TextureUsage, texture_crc};
use rustc_hash::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};

const ID_BITS: u32 = 0xffff_f000;
const INDEX_BITS: usize = 0xfff;
const MAX_DEPTH: usize = 64;
const INTRINSIC_CLIP: u16 = 14;
const INJECTED_CBUFFERS: [&str; 9] = [
    "CBScreen",
    "CBViewProjection",
    "CBHDRFactor",
    "CBROPTest",
    "CBDissolve",
    "CBFog",
    "CBAmbient",
    "CBLightMask",
    "CBSkinning",
];

/// Precomputed `.mfx` object graph used to prune function-slot branches per shader.
pub(super) struct EffectGraph {
    pub(super) is_fn: Vec<bool>,
    pub(super) is_tex: Vec<bool>,
    pub(super) names: Vec<String>,
    pub(super) idbits: Vec<u32>,
    pub(super) fdeps: Vec<Vec<usize>>,
    pub(super) odeps: Vec<Vec<usize>>,
    pub(super) fn_domain: Vec<Vec<u32>>,
    pub(super) direct_tex_or_samp: Vec<BTreeSet<usize>>,
    pub(super) direct_cbuffers: Vec<BTreeSet<usize>>,
    pub(super) direct_ctab: Vec<BTreeSet<String>>,
    pub(super) has_clip: Vec<bool>,
    pub(super) passes_by_key: FxHashMap<(String, usize), Pass>,
    pub(super) tex_orders: TexCrcOrders,
}

impl EffectGraph {
    pub(super) fn build(effect: &Effect) -> Self {
        let n = effect.objects.len();
        let mut is_fn = vec![false; n];
        let mut is_tex = vec![false; n];
        let mut is_tex_or_samp = vec![false; n];
        let mut is_non_injected_cbuf = vec![false; n];
        let mut names = Vec::with_capacity(n);
        let mut idbits = vec![0u32; n];
        let mut passes_by_key = FxHashMap::default();

        for (i, obj_opt) in effect.objects.iter().enumerate() {
            let name = effect.name_of(i);
            if let Some(obj) = obj_opt.as_ref() {
                is_fn[i] = obj.kind == FUNCTION;
                is_tex[i] = obj.kind == TEXTURE;
                is_tex_or_samp[i] = matches!(obj.kind, TEXTURE | SAMPLER | SAMPLERCMP);
                is_non_injected_cbuf[i] =
                    obj.kind == CBUFFER && !INJECTED_CBUFFERS.contains(&name.as_str());
                if let Some(raw_name) = obj.name.as_ref() {
                    idbits[i] = (object_id(raw_name.as_bytes()) << HANDLE_ID_SHIFT) & ID_BITS;
                }
                if obj.kind == TECHNIQUE
                    && let Ok(passes) = obj.passes()
                {
                    for (pi, pass) in passes.into_iter().enumerate() {
                        passes_by_key.insert((name.clone(), pi), pass);
                    }
                }
            }
            names.push(name);
        }

        let (fdeps, odeps, direct_tex_or_samp, direct_cbuffers, slots) =
            collect_deps(effect, &is_fn, &is_tex_or_samp, &is_non_injected_cbuf);
        let (direct_ctab, has_clip) = collect_fn_signals(effect, &is_fn, &names);
        let fn_domain = build_fn_domains(effect, n, &is_fn, &names, &idbits, &slots);
        let tex_values = collect_tex_values();
        let tex_orders = TexCrcOrders::build(&tex_values);

        Self {
            is_fn,
            is_tex,
            names,
            idbits,
            fdeps,
            odeps,
            fn_domain,
            direct_tex_or_samp,
            direct_cbuffers,
            direct_ctab,
            has_clip,
            passes_by_key,
            tex_orders,
        }
    }

    pub(super) fn pass_of(&self, technique: &str, pass: usize) -> Option<Pass> {
        self.passes_by_key
            .get(&(technique.to_owned(), pass))
            .copied()
    }

    pub(super) fn stage_words(effect: &Effect, pass: &Pass) -> Vec<(usize, u32)> {
        let mut out = Vec::new();
        for handle in pass.stages().into_iter().filter(|&h| h != 0) {
            if let Ok(index) = effect.object_index_by_handle(handle) {
                let idx_u32 = u32::try_from(index).unwrap_or(0);
                out.push((index, (handle & ID_BITS) | idx_u32));
            }
        }
        out
    }

    /// Returns pruned and resource/`CTAB`/SM3-scored candidate function CRCs for `slot`.
    pub(super) fn slot_candidates(
        &self,
        slot: usize,
        shader_res: &BTreeSet<usize>,
        shader_ctab: &BTreeSet<String>,
        ps_flags: ProgramFlags,
        strict_res: bool,
    ) -> Vec<u32> {
        let domain = &self.fn_domain[slot];
        if domain.is_empty() {
            return vec![u32::try_from(slot).unwrap_or(0)];
        }
        let want_clip = ps_flags.contains(ProgramFlags::TEXKILL);
        let want_vface = ps_flags.contains(ProgramFlags::VFACE);
        let mut kept: Vec<(i32, usize, u32)> = Vec::with_capacity(domain.len());
        let mut fallback: Vec<(i32, usize, u32)> = Vec::with_capacity(domain.len());
        for &crc in domain {
            let fn_idx = usize::try_from(crc).unwrap_or(0) & INDEX_BITS;
            let tex_deps = self.direct_tex_or_samp.get(fn_idx);
            let cb_deps = self.direct_cbuffers.get(fn_idx);
            let tex_ok = tex_deps.is_none_or(|deps| deps.is_subset(shader_res));
            let cb_ok = cb_deps.is_none_or(|deps| deps.is_subset(shader_res));
            let res_hits = tex_deps.map_or(0, |d| d.intersection(shader_res).count())
                + cb_deps.map_or(0, |d| d.intersection(shader_res).count());
            let ctab_hits = self
                .direct_ctab
                .get(fn_idx)
                .map_or(0, |d| d.intersection(shader_ctab).count());
            let clip_here = self.has_clip.get(fn_idx).copied().unwrap_or(false);
            let sm3_bonus = if clip_here && want_clip {
                4
            } else if clip_here && !want_clip {
                -4
            } else {
                0
            } + if want_vface
                && self
                    .names
                    .get(fn_idx)
                    .is_some_and(|n| n.contains("TwoSided"))
            {
                3
            } else {
                0
            };
            let score = sm3_bonus + i32::try_from(ctab_hits * 2 + res_hits).unwrap_or(i32::MAX / 2);
            if tex_ok && cb_ok {
                kept.push((score, ctab_hits + res_hits, crc));
            } else {
                fallback.push((score, ctab_hits + res_hits, crc));
            }
        }
        kept.sort_by_key(|a| std::cmp::Reverse((a.0, a.1)));
        fallback.sort_by_key(|a| std::cmp::Reverse((a.0, a.1)));
        if strict_res {
            let chosen = if kept.is_empty() { fallback } else { kept };
            chosen.into_iter().map(|(_, _, crc)| crc).collect()
        } else {
            kept.into_iter()
                .chain(fallback)
                .map(|(_, _, crc)| crc)
                .collect()
        }
    }

    /// Computes a conservative function-slot upper bound for residual reporting.
    pub(super) fn pass_branch_estimate(
        &self,
        effect: &Effect,
        pass: &Pass,
        shader_res: &BTreeSet<usize>,
    ) -> u64 {
        let empty_ctab = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut stack: Vec<usize> = pass
            .stages()
            .into_iter()
            .filter(|&h| h != 0)
            .filter_map(|h| effect.object_index_by_handle(h).ok())
            .collect();
        let mut product = 1u64;
        while let Some(f) = stack.pop() {
            if !seen.insert(f) || !self.is_fn.get(f).copied().unwrap_or(false) {
                continue;
            }
            for &d in &self.fdeps[f] {
                if self.fn_domain[d].is_empty() {
                    stack.push(d);
                } else {
                    let cands = self.slot_candidates(
                        d,
                        shader_res,
                        &empty_ctab,
                        ProgramFlags::empty(),
                        true,
                    );
                    let factor = u64::try_from(cands.len().max(1)).unwrap_or(1);
                    product = product.saturating_mul(factor);
                    for crc in cands {
                        stack.push(usize::try_from(crc).unwrap_or(0) & INDEX_BITS);
                    }
                }
            }
        }
        product
    }
}

fn collect_fn_signals(
    effect: &Effect,
    is_fn: &[bool],
    names: &[String],
) -> (Vec<BTreeSet<String>>, Vec<bool>) {
    let n = effect.objects.len();
    let bodies = effect.function_bodies();
    let mut direct_ctab = vec![BTreeSet::new(); n];
    let mut has_clip = vec![false; n];
    for (i, obj_opt) in effect.objects.iter().enumerate() {
        if !is_fn[i] {
            continue;
        }
        let Some(obj) = obj_opt.as_ref() else {
            continue;
        };
        if let Ok(func) = obj.function() {
            for &dep in &func.depends {
                let d = usize::from(dep);
                if let Some(dep_obj) = effect.object(d)
                    && matches!(dep_obj.kind, TEXTURE | SAMPLER | SAMPLERCMP)
                    && let Some(name) = names.get(d)
                {
                    direct_ctab[i].insert(name.clone());
                }
            }
        }
        let Some(Ok(body)) = bodies.get(&i) else {
            continue;
        };
        if let Some(root) = &body.statement {
            scan_stmt_signals(effect, root, &mut direct_ctab[i], &mut has_clip[i]);
        }
    }
    (direct_ctab, has_clip)
}

fn scan_stmt_signals(
    effect: &Effect,
    root: &Statement,
    ctab: &mut BTreeSet<String>,
    has_clip: &mut bool,
) {
    let mut stack: Vec<&Statement> = vec![root];
    while let Some(stmt) = stack.pop() {
        match stmt {
            Statement::Block { statements, .. } => stack.extend(statements.iter()),
            Statement::Declaration { initializer, .. } => {
                if let Some(expr) = initializer {
                    scan_expr_signals(effect, &expr.sequences, ctab, has_clip);
                }
            }
            Statement::Expression(expr) | Statement::Return(Some(expr)) => {
                scan_expr_signals(effect, &expr.sequences, ctab, has_clip);
            }
            Statement::If {
                condition,
                then,
                otherwise,
                ..
            } => {
                scan_expr_signals(effect, &condition.sequences, ctab, has_clip);
                stack.push(then.as_ref());
                if let Some(els) = otherwise {
                    stack.push(els.as_ref());
                }
            }
            Statement::While {
                condition, body, ..
            }
            | Statement::Do {
                condition, body, ..
            } => {
                scan_expr_signals(effect, &condition.sequences, ctab, has_clip);
                stack.push(body.as_ref());
            }
            Statement::For {
                initializers,
                condition,
                iterators,
                body,
                ..
            } => {
                stack.extend(initializers.iter());
                if let Some(cond) = condition {
                    scan_expr_signals(effect, &cond.sequences, ctab, has_clip);
                }
                stack.extend(iterators.iter());
                stack.push(body.as_ref());
            }
            Statement::Switch { selector, body, .. } => {
                scan_expr_signals(effect, &selector.sequences, ctab, has_clip);
                stack.push(body.as_ref());
            }
            Statement::Discard => *has_clip = true,
            Statement::Case(_)
            | Statement::Break
            | Statement::Return(None)
            | Statement::Continue
            | Statement::Empty => {}
        }
    }
}

fn scan_expr_signals(
    effect: &Effect,
    seqs: &[Sequence],
    ctab: &mut BTreeSet<String>,
    has_clip: &mut bool,
) {
    for &seq in seqs {
        match seq {
            Sequence::Variable { cbuffer, variable } => {
                if let Some(obj) = effect.object(usize::from(cbuffer))
                    && obj.kind == CBUFFER
                    && let Some(cb) = obj.constant_buffer()
                    && let Some(var) = cb.variables.get(usize::from(variable))
                    && let Some(name) = var.name.as_ref()
                {
                    ctab.insert(String::from_utf8_lossy(name.as_bytes()).into_owned());
                }
            }
            Sequence::Intrinsic { intrinsic, .. } if intrinsic == INTRINSIC_CLIP => {
                *has_clip = true;
            }
            _ => {}
        }
    }
}

type DepsOut = (
    Vec<Vec<usize>>,
    Vec<Vec<usize>>,
    Vec<BTreeSet<usize>>,
    Vec<BTreeSet<usize>>,
    BTreeSet<usize>,
);

fn collect_deps(
    effect: &Effect,
    is_fn: &[bool],
    is_tex_or_samp: &[bool],
    is_non_injected_cbuf: &[bool],
) -> DepsOut {
    let n = effect.objects.len();
    let mut fdeps = vec![Vec::new(); n];
    let mut odeps = vec![Vec::new(); n];
    let mut direct_tex_or_samp = vec![BTreeSet::new(); n];
    let mut direct_cbuffers = vec![BTreeSet::new(); n];
    let mut slots = BTreeSet::new();
    for (i, obj_opt) in effect.objects.iter().enumerate() {
        let Some(obj) = obj_opt.as_ref().filter(|o| o.kind == FUNCTION) else {
            continue;
        };
        let Ok(func) = obj.function() else {
            continue;
        };
        for dep in func.depends {
            let d = usize::from(dep);
            if is_fn.get(d).copied().unwrap_or(false) {
                fdeps[i].push(d);
                slots.insert(d);
            } else {
                odeps[i].push(d);
                if is_tex_or_samp.get(d).copied().unwrap_or(false) {
                    direct_tex_or_samp[i].insert(d);
                }
                if is_non_injected_cbuf.get(d).copied().unwrap_or(false) {
                    direct_cbuffers[i].insert(d);
                }
            }
        }
    }
    (fdeps, odeps, direct_tex_or_samp, direct_cbuffers, slots)
}

fn build_fn_domains(
    effect: &Effect,
    n: usize,
    is_fn: &[bool],
    names: &[String],
    idbits: &[u32],
    slots: &BTreeSet<usize>,
) -> Vec<Vec<u32>> {
    let mut ref_by_slot: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (target_slot, ref_fn) in effect.reference_functions() {
        if is_fn.get(ref_fn).copied().unwrap_or(false) {
            ref_by_slot.entry(target_slot).or_default().push(ref_fn);
        }
    }
    let mut fn_domain = vec![Vec::new(); n];
    for &i in slots {
        let mut candidates = vec![i];
        let mut j = i + 1;
        while j < n && is_fn[j] && !slots.contains(&j) && names[j].starts_with(&names[i]) {
            candidates.push(j);
            j += 1;
        }
        if let Some(refs) = ref_by_slot.get(&i) {
            for &ref_fn in refs {
                if !candidates.contains(&ref_fn) {
                    candidates.push(ref_fn);
                }
            }
        }
        if candidates.len() > 1 {
            fn_domain[i] = candidates
                .iter()
                .map(|&f| {
                    let idx_u32 = u32::try_from(f).unwrap_or(0);
                    ((idbits[i] ^ idbits[f]) & ID_BITS) | idx_u32
                })
                .collect();
        }
    }
    fn_domain
}

fn collect_tex_values() -> Vec<u32> {
    let set: BTreeSet<u32> = (0..=u8::MAX)
        .flat_map(|fmt| {
            [
                texture_crc(fmt, TextureUsage::DEFAULT),
                texture_crc(fmt, TextureUsage::RENDER_TARGET),
            ]
        })
        .collect();
    set.into_iter().collect()
}

/// Depth guard matching `sShader2::addShaderCRC`.
pub(super) const fn within_depth(depth: usize) -> bool {
    depth <= MAX_DEPTH
}
