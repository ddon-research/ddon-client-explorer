//! VS-to-PS interpolator packing (`TEXCOORD0..9`), pack-before-prune, and array prefix
//! compaction (`elements <= decl_elements`).

use super::bridge_liveness::PixelInputUsage;
use super::text_of;
use super::wrapper::{is_position_semantic, is_vpos_semantic, scalar_cols, struct_slot};
use crate::Error;
use crate::shader::{FunctionBody, Variable};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fmt::Write as _;

const MAX_TEXCOORD_SLOTS: usize = 10;

/// Component scalar type of an interpolator field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScalarKind {
    Float,
    Int,
    UInt,
    Bool,
}

impl ScalarKind {
    pub(super) const fn of(var: &Variable) -> Self {
        match var.type_info & 0xf {
            3 => Self::Bool,
            4 => Self::Int,
            5 => Self::UInt,
            _ => Self::Float,
        }
    }

    fn to_float_cast(self, cols: usize) -> String {
        if self == Self::Float {
            String::new()
        } else {
            format!("({})", vec_type(cols))
        }
    }

    fn cast_from_float(self, cols: usize) -> String {
        let base = match self {
            Self::Float => return String::new(),
            Self::Int => "int",
            Self::UInt => "uint",
            Self::Bool => "bool",
        };
        if cols <= 1 {
            format!("({base})")
        } else {
            format!("({base}{})", cols.min(4))
        }
    }
}

/// One non-position interpolator field or array element to pack.
#[derive(Clone, Debug)]
pub(super) struct InterpField {
    pub(super) name: String,
    pub(super) leaf_name: String,
    pub(super) sem: Option<(String, u8)>,
    pub(super) cols: usize,
    pub(super) elements: usize,
    pub(super) decl_elements: usize,
    pub(super) scalar: ScalarKind,
    pub(super) live: bool,
}

/// Assignment of one scalar/vector `InterpField` to a packed `TEXCOORD` bin.
#[derive(Clone, Debug)]
pub(super) struct PackedFieldPlace {
    pub(super) field: InterpField,
    pub(super) lane_start: usize,
}

/// One packed `TEXCOORD<reg>` bin holding 1..=4 components.
#[derive(Clone, Debug)]
pub(super) struct PackedBin {
    pub(super) reg: usize,
    pub(super) used_cols: usize,
    pub(super) fields: Vec<PackedFieldPlace>,
}

/// One contiguous `TEXCOORD` range reserved for an array interpolator (`float4[N]`).
#[derive(Clone, Debug)]
pub(super) struct PackedArray {
    pub(super) field: InterpField,
    pub(super) start_reg: usize,
}

/// Complete VS→PS `TEXCOORD` packing plan.
#[derive(Clone, Debug, Default)]
pub(super) struct InterpPlan {
    pub(super) arrays: Vec<PackedArray>,
    pub(super) bins: Vec<PackedBin>,
}

impl InterpPlan {
    /// Packs all non-position interpolators (arrays first in contiguous `float4` slots, then
    /// scalars/vectors sorted strictly by `cols` descending via first-fit), then prunes dead
    /// bins (where every field has `!live`) and zero-element arrays, renumbering surviving
    /// registers sequentially `0..next_reg`.
    pub(super) fn build(fields: Vec<InterpField>) -> Result<Self, Error> {
        let mut arrays = Vec::new();
        let mut scalars = Vec::new();
        for f in fields {
            if f.decl_elements > 1 {
                if f.live && f.elements > 0 {
                    arrays.push(f);
                }
            } else {
                scalars.push(f);
            }
        }

        let mut next_reg = 0usize;
        let mut packed_arrays = Vec::with_capacity(arrays.len());
        for arr in arrays {
            let start_reg = next_reg;
            next_reg += arr.elements;
            packed_arrays.push(PackedArray {
                field: arr,
                start_reg,
            });
        }

        // Stable sort strictly descending by component count, preserving declaration order on ties.
        scalars.sort_by_key(|f| Reverse(f.cols));

        let mut bins: Vec<PackedBin> = Vec::new();
        for f in scalars {
            let need = f.cols.clamp(1, 4);
            if let Some(bin) = bins.iter_mut().find(|b| 4 - b.used_cols >= need) {
                let lane_start = bin.used_cols;
                bin.used_cols += need;
                bin.fields.push(PackedFieldPlace {
                    field: f,
                    lane_start,
                });
            } else {
                let reg = next_reg;
                next_reg += 1;
                bins.push(PackedBin {
                    reg,
                    used_cols: need,
                    fields: vec![PackedFieldPlace {
                        field: f,
                        lane_start: 0,
                    }],
                });
            }
        }

        // Prune bins where every member is dead, then renumber surviving bins sequentially.
        bins.retain(|b| b.fields.iter().any(|p| p.field.live));
        let mut bin_reg = packed_arrays
            .iter()
            .map(|a| a.field.elements)
            .sum::<usize>();
        for bin in &mut bins {
            bin.reg = bin_reg;
            bin_reg += 1;
        }

        if bin_reg > MAX_TEXCOORD_SLOTS {
            return Err(Error::Invalid {
                what: "interpolators",
                why: "exceed shader model 3 TEXCOORD register capacity",
            });
        }

        Ok(Self {
            arrays: packed_arrays,
            bins,
        })
    }

