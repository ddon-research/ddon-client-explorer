//! Targeted PC 2.3 draw-state suffix variants (`FLightMask`, `FMorph`, pass-17
//! `FDeferredLightingSamplingLight`, `FBruteForceLighting`, `FFrontFaceNormalTwoSidedLH`,
//! `FAlphaToCoverageROP`, `tLightMaskMap`, `tDepthMap`) layered onto `shader_reach` suffixes.

use super::ID_BITS;
use super::collect::{DrawWrites, MaterialDrawInfo, MaterialSet, RefOverride};
use super::draw_writes::SuffixSource;
use crate::shader::{Effect, HANDLE_ID_SHIFT, object_id};
use crate::shader_package::key::{
    AlphaTest, BruteForceLight, DeferredSampling, DrawState, LightMask, Lighting, PASS_TRANSPARENT,
    RequestHead, States, request_words,
};
use rustc_hash::{FxBuildHasher, FxHashMap};
use std::collections::{BTreeMap, BTreeSet};

/// One slot-level override vector produced by a PC 2.3 runtime draw rule.
pub(super) struct ExtraSuffix {
    pub(super) words: Vec<u32>,
    pub(super) source: SuffixSource,
}

struct SlotIds {
    by_id: FxHashMap<u32, usize>,
}

impl SlotIds {
    fn build(effect: &Effect) -> Self {
        let mut by_id = FxHashMap::with_capacity_and_hasher(effect.objects.len(), FxBuildHasher);
        for (idx, obj) in effect.objects.iter().enumerate() {
            if let Some(name) = obj.as_ref().and_then(|o| o.name.as_ref()) {
                by_id.entry(object_id(name.as_bytes())).or_insert(idx);
            }
        }
        Self { by_id }
    }

    fn resolve(&self, name: &str) -> Option<(u32, usize)> {
        let id = object_id(name.as_bytes());
        let index = *self.by_id.get(&id)?;
        Some((id << HANDLE_ID_SHIFT, index))
    }

    fn fn_write(&self, slot: &str, function: &str) -> Option<(usize, u32)> {
        let (slot_h, at) = self.resolve(slot)?;
        let (fn_h, idx) = self.resolve(function)?;
        let idx_u32 = u32::try_from(idx).ok()?;
        Some((at, ((slot_h ^ fn_h) & ID_BITS) | idx_u32))
    }

    fn tex_write(&self, name: &str) -> Option<(usize, u32)> {
        let (h, at) = self.resolve(name)?;
        Some((at, h & ID_BITS))
    }
}

/// DX9 decode mode for 24-bit depth render-target textures (`PC_DECODE_MODES` `(15, 0x0a)`).
const DEPTH24_CRC: u32 = 0x0a;

struct ResolvedExtras {
    light_mask_tex: Option<(usize, u32)>,
    depth_tex: Option<(usize, u32)>,
    depth_tex_d24: Option<(usize, u32)>,
    morph_write: Option<(usize, u32)>,
    two_sided_write: Option<(usize, u32)>,
    a2c_rop_write: Option<(usize, u32)>,
    bf_writes: Vec<(usize, u32)>,
    dsf_writes: Vec<(usize, u32)>,
    solid_lm: Vec<(usize, u32)>,
    trans_lm: Vec<(usize, u32)>,
}

impl ResolvedExtras {
    fn build(effect: &Effect) -> Self {
        let ids = SlotIds::build(effect);
        let depth_tex = ids.tex_write("tDepthMap");
        let depth_tex_d24 = depth_tex.map(|(slot, h)| (slot, h | DEPTH24_CRC));
        Self {
            light_mask_tex: ids.tex_write("tLightMaskMap"),
            depth_tex,
            depth_tex_d24,
            morph_write: ids.fn_write("FMorph", "FMorphPosition"),
            two_sided_write: ids.fn_write("FFrontFaceNormal", "FFrontFaceNormalTwoSidedLH"),
            a2c_rop_write: ids.fn_write("FAlphaTest", "FAlphaToCoverageROP"),
            bf_writes: [BruteForceLight::Full, BruteForceLight::Approximate]
                .into_iter()
                .filter_map(BruteForceLight::slot_choice)
                .filter_map(|c| ids.fn_write(c.slot, c.function))
                .collect(),
            dsf_writes: [
                DeferredSampling::DiscontinuityFiltering,
                DeferredSampling::DiscontinuityFilteringLayer1,
                DeferredSampling::ComformanceFiltering,
            ]
            .into_iter()
            .map(DeferredSampling::slot_choice)
            .filter_map(|c| ids.fn_write(c.slot, c.function))
            .collect(),
            solid_lm: [LightMask::Enable, LightMask::RtSolid0, LightMask::RtSolid1]
                .into_iter()
                .filter_map(LightMask::slot_choice)
                .filter_map(|c| ids.fn_write(c.slot, c.function))
                .collect(),
            trans_lm: [
                LightMask::Enable,
                LightMask::ShadowMultiRt0,
                LightMask::ShadowMultiRt1,
                LightMask::ShadowMultiRt01,
                LightMask::RtTransparent0,
                LightMask::RtTransparent1,
            ]
            .into_iter()
            .filter_map(LightMask::slot_choice)
            .filter_map(|c| ids.fn_write(c.slot, c.function))
            .collect(),
        }
    }

