//! Parallel streamed DFS over function slots and inner XOR evaluation of texture slots.

use super::crc_gf2::CrcGf2;
use super::eval::{
    LeafEvalCtx, SubsetPrep, eval_split_prefix, eval_whole_leaf, prepare_subset, subset_suffix_len,
};
use super::matcher::{BITSET_WORDS, BitsetLengthView, BloomCache, LengthMatcher, PackageIndex};
use super::model::{EffectModel, ID_BITS, INDEX_BITS, PassPlan, TEX_VALS};
use super::{EnumError, EnumeratedHit, FilterMode};
use crate::shader::Effect;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// Maximum recursion depth for function dependencies (`MAX_DEPTH` in `key.rs`).
const MAX_FN_DEPTH: usize = 64;
/// Maximum number of distinct texture slots per function leaf.
pub(super) const MAX_TEX_SLOTS: usize = 32;
/// Target number of parallel work items when splitting `dfs_fn`.
const TARGET_WORK_ITEMS: usize = 512;
/// Maximum shallow expansion depth when building parallel `dfs_fn` tasks.
const SPLIT_DEPTH_LIMIT: usize = 4;

#[derive(Clone, Copy)]
pub(super) enum TemplateItem {
    Fixed(u32),
    Tex(usize),
}

pub(super) struct LeafTemplate {
    pub(super) items: Vec<TemplateItem>,
    pub(super) tex_dense: Vec<usize>,
    pub(super) fixed_count: usize,
}

#[derive(Clone)]
struct WalkState {
    pass_idx: usize,
    crcs: Vec<u32>,
    chosen: Vec<bool>,
    fn_choices: Vec<(usize, u32)>,
    depth: usize,
}

struct TexSplitTask {
    pass_idx: usize,
    fn_choices: Vec<(usize, u32)>,
    template: Arc<LeafTemplate>,
    mask: u64,
    suffix_len: usize,
    base_crc: u32,
    active_slots: Vec<usize>,
    m_tables: Vec<[u32; TEX_VALS]>,
    prefix_vals: Vec<u8>,
}

enum WorkItem {
    Fn(WalkState),
    TexSplit(TexSplitTask),
}

pub(super) struct RunOutput {
    pub(super) by_pass: Vec<(u64, u64)>,
    pub(super) hits: Vec<EnumeratedHit>,
}

pub(super) struct SharedEnv<'a> {
    pub(super) effect: &'a Effect,
    pub(super) model: &'a EffectModel,
    pub(super) pkg: &'a PackageIndex,
    pub(super) crc: &'a CrcGf2,
    pub(super) passes: &'a [PassPlan],
}

pub(super) struct WorkerState {
    pub(super) by_pass: Vec<(u64, u64)>,
    pub(super) hits: Vec<EnumeratedHit>,
    pub(super) scratch_words: Vec<u32>,
}

impl WorkerState {
    fn new(pass_count: usize) -> Self {
        Self {
            by_pass: vec![(0, 0); pass_count],
            hits: Vec::new(),
            scratch_words: Vec::with_capacity(64),
        }
    }
}

/// Runs streamed enumeration over `passes` using `mode`.
pub(super) fn run_enumeration(env: &RunEnv<'_>, mode: FilterMode) -> Result<RunOutput, EnumError> {
    let shared = SharedEnv {
        effect: env.effect,
        model: env.model,
        pkg: env.pkg,
        crc: env.crc,
        passes: env.passes,
    };
    match mode {
        FilterMode::PlayoutBloom => run_bloom_mode(&shared),
        FilterMode::UnfilteredBitset => run_bitset_mode(&shared),
    }
}

pub(super) struct RunEnv<'a> {
    pub(super) effect: &'a Effect,
    pub(super) model: &'a EffectModel,
    pub(super) pkg: &'a PackageIndex,
    pub(super) crc: &'a CrcGf2,
    pub(super) passes: &'a [PassPlan],
}

