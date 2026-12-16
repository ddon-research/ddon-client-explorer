//! Effect-side feature extraction for `.mfx` `(technique, pass)` candidates, transitive
//! resources, `CTAB` symbols, and slot variants.

use super::{ResolvedResource, ShaderDescInfo};
use crate::shader::{
    CBUFFER, Effect, FUNCTION, FunctionBody, HANDLE_ID_SHIFT, ObjectBody, SAMPLER, SAMPLERCMP,
    Sequence, Statement, TECHNIQUE, TEXTURE, Variable, object_id,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const PACKED_ATTR: u32 = 0x8000;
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
    pub(super) variants: Vec<SlotVariant>,
}

#[derive(Clone)]
pub(super) struct SlotVariant {
    pub(super) name: String,
    pub(super) resources: BTreeSet<usize>,
    pub(super) ctab: BTreeSet<String>,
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
    pub(super) req_ctab: BTreeSet<String>,
    pub(super) max_ctab: BTreeSet<String>,
    pub(super) vs_semantics: BTreeSet<String>,
    pub(super) ps_color_outs: Option<u8>,
    pub(super) ps_depth_out: bool,
    pub(super) ps_can_discard: bool,
    pub(super) slot_hints: Vec<SlotHint>,
}

pub(super) struct EffectIndex {
    pub(super) by_id: HashMap<u32, usize>,
    pub(super) injected_cbuffers: BTreeSet<usize>,
    pub(super) passes: Vec<PassFeatures>,
}

pub(super) struct ProgramExtracted {
    pub(super) program_index: usize,
    pub(super) stage: &'static str,
    pub(super) ctab_parsed: bool,
    pub(super) ctab_symbols: Vec<String>,
    pub(super) ctab_set: BTreeSet<String>,
    pub(super) encode_target_hints: Vec<String>,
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
    pub(super) ctab_set: BTreeSet<String>,
    pub(super) encode_target_hints: Vec<String>,
}

pub(super) struct PackageExtracted {
    pub(super) shaders: Vec<ShaderExtracted>,
    pub(super) programs: Vec<ProgramExtracted>,
    pub(super) by_program: Vec<Vec<usize>>,
    pub(super) resources_total: usize,
    pub(super) resources_resolved: usize,
    pub(super) ctab_parsed: usize,
}