    /// Emits struct fields for the packed `TEXCOORD` slots (`__tc_arr*` and `__tc*`).
    pub(super) fn emit_struct_fields(&self, out: &mut String) {
        for (idx, arr) in self.arrays.iter().enumerate() {
            let ty = vec_type(arr.field.cols);
            let sem = texcoord_sem(arr.start_reg);
            let _ = writeln!(
                out,
                "    {ty} __tc_arr{idx}[{}] : {sem};",
                arr.field.elements
            );
        }
        for bin in &self.bins {
            let ty = vec_type(bin.used_cols);
            let sem = texcoord_sem(bin.reg);
            let _ = writeln!(out, "    {ty} __tc{} : {sem};", bin.reg);
        }
    }

    /// Emits `float4` struct fields for VS `TEXCOORD` outputs.
    pub(super) fn emit_vs_struct_fields(&self, out: &mut String) {
        for (idx, arr) in self.arrays.iter().enumerate() {
            let sem = texcoord_sem(arr.start_reg);
            let _ = writeln!(
                out,
                "    float4 __tc_arr{idx}[{}] : {sem};",
                arr.field.elements
            );
        }
        for bin in &self.bins {
            let sem = texcoord_sem(bin.reg);
            let _ = writeln!(out, "    float4 __tc{} : {sem};", bin.reg);
        }
    }

    /// Emits VS output assignments from `src_prefix` (e.g. `__o.`) into `dst_prefix` (`__out.`),
    /// emitting all fields in surviving bins and zero-padding sub-4 components to `float4`.
    pub(super) fn emit_vs_writes(&self, out: &mut String, src_prefix: &str, dst_prefix: &str) {
        for (idx, arr) in self.arrays.iter().enumerate() {
            let cast = arr.field.scalar.to_float_cast(arr.field.cols);
            let pad = ", 0.0".repeat(4usize.saturating_sub(arr.field.cols));
            for elem in 0..arr.field.elements {
                let rhs = format!("{cast}{src_prefix}{}[{elem}]", arr.field.name);
                if pad.is_empty() {
                    let _ = writeln!(out, "    {dst_prefix}__tc_arr{idx}[{elem}] = {rhs};");
                } else {
                    let _ = writeln!(
                        out,
                        "    {dst_prefix}__tc_arr{idx}[{elem}] = float4({rhs}{pad});"
                    );
                }
            }
        }
        for bin in &self.bins {
            if bin.fields.len() == 1 {
                let place = &bin.fields[0];
                let expr = format!("{src_prefix}{}", place.field.name);
                let cast = place.field.scalar.to_float_cast(place.field.cols);
                let pad = ", 0.0".repeat(4usize.saturating_sub(place.field.cols));
                if pad.is_empty() {
                    let _ = writeln!(out, "    {dst_prefix}__tc{} = {cast}{expr};", bin.reg);
                } else {
                    let _ = writeln!(
                        out,
                        "    {dst_prefix}__tc{} = float4({cast}{expr}{pad});",
                        bin.reg
                    );
                }
            } else {
                let mut parts = Vec::new();
                for place in &bin.fields {
                    let expr = format!("{src_prefix}{}", place.field.name);
                    let scalar_cast = if place.field.scalar == ScalarKind::Float {
                        ""
                    } else {
                        "(float)"
                    };
                    if place.field.cols == 1 {
                        parts.push(format!("{scalar_cast}{expr}"));
                    } else {
                        for c in 0..place.field.cols {
                            let ch = lane_char(c);
                            parts.push(format!("{scalar_cast}{expr}.{ch}"));
                        }
                    }
                }
                for _ in bin.used_cols..4 {
                    parts.push("0.0".to_owned());
                }
                let _ = writeln!(
                    out,
                    "    {dst_prefix}__tc{} = float4({});",
                    bin.reg,
                    parts.join(", ")
                );
            }
        }
    }