fn run_bloom_mode(shared: &SharedEnv<'_>) -> Result<RunOutput, EnumError> {
    let bloom_cache = BloomCache::new();
    let tasks = build_work_items(shared, true)?;
    execute_tasks(shared, &tasks, None, &|len| {
        bloom_cache
            .get_or_build(len, shared.pkg, shared.crc)
            .ok_or(EnumError::SuffixTooLong { len })
            .map(Some)
    })
}

fn run_bitset_mode(shared: &SharedEnv<'_>) -> Result<RunOutput, EnumError> {
    let lengths = collect_active_lengths(shared)?;
    let mut total = RunOutput {
        by_pass: vec![(0, 0); shared.passes.len()],
        hits: Vec::new(),
    };
    let mut bitset = vec![0u64; BITSET_WORDS];
    let tasks = build_work_items(shared, true)?;

    for len in lengths {
        let view = BitsetLengthView::build(shared.pkg, shared.crc, len, &mut bitset);
        let out = execute_tasks(shared, &tasks, Some(len), &|n| {
            Ok(if n == len { Some(&view) } else { None })
        })?;
        for (dst, src) in total.by_pass.iter_mut().zip(out.by_pass) {
            dst.0 += src.0;
            dst.1 += src.1;
        }
        total.hits.extend(out.hits);
    }
    Ok(total)
}

fn build_work_items(
    shared: &SharedEnv<'_>,
    split_large_tex: bool,
) -> Result<Vec<WorkItem>, EnumError> {
    let mut queue: Vec<WalkState> = (0..shared.passes.len())
        .map(|pass_idx| WalkState {
            pass_idx,
            crcs: shared.model.defaults.clone(),
            chosen: vec![false; shared.model.defaults.len()],
            fn_choices: Vec::new(),
            depth: 0,
        })
        .collect();
    let mut items = Vec::new();

    while let Some(mut state) = queue.pop() {
        let pass = &shared.passes[state.pass_idx];
        if let Some(slot) =
            find_next_fn_slot(shared.model, &state.crcs, &state.chosen, &pass.stages)?
        {
            if items.len() + queue.len() < TARGET_WORK_ITEMS && state.depth < SPLIT_DEPTH_LIMIT {
                expand_fn_slot(shared.model, &mut state, slot, &mut queue);
            } else {
                items.push(WorkItem::Fn(state));
            }
        } else {
            let template = Arc::new(build_leaf_template(
                shared.model,
                &state.crcs,
                &pass.stages,
            )?);
            push_leaf_items(shared, &state, &template, split_large_tex, &mut items)?;
        }
    }
    Ok(items)
}

fn expand_fn_slot(
    model: &EffectModel,
    state: &mut WalkState,
    slot: usize,
    queue: &mut Vec<WalkState>,
) {
    state.chosen[slot] = true;
    for &crc_val in &model.fn_domain[slot] {
        let mut child = state.clone();
        child.crcs[slot] = crc_val;
        child.fn_choices.push((slot, crc_val));
        child.depth += 1;
        queue.push(child);
    }
}