    fn watched_slots(&self) -> BTreeSet<usize> {
        let mut set = BTreeSet::new();
        for s in [
            self.light_mask_tex,
            self.depth_tex,
            self.morph_write,
            self.two_sided_write,
            self.a2c_rop_write,
        ]
        .into_iter()
        .flatten()
        {
            set.insert(s.0);
        }
        for s in self
            .bf_writes
            .iter()
            .chain(&self.dsf_writes)
            .chain(&self.solid_lm)
            .chain(&self.trans_lm)
        {
            set.insert(s.0);
        }
        set
    }

    fn push_light_mask_variants(&self, draw: DrawState, out: &mut Vec<Vec<(usize, u32)>>) {
        let lm_list = if draw.scene_pass == PASS_TRANSPARENT {
            &self.trans_lm
        } else {
            &self.solid_lm
        };
        for &lm in lm_list {
            out.push(vec![lm]);
            if let Some(tex) = self.light_mask_tex {
                out.push(vec![lm, tex]);
                if let Some(d_tex) = self.depth_tex {
                    out.push(vec![lm, tex, d_tex]);
                }
                if let Some(d_tex_24) = self.depth_tex_d24 {
                    out.push(vec![lm, tex, d_tex_24]);
                }
            }
        }
        if let Some(tex) = self.depth_tex {
            out.push(vec![tex]);
        }
        if let Some(tex) = self.depth_tex_d24 {
            out.push(vec![tex]);
        }
    }

    fn variants_for(&self, draw: DrawState, brdf_allowed: bool) -> Vec<Vec<(usize, u32)>> {
        let mut out = Vec::new();
        self.push_light_mask_variants(draw, &mut out);
        for single in [self.morph_write, self.two_sided_write]
            .into_iter()
            .flatten()
        {
            out.push(vec![single]);
        }
        if draw.alpha_test == AlphaTest::Coverage
            && let Some(rop) = self.a2c_rop_write
        {
            out.push(vec![rop]);
        }
        if draw.lighting == Lighting::Forward {
            for &bf in &self.bf_writes {
                out.push(vec![bf]);
            }
        }
        if brdf_allowed
            && draw.scene_pass == PASS_TRANSPARENT
            && matches!(draw.lighting, Lighting::Deferred(_))
        {
            for &dsf in &self.dsf_writes {
                out.push(vec![dsf]);
                if let Some(lm) = self.trans_lm.first().copied() {
                    out.push(vec![dsf, lm]);
                }
            }
        }
        out
    }
}

