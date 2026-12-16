//! Direct3D 9 shader bridge transforms (`RequestHead` + paired stage analysis):
//! `VPOS + 0.5`, `fScreenHalfPixelOffset`, `encode_targets` (`FOutputEncode*`),
//! `playout` vertex packing (`bridge_input`), and VS→PS interpolator packing (`bridge_pack`).

use super::bridge_encode::emit_encode_helper;
use super::bridge_input::PackedVertexInputs;
use super::bridge_liveness::{PixelInputUsage, analyze_pixel_inputs};
use super::bridge_pack::{
    InterpPlan, build_bare_ps_plan, collect_ps_struct_interpolators, collect_struct_interpolators,
};
use super::direct3d9::{Owner, SemanticPool, SemanticRole, semantic_with_pool};
use super::wrapper::{
    IMPL_PREFIX, entry_default, is_position_semantic, is_vpos_semantic, scalar_cols, struct_slot,
};
use super::{Dialect, Global, Stage, argument_semantic, text_of};
use crate::Error;
use crate::shader::{CBUFFER, Effect, FunctionBody, Variable};
use crate::shader_package::key::{RequestHead, States};
use std::collections::BTreeMap;
use std::fmt::Write as _;

const PACKED_ATTR: u32 = 0x8000;

/// Per-request inputs that drive Direct3D 9 shader-bridge transformations in
/// [`super::ProgramWriter::program_for_request`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BridgeRequest<'a> {
    /// Input layouts (`[u32; 4]`) and render-target output encoding (`encode_targets`).
    pub head: &'a RequestHead,
    /// The paired stage's entry object index (for a vertex shader, its paired pixel shader entry).
    pub paired_entry: Option<usize>,
}

/// Emits the Direct3D 9 bridge entry wrapper for vertex or pixel `stage`.
#[expect(
    clippy::too_many_arguments,
    reason = "dispatches vertex or pixel bridge wrapper emission with stage globals"
)]
pub(super) fn emit_bridge_entry(
    out: &mut String,
    effect: &Effect,
    entry: usize,
    stage: Option<Stage>,
    body: &FunctionBody,
    bodies: &BTreeMap<usize, Result<FunctionBody, Error>>,
    structs: &BTreeMap<usize, Vec<Variable>>,
    globals: &mut Vec<Global>,
    states: &States,
    bridge: &BridgeRequest<'_>,
) -> Result<(), Error> {
    match stage {
        Some(Stage::Vertex) => {
            let half_pixel = ensure_half_pixel_global(effect, globals);
            emit_bridge_vertex_wrapper(
                out,
                effect,
                entry,
                body,
                bodies,
                structs,
                states,
                bridge,
                (&half_pixel.0, &half_pixel.1),
            )
        }
        Some(Stage::Pixel) => emit_bridge_pixel_wrapper(
            out, effect, entry, body, bodies, structs, globals, states, bridge,
        ),
        None => Ok(()),
    }
}

/// Ensures `CBScreen`'s `fScreenHalfPixelOffset` global (packed or unpacked) is present for VS
/// bridge wrappers and returns `(x_expr, y_expr)`.
pub(super) fn ensure_half_pixel_global(
    effect: &Effect,
    globals: &mut Vec<Global>,
) -> (String, String) {
    let Some((cb_idx, var)) = find_cbuffer_var(effect, "fScreenHalfPixelOffset") else {
        let decl = "float2 fScreenHalfPixelOffset;".to_owned();
        if !globals
            .iter()
            .any(|g| g.declaration.contains("fScreenHalfPixelOffset"))
        {
            globals.push(Global {
                owner: Owner::ConstantBuffer,
                object: u16::MAX,
                offset: 0,
                declaration: decl,
            });
        }
        return (
            "fScreenHalfPixelOffset.x".to_owned(),
            "fScreenHalfPixelOffset.y".to_owned(),
        );
    };
    let elements = var.type_info >> 20;
    if var.attr & PACKED_ATTR == 0 || !matches!(var.ctype, 2 | 3) || elements > 1 {
        let global = Global {
            owner: Owner::ConstantBuffer,
            object: cb_idx,
            offset: var.offset,
            declaration: format!("{};", effect.declaration(var)),
        };
        if !globals.contains(&global) {
            globals.push(global);
        }
        return (
            "fScreenHalfPixelOffset.x".to_owned(),
            "fScreenHalfPixelOffset.y".to_owned(),
        );
    }
    let first = usize::from(var.offset % 4);
    let packed = format!(
        "{}__packed{}",
        effect.object_name(cb_idx).trim_start_matches('$'),
        var.offset / 4
    );
    let global = Global {
        owner: Owner::ConstantBuffer,
        object: cb_idx,
        offset: var.offset / 4 * 4,
        declaration: format!("float4 {packed};"),
    };
    if !globals.contains(&global) {
        globals.push(global);
    }
    let lanes = ["x", "y", "z", "w"];
    let ch0 = lanes.get(first).copied().unwrap_or("x");
    let ch1 = lanes.get(first + 1).copied().unwrap_or("y");
    (format!("{packed}.{ch0}"), format!("{packed}.{ch1}"))
}

