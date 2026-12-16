//! Effect graph preprocessing, texture domain tables, and tier-based pass selection.

use super::crc_gf2::CrcGf2;
use super::{EnumConfig, EnumError, TIER1_TECHNIQUES, TIER2_TECHNIQUES, Tier};
use crate::shader::{Effect, FUNCTION, HANDLE_ID_SHIFT, Pass, TECHNIQUE, TEXTURE, object_id};
use crate::shader_package::key::{TextureUsage, texture_crc};
use std::collections::{BTreeMap, BTreeSet};

/// High 20 bits of an object handle or state word.
pub(super) const ID_BITS: u32 = 0xffff_f000;
/// Low 12 bits indexing `Effect::objects`.
pub(super) const INDEX_BITS: usize = 0xfff;
/// Number of distinct non-unset `texture_crc` values in the PC layout.
pub(super) const TEX_VALS: usize = 16;
/// Number of suffix word distances with precomputed per-texture XOR tables.
pub(super) const TEX_DIST_LIMIT: usize = 32;

/// Preprocessed effect graph and texture CRC tables.
pub(super) struct EffectModel {
    pub(super) fdeps: Vec<Vec<usize>>,
    pub(super) odeps: Vec<Vec<usize>>,
    pub(super) is_fn: Vec<bool>,
    pub(super) is_tex: Vec<bool>,
    pub(super) idbits: Vec<u32>,
    pub(super) names: Vec<String>,
    pub(super) fn_domain: Vec<Vec<u32>>,
    pub(super) defaults: Vec<u32>,
    pub(super) tex_values: [u32; TEX_VALS],
    pub(super) tex_dense_id: Vec<Option<usize>>,
    pub(super) tex_objs: Vec<usize>,
    pub(super) tex_word_crc0: Vec<[u32; TEX_VALS]>,
    pub(super) tex_xor_dist: Vec<[[u32; TEX_VALS]; TEX_DIST_LIMIT]>,
}

/// One selected pass to enumerate.
#[derive(Clone)]
pub(super) struct PassPlan {
    pub(super) technique_name: String,
    pub(super) pass_index: usize,
    pub(super) pass: Pass,
    pub(super) stages: Vec<u32>,
}

impl EffectModel {
    /// Builds the dependency graph, slot domains, and precomputed texture XOR tables.
    pub(super) fn build(effect: &Effect, crc: &CrcGf2) -> Self {
        let n = effect.objects.len();
        let is_fn: Vec<bool> = effect
            .objects
            .iter()
            .map(|o| o.as_ref().is_some_and(|obj| obj.kind == FUNCTION))
            .collect();
        let is_tex: Vec<bool> = effect
            .objects
            .iter()
            .map(|o| o.as_ref().is_some_and(|obj| obj.kind == TEXTURE))
            .collect();
        let names: Vec<String> = (0..n).map(|i| effect.name_of(i)).collect();
        let idbits: Vec<u32> = effect
            .objects
            .iter()
            .map(|o| {
                o.as_ref()
                    .and_then(|obj| obj.name.as_ref())
                    .map_or(0, |name| {
                        (object_id(name.as_bytes()) << HANDLE_ID_SHIFT) & ID_BITS
                    })
            })
            .collect();
        let (fdeps, odeps, slots) = collect_deps(effect, &is_fn);
        let fn_domain = build_fn_domains(effect, n, &is_fn, &names, &idbits, &slots);
        let defaults = (0..n)
            .map(|i| {
                if is_fn[i] {
                    u32::try_from(i).unwrap_or(0)
                } else {
                    0
                }
            })
            .collect();
        let tex_values = collect_tex_values();
        let (tex_dense_id, tex_objs, tex_word_crc0, tex_xor_dist) =
            build_tex_tables(&is_tex, &idbits, &tex_values, crc);

        Self {
            fdeps,
            odeps,
            is_fn,
            is_tex,
            idbits,
            names,
            fn_domain,
            defaults,
            tex_values,
            tex_dense_id,
            tex_objs,
            tex_word_crc0,
            tex_xor_dist,
        }
    }