    /// Emits PS input unpacking from `src_prefix` (`__in.`) into `dst_prefix` (`I.`),
    /// emitting assignments only for `live` fields so dead bin-mate lanes are trimmed.
    pub(super) fn emit_ps_reads(&self, out: &mut String, src_prefix: &str, dst_prefix: &str) {
        for (idx, arr) in self.arrays.iter().enumerate() {
            let cast = arr.field.scalar.cast_from_float(arr.field.cols);
            for elem in 0..arr.field.elements {
                let _ = writeln!(
                    out,
                    "    {dst_prefix}{}[{elem}] = {cast}{src_prefix}__tc_arr{idx}[{elem}];",
                    arr.field.name
                );
            }
        }
        for bin in &self.bins {
            if bin.fields.len() == 1 {
                let place = &bin.fields[0];
                if !place.field.live {
                    continue;
                }
                let rhs = if place.lane_start == 0 && place.field.cols == bin.used_cols {
                    format!("{src_prefix}__tc{}", bin.reg)
                } else {
                    let swiz: String = (0..place.field.cols)
                        .map(|c| lane_char(place.lane_start + c))
                        .collect();
                    format!("{src_prefix}__tc{}.{swiz}", bin.reg)
                };
                let lhs = format!("{dst_prefix}{}", place.field.name);
                let cast = place.field.scalar.cast_from_float(place.field.cols);
                let _ = writeln!(out, "    {lhs} = {cast}{rhs};");
            } else {
                for place in &bin.fields {
                    if !place.field.live {
                        continue;
                    }
                    let swiz: String = (0..place.field.cols)
                        .map(|c| lane_char(place.lane_start + c))
                        .collect();
                    let rhs = format!("{src_prefix}__tc{}.{swiz}", bin.reg);
                    let lhs = format!("{dst_prefix}{}", place.field.name);
                    let cast = place.field.scalar.cast_from_float(place.field.cols);
                    let _ = writeln!(out, "    {lhs} = {cast}{rhs};");
                }
            }
        }
    }
}

/// Collects all non-position/non-VPOS interpolator fields from VS return struct `members`,
/// tagged with liveness and array live prefix length against the paired PS (`ps_body` + `ps_usage`).
pub(super) fn collect_struct_interpolators(
    ret_slot: usize,
    members: &[Variable],
    structs: &BTreeMap<usize, Vec<Variable>>,
    ps_body: Option<&FunctionBody>,
    ps_usage: Option<&PixelInputUsage>,
) -> Vec<InterpField> {
    let mut fields = Vec::new();
    for (idx, member) in members.iter().enumerate() {
        if is_position_semantic(member) || is_vpos_semantic(member) {
            continue;
        }
        let (live, live_elems) =
            vs_member_liveness(ret_slot, idx, member, structs, ps_body, ps_usage);
        push_var_fields("", member, structs, &mut fields, 0, live, live_elems);
    }
    fields
}