fn find_cbuffer_var<'e>(effect: &'e Effect, name: &str) -> Option<(u16, &'e Variable)> {
    for (idx, obj_opt) in effect.objects.iter().enumerate() {
        let Some(obj) = obj_opt.as_ref().filter(|o| o.kind == CBUFFER) else {
            continue;
        };
        let Some(cb) = obj.constant_buffer() else {
            continue;
        };
        for var in &cb.variables {
            if var.name.as_ref().is_some_and(|n| text_of(n) == name) {
                let cb_idx = u16::try_from(idx).ok()?;
                return Some((cb_idx, var));
            }
        }
    }
    None
}

pub(super) fn resolve_cbuffer_scalar(
    effect: &Effect,
    var_name: &str,
    globals: &mut Vec<Global>,
) -> String {
    let Some((cb_idx, var)) = find_cbuffer_var(effect, var_name) else {
        let decl = format!("float {var_name};");
        if !globals.iter().any(|g| g.declaration == decl) {
            globals.push(Global {
                owner: Owner::ConstantBuffer,
                object: u16::MAX,
                offset: 0,
                declaration: decl,
            });
        }
        return var_name.to_owned();
    };
    let elements = var.type_info >> 20;
    if var.attr & PACKED_ATTR == 0 || !matches!(var.ctype, 2 | 3) || elements > 1 {
        let decl = format!("{};", effect.declaration(var));
        let global = Global {
            owner: Owner::ConstantBuffer,
            object: cb_idx,
            offset: var.offset,
            declaration: decl,
        };
        if !globals.contains(&global) {
            globals.push(global);
        }
        return var_name.to_owned();
    }
    let first = usize::from(var.offset % 4);
    let packed = format!(
        "{}__packed{}",
        effect.object_name(cb_idx).trim_start_matches('$'),
        var.offset / 4
    );
    let global = Global {
        owner: Owner::ConstantBuffer,
        object: cb_idx,
        offset: var.offset / 4 * 4,
        declaration: format!("float4 {packed};"),
    };
    if !globals.contains(&global) {
        globals.push(global);
    }
    let lane = ["x", "y", "z", "w"].get(first).copied().unwrap_or("x");
    format!("{packed}.{lane}")
}

