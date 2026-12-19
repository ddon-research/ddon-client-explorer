//! Stage-specific `.mfx` signature, expression-tree feature, and texture-dimension
//! extraction for `shader_reverse`.

use super::features::FnInfo;
use crate::shader::{
    CBUFFER, Effect, FunctionBody, SAMPLER, SAMPLERCMP, Sequence, Statement, TEXTURE, Variable,
};
use std::collections::{BTreeMap, BTreeSet};

const PACKED_ATTR: u32 = 0x8000;
const INTRINSIC_CLIP: u16 = 14;
const INTRINSIC_SAMPLE: u16 = 96;
const INTRINSIC_LOAD: u16 = 102;

bitflags::bitflags! {
    /// Texture dimensions present in a pass's required, selected, or maximal resource set.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub(super) struct TextureDims: u8 {
        const D1 = 1 << 0;
        const D2 = 1 << 1;
        const CUBE = 1 << 2;
        const VOLUME = 1 << 3;
    }
}

impl TextureDims {
    pub(super) const fn has_1d(self) -> bool {
        self.contains(Self::D1)
    }

    pub(super) const fn has_cube(self) -> bool {
        self.contains(Self::CUBE)
    }

    pub(super) const fn has_volume(self) -> bool {
        self.contains(Self::VOLUME)
    }

    pub(super) const fn set_1d(&mut self) {
        *self = self.union(Self::D1);
    }

    pub(super) const fn set_2d(&mut self) {
        *self = self.union(Self::D2);
    }

    pub(super) const fn set_cube(&mut self) {
        *self = self.union(Self::CUBE);
    }

    pub(super) const fn set_volume(&mut self) {
        *self = self.union(Self::VOLUME);
    }

    pub(super) const fn record_ttype(&mut self, ttype: u8) {
        match ttype {
            1 | 4 => self.set_1d(),
            2 | 5 | 8 | 9 => self.set_2d(),
            3 => self.set_volume(),
            6 | 7 => self.set_cube(),
            _ => {}
        }
    }

    pub(super) const fn merge(&mut self, other: Self) {
        *self = self.union(other);
    }
}

bitflags::bitflags! {
    /// Bitmask of pixel-shader special input semantics (`VPOS`, `VFACE`, `COLOR0`).
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub(super) struct PsInputFlags: u8 {
        const VPOS = 1 << 0;
        const VFACE = 1 << 1;
        const COLOR0 = 1 << 2;
    }
}

impl PsInputFlags {
    pub(super) const fn has_vpos(self) -> bool {
        self.contains(Self::VPOS)
    }

    pub(super) const fn has_vface(self) -> bool {
        self.contains(Self::VFACE)
    }

    pub(super) const fn has_color0(self) -> bool {
        self.contains(Self::COLOR0)
    }

    pub(super) const fn set_vpos(&mut self) {
        *self = self.union(Self::VPOS);
    }

    pub(super) const fn set_vface(&mut self) {
        *self = self.union(Self::VFACE);
    }

    pub(super) const fn set_color0(&mut self) {
        *self = self.union(Self::COLOR0);
    }
}

/// Extracted pixel-stage entry input and output semantics from an `.mfx` function.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct PsSignature {
    pub(super) color_outs: Option<u8>,
    pub(super) depth_out: bool,
    pub(super) inputs: PsInputFlags,
}

pub(super) const fn is_resource_kind(kind: u8) -> bool {
    matches!(kind, CBUFFER | TEXTURE | SAMPLER | SAMPLERCMP)
}

pub(super) fn texture_dims_of(
    resources: &BTreeSet<usize>,
    tex_ttypes: &BTreeMap<usize, u8>,
) -> TextureDims {
    let mut dims = TextureDims::default();
    for &r in resources {
        if let Some(&ttype) = tex_ttypes.get(&r) {
            dims.record_ttype(ttype);
        }
    }
    dims
}

