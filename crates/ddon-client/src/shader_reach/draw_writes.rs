//! Draw-state slot precomputation, distinct request-suffix enumeration, and hash matching.

use super::ID_BITS;
use super::collect::{DrawWrites, MaterialDrawInfo, MaterialSet, RefOverride, enumerate_draws};
use crate::index::parallel;
use crate::shader::{Effect, HANDLE_ID_SHIFT, object_id};
use crate::shader_enum::crc_gf2::{CrcGf2, FNV_BASIS, fnv1_continue};
use crate::shader_package::Package;
use crate::shader_package::key::{
    AmbientMask, DeferredLight, Dissolve, DrawState, Lighting, PASS_TRANSPARENT, RequestHead,
    States, request_words, shader_id,
};
use rustc_hash::{FxBuildHasher, FxHashMap, FxHashSet};
use std::collections::{BTreeMap, BTreeSet};

/// Sentinel value placed in every state slot when measuring which slots a [`DrawState`] writes.
const SENTINEL: u32 = 0xffff_ffff;
/// Number of `encode_targets` values covered (all 6 low bits, matching `shader_enum`).
const ENCODE_TARGETS_COUNT: u32 = 64;

pub(super) type SlotWrites = Vec<(usize, u32)>;

#[derive(Clone)]
pub(super) struct SuffixSource {
    pub(super) set: usize,
    pub(super) pass: usize,
    pub(super) draw: DrawState,
    pub(super) applied_refs: Vec<RefOverride>,
    pub(super) extra_writes: Vec<(usize, u32)>,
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
                        extra_writes: Vec::new(),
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

#[derive(Clone, Copy)]
struct HeadEntry {
    id: u64,
    head_idx: usize,
    encode_targets: u32,
    fnv_head: u32,
}

/// Precomputed `playout`-indexed GF(2) CRC-32 lookup table mapping `(suffix_len, crc0(suffix))`
/// to matching `(request_id, head, encode_targets)` entries in O(1).
pub(super) struct PlayoutMatcher {
    crc: CrcGf2,
    heads: Vec<[u32; 4]>,
    entries: Vec<HeadEntry>,
    by_len: FxHashMap<usize, FxHashMap<u32, Vec<usize>>>,
}

impl PlayoutMatcher {
    pub(super) fn build(
        package: &Package,
        valid_ids: &FxHashMap<u64, usize>,
        distinct_lengths: &BTreeSet<usize>,
    ) -> Self {
        let crc = CrcGf2::new();
        let mut head_to_idx: FxHashMap<[u32; 4], usize> = FxHashMap::default();
        let mut heads: Vec<[u32; 4]> = Vec::new();
        let mut head_crcs: Vec<u32> = Vec::new();
        let mut entries: Vec<HeadEntry> =
            Vec::with_capacity(valid_ids.len() * (ENCODE_TARGETS_COUNT as usize));

        let mut sorted_ids: Vec<(u64, usize)> = valid_ids.iter().map(|(&k, &v)| (k, v)).collect();
        sorted_ids.sort_unstable();

        for (id, shader_index) in sorted_ids {
            let Some(shader) = package.shaders.get(shader_index) else {
                continue;
            };
            let Some(layouts) = usize::try_from(shader.playout.0)
                .ok()
                .and_then(|idx| package.inputs.get(idx))
                .map(|input| input.layouts)
            else {
                continue;
            };
            let head_idx = *head_to_idx.entry(layouts).or_insert_with(|| {
                let idx = heads.len();
                heads.push(layouts);
                idx
            });
            let mut prefix = [0u32; 5];
            let mut plen = 0usize;
            for (slot, &handle) in layouts.iter().enumerate() {
                if handle != 0 {
                    prefix[plen] = (handle & ID_BITS) | u32::try_from(slot).unwrap_or(0);
                    plen += 1;
                }
            }
            for et in 0..ENCODE_TARGETS_COUNT {
                prefix[plen] = et;
                let words = &prefix[..=plen];
                let h_crc = crc.run(u32::MAX, words);
                let h_fnv = fnv1_continue(FNV_BASIS, words);
                entries.push(HeadEntry {
                    id,
                    head_idx,
                    encode_targets: et,
                    fnv_head: h_fnv,
                });
                head_crcs.push(h_crc);
            }
        }

        let mut by_len: FxHashMap<usize, FxHashMap<u32, Vec<usize>>> =
            FxHashMap::with_capacity_and_hasher(distinct_lengths.len(), FxBuildHasher);
        for &len in distinct_lengths {
            let mut map: FxHashMap<u32, Vec<usize>> =
                FxHashMap::with_capacity_and_hasher(entries.len(), FxBuildHasher);
            for (idx, (&entry, &h_crc)) in entries.iter().zip(&head_crcs).enumerate() {
                let Ok(high) = u32::try_from(entry.id >> 32) else {
                    continue;
                };
                let target_crc0 = crc.carry_zeros(h_crc, len) ^ high;
                map.entry(target_crc0).or_default().push(idx);
            }
            by_len.insert(len, map);
        }
        Self {
            crc,
            heads,
            entries,
            by_len,
        }
    }

    pub(super) fn match_suffixes(
        &self,
        distinct: &[(Vec<u32>, SuffixSource)],
        valid_ids: &FxHashMap<u64, usize>,
    ) -> Vec<RequestMatch> {
        let indexed: Vec<(usize, &Vec<u32>)> = distinct
            .iter()
            .enumerate()
            .map(|(di, (stage, _))| (di, stage))
            .collect();
        let chunks = parallel(&indexed, |&(di, stage)| {
            let mut hits = Vec::new();
            let Some(map) = self.by_len.get(&stage.len()) else {
                return hits;
            };
            let crc0 = self.crc.run(0, stage);
            let Some(candidates) = map.get(&crc0) else {
                return hits;
            };
            let mut words = Vec::with_capacity(5 + stage.len());
            for &entry_idx in candidates {
                let entry = self.entries[entry_idx];
                let low = fnv1_continue(entry.fnv_head, stage);
                if low != u32::try_from(entry.id & 0xffff_ffff).unwrap_or(0) {
                    continue;
                }
                let layouts = self.heads[entry.head_idx];
                words.clear();
                for (slot, &handle) in layouts.iter().enumerate() {
                    if handle != 0 {
                        words.push((handle & ID_BITS) | u32::try_from(slot).unwrap_or(0));
                    }
                }
                words.push(entry.encode_targets);
                words.extend_from_slice(stage);
                let id = shader_id(&words);
                if id == entry.id
                    && let Some(&shader_index) = valid_ids.get(&id)
                {
                    hits.push(RequestMatch {
                        id,
                        shader_index,
                        suffix_index: di,
                        layouts,
                        encode_targets: entry.encode_targets,
                    });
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
}

pub(super) fn match_requests_by_playout(
    package: &Package,
    distinct: &[(Vec<u32>, SuffixSource)],
    valid_ids: &FxHashMap<u64, usize>,
) -> Vec<RequestMatch> {
    if distinct.is_empty() || valid_ids.is_empty() {
        return Vec::new();
    }
    let lengths: BTreeSet<usize> = distinct.iter().map(|(w, _)| w.len()).collect();
    let matcher = PlayoutMatcher::build(package, valid_ids, &lengths);
    matcher.match_suffixes(distinct, valid_ids)
}