pub(super) fn build_effect_index(effect: &Effect) -> EffectIndex {
    let n = effect.objects.len();
    let mut by_id = HashMap::with_capacity(n);
    let mut injected_cbuffers = BTreeSet::new();
    for (idx, obj_opt) in effect.objects.iter().enumerate() {
        if let Some(obj) = obj_opt.as_ref() {
            if let Some(name) = obj.name.as_ref() {
                by_id.entry(object_id(name.as_bytes())).or_insert(idx);
            }
            if obj.kind == CBUFFER && is_injected_cbuffer(&effect.name_of(idx)) {
                injected_cbuffers.insert(idx);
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
                let d = usize::from(dep);
                record_dep(effect, d, &mut info, &mut slots);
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
    let mut closure_cache: HashMap<usize, (BTreeSet<usize>, BTreeSet<String>, bool)> =
        HashMap::new();
    let passes = collect_passes(
        effect,
        &by_id,
        &fns,
        &domains,
        &bodies,
        &structs,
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

fn is_resource_kind(kind: u8) -> bool {
    matches!(kind, CBUFFER | TEXTURE | SAMPLER | SAMPLERCMP)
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

fn extract_body_features(effect: &Effect, body: &FunctionBody, info: &mut FnInfo) {
    let Some(root) = &body.statement else {
        return;
    };
    let mut stack = vec![root];
    while let Some(stmt) = stack.pop() {
        match stmt {
            Statement::Block { statements, .. } => stack.extend(statements.iter()),
            Statement::Declaration { initializer, .. } => {
                if let Some(expr) = initializer {
                    scan_expression(effect, &expr.sequences, info);
                }
            }
            Statement::Expression(expr) | Statement::Return(Some(expr)) => {
                scan_expression(effect, &expr.sequences, info);
            }
            Statement::If {
                condition,
                then,
                otherwise,
                ..
            } => {
                scan_expression(effect, &condition.sequences, info);
                stack.push(then);
                if let Some(els) = otherwise {
                    stack.push(els);
                }
            }
            Statement::While {
                condition, body, ..
            }
            | Statement::Do {
                condition, body, ..
            } => {
                scan_expression(effect, &condition.sequences, info);
                stack.push(body);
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
                    scan_expression(effect, &cond.sequences, info);
                }
                stack.extend(iterators.iter());
                stack.push(body);
            }
            Statement::Switch { selector, body, .. } => {
                scan_expression(effect, &selector.sequences, info);
                stack.push(body);
            }
            Statement::Discard => info.can_discard = true,
            Statement::Case(_)
            | Statement::Break
            | Statement::Return(None)
            | Statement::Continue
            | Statement::Empty => {}
        }
    }
}

fn scan_expression(effect: &Effect, seqs: &[Sequence], info: &mut FnInfo) {
    let mut obj_stack: Vec<Option<u16>> = Vec::new();
    for &seq in seqs {
        match seq {
            Sequence::Variable { cbuffer, variable } => {
                obj_stack.push(record_var_seq(effect, cbuffer, variable, info));
            }
            Sequence::System { kind, object, .. } => {
                obj_stack.push(record_system_seq(effect, kind, object, info));
            }
            Sequence::Method {
                arguments,
                function,
            } => {
                let pop_n = usize::from(arguments) + 1;
                let base = obj_stack.len().saturating_sub(pop_n);
                let args: Vec<Option<u16>> = obj_stack.drain(base..).collect();
                record_method_call(effect, function, arguments, &args, info);
                obj_stack.push(None);
            }
            Sequence::Intrinsic {
                arguments,
                intrinsic,
            } => {
                if intrinsic == 13 {
                    info.can_discard = true;
                }
                truncate_push(&mut obj_stack, usize::from(arguments));
            }
            Sequence::Operator {
                arguments,
                operator,
            } => {
                let arity = operator_arity(operator, arguments);
                truncate_push(&mut obj_stack, arity);
            }
            Sequence::Function { arguments, .. } | Sequence::Construct { arguments, .. } => {
                truncate_push(&mut obj_stack, usize::from(arguments));
            }
            Sequence::ImmediateConstruct { arguments, .. } => {
                truncate_push(&mut obj_stack, usize::from(arguments));
            }
            Sequence::Subscript { .. }
            | Sequence::Cast(_)
            | Sequence::StructCast { .. }
            | Sequence::Member { .. } => {
                if let Some(last) = obj_stack.last_mut() {
                    *last = None;
                }
            }
            Sequence::Immediate { .. } | Sequence::DefaultArgument { .. } => {
                obj_stack.push(None);
            }
        }
    }
}

fn truncate_push(stack: &mut Vec<Option<u16>>, pop_n: usize) {
    let base = stack.len().saturating_sub(pop_n);
    stack.truncate(base);
    stack.push(None);
}

const fn operator_arity(operator: u16, arguments: u16) -> usize {
    if arguments != 0 {
        arguments as usize
    } else if matches!(operator, 143 | 142 | 145 | 144 | 126 | 33 | 151 | 152) {
        1
    } else {
        2
    }
}

fn record_var_seq(effect: &Effect, cbuffer: u16, variable: u16, info: &mut FnInfo) -> Option<u16> {
    if cbuffer == 0 {
        return None;
    }
    let obj = effect.object(usize::from(cbuffer))?;
    if is_resource_kind(obj.kind) {
        info.direct_res.insert(usize::from(cbuffer));
    }
    if obj.kind == CBUFFER
        && let Some(cb) = obj.constant_buffer()
        && let Some(var) = cb.variables.get(usize::from(variable))
    {
        record_cbuffer_ctab(effect, cbuffer, var, &mut info.direct_ctab);
    }
    matches!(obj.kind, TEXTURE | SAMPLER | SAMPLERCMP).then_some(cbuffer)
}

fn record_system_seq(effect: &Effect, kind: u8, object: u16, info: &mut FnInfo) -> Option<u16> {
    if kind != 1 || object == 0 {
        return None;
    }
    if effect
        .object(usize::from(object))
        .is_some_and(|o| is_resource_kind(o.kind))
    {
        info.direct_res.insert(usize::from(object));
    }
    Some(object)
}

fn record_method_call(
    effect: &Effect,
    function: u16,
    arguments: u16,
    args: &[Option<u16>],
    info: &mut FnInfo,
) {
    let Some(Some(tex_idx)) = args.first().copied() else {
        return;
    };
    let Some(tex_obj) = effect
        .object(usize::from(tex_idx))
        .filter(|o| o.kind == TEXTURE)
    else {
        return;
    };
    let Some(tex_name) = tex_obj.name.as_ref() else {
        return;
    };
    let tex_str = String::from_utf8_lossy(tex_name.as_bytes());
    if function == 102 {
        info.direct_ctab.insert(format!("__load__{tex_str}"));
        info.direct_ctab.insert(format!("__{tex_str}__invsize"));
    } else if let Some(Some(samp_idx)) = args.get(1).copied()
        && let Some(samp_obj) = effect
            .object(usize::from(samp_idx))
            .filter(|o| matches!(o.kind, SAMPLER | SAMPLERCMP))
        && let Some(samp_name) = samp_obj.name.as_ref()
    {
        let samp_str = String::from_utf8_lossy(samp_name.as_bytes());
        info.direct_ctab.insert(format!("{samp_str}__{tex_str}"));
        if function == 96 && arguments >= 3 {
            info.direct_ctab.insert(format!("__{tex_str}__invsize"));
        }
    }
}

fn record_cbuffer_ctab(
    effect: &Effect,
    cbuffer: u16,
    var: &crate::shader::Variable,
    out: &mut BTreeSet<String>,
) {
    let elements = var.type_info >> 20;
    if var.attr & PACKED_ATTR != 0 && matches!(var.ctype, 2 | 3) && elements <= 1 {
        let cb_name = effect.name_of(usize::from(cbuffer));
        let prefix = cb_name.trim_start_matches('$');
        out.insert(format!("{prefix}__packed{}", var.offset / 4));
    } else if let Some(name) = var.name.as_ref() {
        out.insert(String::from_utf8_lossy(name.as_bytes()).into_owned());
    }
}

fn default_closure(
    fn_idx: usize,
    fns: &[FnInfo],
    cache: &mut HashMap<usize, (BTreeSet<usize>, BTreeSet<String>, bool)>,
) -> (BTreeSet<usize>, BTreeSet<String>, bool) {
    if let Some(cached) = cache.get(&fn_idx) {
        return cached.clone();
    }
    let mut res = BTreeSet::new();
    let mut ctab = BTreeSet::new();
    let mut discard = false;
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
        discard |= info.can_discard;
        for &dep in &info.fdeps {
            stack.push((dep, depth + 1));
        }
    }
    let val = (res, ctab, discard);
    cache.insert(fn_idx, val.clone());
    val
}

fn collect_passes(
    effect: &Effect,
    by_id: &HashMap<u32, usize>,
    fns: &[FnInfo],
    domains: &[Vec<usize>],
    bodies: &BTreeMap<usize, Result<FunctionBody, crate::Error>>,
    structs: &BTreeMap<usize, Vec<crate::shader::Variable>>,
    closure_cache: &mut HashMap<usize, (BTreeSet<usize>, BTreeSet<String>, bool)>,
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
            let resolve = |h: u32| -> Option<usize> {
                (h != 0)
                    .then(|| by_id.get(&(h >> HANDLE_ID_SHIFT)).copied())
                    .flatten()
            };
            let vs_entry = resolve(pass.vs_handle);
            let ps_entry = resolve(pass.ps_handle);
            let roots: Vec<usize> = pass.stages().into_iter().filter_map(resolve).collect();
            if roots.is_empty() {
                continue;
            }
            let closures = gather_pass_closures(&roots, fns, domains);
            let vs_semantics = vs_entry
                .and_then(|vs| bodies.get(&vs)?.as_ref().ok())
                .map_or_else(BTreeSet::new, |body| {
                    collect_vs_input_semantics(body, structs)
                });
            let (ps_color_outs, ps_depth_out) = ps_entry
                .and_then(|ps| bodies.get(&ps)?.as_ref().ok())
                .map_or((None, false), |body| collect_ps_outputs(body, structs));
            let mut slot_hints = Vec::new();
            for slot in closures.reachable_slots {
                let variants = domains[slot]
                    .iter()
                    .map(|&v| {
                        let (v_res, v_ctab, _) = default_closure(v, fns, closure_cache);
                        SlotVariant {
                            name: fns[v].name.clone(),
                            resources: v_res,
                            ctab: v_ctab,
                        }
                    })
                    .collect();
                slot_hints.push(SlotHint {
                    slot_name: fns[slot].name.clone(),
                    variants,
                });
            }
            out.push(PassFeatures {
                technique: tech_name.clone(),
                pass: pi,
                stages: StagePresence {
                    has_vs: vs_entry.is_some(),
                    has_ps: ps_entry.is_some(),
                },
                req_res: closures.req_res,
                max_res: closures.max_res,
                req_ctab: closures.req_ctab,
                max_ctab: closures.max_ctab,
                vs_semantics,
                ps_color_outs,
                ps_depth_out,
                ps_can_discard: closures.can_discard,
                slot_hints,
            });
        }
    }
    out
}

struct PassClosures {
    req_res: BTreeSet<usize>,
    max_res: BTreeSet<usize>,
    req_ctab: BTreeSet<String>,
    max_ctab: BTreeSet<String>,
    can_discard: bool,
    reachable_slots: Vec<usize>,
}

fn gather_pass_closures(roots: &[usize], fns: &[FnInfo], domains: &[Vec<usize>]) -> PassClosures {
    let mut req_res = BTreeSet::new();
    let mut req_ctab = BTreeSet::new();
    let mut max_res = BTreeSet::new();
    let mut max_ctab = BTreeSet::new();
    let mut can_discard = false;

    // Required: default path traversal without expanding branched slots.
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
        can_discard |= info.can_discard;
        for &d in &info.fdeps {
            if domains[d].is_empty() {
                stack.push((d, depth + 1));
            }
        }
    }

    // Maximal (req U opt): expand all variants of every reachable branched slot.
    let mut seen_max = BTreeSet::new();
    let mut branched_slots = BTreeSet::new();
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
        can_discard |= info.can_discard;
        for &d in &info.fdeps {
            if domains[d].is_empty() {
                max_stack.push((d, depth + 1));
            } else {
                branched_slots.insert(d);
                for &variant in &domains[d] {
                    max_stack.push((variant, depth + 1));
                }
            }
        }
    }

    PassClosures {
        req_res,
        max_res,
        req_ctab,
        max_ctab,
        can_discard,
        reachable_slots: branched_slots.into_iter().collect(),
    }
}

