//! Draw-state slot precomputation, distinct request-suffix enumeration, and hash matching.

use super::ID_BITS;
use super::collect::{DrawWrites, MaterialDrawInfo, MaterialSet, RefOverride, enumerate_draws};
use crate::index::parallel;
use crate::shader::{Effect, HANDLE_ID_SHIFT, object_id};
use crate::shader_package::key::{
    AmbientMask, DeferredLight, Dissolve, DrawState, Lighting, PASS_TRANSPARENT, RequestHead,
    States, request_words, shader_id,
};
use rustc_hash::{FxBuildHasher, FxHashMap, FxHashSet};
use std::collections::{BTreeMap, BTreeSet};

/// Sentinel value placed in every state slot when measuring which slots a [`DrawState`] writes.
const SENTINEL: u32 = 0xffff_ffff;

pub(super) type SlotWrites = Vec<(usize, u32)>;

#[derive(Clone)]
pub(super) struct SuffixSource {
    pub(super) set: usize,
    pub(super) pass: usize,
    pub(super) draw: DrawState,
    pub(super) applied_refs: Vec<RefOverride>,
}

pub(super) struct RequestMatch {
    pub(super) id: u64,
    pub(super) shader_index: usize,
    pub(super) suffix_index: usize,
    pub(super) layouts: [u32; 4],
    pub(super) encode_targets: u32,
}

fn build_object_id_map(effect: &Effect) -> FxHashMap<u32, usize> {
    let mut map = FxHashMap::with_capacity_and_hasher(effect.objects.len(), FxBuildHasher);
    for (index, object) in effect.objects.iter().enumerate() {
        if let Some(name) = object.as_ref().and_then(|o| o.name.as_ref()) {
            map.entry(object_id(name.as_bytes())).or_insert(index);
        }
    }
    map
}

fn apply_draw_indexed(
    effect: &Effect,
    by_id: &FxHashMap<u32, usize>,
    draw: &DrawState,
    brdf: usize,
    states: &mut States,
) -> Option<()> {
    let resolve = |name: &str| -> Option<(u32, usize)> {
        let id = object_id(name.as_bytes());
        let index = *by_id.get(&id)?;
        Some((id << HANDLE_ID_SHIFT, index))
    };
    let set_fn = |states: &mut States, slot: &str, function: &str| -> Option<()> {
        let (slot_h, at) = resolve(slot)?;
        let (fn_h, idx) = resolve(function)?;
        let idx_u32 = u32::try_from(idx).ok()?;
        states.set(at, ((slot_h ^ fn_h) & ID_BITS) | idx_u32).ok()
    };
    for choice in draw.choices() {
        set_fn(states, choice.slot, choice.function)?;
    }
    let deferred_list = draw.deferred_choices();
    let deferred = !deferred_list.is_empty() && {
        let brdf_idx = usize::try_from(states.crc(brdf).ok()? & 0xfff).ok()?;
        let name = effect.name_of(brdf_idx);
        name == "FBRDF" || name == "FBRDFHalfLambert"
    };
    if deferred {
        for choice in deferred_list {
            set_fn(states, choice.slot, choice.function)?;
        }
    }
    let mut targets_set = |name: &str| -> Option<()> {
        let (h, at) = resolve(name)?;
        states.set(at, h & ID_BITS).ok()
    };
    if draw.dissolve == Dissolve::Texture {
        targets_set("tNoise")?;
    }
    if draw.ambient_mask == AmbientMask::On && (draw.scene_pass == 12 || draw.scene_pass == 13) {
        targets_set("tAmbientMaskMap")?;
    }
    if deferred {
        targets_set("tLightAccumulationTexture0")?;
        if draw.lighting == Lighting::Deferred(DeferredLight::SeparateSpecular) {
            targets_set("tLightAccumulationTexture1")?;
        }
        if draw.scene_pass == PASS_TRANSPARENT {
            let _ = targets_set("tDSFBuffer");
        }
    }
    Some(())
}