/// Emits the bridge vertex entry wrapper covering `playout` input unpacking, `fScreenHalfPixelOffset`,
/// `o1.xy : COLOR0 = o0.zw`, and `TEXCOORD0..8` interpolator packing.
#[expect(
    clippy::too_many_arguments,
    reason = "bridge VS wrapper combines effect, AST bodies, structs, states, half-pixel, and request head"
)]
pub(super) fn emit_bridge_vertex_wrapper(
    out: &mut String,
    effect: &Effect,
    entry: usize,
    body: &FunctionBody,
    bodies: &BTreeMap<usize, Result<FunctionBody, Error>>,
    structs: &BTreeMap<usize, Vec<Variable>>,
    states: &States,
    bridge: &BridgeRequest<'_>,
    half_pixel: (&str, &str),
) -> Result<(), Error> {
    let fn_name = effect.name_of(entry);
    let (params, preamble, call_args) =
        if let Some(packed) = PackedVertexInputs::build(effect, bridge.head.layouts) {
            packed.emit_wrapper_inputs(out, effect, body, structs)
        } else {
            let mut in_pool = SemanticPool::new(SemanticRole::VertexInput);
            collect_unpacked_vs_inputs(effect, body, structs, &mut in_pool)
        };

    let ps_usage = bridge
        .paired_entry
        .map(|ps_idx| analyze_pixel_inputs(effect, ps_idx, bodies, structs, states));
    let needs_color0 =
        bridge.head.encode_targets == 0xa || ps_usage.as_ref().is_some_and(|u| u.reads_svpos_zw);

    let Some(ret_slot) = struct_slot(&body.ret) else {
        emit_nonstruct_vs_wrapper(
            out,
            effect,
            body,
            &fn_name,
            &params,
            &preamble,
            &call_args,
            needs_color0,
            half_pixel,
        );
        return Ok(());
    };
    let Some(members) = structs.get(&ret_slot) else {
        return Ok(());
    };
    emit_struct_vs_wrapper(
        out,
        effect,
        &fn_name,
        &params,
        &preamble,
        &call_args,
        ret_slot,
        members,
        structs,
        bodies,
        ps_usage.as_ref(),
        bridge.paired_entry,
        needs_color0,
        half_pixel,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "emits non-struct VS return wrapper"
)]
fn emit_nonstruct_vs_wrapper(
    out: &mut String,
    effect: &Effect,
    body: &FunctionBody,
    fn_name: &str,
    params: &[String],
    preamble: &str,
    call_args: &[String],
    needs_color0: bool,
    half_pixel: (&str, &str),
) {
    let (hp_x, hp_y) = half_pixel;
    let ret_ty = effect.variable_type(&body.ret);
    if ret_ty == "void" {
        let _ = writeln!(out, "void {fn_name}({})\n{{", params.join(", "));
        out.push_str(preamble);
        let _ = writeln!(out, "    {IMPL_PREFIX}{fn_name}({});", call_args.join(", "));
        out.push_str("}\n");
        return;
    }
    let widened = widen_pos_expr("__raw_pos", scalar_cols(&body.ret));
    if needs_color0 {
        out.push_str(
            "struct __BRIDGE_VS_OUT\n{\n    float4 __pos : POSITION;\n    float2 __svpos_zw : COLOR0;\n};\n",
        );
        let _ = writeln!(out, "__BRIDGE_VS_OUT {fn_name}({})\n{{", params.join(", "));
        out.push_str(preamble);
        let _ = writeln!(
            out,
            "    {ret_ty} __raw_pos = {IMPL_PREFIX}{fn_name}({});",
            call_args.join(", ")
        );
        out.push_str("    __BRIDGE_VS_OUT __out = (__BRIDGE_VS_OUT)0;\n");
        let _ = writeln!(out, "    __out.__pos = {widened};");
        out.push_str("    __out.__svpos_zw = __out.__pos.zw;\n");
        let _ = writeln!(
            out,
            "    __out.__pos.xy += __out.__pos.w * float2(-{hp_x}, {hp_y});"
        );
        out.push_str("    return __out;\n}\n");
    } else {
        let _ = writeln!(
            out,
            "float4 {fn_name}({}) : POSITION\n{{",
            params.join(", ")
        );
        out.push_str(preamble);
        let _ = writeln!(
            out,
            "    {ret_ty} __raw_pos = {IMPL_PREFIX}{fn_name}({});",
            call_args.join(", ")
        );
        let _ = writeln!(out, "    float4 __pos = {widened};");
        let _ = writeln!(out, "    __pos.xy += __pos.w * float2(-{hp_x}, {hp_y});");
        out.push_str("    return __pos;\n}\n");
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "emits packed struct VS return wrapper"
)]
fn emit_struct_vs_wrapper(
    out: &mut String,
    effect: &Effect,
    fn_name: &str,
    params: &[String],
    preamble: &str,
    call_args: &[String],
    ret_slot: usize,
    members: &[Variable],
    structs: &BTreeMap<usize, Vec<Variable>>,
    bodies: &BTreeMap<usize, Result<FunctionBody, Error>>,
    ps_usage: Option<&PixelInputUsage>,
    paired_entry: Option<usize>,
    needs_color0: bool,
    half_pixel: (&str, &str),
) -> Result<(), Error> {
    let (hp_x, hp_y) = half_pixel;
    let orig_ret_name = effect.object_name(u16::try_from(ret_slot).unwrap_or(0));
    let wrap_ret_name = format!("__OUT_{orig_ret_name}");
    let ps_body = paired_entry
        .and_then(|ps_idx| bodies.get(&ps_idx))
        .and_then(|r| r.as_ref().ok());

    let pos_member = members.iter().find(|m| is_position_semantic(m));
    let fields = collect_struct_interpolators(ret_slot, members, structs, ps_body, ps_usage);
    let plan = InterpPlan::build(fields)?;

    let _ = writeln!(out, "struct {wrap_ret_name}\n{{");
    if pos_member.is_some() {
        out.push_str("    float4 __pos : POSITION;\n");
        if needs_color0 {
            out.push_str("    float2 __svpos_zw : COLOR0;\n");
        }
    }
    plan.emit_struct_fields(out);
    out.push_str("};\n");

    let _ = writeln!(out, "{wrap_ret_name} {fn_name}({})\n{{", params.join(", "));
    out.push_str(preamble);
    let _ = writeln!(
        out,
        "    {orig_ret_name} __o = {IMPL_PREFIX}{fn_name}({});",
        call_args.join(", ")
    );
    let _ = writeln!(out, "    {wrap_ret_name} __out = ({wrap_ret_name})0;");
    if let Some(pos) = pos_member {
        let m_name = pos.name.as_ref().map_or_else(String::new, text_of);
        let widened = widen_pos_expr(&format!("__o.{m_name}"), scalar_cols(pos));
        let _ = writeln!(out, "    __out.__pos = {widened};");
        if needs_color0 {
            out.push_str("    __out.__svpos_zw = __out.__pos.zw;\n");
        }
        let _ = writeln!(
            out,
            "    __out.__pos.xy += __out.__pos.w * float2(-{hp_x}, {hp_y});"
        );
    }
    plan.emit_vs_writes(out, "__o.", "__out.");
    out.push_str("    return __out;\n}\n");
    Ok(())
}