/// Builds the packed `TEXCOORD` interpolator plan for a PS input struct parameter.
/// When `paired_entry` is a VS returning a *different* struct, aligns PS's bins and lane
/// offsets directly to the paired VS's surviving `InterpPlan` so packed lanes match.
#[expect(
    clippy::too_many_arguments,
    reason = "aligns PS struct interpolator plan with optional paired VS return struct"
)]
pub(super) fn build_ps_struct_plan(
    bodies: &BTreeMap<usize, Result<FunctionBody, Error>>,
    structs: &BTreeMap<usize, Vec<Variable>>,
    ps_body: &FunctionBody,
    ps_usage: &PixelInputUsage,
    arg_idx: u16,
    ps_slot: usize,
    ps_members: &[Variable],
    paired_entry: Option<usize>,
) -> Result<InterpPlan, Error> {
    let ps_fields = collect_ps_struct_interpolators(ps_members, structs, ps_usage, arg_idx);
    let Some(vs_idx) = paired_entry else {
        return InterpPlan::build(ps_fields);
    };
    let Some(Ok(vs_body)) = bodies.get(&vs_idx) else {
        return InterpPlan::build(ps_fields);
    };
    let Some(vs_slot) = struct_slot(&vs_body.ret) else {
        return Ok(InterpPlan::default());
    };
    if vs_slot == ps_slot {
        return InterpPlan::build(ps_fields);
    }
    let Some(vs_members) = structs.get(&vs_slot) else {
        return InterpPlan::build(ps_fields);
    };
    let vs_fields =
        collect_struct_interpolators(vs_slot, vs_members, structs, Some(ps_body), Some(ps_usage));
    let vs_plan = InterpPlan::build(vs_fields)?;
    Ok(align_vs_plan_to_ps(&vs_plan, &ps_fields))
}

fn fields_match_interp(a: &InterpField, b: &InterpField) -> bool {
    if let (Some((sa, ia)), Some((sb, ib))) = (&a.sem, &b.sem) {
        return sa.eq_ignore_ascii_case(sb) && ia == ib;
    }
    !a.leaf_name.is_empty() && a.leaf_name == b.leaf_name
}

fn find_matching_ps_field<'a>(
    vs_field: &InterpField,
    ps_fields: &'a [InterpField],
) -> Option<&'a InterpField> {
    ps_fields
        .iter()
        .find(|pf| pf.name == vs_field.name && fields_match_interp(vs_field, pf))
        .or_else(|| {
            ps_fields
                .iter()
                .find(|pf| fields_match_interp(vs_field, pf))
        })
}

fn align_vs_plan_to_ps(vs_plan: &InterpPlan, ps_fields: &[InterpField]) -> InterpPlan {
    let mut arrays = Vec::new();
    for vs_arr in &vs_plan.arrays {
        if let Some(ps_field) = find_matching_ps_field(&vs_arr.field, ps_fields)
            && ps_field.live
            && ps_field.decl_elements > 1
        {
            let mut field = ps_field.clone();
            field.cols = ps_field.cols.min(vs_arr.field.cols);
            field.elements = vs_arr.field.elements.min(ps_field.decl_elements);
            arrays.push(PackedArray {
                field,
                start_reg: vs_arr.start_reg,
            });
        }
    }

    let mut bins = Vec::new();
    for vs_bin in &vs_plan.bins {
        let mut any_live = false;
        let mut fields = Vec::with_capacity(vs_bin.fields.len());
        for vs_place in &vs_bin.fields {
            if let Some(ps_field) = find_matching_ps_field(&vs_place.field, ps_fields)
                && ps_field.decl_elements == 1
            {
                let mut field = ps_field.clone();
                field.cols = ps_field.cols.min(vs_place.field.cols);
                any_live |= field.live;
                fields.push(PackedFieldPlace {
                    field,
                    lane_start: vs_place.lane_start,
                });
            } else {
                let mut placeholder = vs_place.field.clone();
                placeholder.live = false;
                fields.push(PackedFieldPlace {
                    field: placeholder,
                    lane_start: vs_place.lane_start,
                });
            }
        }
        if any_live {
            bins.push(PackedBin {
                reg: vs_bin.reg,
                used_cols: vs_bin.used_cols,
                fields,
            });
        }
    }

    InterpPlan { arrays, bins }
}

/// Collects all non-position/non-VPOS interpolator fields from PS input struct `members`,
/// tagged with liveness from `ps_usage`, flattening nested structs (`ctype == 5`).
fn collect_ps_struct_interpolators(
    members: &[Variable],
    structs: &BTreeMap<usize, Vec<Variable>>,
    ps_usage: &PixelInputUsage,
    arg_idx: u16,
) -> Vec<InterpField> {
    let mut fields = Vec::new();
    for (idx, member) in members.iter().enumerate() {
        if is_position_semantic(member) || is_vpos_semantic(member) {
            continue;
        }
        let live =
            u16::try_from(idx).map_or(true, |m_u16| ps_usage.is_struct_member_live(arg_idx, m_u16));
        push_var_fields("", member, structs, &mut fields, 0, live, None);
    }
    fields
}