    /// Returns the 16 XOR contributions `A_dist(crc_0(tex_word))` for a dense texture slot.
    #[inline]
    pub(super) fn tex_xor_at(
        &self,
        dense_tex: usize,
        dist: usize,
        crc: &CrcGf2,
    ) -> [u32; TEX_VALS] {
        if let Some(row) = self.tex_xor_dist[dense_tex].get(dist) {
            return *row;
        }
        let mut out = [0u32; TEX_VALS];
        for (slot, &crc0) in out.iter_mut().zip(&self.tex_word_crc0[dense_tex]) {
            *slot = crc.carry_zeros(crc0, dist);
        }
        out
    }

    /// Returns the full state word `idbits | tex_value` for a dense texture and value index.
    #[inline]
    pub(super) fn tex_state_word(&self, dense_tex: usize, val_idx: usize) -> u32 {
        let obj = self.tex_objs[dense_tex];
        self.idbits[obj] | self.tex_values[val_idx]
    }
}

fn collect_deps(
    effect: &Effect,
    is_fn: &[bool],
) -> (Vec<Vec<usize>>, Vec<Vec<usize>>, BTreeSet<usize>) {
    let n = effect.objects.len();
    let mut fdeps = vec![Vec::new(); n];
    let mut odeps = vec![Vec::new(); n];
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
            }
        }
    }
    (fdeps, odeps, slots)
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

fn collect_tex_values() -> [u32; TEX_VALS] {
    let set: BTreeSet<u32> = (0..=u8::MAX)
        .flat_map(|fmt| {
            [
                texture_crc(fmt, TextureUsage::DEFAULT),
                texture_crc(fmt, TextureUsage::RENDER_TARGET),
            ]
        })
        .collect();
    let mut out = [0u32; TEX_VALS];
    for (slot, val) in out.iter_mut().zip(set) {
        *slot = val;
    }
    out
}

type TexTables = (
    Vec<Option<usize>>,
    Vec<usize>,
    Vec<[u32; TEX_VALS]>,
    Vec<[[u32; TEX_VALS]; TEX_DIST_LIMIT]>,
);

fn build_tex_tables(
    is_tex: &[bool],
    idbits: &[u32],
    tex_values: &[u32; TEX_VALS],
    crc: &CrcGf2,
) -> TexTables {
    let mut tex_dense_id = vec![None; is_tex.len()];
    let mut tex_objs = Vec::new();
    let mut tex_word_crc0 = Vec::new();
    let mut tex_xor_dist = Vec::new();

    for (obj, &flag) in is_tex.iter().enumerate() {
        if !flag {
            continue;
        }
        let dense = tex_objs.len();
        tex_dense_id[obj] = Some(dense);
        tex_objs.push(obj);

        let mut base = [0u32; TEX_VALS];
        for (v, &val) in tex_values.iter().enumerate() {
            base[v] = crc.run(0, &[idbits[obj] | val]);
        }
        tex_word_crc0.push(base);

        let mut dists = [[0u32; TEX_VALS]; TEX_DIST_LIMIT];
        for (dist, row) in dists.iter_mut().enumerate() {
            for (v, &crc0) in base.iter().enumerate() {
                row[v] = crc.carry_zeros(crc0, dist);
            }
        }
        tex_xor_dist.push(dists);
    }

    (tex_dense_id, tex_objs, tex_word_crc0, tex_xor_dist)
}

/// Selects passes matching `config` from `effect`.
pub(super) fn select_passes(
    effect: &Effect,
    model: &EffectModel,
    head_count: usize,
    config: &EnumConfig,
) -> Result<Vec<PassPlan>, EnumError> {
    let mut by_name: BTreeMap<&str, (usize, Vec<Pass>)> = BTreeMap::new();
    for (ti, obj_opt) in effect.objects.iter().enumerate() {
        let Some(obj) = obj_opt.as_ref().filter(|o| o.kind == TECHNIQUE) else {
            continue;
        };
        let Ok(passes) = obj.passes() else {
            continue;
        };
        by_name.insert(model.names[ti].as_str(), (ti, passes));
    }

    for name in &config.techniques {
        if !by_name.contains_key(name.as_str()) {
            return Err(EnumError::UnknownTechnique(name.clone()));
        }
    }

    let mut selected = Vec::new();
    for (name, (_, passes)) in by_name {
        if !technique_matches(name, effect, model, &passes, head_count, config) {
            continue;
        }
        for (pi, pass) in passes.into_iter().enumerate() {
            if should_skip_pass(name, pi, config) {
                continue;
            }
            let stages = resolve_stages(effect, &pass)?;
            selected.push(PassPlan {
                technique_name: name.to_owned(),
                pass_index: pi,
                pass,
                stages,
            });
        }
    }
    Ok(selected)
}