/// Emits the bridge pixel entry wrapper covering `VPOS + 0.5`, `COLOR0` `.zw` recovery,
/// packed `TEXCOORD0..8` unpacking, and `encode_targets` (`FOutputEncode*`).
#[expect(
    clippy::too_many_arguments,
    reason = "bridge PS wrapper combines effect, AST bodies, structs, globals, states, and request head"
)]
pub(super) fn emit_bridge_pixel_wrapper(
    out: &mut String,
    effect: &Effect,
    entry: usize,
    body: &FunctionBody,
    bodies: &BTreeMap<usize, Result<FunctionBody, Error>>,
    structs: &BTreeMap<usize, Vec<Variable>>,
    globals: &mut Vec<Global>,
    states: &States,
    bridge: &BridgeRequest<'_>,
) -> Result<(), Error> {
    let fn_name = effect.name_of(entry);
    let ps_usage = analyze_pixel_inputs(effect, entry, bodies, structs, states);
    let needs_color0 = bridge.head.encode_targets == 0xa || ps_usage.reads_svpos_zw;

    let (mut struct_defs, mut params, mut preamble, mut call_args) =
        (String::new(), Vec::new(), String::new(), Vec::new());
    if needs_color0 {
        params.push("float2 __svpos_zw : COLOR0".to_owned());
    }
    let (bare_interp_indices, bare_plan_opt) =
        build_bare_ps_plan(body, &ps_usage, &mut struct_defs, &mut params)?;
    let (mut vpos_params, mut vface_params, mut out_params) = (Vec::new(), Vec::new(), Vec::new());
    for (idx, arg) in body
        .locals
        .iter()
        .take(usize::from(body.arguments))
        .enumerate()
    {
        let arg_name = arg
            .name
            .as_ref()
            .map_or_else(|| format!("__a{idx}"), text_of);
        let default = entry_default(arg);
        if arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0 {
            let mut out_pool = SemanticPool::new(SemanticRole::PixelOutput);
            let sem = semantic_with_pool(arg, &mut out_pool, structs);
            out_params.push(format!("{}{sem}{default}", effect.declaration(arg)));
        } else if is_vpos_semantic(arg) {
            let raw = format!("__vpos_{arg_name}");
            vpos_params.push(format!("float2 {raw} : VPOS{default}"));
            let ty = effect.variable_type(arg);
            let padded = widen_vpos_xy(&raw, scalar_cols(arg), ps_usage.reads_svpos_zw);
            let _ = writeln!(preamble, "    {ty} {arg_name} = {padded};");
        } else if let Some(slot) = struct_slot(arg)
            && let Some(members) = structs.get(&slot)
        {
            emit_ps_struct_param(
                effect,
                slot,
                members,
                structs,
                idx,
                &arg_name,
                &default,
                &ps_usage,
                &mut struct_defs,
                &mut params,
                &mut preamble,
            )?;
        } else if is_vface_param(arg) {
            vface_params.push(format!("{} : VFACE{default}", effect.declaration(arg)));
        } else if bare_interp_indices.contains(&idx) {
            let ty = effect.variable_type(arg);
            let elements = usize::try_from(arg.type_info >> 20).unwrap_or(1).max(1);
            if elements > 1 {
                let _ = writeln!(preamble, "    {ty} {arg_name}[{elements}];");
            } else {
                let _ = writeln!(preamble, "    {ty} {arg_name} = ({ty})0;");
            }
        }
        call_args.push(arg_name);
    }
    if let Some(plan) = &bare_plan_opt {
        plan.emit_ps_reads(&mut preamble, "__bares.", "");
    }
    params.extend(vpos_params);
    params.extend(vface_params);
    params.extend(out_params);
    let encode_fn = emit_encode_helper(out, effect, bridge.head.encode_targets, globals);
    out.push_str(&struct_defs);
    emit_ps_wrapper_body(
        out,
        effect,
        body,
        structs,
        &fn_name,
        &params,
        &preamble,
        &call_args,
        encode_fn,
        bridge.head.encode_targets,
    );
    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "emits packed PS input struct and preamble unpacking"
)]
fn emit_ps_struct_param(
    effect: &Effect,
    slot: usize,
    members: &[Variable],
    structs: &BTreeMap<usize, Vec<Variable>>,
    arg_idx: usize,
    arg_name: &str,
    default: &str,
    ps_usage: &PixelInputUsage,
    struct_defs: &mut String,
    params: &mut Vec<String>,
    preamble: &mut String,
) -> Result<(), Error> {
    let orig_name = effect.object_name(u16::try_from(slot).unwrap_or(0));
    let arg_idx_u16 = u16::try_from(arg_idx).unwrap_or(0);
    let fields = collect_ps_struct_interpolators(members, structs, ps_usage, arg_idx_u16);
    let plan = InterpPlan::build(fields)?;
    let has_vpos = members.iter().any(is_vpos_semantic);
    let has_interp = !plan.arrays.is_empty() || !plan.bins.is_empty();

    let _ = writeln!(preamble, "    {orig_name} {arg_name} = ({orig_name})0;");
    if !has_interp && !has_vpos {
        return Ok(());
    }
    let wrap_struct = format!("__BRIDGE_PS_{orig_name}");
    let _ = writeln!(struct_defs, "struct {wrap_struct}\n{{");
    plan.emit_struct_fields(struct_defs);
    for member in members {
        if is_vpos_semantic(member) {
            let m_name = member.name.as_ref().map_or_else(String::new, text_of);
            let _ = writeln!(struct_defs, "    float2 {m_name} : VPOS;");
        }
    }
    struct_defs.push_str("};\n");
    let raw = format!("__in_{arg_name}");
    params.push(format!("{wrap_struct} {raw}{default}"));
    plan.emit_ps_reads(preamble, &format!("{raw}."), &format!("{arg_name}."));
    for member in members {
        if is_vpos_semantic(member) {
            let m_name = member.name.as_ref().map_or_else(String::new, text_of);
            let padded = widen_vpos_xy(
                &format!("{raw}.{m_name}"),
                scalar_cols(member),
                ps_usage.reads_svpos_zw,
            );
            let _ = writeln!(preamble, "    {arg_name}.{m_name} = {padded};");
        }
    }
    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "emits PS wrapper signature and FOutputEncode return wrapping"
)]
fn emit_ps_wrapper_body(
    out: &mut String,
    effect: &Effect,
    body: &FunctionBody,
    structs: &BTreeMap<usize, Vec<Variable>>,
    fn_name: &str,
    params: &[String],
    preamble: &str,
    call_args: &[String],
    encode_fn: Option<&'static str>,
    encode_targets: u32,
) {
    let ret_ty = effect.variable_type(&body.ret);
    let wrap_ret_ty = if encode_fn.is_some() && ret_ty != "void" && body.ret.ctype != 5 {
        "float4"
    } else {
        &ret_ty
    };
    let ret_sem = if ret_ty == "void" || body.ret.ctype == 5 {
        String::new()
    } else {
        let mut out_pool = SemanticPool::new(SemanticRole::PixelOutput);
        semantic_with_pool(&body.ret, &mut out_pool, structs)
    };
    let _ = writeln!(
        out,
        "{wrap_ret_ty} {fn_name}({}){ret_sem}\n{{",
        params.join(", ")
    );
    out.push_str(preamble);

    if ret_ty == "void" {
        let _ = writeln!(out, "    {IMPL_PREFIX}{fn_name}({});", call_args.join(", "));
        if let Some(enc) = encode_fn
            && let Some(out_c0) = find_out_color0_param(body)
        {
            let arg = if encode_targets == 0xa {
                "__svpos_zw"
            } else {
                &out_c0
            };
            let _ = writeln!(out, "    {out_c0} = {enc}({arg});");
        }
    } else if let Some(slot) = struct_slot(&body.ret)
        && let Some(members) = structs.get(&slot)
    {
        let _ = writeln!(
            out,
            "    {ret_ty} __out = {IMPL_PREFIX}{fn_name}({});",
            call_args.join(", ")
        );
        if let Some(enc) = encode_fn
            && let Some(c0_member) = find_color0_member(members)
        {
            let arg = if encode_targets == 0xa {
                "__svpos_zw".to_owned()
            } else {
                format!("__out.{c0_member}")
            };
            let _ = writeln!(out, "    __out.{c0_member} = {enc}({arg});");
        }
        out.push_str("    return __out;\n");
    } else if let Some(enc) = encode_fn {
        let cols = scalar_cols(&body.ret);
        if cols < 4 {
            let _ = writeln!(
                out,
                "    {ret_ty} __res = {IMPL_PREFIX}{fn_name}({});",
                call_args.join(", ")
            );
            let widened = widen_pos_expr("__res", cols);
            let _ = writeln!(out, "    float4 __c = {widened};");
        } else {
            let _ = writeln!(
                out,
                "    float4 __c = {IMPL_PREFIX}{fn_name}({});",
                call_args.join(", ")
            );
        }
        if encode_targets == 0xa {
            out.push_str("    float4 __dummy = __c;\n");
            let _ = writeln!(out, "    return {enc}(__svpos_zw);");
        } else {
            let _ = writeln!(out, "    return {enc}(__c);");
        }
    } else {
        let _ = writeln!(
            out,
            "    return {IMPL_PREFIX}{fn_name}({});",
            call_args.join(", ")
        );
    }
    out.push_str("}\n");
}