fn push_leaf_items(
    shared: &SharedEnv<'_>,
    state: &WalkState,
    template: &Arc<LeafTemplate>,
    split_large_tex: bool,
    items: &mut Vec<WorkItem>,
) -> Result<(), EnumError> {
    let t_count = template.tex_dense.len();
    if t_count > MAX_TEX_SLOTS {
        return Err(EnumError::TooManyTextureSlots {
            technique: shared.passes[state.pass_idx].technique_name.clone(),
            count: t_count,
        });
    }
    if !split_large_tex || t_count < 5 {
        items.push(WorkItem::TexSplit(TexSplitTask {
            pass_idx: state.pass_idx,
            fn_choices: state.fn_choices.clone(),
            template: Arc::clone(template),
            mask: u64::MAX,
            suffix_len: 0,
            base_crc: 0,
            active_slots: Vec::new(),
            m_tables: Vec::new(),
            prefix_vals: Vec::new(),
        }));
        return Ok(());
    }
    for mask in 0..(1u64 << t_count) {
        let prep = prepare_subset(shared.model, shared.crc, template, mask);
        let k = prep.active_slots.len();
        match k.cmp(&5) {
            std::cmp::Ordering::Less => {
                items.push(make_split_task(
                    state.pass_idx,
                    &state.fn_choices,
                    template,
                    mask,
                    prep,
                    Vec::new(),
                ));
            }
            std::cmp::Ordering::Equal => {
                for v0 in 0..u8::try_from(TEX_VALS).unwrap_or(16) {
                    items.push(make_split_task(
                        state.pass_idx,
                        &state.fn_choices,
                        template,
                        mask,
                        prep.clone(),
                        vec![v0],
                    ));
                }
            }
            std::cmp::Ordering::Greater => {
                let limit = u8::try_from(TEX_VALS).unwrap_or(16);
                for v0 in 0..limit {
                    for v1 in 0..limit {
                        items.push(make_split_task(
                            state.pass_idx,
                            &state.fn_choices,
                            template,
                            mask,
                            prep.clone(),
                            vec![v0, v1],
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

fn make_split_task(
    pass_idx: usize,
    fn_choices: &[(usize, u32)],
    template: &Arc<LeafTemplate>,
    mask: u64,
    prep: SubsetPrep,
    prefix_vals: Vec<u8>,
) -> WorkItem {
    WorkItem::TexSplit(TexSplitTask {
        pass_idx,
        fn_choices: fn_choices.to_vec(),
        template: Arc::clone(template),
        mask,
        suffix_len: prep.suffix_len,
        base_crc: prep.base_crc,
        active_slots: prep.active_slots,
        m_tables: prep.m_tables,
        prefix_vals,
    })
}

fn collect_active_lengths(shared: &SharedEnv<'_>) -> Result<BTreeSet<usize>, EnumError> {
    let tasks = build_work_items(shared, false)?;
    let next = AtomicUsize::new(0);
    let threads = thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let results: Vec<Result<BTreeSet<usize>, EnumError>> = thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut lengths = BTreeSet::new();
                    loop {
                        let idx = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = tasks.get(idx) else {
                            break;
                        };
                        match item {
                            WorkItem::Fn(state) => {
                                let mut walk = state.clone();
                                collect_fn_lengths(shared, &mut walk, &mut lengths)?;
                            }
                            WorkItem::TexSplit(task) => {
                                record_template_lengths(&task.template, &mut lengths);
                            }
                        }
                    }
                    Ok(lengths)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    });
    let mut merged = BTreeSet::new();
    for res in results {
        merged.extend(res?);
    }
    Ok(merged)
}

fn collect_fn_lengths(
    shared: &SharedEnv<'_>,
    state: &mut WalkState,
    lengths: &mut BTreeSet<usize>,
) -> Result<(), EnumError> {
    let pass = &shared.passes[state.pass_idx];
    if let Some(slot) = find_next_fn_slot(shared.model, &state.crcs, &state.chosen, &pass.stages)? {
        state.chosen[slot] = true;
        for i in 0..shared.model.fn_domain[slot].len() {
            let crc_val = shared.model.fn_domain[slot][i];
            state.crcs[slot] = crc_val;
            state.fn_choices.push((slot, crc_val));
            collect_fn_lengths(shared, state, lengths)?;
            state.fn_choices.pop();
        }
        state.chosen[slot] = false;
        state.crcs[slot] = shared.model.defaults[slot];
        return Ok(());
    }
    let template = build_leaf_template(shared.model, &state.crcs, &pass.stages)?;
    if template.tex_dense.len() > MAX_TEX_SLOTS {
        return Err(EnumError::TooManyTextureSlots {
            technique: pass.technique_name.clone(),
            count: template.tex_dense.len(),
        });
    }
    record_template_lengths(&template, lengths);
    Ok(())
}

fn record_template_lengths(template: &LeafTemplate, lengths: &mut BTreeSet<usize>) {
    let t_count = template.tex_dense.len();
    for mask in 0..(1u64 << t_count) {
        lengths.insert(subset_suffix_len(template, mask));
    }
}

fn execute_tasks<'m, M: LengthMatcher + 'm>(
    shared: &SharedEnv<'_>,
    tasks: &[WorkItem],
    target_len: Option<usize>,
    get_matcher: &(impl Fn(usize) -> Result<Option<&'m M>, EnumError> + Sync),
) -> Result<RunOutput, EnumError> {
    let next = AtomicUsize::new(0);
    let threads = thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let worker_results: Vec<Result<WorkerState, EnumError>> = thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut worker = WorkerState::new(shared.passes.len());
                    loop {
                        let idx = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = tasks.get(idx) else {
                            break;
                        };
                        run_work_item(shared, item, target_len, get_matcher, &mut worker)?;
                    }
                    Ok(worker)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    });

    let mut total = RunOutput {
        by_pass: vec![(0, 0); shared.passes.len()],
        hits: Vec::new(),
    };
    for res in worker_results {
        let w = res?;
        for (dst, src) in total.by_pass.iter_mut().zip(w.by_pass) {
            dst.0 += src.0;
            dst.1 += src.1;
        }
        total.hits.extend(w.hits);
    }
    Ok(total)
}

fn run_work_item<'m, M: LengthMatcher + 'm>(
    shared: &SharedEnv<'_>,
    item: &WorkItem,
    target_len: Option<usize>,
    get_matcher: &impl Fn(usize) -> Result<Option<&'m M>, EnumError>,
    worker: &mut WorkerState,
) -> Result<(), EnumError> {
    match item {
        WorkItem::Fn(state) => {
            let mut walk = state.clone();
            dfs_fn(shared, &mut walk, target_len, get_matcher, worker)
        }
        WorkItem::TexSplit(task) if task.mask == u64::MAX => eval_whole_leaf(
            shared,
            task.pass_idx,
            &task.fn_choices,
            &task.template,
            target_len,
            get_matcher,
            worker,
        ),
        WorkItem::TexSplit(task) => {
            if target_len.is_some_and(|want| want != task.suffix_len) {
                return Ok(());
            }
            let Some(matcher) = get_matcher(task.suffix_len)? else {
                return Ok(());
            };
            let ctx = LeafEvalCtx {
                shared,
                pass_idx: task.pass_idx,
                fn_choices: &task.fn_choices,
                template: &task.template,
                mask: task.mask,
                active_slots: &task.active_slots,
                m_tables: &task.m_tables,
                matcher,
            };
            eval_split_prefix(&ctx, task.base_crc, &task.prefix_vals, worker)
        }
    }
}

fn dfs_fn<'m, M: LengthMatcher + 'm>(
    shared: &SharedEnv<'_>,
    state: &mut WalkState,
    target_len: Option<usize>,
    get_matcher: &impl Fn(usize) -> Result<Option<&'m M>, EnumError>,
    worker: &mut WorkerState,
) -> Result<(), EnumError> {
    let pass = &shared.passes[state.pass_idx];
    if let Some(slot) = find_next_fn_slot(shared.model, &state.crcs, &state.chosen, &pass.stages)? {
        state.chosen[slot] = true;
        for i in 0..shared.model.fn_domain[slot].len() {
            let crc_val = shared.model.fn_domain[slot][i];
            state.crcs[slot] = crc_val;
            state.fn_choices.push((slot, crc_val));
            dfs_fn(shared, state, target_len, get_matcher, worker)?;
            state.fn_choices.pop();
        }
        state.chosen[slot] = false;
        state.crcs[slot] = shared.model.defaults[slot];
        return Ok(());
    }
    let template = build_leaf_template(shared.model, &state.crcs, &pass.stages)?;
    if template.tex_dense.len() > MAX_TEX_SLOTS {
        return Err(EnumError::TooManyTextureSlots {
            technique: pass.technique_name.clone(),
            count: template.tex_dense.len(),
        });
    }
    eval_whole_leaf(
        shared,
        state.pass_idx,
        &state.fn_choices,
        &template,
        target_len,
        get_matcher,
        worker,
    )
}

fn find_next_fn_slot(
    model: &EffectModel,
    crcs: &[u32],
    chosen: &[bool],
    stages: &[u32],
) -> Result<Option<usize>, EnumError> {
    for &handle in stages {
        if let Some(slot) = find_next_in_fn(model, crcs, chosen, handle, 0)? {
            return Ok(Some(slot));
        }
    }
    Ok(None)
}

fn find_next_in_fn(
    model: &EffectModel,
    crcs: &[u32],
    chosen: &[bool],
    handle: u32,
    depth: usize,
) -> Result<Option<usize>, EnumError> {
    if depth > MAX_FN_DEPTH {
        return Err(EnumError::DependencyCycle);
    }
    let i = usize::try_from(handle).unwrap_or(0) & INDEX_BITS;
    if !model.is_fn.get(i).copied().unwrap_or(false) {
        return Ok(None);
    }
    for &d in &model.fdeps[i] {
        if !model.fn_domain[d].is_empty() && !chosen[d] {
            return Ok(Some(d));
        }
        if let Some(slot) = find_next_in_fn(model, crcs, chosen, crcs[d], depth + 1)? {
            return Ok(Some(slot));
        }
    }
    Ok(None)
}

fn build_leaf_template(
    model: &EffectModel,
    crcs: &[u32],
    stages: &[u32],
) -> Result<LeafTemplate, EnumError> {
    let mut items = Vec::new();
    let mut tex_dense = Vec::new();
    let mut fixed_count = 0usize;
    for &handle in stages {
        append_fn_template(
            model,
            crcs,
            handle,
            0,
            &mut items,
            &mut tex_dense,
            &mut fixed_count,
        )?;
    }
    Ok(LeafTemplate {
        items,
        tex_dense,
        fixed_count,
    })
}

fn append_fn_template(
    model: &EffectModel,
    crcs: &[u32],
    handle: u32,
    depth: usize,
    items: &mut Vec<TemplateItem>,
    tex_dense: &mut Vec<usize>,
    fixed_count: &mut usize,
) -> Result<(), EnumError> {
    if depth > MAX_FN_DEPTH {
        return Err(EnumError::DependencyCycle);
    }
    if handle & ID_BITS != 0 {
        items.push(TemplateItem::Fixed(handle & ID_BITS));
        *fixed_count += 1;
    }
    let i = usize::try_from(handle).unwrap_or(0) & INDEX_BITS;
    if !model.is_fn.get(i).copied().unwrap_or(false) {
        return Ok(());
    }
    for &d in &model.fdeps[i] {
        append_fn_template(
            model,
            crcs,
            crcs[d],
            depth + 1,
            items,
            tex_dense,
            fixed_count,
        )?;
    }
    for &d in &model.odeps[i] {
        if model.is_tex.get(d).copied().unwrap_or(false) {
            if let Some(dense) = model.tex_dense_id[d] {
                let slot_idx =
                    if let Some(pos) = tex_dense.iter().position(|&existing| existing == dense) {
                        pos
                    } else {
                        tex_dense.push(dense);
                        tex_dense.len() - 1
                    };
                items.push(TemplateItem::Tex(slot_idx));
            }
        } else if crcs[d] != 0 {
            items.push(TemplateItem::Fixed(crcs[d]));
            *fixed_count += 1;
        }
    }
    Ok(())
}
