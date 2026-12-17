//! Effect-side feature extraction for `.mfx` `(technique, pass)` candidates, per-stage
//! `CTAB` symbols, transitive resources, texture dimensions, and slot variants.

use super::features_stage::{
    PsInputFlags, PsSignature, TextureDims, collect_ps_signature, collect_vs_input_semantics,
    extract_body_features, is_resource_kind, texture_dims_of,
};
use super::{ResolvedResource, ShaderDescInfo};
use crate::shader::{
    CBUFFER, Effect, FUNCTION, FunctionBody, HANDLE_ID_SHIFT, ObjectBody, TECHNIQUE, TEXTURE,
    Variable, object_id,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const MAX_DEPTH: usize = 64;

#[derive(Clone, Default)]
pub(super) struct FnInfo {
    pub(super) is_fn: bool,
    pub(super) name: String,
    pub(super) fdeps: Vec<usize>,
    pub(super) direct_res: BTreeSet<usize>,
    pub(super) direct_ctab: BTreeSet<String>,
    pub(super) can_discard: bool,
}

#[derive(Clone)]
pub(super) struct SlotHint {
    pub(super) slot_name: String,
    pub(super) in_vs: bool,
    pub(super) in_ps: bool,
    pub(super) variants: Vec<SlotVariant>,
}

#[derive(Clone)]
pub(super) struct SlotVariant {
    pub(super) name: String,
    pub(super) resources: BTreeSet<usize>,
    pub(super) ctab: BTreeSet<String>,
    pub(super) tex_dims: TextureDims,
    pub(super) can_discard: bool,
    pub(super) nested_slots: Vec<usize>,
}

pub(super) struct StagePresence {
    pub(super) has_vs: bool,
    pub(super) has_ps: bool,
}

pub(super) struct PassFeatures {
    pub(super) technique: String,
    pub(super) pass: usize,
    pub(super) stages: StagePresence,
    pub(super) req_res: BTreeSet<usize>,
    pub(super) max_res: BTreeSet<usize>,
    pub(super) req_vs_ctab: BTreeSet<String>,
    pub(super) max_vs_ctab: BTreeSet<String>,
    pub(super) req_ps_ctab: BTreeSet<String>,
    pub(super) max_ps_ctab: BTreeSet<String>,
    pub(super) max_ctab: BTreeSet<String>,
    pub(super) vs_semantics: BTreeSet<String>,
    pub(super) ps_sig: PsSignature,
    pub(super) req_can_discard: bool,
    pub(super) ps_can_discard: bool,
    pub(super) req_tex_dims: TextureDims,
    pub(super) max_tex_dims: TextureDims,
    pub(super) direct_slots: Vec<usize>,
    pub(super) slot_hints: Vec<SlotHint>,
}

pub(super) struct EffectIndex {
    pub(super) by_id: HashMap<u32, usize>,
    pub(super) injected_cbuffers: BTreeSet<usize>,
    pub(super) passes: Vec<PassFeatures>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Sm3Flags {
    pub(super) ps_inputs: PsInputFlags,
    pub(super) ps_has_texkill: bool,
    pub(super) ps_color_out_count: u8,
    pub(super) ps_writes_depth: bool,
    pub(super) sampler_dims: TextureDims,
}

pub(super) struct ProgramExtracted {
    pub(super) program_index: usize,
    pub(super) stage: &'static str,
    pub(super) ctab_parsed: bool,
    pub(super) ctab_symbols: Vec<String>,
    pub(super) ctab_set: BTreeSet<String>,
    pub(super) encode_target_hints: Vec<String>,
    pub(super) sm3: Sm3Flags,
}

pub(super) struct ShaderExtracted {
    pub(super) shader_index: usize,
    pub(super) desc: ShaderDescInfo,
    pub(super) pvs: Option<usize>,
    pub(super) pps: Option<usize>,
    pub(super) playout: Option<usize>,
    pub(super) playout_semantics: BTreeSet<String>,
    pub(super) resources: Vec<ResolvedResource>,
    pub(super) res_set: BTreeSet<usize>,
    pub(super) vs_ctab_set: BTreeSet<String>,
    pub(super) ps_ctab_set: BTreeSet<String>,
    pub(super) ctab_set: BTreeSet<String>,
    pub(super) encode_target_hints: Vec<String>,
    pub(super) sm3: Sm3Flags,
}

pub(super) struct PackageExtracted {
    pub(super) shaders: Vec<ShaderExtracted>,
    pub(super) programs: Vec<ProgramExtracted>,
    pub(super) by_program: Vec<Vec<usize>>,
    pub(super) resources_total: usize,
    pub(super) resources_resolved: usize,
    pub(super) ctab_parsed: usize,
}

#[derive(Clone)]
struct VariantClosure {
    res: BTreeSet<usize>,
    ctab: BTreeSet<String>,
    can_discard: bool,
    nested_slots: Vec<usize>,
}

pub(super) fn build_effect_index(effect: &Effect) -> EffectIndex {
    let n = effect.objects.len();
    let mut by_id = HashMap::with_capacity(n);
    let mut injected_cbuffers = BTreeSet::new();
    let mut tex_ttypes = BTreeMap::new();
    for (idx, obj_opt) in effect.objects.iter().enumerate() {
        if let Some(obj) = obj_opt.as_ref() {
            if let Some(name) = obj.name.as_ref() {
                by_id.entry(object_id(name.as_bytes())).or_insert(idx);
            }
            if obj.kind == CBUFFER && is_injected_cbuffer(&effect.name_of(idx)) {
                injected_cbuffers.insert(idx);
            }
            if obj.kind == TEXTURE
                && let ObjectBody::Texture(tex) = &obj.body
            {
                tex_ttypes.insert(idx, tex.ttype);
            }
        }
    }

    let bodies = effect.function_bodies();
    let structs: BTreeMap<usize, Vec<Variable>> = effect
        .objects
        .iter()
        .enumerate()
        .filter_map(|(idx, obj_opt)| match &obj_opt.as_ref()?.body {
            ObjectBody::Structure(s) => Some((idx, s.members.clone())),
            _ => None,
        })
        .collect();
    let mut fns = vec![FnInfo::default(); n];
    let mut slots = BTreeSet::new();
    for (idx, obj_opt) in effect.objects.iter().enumerate() {
        let Some(obj) = obj_opt.as_ref().filter(|o| o.kind == FUNCTION) else {
            continue;
        };
        let mut info = FnInfo {
            is_fn: true,
            name: effect.name_of(idx),
            ..FnInfo::default()
        };
        if let Ok(func) = obj.function() {
            for dep in func.depends {
                record_dep(effect, usize::from(dep), &mut info, &mut slots);
            }
            for obj_ref in func.objects {
                let d = usize::from(obj_ref);
                if effect.object(d).is_some_and(|o| is_resource_kind(o.kind)) {
                    info.direct_res.insert(d);
                }
            }
        }
        if let Some(Ok(body)) = bodies.get(&idx) {
            extract_body_features(effect, body, &mut info);
        }
        fns[idx] = info;
    }

    let domains = build_domains(effect, &fns, &slots);
    let mut closure_cache: HashMap<usize, VariantClosure> = HashMap::new();
    let passes = collect_passes(
        effect,
        &by_id,
        &fns,
        &domains,
        &bodies,
        &structs,
        &tex_ttypes,
        &mut closure_cache,
    );
    EffectIndex {
        by_id,
        injected_cbuffers,
        passes,
    }
}

fn is_injected_cbuffer(name: &str) -> bool {
    matches!(
        name.trim_start_matches('$'),
        "CBScreen" | "CBHDRFactor" | "CBROPTest"
    )
}

fn record_dep(effect: &Effect, d: usize, info: &mut FnInfo, slots: &mut BTreeSet<usize>) {
    let Some(obj) = effect.object(d) else {
        return;
    };
    if obj.kind == FUNCTION {
        info.fdeps.push(d);
        slots.insert(d);
    } else if is_resource_kind(obj.kind) {
        info.direct_res.insert(d);
    }
}

fn build_domains(effect: &Effect, fns: &[FnInfo], slots: &BTreeSet<usize>) -> Vec<Vec<usize>> {
    let n = fns.len();
    let mut ref_by_slot: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (slot, ref_fn) in effect.reference_functions() {
        if fns.get(ref_fn).is_some_and(|f| f.is_fn) {
            ref_by_slot.entry(slot).or_default().push(ref_fn);
        }
    }
    let mut domains = vec![Vec::new(); n];
    for &i in slots {
        let mut cands = vec![i];
        let mut j = i + 1;
        while j < n && fns[j].is_fn && !slots.contains(&j) && fns[j].name.starts_with(&fns[i].name)
        {
            cands.push(j);
            j += 1;
        }
        if let Some(refs) = ref_by_slot.get(&i) {
            for &r in refs {
                if !cands.contains(&r) {
                    cands.push(r);
                }
            }
        }
        if cands.len() > 1 {
            domains[i] = cands;
        }
    }
    domains
}

fn variant_closure(
    fn_idx: usize,
    fns: &[FnInfo],
    domains: &[Vec<usize>],
    cache: &mut HashMap<usize, VariantClosure>,
) -> VariantClosure {
    if let Some(cached) = cache.get(&fn_idx) {
        return cached.clone();
    }
    let mut res = BTreeSet::new();
    let mut ctab = BTreeSet::new();
    let mut can_discard = false;
    let mut nested = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut stack = vec![(fn_idx, 0usize)];
    while let Some((cur, depth)) = stack.pop() {
        if depth > MAX_DEPTH || !seen.insert(cur) {
            continue;
        }
        let Some(info) = fns.get(cur) else {
            continue;
        };
        res.extend(&info.direct_res);
        ctab.extend(info.direct_ctab.iter().cloned());
        can_discard |= info.can_discard;
        for &dep in &info.fdeps {
            if domains[dep].is_empty() {
                stack.push((dep, depth + 1));
            } else {
                nested.insert(dep);
            }
        }
    }
    let val = VariantClosure {
        res,
        ctab,
        can_discard,
        nested_slots: nested.into_iter().collect(),
    };
    cache.insert(fn_idx, val.clone());
    val
}

#[expect(
    clippy::too_many_arguments,
    reason = "builds PassFeatures across all techniques using precomputed stage bodies and domains"
)]
fn collect_passes(
    effect: &Effect,
    by_id: &HashMap<u32, usize>,
    fns: &[FnInfo],
    domains: &[Vec<usize>],
    bodies: &BTreeMap<usize, Result<FunctionBody, crate::Error>>,
    structs: &BTreeMap<usize, Vec<Variable>>,
    tex_ttypes: &BTreeMap<usize, u8>,
    closure_cache: &mut HashMap<usize, VariantClosure>,
) -> Vec<PassFeatures> {
    let mut out = Vec::new();
    for (ti, obj_opt) in effect.objects.iter().enumerate() {
        let Some(obj) = obj_opt.as_ref().filter(|o| o.kind == TECHNIQUE) else {
            continue;
        };
        let Ok(passes) = obj.passes() else {
            continue;
        };
        let tech_name = effect.name_of(ti);
        for (pi, pass) in passes.iter().enumerate() {
            if let Some(features) = build_pass_features(
                &tech_name,
                pi,
                pass,
                by_id,
                fns,
                domains,
                bodies,
                structs,
                tex_ttypes,
                closure_cache,
            ) {
                out.push(features);
            }
        }
    }
    out
}