fn collect_unpacked_vs_inputs(
    effect: &Effect,
    body: &FunctionBody,
    structs: &BTreeMap<usize, Vec<Variable>>,
    in_pool: &mut SemanticPool,
) -> (Vec<String>, String, Vec<String>) {
    let mut params = Vec::new();
    let mut call_args = Vec::new();
    for (idx, arg) in body
        .locals
        .iter()
        .take(usize::from(body.arguments))
        .enumerate()
    {
        let arg_name = arg
            .name
            .as_ref()
            .map_or_else(|| format!("__a{idx}"), text_of);
        let default = entry_default(arg);
        let sem = argument_semantic(
            arg,
            Dialect::Direct3D9,
            super::Role::Entry,
            Some(Stage::Vertex),
            Some(in_pool),
            structs,
        );
        params.push(format!("{}{sem}{default}", effect.declaration(arg)));
        call_args.push(arg_name);
    }
    (params, String::new(), call_args)
}

fn widen_pos_expr(expr: &str, cols: u8) -> String {
    match cols {
        1 => format!("float4({expr}, 0.0, 0.0, 1.0)"),
        2 => format!("float4({expr}, 0.0, 1.0)"),
        3 => format!("float4({expr}, 1.0)"),
        _ => expr.to_owned(),
    }
}