fn technique_matches(
    name: &str,
    effect: &Effect,
    model: &EffectModel,
    passes: &[Pass],
    head_count: usize,
    config: &EnumConfig,
) -> bool {
    if !config.techniques.is_empty() {
        return config.techniques.iter().any(|t| t == name);
    }
    let tier = config.tier.unwrap_or(Tier::Tier1);
    match tier {
        Tier::Small => census_log10(effect, model, passes, head_count) <= 12.0,
        Tier::Tier1 => TIER1_TECHNIQUES.contains(&name),
        Tier::Tier2 => TIER2_TECHNIQUES.contains(&name),
        Tier::AllTractable => {
            TIER1_TECHNIQUES.contains(&name)
                || TIER2_TECHNIQUES.contains(&name)
                || name == "TSoftBody"
                || census_log10(effect, model, passes, head_count) <= 12.0
        }
    }
}

fn should_skip_pass(name: &str, pass_index: usize, config: &EnumConfig) -> bool {
    if let Some(ref allow) = config.passes
        && !allow.contains(&pass_index)
    {
        return true;
    }
    config.techniques.is_empty()
        && config.tier == Some(Tier::AllTractable)
        && name == "TSoftBody"
        && pass_index == 20
}

fn resolve_stages(effect: &Effect, pass: &Pass) -> Result<Vec<u32>, EnumError> {
    let mut stages = Vec::new();
    for handle in pass.stages().into_iter().filter(|h| *h != 0) {
        let index = effect.object_index_by_handle(handle)?;
        let index_u32 = u32::try_from(index).unwrap_or(0);
        stages.push((handle & ID_BITS) | index_u32);
    }
    Ok(stages)
}

/// Union upper-bound `log10` of a technique's space, used to classify `Tier::Small`.
fn census_log10(effect: &Effect, model: &EffectModel, passes: &[Pass], head_count: usize) -> f64 {
    let head_u32 = u32::try_from(head_count.max(1)).unwrap_or(u32::MAX);
    let head_space = f64::from(head_u32).log10();
    let mut total_log = f64::NEG_INFINITY;
    for pass in passes {
        let pass_log = pass_census_log10(effect, model, pass, head_space);
        total_log = log10_add(total_log, pass_log);
    }
    total_log
}

fn pass_census_log10(effect: &Effect, model: &EffectModel, pass: &Pass, head_log: f64) -> f64 {
    let mut fn_slots: BTreeMap<usize, usize> = BTreeMap::new();
    let mut textures = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut stack: Vec<usize> = pass
        .stages()
        .into_iter()
        .filter(|h| *h != 0)
        .filter_map(|h| effect.object_index_by_handle(h).ok())
        .collect();

    while let Some(f) = stack.pop() {
        if !seen.insert(f) || !model.is_fn.get(f).copied().unwrap_or(false) {
            continue;
        }
        for &d in &model.fdeps[f] {
            if model.fn_domain[d].is_empty() {
                stack.push(d);
            } else {
                fn_slots.insert(d, model.fn_domain[d].len());
                for &crc in &model.fn_domain[d] {
                    stack.push(usize::try_from(crc).unwrap_or(0) & INDEX_BITS);
                }
            }
        }
        for &d in &model.odeps[f] {
            if model.is_tex.get(d).copied().unwrap_or(false) {
                textures.insert(d);
            }
        }
    }

    let fn_log: f64 = fn_slots
        .values()
        .map(|&c| f64::from(u32::try_from(c).unwrap_or(u32::MAX)).log10())
        .sum();
    let tex_u32 = u32::try_from(textures.len()).unwrap_or(u32::MAX);
    let tex_log = f64::from(tex_u32) * 27.0f64.log10();
    fn_log + tex_log + head_log
}

fn log10_add(a: f64, b: f64) -> f64 {
    if a == f64::NEG_INFINITY {
        return b;
    }
    if b == f64::NEG_INFINITY {
        return a;
    }
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    hi + (1.0 + 10.0f64.powf(lo - hi)).log10()
}