#[expect(
    clippy::too_many_arguments,
    reason = "extracts one PassFeatures record from stage closures, signatures, and slot domains"
)]
fn build_pass_features(
    tech_name: &str,
    pi: usize,
    pass: &crate::shader::Pass,
    by_id: &HashMap<u32, usize>,
    fns: &[FnInfo],
    domains: &[Vec<usize>],
    bodies: &BTreeMap<usize, Result<FunctionBody, crate::Error>>,
    structs: &BTreeMap<usize, Vec<Variable>>,
    tex_ttypes: &BTreeMap<usize, u8>,
    closure_cache: &mut HashMap<usize, VariantClosure>,
) -> Option<PassFeatures> {
    let resolve = |h: u32| -> Option<usize> {
        (h != 0)
            .then(|| by_id.get(&(h >> HANDLE_ID_SHIFT)).copied())
            .flatten()
    };
    let vs_entry = resolve(pass.vs_handle);
    let ps_entry = resolve(pass.ps_handle);
    let other_roots: Vec<usize> = [
        pass.hs_handle,
        pass.ds_handle,
        pass.gs_handle,
        pass.cs_handle,
    ]
    .into_iter()
    .filter_map(resolve)
    .collect();
    if vs_entry.is_none() && ps_entry.is_none() && other_roots.is_empty() {
        return None;
    }

    let vs_cl = vs_entry.map(|vs| gather_stage_closures(&[vs], fns, domains));
    let ps_cl = ps_entry.map(|ps| gather_stage_closures(&[ps], fns, domains));
    let other_cl =
        (!other_roots.is_empty()).then(|| gather_stage_closures(&other_roots, fns, domains));

    let (req_res, max_res) = merge_res_sets(vs_cl.as_ref(), ps_cl.as_ref(), other_cl.as_ref());
    let (req_vs_ctab, max_vs_ctab) = vs_cl.as_ref().map_or_else(Default::default, |c| {
        (c.req_ctab.clone(), c.max_ctab.clone())
    });
    let (req_ps_ctab, max_ps_ctab) = ps_cl.as_ref().map_or_else(Default::default, |c| {
        (c.req_ctab.clone(), c.max_ctab.clone())
    });
    let max_ctab = merge_max_ctab(&max_vs_ctab, &max_ps_ctab, other_cl.as_ref());

    let vs_semantics = vs_entry
        .and_then(|vs| bodies.get(&vs)?.as_ref().ok())
        .map_or_else(BTreeSet::new, |body| {
            collect_vs_input_semantics(body, structs)
        });
    let ps_sig = ps_entry
        .and_then(|ps| bodies.get(&ps)?.as_ref().ok())
        .map_or_else(PsSignature::default, |body| {
            collect_ps_signature(body, structs)
        });

    let req_can_discard = ps_cl.as_ref().is_some_and(|c| c.req_can_discard)
        || other_cl.as_ref().is_some_and(|c| c.req_can_discard);
    let ps_can_discard = ps_cl.as_ref().is_some_and(|c| c.max_can_discard)
        || other_cl.as_ref().is_some_and(|c| c.max_can_discard);

    let (direct_slots, slot_hints) = build_slot_hints(
        vs_cl.as_ref(),
        ps_cl.as_ref(),
        other_cl.as_ref(),
        fns,
        domains,
        tex_ttypes,
        closure_cache,
    );

    let req_tex_dims = texture_dims_of(&req_res, tex_ttypes);
    let max_tex_dims = texture_dims_of(&max_res, tex_ttypes);

    Some(PassFeatures {
        technique: tech_name.to_owned(),
        pass: pi,
        stages: StagePresence {
            has_vs: vs_entry.is_some(),
            has_ps: ps_entry.is_some(),
        },
        req_res,
        max_res,
        req_vs_ctab,
        max_vs_ctab,
        req_ps_ctab,
        max_ps_ctab,
        max_ctab,
        vs_semantics,
        ps_sig,
        req_can_discard,
        ps_can_discard,
        req_tex_dims,
        max_tex_dims,
        direct_slots,
        slot_hints,
    })
}