fn widen_vpos_xy(raw: &str, cols: u8, has_zw: bool) -> String {
    let xy = format!("({raw} + 0.5)");
    match (cols, has_zw) {
        (2, _) => xy,
        (3, true) => format!("float3({xy}, __svpos_zw.x)"),
        (3, false) => format!("float3({xy}, 0.0)"),
        (_, true) => format!("float4({xy}, __svpos_zw.x, __svpos_zw.y)"),
        (_, false) => format!("float4({xy}, 0.0, 1.0)"),
    }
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

fn is_color0_semantic(var: &Variable) -> bool {
    let Some(sname) = &var.sname else {
        return false;
    };
    let upper = text_of(sname).to_ascii_uppercase();
    matches!(upper.as_str(), "COLOR" | "SV_TARGET") && var.sindex == 0
}

fn find_out_color0_param(body: &FunctionBody) -> Option<String> {
    for arg in body.locals.iter().take(usize::from(body.arguments)) {
        let is_out = arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0;
        if is_out && is_color0_semantic(arg) {
            return arg.name.as_ref().map(text_of);
        }
    }
    None
}

fn find_color0_member(members: &[Variable]) -> Option<String> {
    members
        .iter()
        .find(|m| is_color0_semantic(m))
        .and_then(|m| m.name.as_ref().map(text_of))
}