/// Builds a packed `TEXCOORD` interpolator plan for bare PS input parameters using
/// pack-before-prune and array live-prefix compaction, keeping all bare indices for wrapper locals.
pub(super) fn build_bare_ps_plan(
    body: &FunctionBody,
    ps_usage: &PixelInputUsage,
    include_color0: bool,
    struct_defs: &mut String,
    params: &mut Vec<String>,
) -> Result<(Vec<usize>, Option<InterpPlan>), Error> {
    let mut indices = Vec::new();
    let mut fields = Vec::new();
    for (idx, arg) in body
        .locals
        .iter()
        .take(usize::from(body.arguments))
        .enumerate()
    {
        let is_out = arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0;
        if !is_out && !is_vpos_semantic(arg) && !is_vface_param(arg) && struct_slot(arg).is_none() {
            indices.push(idx);
            let name = arg
                .name
                .as_ref()
                .map_or_else(|| format!("__a{idx}"), text_of);
            let decl_elements = usize::try_from(arg.type_info >> 20).unwrap_or(1).max(1);
            let cols = usize::from(scalar_cols(arg)).max(1);
            let (live, elements) = if let Ok(arg_u16) = u16::try_from(idx) {
                if decl_elements > 1 {
                    let live_elems = ps_usage.live_array_elements(arg_u16, decl_elements);
                    (live_elems > 0, live_elems)
                } else {
                    (ps_usage.is_param_live(arg_u16), 1)
                }
            } else {
                (true, decl_elements)
            };
            let sem = arg.sname.as_ref().map(|s| (text_of(s), arg.sindex));
            fields.push(InterpField {
                name: name.clone(),
                leaf_name: name,
                sem,
                cols,
                elements,
                decl_elements,
                scalar: ScalarKind::of(arg),
                live,
            });
        }
    }
    if fields.is_empty() {
        return Ok((indices, None));
    }
    let plan = InterpPlan::build(fields)?;
    if plan.arrays.is_empty() && plan.bins.is_empty() {
        return Ok((indices, None));
    }
    struct_defs.push_str("struct __BRIDGE_PS_BARES\n{\n");
    if include_color0 {
        struct_defs.push_str("    float2 __svpos_zw : COLOR0;\n");
    }
    plan.emit_struct_fields(struct_defs);
    struct_defs.push_str("};\n");
    params.push("__BRIDGE_PS_BARES __bares".to_owned());
    Ok((indices, Some(plan)))
}

/// Pushes one interpolator variable or recursively flattens nested `struct` (`ctype == 5`)
/// fields so packed slots always carry scalar/vector/array primitives.
pub(super) fn push_var_fields(
    prefix: &str,
    var: &Variable,
    structs: &BTreeMap<usize, Vec<Variable>>,
    out: &mut Vec<InterpField>,
    depth: usize,
    live: bool,
    live_elements: Option<usize>,
) {
    if is_position_semantic(var) || is_vpos_semantic(var) {
        return;
    }
    let name_part = var.name.as_ref().map_or_else(String::new, text_of);
    let path = if prefix.is_empty() {
        name_part.clone()
    } else {
        format!("{prefix}.{name_part}")
    };
    let decl_elements = usize::try_from(var.type_info >> 20).unwrap_or(1).max(1);
    if var.ctype == 5 {
        if depth >= 8 {
            return;
        }
        let Ok(slot) = usize::try_from(var.type_info & 0xfff) else {
            return;
        };
        let Some(inner) = structs.get(&slot) else {
            return;
        };
        if decl_elements > 1 {
            for elem in 0..decl_elements {
                let elem_prefix = format!("{path}[{elem}]");
                for member in inner {
                    push_var_fields(&elem_prefix, member, structs, out, depth + 1, live, None);
                }
            }
        } else {
            for member in inner {
                push_var_fields(&path, member, structs, out, depth + 1, live, None);
            }
        }
        return;
    }
    let cols = usize::from(scalar_cols(var)).max(1);
    let elements = if decl_elements > 1 {
        if live {
            live_elements.unwrap_or(decl_elements).min(decl_elements)
        } else {
            0
        }
    } else {
        1
    };
    let sem = var.sname.as_ref().map(|s| (text_of(s), var.sindex));
    out.push(InterpField {
        name: path,
        leaf_name: name_part,
        sem,
        cols,
        elements,
        decl_elements,
        scalar: ScalarKind::of(var),
        live,
    });
}

