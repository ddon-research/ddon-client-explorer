//! Streamed texture-subset XOR evaluation, candidate `D_n` + FNV-1 verification, and
//! `request_words` / `shader_id` confirmation.

use super::crc_gf2::{CrcGf2, fnv1_continue};
use super::matcher::LengthMatcher;
use super::model::{EffectModel, TEX_VALS};
use super::walk::{LeafTemplate, MAX_TEX_SLOTS, SharedEnv, TemplateItem, WorkerState};
use super::{EnumError, EnumeratedHit};
use crate::shader_package::key::{States, request_words, shader_id};

/// Precomputed GF(2) state for one active texture subset `S` of a function leaf.
#[derive(Clone)]
pub(super) struct SubsetPrep {
    pub(super) suffix_len: usize,
    pub(super) base_crc: u32,
    pub(super) active_slots: Vec<usize>,
    pub(super) m_tables: Vec<[u32; TEX_VALS]>,
}

/// Borrowed context passed into the inner texture combination loop.
pub(super) struct LeafEvalCtx<'a, M: LengthMatcher> {
    pub(super) shared: &'a SharedEnv<'a>,
    pub(super) pass_idx: usize,
    pub(super) fn_choices: &'a [(usize, u32)],
    pub(super) template: &'a LeafTemplate,
    pub(super) mask: u64,
    pub(super) active_slots: &'a [usize],
    pub(super) m_tables: &'a [[u32; TEX_VALS]],
    pub(super) matcher: &'a M,
}

/// Returns the exact suffix word count for `template` under active texture `mask`.
pub(super) fn subset_suffix_len(template: &LeafTemplate, mask: u64) -> usize {
    let mut len = template.fixed_count;
    for item in &template.items {
        if let TemplateItem::Tex(s) = *item
            && (mask >> s) & 1 != 0
        {
            len += 1;
        }
    }
    len
}

/// Precomputes `base_crc` and per-slot suffix-position XOR tables `M_{n-1-p}[v]` for `mask`.
pub(super) fn prepare_subset(
    model: &EffectModel,
    crc: &CrcGf2,
    template: &LeafTemplate,
    mask: u64,
) -> SubsetPrep {
    let suffix_len = subset_suffix_len(template, mask);
    let mut active_slots = Vec::new();
    let mut slot_to_active = [usize::MAX; MAX_TEX_SLOTS];
    for (s, slot) in slot_to_active
        .iter_mut()
        .enumerate()
        .take(template.tex_dense.len())
    {
        if (mask >> s) & 1 != 0 {
            *slot = active_slots.len();
            active_slots.push(s);
        }
    }
    let mut m_tables = vec![[0u32; TEX_VALS]; active_slots.len()];
    let mut base_crc = 0u32;
    let mut pos = 0usize;

    for item in &template.items {
        match *item {
            TemplateItem::Fixed(w) => {
                base_crc = crc.run(base_crc, &[w]);
                pos += 1;
            }
            TemplateItem::Tex(s) if (mask >> s) & 1 != 0 => {
                base_crc = crc.run(base_crc, &[0]);
                let dist = suffix_len - 1 - pos;
                let xor_row = model.tex_xor_at(template.tex_dense[s], dist, crc);
                let dst = &mut m_tables[slot_to_active[s]];
                for (d, &x) in dst.iter_mut().zip(&xor_row) {
                    *d ^= x;
                }
                pos += 1;
            }
            TemplateItem::Tex(_) => {}
        }
    }

    SubsetPrep {
        suffix_len,
        base_crc,
        active_slots,
        m_tables,
    }
}