pub(super) fn extract_body_features(effect: &Effect, body: &FunctionBody, info: &mut FnInfo) {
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
                if intrinsic == INTRINSIC_CLIP {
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
    if function == INTRINSIC_LOAD {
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
        if function == INTRINSIC_SAMPLE && arguments >= 3 {
            info.direct_ctab.insert(format!("__{tex_str}__invsize"));
        }
    }
}

fn record_cbuffer_ctab(effect: &Effect, cbuffer: u16, var: &Variable, out: &mut BTreeSet<String>) {
    let elements = var.type_info >> 20;
    if var.attr & PACKED_ATTR != 0 && matches!(var.ctype, 2 | 3) && elements <= 1 {
        let cb_name = effect.name_of(usize::from(cbuffer));
        let prefix = cb_name.trim_start_matches('$');
        out.insert(format!("{prefix}__packed{}", var.offset / 4));
    } else if let Some(name) = var.name.as_ref() {
        out.insert(String::from_utf8_lossy(name.as_bytes()).into_owned());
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

pub(super) fn collect_vs_input_semantics(
    body: &FunctionBody,
    structs: &BTreeMap<usize, Vec<Variable>>,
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

pub(super) fn collect_ps_signature(
    body: &FunctionBody,
    structs: &BTreeMap<usize, Vec<Variable>>,
) -> PsSignature {
    let mut sig = PsSignature::default();
    let mut colors = 0u8;
    let mut depth_out = false;

    let mut check_output = |v: &Variable| {
        let Some(sname) = v.sname.as_ref() else {
            return;
        };
        let upper = String::from_utf8_lossy(sname.as_bytes()).to_ascii_uppercase();
        if matches!(upper.as_str(), "SV_TARGET" | "COLOR")
            || upper
                .strip_prefix("SV_TARGET")
                .or_else(|| upper.strip_prefix("COLOR"))
                .is_some_and(|rest| rest.parse::<u8>().is_ok())
        {
            colors = colors.saturating_add(1);
        } else if upper == "SV_DEPTH" || upper == "DEPTH" {
            depth_out = true;
        }
    };

    if body.ret.ctype == 5 {
        let slot = usize::try_from(body.ret.type_info & 0xfff).unwrap_or(usize::MAX);
        if let Some(members) = structs.get(&slot) {
            for m in members {
                check_output(m);
            }
        }
    } else {
        check_output(&body.ret);
    }

    for arg in body.locals.iter().take(usize::from(body.arguments)) {
        let is_out = arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0;
        if is_out {
            if arg.ctype == 5 {
                let slot = usize::try_from(arg.type_info & 0xfff).unwrap_or(usize::MAX);
                if let Some(members) = structs.get(&slot) {
                    for m in members {
                        check_output(m);
                    }
                }
            } else {
                check_output(arg);
            }
            continue;
        }
        check_ps_input_var(arg, true, &mut sig);
        if arg.ctype == 5 {
            let slot = usize::try_from(arg.type_info & 0xfff).unwrap_or(usize::MAX);
            if let Some(members) = structs.get(&slot) {
                for m in members {
                    check_ps_input_var(m, false, &mut sig);
                }
            }
        }
    }

    sig.color_outs = (colors > 0).then_some(colors);
    sig.depth_out = depth_out;
    sig
}

fn check_ps_input_var(var: &Variable, top_level: bool, sig: &mut PsSignature) {
    if let Some(sname) = var.sname.as_ref() {
        let upper = String::from_utf8_lossy(sname.as_bytes()).to_ascii_uppercase();
        match upper.as_str() {
            "SV_POSITION" | "SVPOSITION" | "VPOS" => sig.inputs.set_vpos(),
            "SV_ISFRONTFACE" | "VFACE" => sig.inputs.set_vface(),
            "COLOR" if var.sindex == 0 => sig.inputs.set_color0(),
            "COLOR0" => sig.inputs.set_color0(),
            _ => {}
        }
    } else if top_level && var.ctype == 2 && (var.type_info & 0xf) == 3 {
        // Unnamed top-level `bool` PS argument lowers to `VFACE` in the DX9 bridge.
        sig.inputs.set_vface();
    }
}