/// Builds additive suffix variants for PC 2.3 draw-state rules that are not part of the base
/// `DrawState` Cartesian product, avoiding multiplicative blowup by emitting only rules valid
/// for each `(pass, draw)` combination.
pub(super) fn build_extra_suffixes(
    effect: &Effect,
    brdf: usize,
    brdf_ok: &BTreeSet<usize>,
    sets: &[MaterialSet],
    writes: &BTreeMap<MaterialDrawInfo, Vec<DrawWrites>>,
    base_distinct: &[(Vec<u32>, SuffixSource)],
) -> Vec<ExtraSuffix> {
    let resolved = ResolvedExtras::build(effect);
    let empty = RequestHead {
        layouts: [0; 4],
        encode_targets: 0,
    };
    let defaults = States::defaults(effect);
    let mut trial = defaults.clone();
    let mut seen: BTreeSet<Vec<u32>> = base_distinct.iter().map(|(w, _)| w.clone()).collect();
    let mut out = Vec::new();
    let watched_slots = resolved.watched_slots();

    for (_, src) in base_distinct {
        let Some((set, pass, allowed, entry)) =
            lookup_source_context(effect, brdf, brdf_ok, sets, writes, src)
        else {
            continue;
        };
        load_source_state(
            &mut trial,
            &defaults,
            set,
            entry,
            allowed,
            &src.applied_refs,
        );
        let reachable =
            super::collect::reachable_target_slots(effect, &pass, &trial, &watched_slots);
        if reachable.is_empty() {
            continue;
        }
        for delta in resolved.variants_for(src.draw, allowed) {
            if !delta.iter().any(|(slot, _)| reachable.contains(slot)) {
                continue;
            }
            let mut saved: Vec<(usize, u32)> = Vec::with_capacity(delta.len());
            for &(slot, crc) in &delta {
                if let Ok(prev) = trial.crc(slot)
                    && prev != crc
                    && trial.set(slot, crc).is_ok()
                {
                    saved.push((slot, prev));
                }
            }
            if saved.is_empty() {
                continue;
            }
            if let Ok(words) = request_words(effect, &pass, &trial, &empty)
                && let Some(suffix) = words.get(1..)
                && seen.insert(suffix.to_vec())
            {
                let saved_slots: BTreeSet<usize> = saved.iter().map(|(s, _)| *s).collect();
                let reached_after =
                    super::collect::reachable_target_slots(effect, &pass, &trial, &saved_slots);
                let applied_extra: Vec<(usize, u32)> = delta
                    .iter()
                    .copied()
                    .filter(|(slot, _)| saved_slots.contains(slot) && reached_after.contains(slot))
                    .collect();
                out.push(ExtraSuffix {
                    words: suffix.to_vec(),
                    source: SuffixSource {
                        set: src.set,
                        pass: src.pass,
                        draw: src.draw,
                        applied_refs: src.applied_refs.clone(),
                        extra_writes: applied_extra,
                    },
                });
            }
            for (slot, prev) in saved {
                let _ = trial.set(slot, prev);
            }
        }
    }
    out
}

fn lookup_source_context<'a>(
    effect: &Effect,
    brdf: usize,
    brdf_ok: &BTreeSet<usize>,
    sets: &'a [MaterialSet],
    writes: &'a BTreeMap<MaterialDrawInfo, Vec<DrawWrites>>,
    src: &SuffixSource,
) -> Option<(&'a MaterialSet, crate::shader::Pass, bool, &'a DrawWrites)> {
    let set = sets.get(src.set)?;
    let pass = effect
        .objects
        .get(set.technique)
        .and_then(Option::as_ref)
        .and_then(|obj| obj.passes().ok())
        .and_then(|passes| passes.get(src.pass).copied())?;
    let entry = writes
        .get(&set.info)?
        .iter()
        .find(|entry| entry.draw == src.draw)?;
    let allowed = set
        .crcs
        .get(brdf)
        .and_then(|crc| usize::try_from(crc & 0xfff).ok())
        .is_some_and(|idx| brdf_ok.contains(&idx));
    Some((set, pass, allowed, entry))
}

fn load_source_state(
    trial: &mut States,
    defaults: &States,
    set: &MaterialSet,
    entry: &DrawWrites,
    allowed: bool,
    applied_refs: &[RefOverride],
) {
    *trial = defaults.clone();
    for (i, crc) in set.crcs.iter().enumerate() {
        let _ = trial.set(i, *crc);
    }
    for &(i, c) in if allowed { &entry.ok } else { &entry.not_ok } {
        let _ = trial.set(i, c);
    }
    for r in applied_refs {
        let _ = trial.set(r.slot, r.crc);
    }
}

/// Applies `applied_refs` and `extra_writes` onto `states` when rebuilding matched states.
pub(super) fn apply_extra_writes(
    states: &mut States,
    applied_refs: &[RefOverride],
    extra_writes: &[(usize, u32)],
) {
    for entry in applied_refs {
        let _ = states.set(entry.slot, entry.crc);
    }
    for &(slot, crc) in extra_writes {
        let _ = states.set(slot, crc);
    }
}