pub(super) fn precompute_draw_writes(
    effect: &Effect,
    brdf: usize,
    sets: &[MaterialSet],
) -> BTreeMap<MaterialDrawInfo, Vec<DrawWrites>> {
    let infos: Vec<MaterialDrawInfo> = sets
        .iter()
        .map(|s| s.info)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let per_info: Vec<(MaterialDrawInfo, Vec<DrawState>)> = infos
        .iter()
        .map(|&info| (info, enumerate_draws(info)))
        .collect();
    let mut unique_draws: Vec<DrawState> = Vec::new();
    let mut seen_draws = FxHashSet::default();
    for (_, list) in &per_info {
        for &draw in list {
            let key = format!("{draw:?}");
            if seen_draws.insert(key) {
                unique_draws.push(draw);
            }
        }
    }
    let by_id = build_object_id_map(effect);
    let n = effect.objects.len();
    let brdf_default = u32::try_from(brdf).unwrap_or(0);
    let computed: Vec<Option<(SlotWrites, SlotWrites)>> = parallel(&unique_draws, |draw| {
        let apply_with_brdf = |brdf_crc: u32| -> Option<SlotWrites> {
            let mut states = States::defaults(effect);
            for i in 0..n {
                let _ = states.set(i, SENTINEL);
            }
            let _ = states.set(brdf, brdf_crc);
            apply_draw_indexed(effect, &by_id, draw, brdf, &mut states)?;
            Some(
                (0..n)
                    .filter_map(|i| {
                        let c = states.crc(i).ok()?;
                        (c != SENTINEL && !(i == brdf && c == brdf_crc)).then_some((i, c))
                    })
                    .collect(),
            )
        };
        Some((apply_with_brdf(brdf_default)?, apply_with_brdf(0)?))
    });
    let mut by_draw_key: FxHashMap<String, (SlotWrites, SlotWrites)> =
        FxHashMap::with_capacity_and_hasher(unique_draws.len(), FxBuildHasher);
    for (draw, result) in unique_draws.into_iter().zip(computed) {
        if let Some(writes) = result {
            by_draw_key.insert(format!("{draw:?}"), writes);
        }
    }
    per_info
        .into_iter()
        .map(|(info, draws)| {
            let resolved = draws
                .into_iter()
                .filter_map(|draw| {
                    let (ok, not_ok) = by_draw_key.get(&format!("{draw:?}"))?;
                    Some(DrawWrites {
                        draw,
                        ok: ok.clone(),
                        not_ok: not_ok.clone(),
                    })
                })
                .collect();
            (info, resolved)
        })
        .collect()
}

pub(super) fn build_distinct_suffixes(
    effect: &Effect,
    brdf: usize,
    brdf_ok: &BTreeSet<usize>,
    sets: &[MaterialSet],
    writes: &BTreeMap<MaterialDrawInfo, Vec<DrawWrites>>,
) -> BTreeMap<Vec<u32>, SuffixSource> {
    let empty = RequestHead {
        layouts: [0; 4],
        encode_targets: 0,
    };
    let indexed: Vec<(usize, &MaterialSet)> = sets.iter().enumerate().collect();
    let per_set = parallel(&indexed, |&(si, set)| {
        let mut out = BTreeMap::new();
        let Some(passes) = effect
            .objects
            .get(set.technique)
            .and_then(Option::as_ref)
            .and_then(|obj| obj.passes().ok())
        else {
            return out;
        };
        let mut base = States::defaults(effect);
        for (i, crc) in set.crcs.iter().enumerate() {
            let _ = base.set(i, *crc);
        }
        let allowed = set
            .crcs
            .get(brdf)
            .and_then(|crc| usize::try_from(crc & 0xfff).ok())
            .is_some_and(|idx| brdf_ok.contains(&idx));
        let Some(draw_list) = writes.get(&set.info) else {
            return out;
        };
        for (pi, pass) in passes.iter().enumerate() {
            for entry in draw_list {
                let mut states = base.clone();
                for &(i, c) in if allowed { &entry.ok } else { &entry.not_ok } {
                    let _ = states.set(i, c);
                }
                let Ok(words) = request_words(effect, pass, &states, &empty) else {
                    continue;
                };
                if let Some(suffix) = words.get(1..) {
                    out.entry(suffix.to_vec()).or_insert(SuffixSource {
                        set: si,
                        pass: pi,
                        draw: entry.draw,
                        applied_refs: Vec::new(),
                    });
                }
            }
        }
        out
    });
    let mut distinct: BTreeMap<Vec<u32>, SuffixSource> = BTreeMap::new();
    for map in per_set {
        for (words, at) in map {
            distinct.entry(words).or_insert(at);
        }
    }
    distinct
}

pub(super) fn match_requests(
    distinct: &[(Vec<u32>, SuffixSource)],
    heads: &[[u32; 4]],
    valid_ids: &FxHashMap<u64, usize>,
) -> Vec<RequestMatch> {
    let indexed: Vec<(usize, &Vec<u32>)> = distinct
        .iter()
        .enumerate()
        .map(|(di, (stage, _))| (di, stage))
        .collect();
    let chunks = parallel(&indexed, |&(di, stage)| {
        let mut hits = Vec::new();
        let mut words = Vec::with_capacity(5 + stage.len());
        for &layouts in heads {
            words.clear();
            for (slot, &handle) in layouts.iter().enumerate() {
                if handle != 0 {
                    let slot_bits = u32::try_from(slot).unwrap_or(0);
                    words.push((handle & ID_BITS) | slot_bits);
                }
            }
            let et_pos = words.len();
            words.push(0);
            words.extend_from_slice(stage);
            for et in 0..64u32 {
                words[et_pos] = et;
                let id = shader_id(&words);
                if let Some(&shader_index) = valid_ids.get(&id) {
                    hits.push(RequestMatch {
                        id,
                        shader_index,
                        suffix_index: di,
                        layouts,
                        encode_targets: et,
                    });
                }
            }
        }
        hits
    });
    let mut found = Vec::new();
    for chunk in chunks {
        found.extend(chunk);
    }
    found
}