fn merge_res_sets(
    vs_cl: Option<&StageClosures>,
    ps_cl: Option<&StageClosures>,
    other_cl: Option<&StageClosures>,
) -> (BTreeSet<usize>, BTreeSet<usize>) {
    let mut req = BTreeSet::new();
    let mut max = BTreeSet::new();
    for cl in [vs_cl, ps_cl, other_cl].into_iter().flatten() {
        req.extend(&cl.req_res);
        max.extend(&cl.max_res);
    }
    (req, max)
}

fn merge_max_ctab(
    max_vs: &BTreeSet<String>,
    max_ps: &BTreeSet<String>,
    other_cl: Option<&StageClosures>,
) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = max_vs.iter().chain(max_ps.iter()).cloned().collect();
    if let Some(cl) = other_cl {
        out.extend(cl.max_ctab.iter().cloned());
    }
    out
}

fn build_slot_hints(
    vs_cl: Option<&StageClosures>,
    ps_cl: Option<&StageClosures>,
    other_cl: Option<&StageClosures>,
    fns: &[FnInfo],
    domains: &[Vec<usize>],
    tex_ttypes: &BTreeMap<usize, u8>,
    closure_cache: &mut HashMap<usize, VariantClosure>,
) -> (Vec<usize>, Vec<SlotHint>) {
    let mut all_slots = BTreeSet::new();
    let mut direct_fn_slots = BTreeSet::new();
    for cl in [vs_cl, ps_cl, other_cl].into_iter().flatten() {
        all_slots.extend(&cl.reachable_slots);
        direct_fn_slots.extend(&cl.direct_slots);
    }
    let ordered: Vec<usize> = all_slots.into_iter().collect();
    let pos_of: HashMap<usize, usize> = ordered
        .iter()
        .enumerate()
        .map(|(pos, &slot)| (slot, pos))
        .collect();

    let hints = ordered
        .iter()
        .map(|&slot| {
            let in_vs = vs_cl.is_some_and(|c| c.reachable_slots.contains(&slot));
            let in_ps = ps_cl.is_some_and(|c| c.reachable_slots.contains(&slot));
            let variants = domains[slot]
                .iter()
                .map(|&v| {
                    let vc = variant_closure(v, fns, domains, closure_cache);
                    let tex_dims = texture_dims_of(&vc.res, tex_ttypes);
                    let nested_slots = vc
                        .nested_slots
                        .iter()
                        .filter_map(|ns| pos_of.get(ns).copied())
                        .collect();
                    SlotVariant {
                        name: fns[v].name.clone(),
                        resources: vc.res,
                        ctab: vc.ctab,
                        tex_dims,
                        can_discard: vc.can_discard,
                        nested_slots,
                    }
                })
                .collect();
            SlotHint {
                slot_name: fns[slot].name.clone(),
                in_vs,
                in_ps,
                variants,
            }
        })
        .collect();
    let direct_slots = direct_fn_slots
        .iter()
        .filter_map(|s| pos_of.get(s).copied())
        .collect();
    (direct_slots, hints)
}

