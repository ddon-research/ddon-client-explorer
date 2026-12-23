//! Projection of deduplicated `.mrl` [`MaterialSet`]s onto `TShadowCast` passes for
//! `shader_reach`.

use super::ID_BITS;
use super::collect::{MaterialDrawInfo, MaterialSet};
use super::draw_writes::SuffixSource;
use crate::shader::{Effect, FUNCTION, HANDLE_ID_SHIFT, TECHNIQUE, object_id};
use crate::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, Dissolve, DrawState, Fog, Instancing, Lambert, Lighting,
    Placement, RequestHead, States, request_words,
};
use std::collections::{BTreeMap, BTreeSet};

const MAX_DEPTH: usize = 64;

/// Projected `TShadowCast` sets and their distinct request suffixes.
pub(super) struct ShadowProjection {
    pub(super) sets: Vec<MaterialSet>,
    pub(super) suffixes: Vec<(Vec<u32>, SuffixSource)>,
}

/// Projects deduplicated material state sets onto `TShadowCast` passes using minimal shadow
/// draw-state axes (`weights`, `alpha_test`, `dissolve`, `instancing`, and `FMorphPosition`).
pub(super) fn build_shadow_cast_suffixes(
    effect: &Effect,
    sets: &[MaterialSet],
    set_offset: usize,
) -> ShadowProjection {
    let Some(tech_idx) = effect.objects.iter().enumerate().find_map(|(i, obj)| {
        let obj = obj.as_ref()?;
        (obj.kind == TECHNIQUE && effect.name_of(i) == "TShadowCast").then_some(i)
    }) else {
        return ShadowProjection {
            sets: Vec::new(),
            suffixes: Vec::new(),
        };
    };
    let Some(passes) = effect
        .objects
        .get(tech_idx)
        .and_then(Option::as_ref)
        .and_then(|obj| obj.passes().ok())
    else {
        return ShadowProjection {
            sets: Vec::new(),
            suffixes: Vec::new(),
        };
    };
    if passes.is_empty() {
        return ShadowProjection {
            sets: Vec::new(),
            suffixes: Vec::new(),
        };
    }

    let defaults = States::defaults(effect);
    let reachable_slots = collect_technique_slots(effect, &passes);
    let projected_sets = project_material_sets(effect, &defaults, tech_idx, sets, &reachable_slots);
    let ctx = ShadowEmitCtx {
        effect,
        passes: &passes,
        defaults: &defaults,
        reachable_slots: &reachable_slots,
        morph_write: resolve_fn_write(effect, "FMorph", "FMorphPosition"),
        a2c_rop_write: resolve_fn_write(effect, "FAlphaTest", "FAlphaToCoverageROP"),
    };
    let mut seen: BTreeSet<Vec<u32>> = BTreeSet::new();
    let mut suffixes = Vec::new();
    for (local_idx, set) in projected_sets.iter().enumerate() {
        emit_set_suffixes(&ctx, set_offset + local_idx, set, &mut seen, &mut suffixes);
    }
    ShadowProjection {
        sets: projected_sets,
        suffixes,
    }
}

struct ShadowEmitCtx<'a> {
    effect: &'a Effect,
    passes: &'a [crate::shader::Pass],
    defaults: &'a States,
    reachable_slots: &'a BTreeSet<usize>,
    morph_write: Option<(usize, u32)>,
    a2c_rop_write: Option<(usize, u32)>,
}

fn project_material_sets(
    effect: &Effect,
    defaults: &States,
    tech_idx: usize,
    sets: &[MaterialSet],
    reachable_slots: &BTreeSet<usize>,
) -> Vec<MaterialSet> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for set in sets {
        let mut crcs: Vec<u32> = (0..effect.objects.len())
            .map(|i| defaults.crc(i).unwrap_or(0))
            .collect();
        for &slot in reachable_slots {
            if let Some(&val) = set.crcs.get(slot)
                && val != 0
            {
                crcs[slot] = val;
            }
        }
        let proj = MaterialSet {
            technique: tech_idx,
            crcs,
            info: set.info,
        };
        if seen.insert(proj.clone()) {
            out.push(proj);
        }
    }
    out
}

fn emit_set_suffixes(
    ctx: &ShadowEmitCtx<'_>,
    global_set_idx: usize,
    set: &MaterialSet,
    seen: &mut BTreeSet<Vec<u32>>,
    suffixes: &mut Vec<(Vec<u32>, SuffixSource)>,
) {
    let empty = RequestHead {
        layouts: [0; 4],
        encode_targets: 0,
    };
    for draw in shadow_draws(set.info) {
        let base_trial = build_shadow_trial(ctx, set, draw);
        for extra_writes in shadow_extra_variants(ctx, draw) {
            let mut trial = base_trial.clone();
            for &(slot, crc) in &extra_writes {
                let _ = trial.set(slot, crc);
            }
            for (pass_idx, pass) in ctx.passes.iter().enumerate() {
                if let Ok(words) = request_words(ctx.effect, pass, &trial, &empty)
                    && let Some(suffix) = words.get(1..)
                    && seen.insert(suffix.to_vec())
                {
                    suffixes.push((
                        suffix.to_vec(),
                        SuffixSource {
                            set: global_set_idx,
                            pass: pass_idx,
                            draw,
                            applied_refs: Vec::new(),
                            extra_writes: extra_writes.clone(),
                        },
                    ));
                }
            }
        }
    }
}