pub(super) fn canonical_vs_semantic(name: &str, sindex: u8) -> String {
    let upper = name.to_ascii_uppercase();
    match upper.as_str() {
        "UV_PRIMARY" | "UV_BASEMAP" if sindex == 0 => "TEXCOORD0".to_owned(),
        "UV_SECONDARY" | "UV_NORMALMAP" if sindex == 0 => "TEXCOORD1".to_owned(),
        "UV_UNIQUE" if sindex == 0 => "TEXCOORD2".to_owned(),
        "UV_EXTEND" | "UV_ALPHAMAP" if sindex == 0 => "TEXCOORD3".to_owned(),
        "VERTEXCOLOR" => format!("COLOR{sindex}"),
        "VERTEXALPHA" if sindex == 0 => "COLOR1".to_owned(),
        "WEIGHT" => format!("BLENDWEIGHT{sindex}"),
        "JOINT" => format!("BLENDINDICES{sindex}"),
        "OS_POSITION" | "VTXPOSITION" => format!("POSITION{sindex}"),
        _ => format!("{upper}{sindex}"),
    }
}

fn collect_vs_input_semantics(
    body: &FunctionBody,
    structs: &BTreeMap<usize, Vec<crate::shader::Variable>>,
) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for arg in body.locals.iter().take(usize::from(body.arguments)) {
        let is_out = arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0;
        if is_out {
            continue;
        }
        if arg.ctype == 5 {
            let slot = usize::try_from(arg.type_info & 0xfff).unwrap_or(usize::MAX);
            if let Some(members) = structs.get(&slot) {
                for m in members {
                    if let Some(sname) = m.sname.as_ref() {
                        let s = String::from_utf8_lossy(sname.as_bytes());
                        out.insert(canonical_vs_semantic(&s, m.sindex));
                    }
                }
            }
        } else if let Some(sname) = arg.sname.as_ref() {
            let s = String::from_utf8_lossy(sname.as_bytes());
            out.insert(canonical_vs_semantic(&s, arg.sindex));
        }
    }
    out
}

fn collect_ps_outputs(
    body: &FunctionBody,
    structs: &BTreeMap<usize, Vec<crate::shader::Variable>>,
) -> (Option<u8>, bool) {
    let mut colors = 0u8;
    let mut depth = false;
    let mut check_var = |v: &crate::shader::Variable| {
        let Some(sname) = v.sname.as_ref() else {
            return;
        };
        let upper = String::from_utf8_lossy(sname.as_bytes()).to_ascii_uppercase();
        if upper == "SV_TARGET" || upper == "COLOR" {
            colors = colors.saturating_add(1);
        } else if upper == "SV_DEPTH" || upper == "DEPTH" {
            depth = true;
        }
    };
    if body.ret.ctype == 5 {
        let slot = usize::try_from(body.ret.type_info & 0xfff).unwrap_or(usize::MAX);
        if let Some(members) = structs.get(&slot) {
            for m in members {
                check_var(m);
            }
        }
    } else {
        check_var(&body.ret);
    }
    ((colors > 0).then_some(colors), depth)
}