/// Evaluates all `2^T` texture subsets of `template` matching `target_len`.
pub(super) fn eval_whole_leaf<'m, M: LengthMatcher + 'm>(
    shared: &SharedEnv<'_>,
    pass_idx: usize,
    fn_choices: &[(usize, u32)],
    template: &LeafTemplate,
    target_len: Option<usize>,
    get_matcher: &impl Fn(usize) -> Result<Option<&'m M>, EnumError>,
    worker: &mut WorkerState,
) -> Result<(), EnumError> {
    let t_count = template.tex_dense.len();
    for mask in 0..(1u64 << t_count) {
        let len = subset_suffix_len(template, mask);
        if target_len.is_some_and(|want| want != len) {
            continue;
        }
        let Some(matcher) = get_matcher(len)? else {
            continue;
        };
        let prep = prepare_subset(shared.model, shared.crc, template, mask);
        let ctx = LeafEvalCtx {
            shared,
            pass_idx,
            fn_choices,
            template,
            mask,
            active_slots: &prep.active_slots,
            m_tables: &prep.m_tables,
            matcher,
        };
        eval_split_prefix(&ctx, prep.base_crc, &[], worker)?;
    }
    Ok(())
}

/// Evaluates all combinations of the remaining texture slots after fixing `prefix_vals`.
pub(super) fn eval_split_prefix<M: LengthMatcher>(
    ctx: &LeafEvalCtx<'_, M>,
    base_crc: u32,
    prefix_vals: &[u8],
    worker: &mut WorkerState,
) -> Result<(), EnumError> {
    let mut vals = [0u8; MAX_TEX_SLOTS];
    let mut acc_crc = base_crc;
    for (idx, &v) in prefix_vals.iter().enumerate() {
        vals[idx] = v;
        acc_crc ^= ctx.m_tables[idx][usize::from(v)];
    }
    let k = ctx.active_slots.len();
    let start = prefix_vals.len();
    let combos = 16u64.pow(u32::try_from(k - start).unwrap_or(0));
    worker.by_pass[ctx.pass_idx].0 += combos;
    eval_tex_tail(ctx, start, k, acc_crc, &mut vals, worker)
}

fn eval_tex_tail<M: LengthMatcher>(
    ctx: &LeafEvalCtx<'_, M>,
    depth: usize,
    k: usize,
    crc_acc: u32,
    vals: &mut [u8; MAX_TEX_SLOTS],
    worker: &mut WorkerState,
) -> Result<(), EnumError> {
    if depth == k {
        if ctx.matcher.contains_crc(crc_acc) {
            return verify_candidate(ctx, crc_acc, &vals[..k], worker);
        }
        return Ok(());
    }
    if depth + 1 == k {
        for (v, &xor_w) in ctx.m_tables[depth].iter().enumerate() {
            let crc0 = crc_acc ^ xor_w;
            if ctx.matcher.contains_crc(crc0) {
                vals[depth] = u8::try_from(v).unwrap_or(0);
                verify_candidate(ctx, crc0, &vals[..k], worker)?;
            }
        }
        return Ok(());
    }
    if depth + 2 == k {
        let m_a = &ctx.m_tables[depth];
        let m_b = &ctx.m_tables[depth + 1];
        for (va, &xor_a) in m_a.iter().enumerate() {
            let mid = crc_acc ^ xor_a;
            for (vb, &xor_b) in m_b.iter().enumerate() {
                let crc0 = mid ^ xor_b;
                if ctx.matcher.contains_crc(crc0) {
                    vals[depth] = u8::try_from(va).unwrap_or(0);
                    vals[depth + 1] = u8::try_from(vb).unwrap_or(0);
                    verify_candidate(ctx, crc0, &vals[..k], worker)?;
                }
            }
        }
        return Ok(());
    }
    for v in 0..TEX_VALS {
        vals[depth] = u8::try_from(v).unwrap_or(0);
        let next_crc = crc_acc ^ ctx.m_tables[depth][v];
        eval_tex_tail(ctx, depth + 1, k, next_crc, vals, worker)?;
    }
    Ok(())
}