fn build_shadow_trial(ctx: &ShadowEmitCtx<'_>, set: &MaterialSet, draw: DrawState) -> States {
    let mut trial = ctx.defaults.clone();
    for &slot in ctx.reachable_slots {
        if let Some(&val) = set.crcs.get(slot)
            && val != 0
        {
            let _ = trial.set(slot, val);
        }
    }
    for choice in draw.choices() {
        if let Some((slot, crc)) = resolve_fn_write(ctx.effect, choice.slot, choice.function) {
            let _ = trial.set(slot, crc);
        }
    }
    if draw.dissolve == Dissolve::Texture
        && let Some((slot, crc)) = resolve_tex_write(ctx.effect, "tNoise")
    {
        let _ = trial.set(slot, crc);
    }
    trial
}

fn shadow_extra_variants(ctx: &ShadowEmitCtx<'_>, draw: DrawState) -> Vec<Vec<(usize, u32)>> {
    let mut variants: Vec<Vec<(usize, u32)>> = vec![Vec::new()];
    if let Some(m) = ctx.morph_write
        && ctx.reachable_slots.contains(&m.0)
    {
        variants.push(vec![m]);
    }
    if draw.alpha_test == AlphaTest::Coverage
        && let Some(r) = ctx.a2c_rop_write
        && ctx.reachable_slots.contains(&r.0)
    {
        variants.push(vec![r]);
    }
    variants
}

fn shadow_draws(info: MaterialDrawInfo) -> Vec<DrawState> {
    let alphas: Vec<AlphaTest> = if info.alphatest {
        vec![AlphaTest::Compare(info.func), AlphaTest::Coverage]
    } else {
        vec![AlphaTest::Off]
    };
    let mut out = Vec::new();
    for weights in [0u8, 1, 2, 4, 8] {
        for &alpha_test in &alphas {
            for dissolve in [Dissolve::Own, Dissolve::Texture] {
                for instancing in [Instancing::Off, Instancing::On] {
                    out.push(DrawState {
                        weights,
                        inputlayout: 0,
                        placement: Placement::World,
                        scene_pass: u32::from(info.draw_pass),
                        lambert: Lambert::Full,
                        color: ColorSpace::Linear,
                        lighting: Lighting::Forward,
                        alpha_test,
                        fog: Fog::Default,
                        ambient_mask: AmbientMask::Off,
                        instancing,
                        dissolve,
                        encode_targets: 0,
                    });
                }
            }
        }
    }
    out
}

fn collect_technique_slots(effect: &Effect, passes: &[crate::shader::Pass]) -> BTreeSet<usize> {
    let n = effect.objects.len();
    let is_fn: Vec<bool> = effect
        .objects
        .iter()
        .map(|o| o.as_ref().is_some_and(|obj| obj.kind == FUNCTION))
        .collect();
    let names: Vec<String> = (0..n).map(|i| effect.name_of(i)).collect();
    let mut seen_fn = BTreeSet::new();
    let mut slots = BTreeSet::new();
    let mut stack: Vec<(usize, usize)> = passes
        .iter()
        .flat_map(crate::shader::Pass::stages)
        .filter(|&h| h != 0)
        .filter_map(|h| effect.object_index_by_handle(h).ok())
        .map(|idx| (idx, 0usize))
        .collect();
    let mut ref_by_slot: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (target, ref_fn) in effect.reference_functions() {
        ref_by_slot.entry(target).or_default().push(ref_fn);
    }
    while let Some((cur, depth)) = stack.pop() {
        if depth > MAX_DEPTH || !seen_fn.insert(cur) || !is_fn.get(cur).copied().unwrap_or(false) {
            continue;
        }
        let Some(obj) = effect.object(cur) else {
            continue;
        };
        let Ok(func) = obj.function() else {
            continue;
        };
        for &dep in &func.depends {
            let d = usize::from(dep);
            slots.insert(d);
            if is_fn.get(d).copied().unwrap_or(false) {
                stack.push((d, depth + 1));
                let mut j = d + 1;
                while j < n && is_fn[j] && names[j].starts_with(&names[d]) {
                    stack.push((j, depth + 1));
                    j += 1;
                }
                if let Some(refs) = ref_by_slot.get(&d) {
                    for &rf in refs {
                        stack.push((rf, depth + 1));
                    }
                }
            }
        }
    }
    slots
}

fn resolve_fn_write(effect: &Effect, slot: &str, function: &str) -> Option<(usize, u32)> {
    let slot_h = object_id(slot.as_bytes()) << HANDLE_ID_SHIFT;
    let fn_h = object_id(function.as_bytes()) << HANDLE_ID_SHIFT;
    let at = effect.object_index_by_handle(slot_h).ok()?;
    let idx = effect.object_index_by_handle(fn_h).ok()?;
    let idx_u32 = u32::try_from(idx).ok()?;
    Some((at, ((slot_h ^ fn_h) & ID_BITS) | idx_u32))
}

fn resolve_tex_write(effect: &Effect, name: &str) -> Option<(usize, u32)> {
    let h = object_id(name.as_bytes()) << HANDLE_ID_SHIFT;
    let at = effect.object_index_by_handle(h).ok()?;
    Some((at, h & ID_BITS))
}