fn vs_member_liveness(
    ret_slot: usize,
    member_idx: usize,
    member: &Variable,
    structs: &BTreeMap<usize, Vec<Variable>>,
    ps_body: Option<&FunctionBody>,
    ps_usage: Option<&PixelInputUsage>,
) -> (bool, Option<usize>) {
    let (Some(body), Some(usage)) = (ps_body, ps_usage) else {
        return (true, None);
    };
    let Ok(m_u16) = u16::try_from(member_idx) else {
        return (true, None);
    };
    let mut has_same_struct = false;
    let mut other_structs = Vec::new();
    for (arg_idx, arg) in body
        .locals
        .iter()
        .take(usize::from(body.arguments))
        .enumerate()
    {
        let is_out = arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0;
        if is_out {
            continue;
        }
        if let Some(slot) = struct_slot(arg) {
            if slot == ret_slot {
                has_same_struct = true;
                if let Ok(a_u16) = u16::try_from(arg_idx)
                    && usage.is_struct_member_live(a_u16, m_u16)
                {
                    return (true, None);
                }
            } else {
                other_structs.push((arg_idx, slot));
            }
        }
    }
    if has_same_struct {
        return (false, None);
    }
    if !other_structs.is_empty() {
        let live = other_structs.into_iter().any(|(arg_idx, slot)| {
            let Some(other_members) = structs.get(&slot) else {
                return false;
            };
            let Ok(a_u16) = u16::try_from(arg_idx) else {
                return false;
            };
            other_members.iter().enumerate().any(|(om_idx, om)| {
                vars_match_interp(member, om)
                    && u16::try_from(om_idx)
                        .is_ok_and(|om_u16| usage.is_struct_member_live(a_u16, om_u16))
            })
        });
        return (live, None);
    }
    let decl_elements = usize::try_from(member.type_info >> 20).unwrap_or(1).max(1);
    let mut any_live = false;
    let mut max_live_elems = 0usize;
    for (arg_idx, arg) in body
        .locals
        .iter()
        .take(usize::from(body.arguments))
        .enumerate()
    {
        let is_out = arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0;
        if !is_out
            && !is_vpos_semantic(arg)
            && !is_vface_param(arg)
            && struct_slot(arg).is_none()
            && vars_match_interp(member, arg)
            && let Ok(a_u16) = u16::try_from(arg_idx)
            && usage.is_param_live(a_u16)
        {
            any_live = true;
            if decl_elements > 1 {
                max_live_elems =
                    max_live_elems.max(usage.live_array_elements(a_u16, decl_elements));
            }
        }
    }
    if !any_live {
        return (false, Some(0));
    }
    let live_elems = (decl_elements > 1).then_some(max_live_elems);
    (true, live_elems)
}

pub(super) fn is_vface_param(arg: &Variable) -> bool {
    let is_out = arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0;
    if is_out {
        return false;
    }
    if let Some(sname) = &arg.sname {
        let upper = text_of(sname).to_ascii_uppercase();
        if matches!(upper.as_str(), "SV_ISFRONTFACE" | "VFACE") {
            return true;
        }
    }
    arg.ctype == 2 && (arg.type_info & 0xf) == 3 && arg.sname.is_none()
}

fn vars_match_interp(a: &Variable, b: &Variable) -> bool {
    if let (Some(sa), Some(sb)) = (&a.sname, &b.sname) {
        return text_of(sa).eq_ignore_ascii_case(&text_of(sb)) && a.sindex == b.sindex;
    }
    matches!((&a.name, &b.name), (Some(na), Some(nb)) if text_of(na) == text_of(nb))
}

fn texcoord_sem(reg: usize) -> String {
    if reg == 0 {
        "TEXCOORD".to_owned()
    } else {
        format!("TEXCOORD{reg}")
    }
}

const fn vec_type(cols: usize) -> &'static str {
    match cols {
        1 => "float",
        2 => "float2",
        3 => "float3",
        _ => "float4",
    }
}

const fn lane_char(idx: usize) -> char {
    match idx {
        0 => 'x',
        1 => 'y',
        2 => 'z',
        _ => 'w',
    }
}