#[cold]
fn verify_candidate<M: LengthMatcher>(
    ctx: &LeafEvalCtx<'_, M>,
    crc0: u32,
    chosen_vals: &[u8],
    worker: &mut WorkerState,
) -> Result<(), EnumError> {
    let entries = ctx.matcher.lookup_dn(crc0);
    if entries.is_empty() {
        return Ok(());
    }
    worker.by_pass[ctx.pass_idx].1 += u64::try_from(entries.len()).unwrap_or(0);
    let mut slot_vals = [0u8; MAX_TEX_SLOTS];
    for (&slot_idx, &val) in ctx.active_slots.iter().zip(chosen_vals) {
        slot_vals[slot_idx] = val;
    }

    worker.scratch_words.clear();
    for item in &ctx.template.items {
        match *item {
            TemplateItem::Fixed(w) => worker.scratch_words.push(w),
            TemplateItem::Tex(s) if (ctx.mask >> s) & 1 != 0 => {
                let word = ctx
                    .shared
                    .model
                    .tex_state_word(ctx.template.tex_dense[s], usize::from(slot_vals[s]));
                worker.scratch_words.push(word);
            }
            TemplateItem::Tex(_) => {}
        }
    }

    for &packed in entries {
        let head_idx = usize::try_from((packed >> 16) & 0xffff).unwrap_or(0);
        let table_idx = usize::try_from(packed & 0xffff).unwrap_or(0);
        let head_info = &ctx.shared.pkg.heads[head_idx];
        let table_entry = &ctx.shared.pkg.table[table_idx];
        if fnv1_continue(head_info.fnv, &worker.scratch_words) != table_entry.low32 {
            continue;
        }
        confirm_with_schema(ctx, &slot_vals, head_idx, table_idx, worker)?;
    }
    Ok(())
}

#[cold]
fn confirm_with_schema<M: LengthMatcher>(
    ctx: &LeafEvalCtx<'_, M>,
    slot_vals: &[u8; MAX_TEX_SLOTS],
    head_idx: usize,
    table_idx: usize,
    worker: &mut WorkerState,
) -> Result<(), EnumError> {
    let mut fn_choices = ctx.fn_choices.to_vec();
    fn_choices.sort_unstable_by_key(|&(slot, _)| slot);
    let mut tex_choices = Vec::new();
    for (s, &dense_tex) in ctx.template.tex_dense.iter().enumerate() {
        if (ctx.mask >> s) & 1 != 0 {
            let tex_obj = ctx.shared.model.tex_objs[dense_tex];
            let tex_word = ctx
                .shared
                .model
                .tex_state_word(dense_tex, usize::from(slot_vals[s]));
            tex_choices.push((tex_obj, tex_word));
        }
    }
    tex_choices.sort_unstable_by_key(|&(tex_obj, _)| tex_obj);

    let mut states = States::defaults(ctx.shared.effect);
    for &(slot, crc_val) in &fn_choices {
        states.set(slot, crc_val)?;
    }
    for &(tex_obj, tex_word) in &tex_choices {
        states.set(tex_obj, tex_word)?;
    }
    let pass = &ctx.shared.passes[ctx.pass_idx];
    let head_info = &ctx.shared.pkg.heads[head_idx];
    let table_entry = &ctx.shared.pkg.table[table_idx];
    let full_words = request_words(ctx.shared.effect, &pass.pass, &states, &head_info.head)?;
    if shader_id(&full_words) != table_entry.id {
        return Ok(());
    }
    let head_len = head_info.words.len();
    let suffix_words = full_words.get(head_len..).unwrap_or_default().to_vec();
    worker.hits.push(EnumeratedHit {
        request_id: table_entry.id,
        shader_index: table_entry.shader_index,
        technique: pass.technique_name.clone(),
        pass: pass.pass_index,
        head_words: head_info.words.clone(),
        suffix_words,
        layouts: head_info.head.layouts,
        encode_targets: head_info.head.encode_targets,
        fn_choices,
        tex_choices,
    });
    Ok(())
}