struct StageClosures {
    req_res: BTreeSet<usize>,
    max_res: BTreeSet<usize>,
    req_ctab: BTreeSet<String>,
    max_ctab: BTreeSet<String>,
    req_can_discard: bool,
    max_can_discard: bool,
    direct_slots: BTreeSet<usize>,
    reachable_slots: BTreeSet<usize>,
}

fn gather_stage_closures(roots: &[usize], fns: &[FnInfo], domains: &[Vec<usize>]) -> StageClosures {
    let mut req_res = BTreeSet::new();
    let mut req_ctab = BTreeSet::new();
    let mut max_res = BTreeSet::new();
    let mut max_ctab = BTreeSet::new();
    let mut req_can_discard = false;
    let mut max_can_discard = false;
    let mut direct_slots = BTreeSet::new();

    let mut seen_req = BTreeSet::new();
    let mut stack: Vec<(usize, usize)> = roots.iter().map(|&r| (r, 0)).collect();
    while let Some((cur, depth)) = stack.pop() {
        if depth > MAX_DEPTH || !seen_req.insert(cur) {
            continue;
        }
        let Some(info) = fns.get(cur) else {
            continue;
        };
        req_res.extend(&info.direct_res);
        req_ctab.extend(info.direct_ctab.iter().cloned());
        req_can_discard |= info.can_discard;
        for &d in &info.fdeps {
            if domains[d].is_empty() {
                stack.push((d, depth + 1));
            } else {
                direct_slots.insert(d);
            }
        }
    }

    let mut seen_max = BTreeSet::new();
    let mut reachable_slots = BTreeSet::new();
    let mut max_stack: Vec<(usize, usize)> = roots.iter().map(|&r| (r, 0)).collect();
    while let Some((cur, depth)) = max_stack.pop() {
        if depth > MAX_DEPTH || !seen_max.insert(cur) {
            continue;
        }
        let Some(info) = fns.get(cur) else {
            continue;
        };
        max_res.extend(&info.direct_res);
        max_ctab.extend(info.direct_ctab.iter().cloned());
        max_can_discard |= info.can_discard;
        for &d in &info.fdeps {
            if domains[d].is_empty() {
                max_stack.push((d, depth + 1));
            } else {
                reachable_slots.insert(d);
                for &variant in &domains[d] {
                    max_stack.push((variant, depth + 1));
                }
            }
        }
    }

    StageClosures {
        req_res,
        max_res,
        req_ctab,
        max_ctab,
        req_can_discard,
        max_can_discard,
        direct_slots,
        reachable_slots,
    }
}
