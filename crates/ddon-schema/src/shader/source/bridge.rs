//! Direct3D 9 shader bridge transforms (`RequestHead` + paired stage analysis):
//! `VPOS + 0.5`, `fScreenHalfPixelOffset`, `encode_targets` (`FOutputEncode*`),
//! `playout` vertex packing (`bridge_input`), and VS→PS interpolator packing (`bridge_pack`).

use super::bridge_encode::{
    color_rt_index, emit_encode_helper, encode_mode, ensure_half_pixel_global, find_color_members,
    find_out_color_params, has_depth24, resolve_cbuffer_scalar,
};
use super::bridge_input::PackedVertexInputs;
use super::bridge_liveness::{PixelInputUsage, analyze_pixel_inputs};
use super::bridge_pack::{
    InterpPlan, build_bare_ps_plan, build_ps_struct_plan, collect_struct_interpolators,
    is_vface_param,
};
use super::direct3d9::{SemanticPool, SemanticRole, semantic_with_pool};
use super::wrapper::{
    IMPL_PREFIX, entry_default, is_position_semantic, is_vpos_semantic, scalar_cols, struct_slot,
};
use super::{Dialect, Global, Stage, argument_semantic, text_of};
use crate::Error;
use crate::shader::{Effect, FunctionBody, Variable};
use crate::shader_package::key::{RequestHead, States};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// Per-request inputs that drive Direct3D 9 shader-bridge transformations in
/// [`super::ProgramWriter::program_for_request`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BridgeRequest<'a> {
    /// Input layouts (`[u32; 4]`) and render-target output encoding (`encode_targets`).
    pub head: &'a RequestHead,
    /// The paired stage's entry object index (for a vertex shader, its paired pixel shader entry;
    /// for a pixel shader, its paired vertex shader entry).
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
                globals,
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
    globals: &mut Vec<Global>,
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

    let ps_usage = bridge.paired_entry.map(|ps_idx| {
        analyze_pixel_inputs(
            effect,
            ps_idx,
            bodies,
            structs,
            states,
            bridge.head.encode_targets,
        )
    });
    let depth24 = has_depth24(bridge.head.encode_targets);
    let needs_color0 = depth24 || ps_usage.as_ref().is_some_and(|u| u.reads_svpos_zw);

    let Some(ret_slot) = struct_slot(&body.ret) else {
        emit_nonstruct_vs_wrapper(
            out,
            effect,
            body,
            globals,
            &fn_name,
            &params,
            &preamble,
            &call_args,
            needs_color0,
            depth24,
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
        globals,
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
        depth24,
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
    globals: &mut Vec<Global>,
    fn_name: &str,
    params: &[String],
    preamble: &str,
    call_args: &[String],
    needs_color0: bool,
    depth24: bool,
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
        if depth24 {
            let depth_bias = resolve_cbuffer_scalar(effect, "fDepthBias", globals);
            let _ = writeln!(out, "    __out.__pos.z += {depth_bias};");
        }
        emit_half_pixel_adjust(out, "__out.__pos", hp_x, hp_y);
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
        emit_half_pixel_adjust(out, "__pos", hp_x, hp_y);
        out.push_str("    return __pos;\n}\n");
    }
}

fn emit_half_pixel_adjust(out: &mut String, pos: &str, hp_x: &str, hp_y: &str) {
    let _ = writeln!(out, "    {pos}.x -= {hp_x} * {pos}.w;");
    let _ = writeln!(out, "    {pos}.y += {hp_y} * {pos}.w;");
}

#[expect(
    clippy::too_many_arguments,
    reason = "emits packed struct VS return wrapper"
)]
fn emit_struct_vs_wrapper(
    out: &mut String,
    effect: &Effect,
    globals: &mut Vec<Global>,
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
    depth24: bool,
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
    plan.emit_vs_struct_fields(out);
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
        if depth24 {
            let depth_bias = resolve_cbuffer_scalar(effect, "fDepthBias", globals);
            let _ = writeln!(out, "    __out.__pos.z += {depth_bias};");
        }
        emit_half_pixel_adjust(out, "__out.__pos", hp_x, hp_y);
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
    let ps_usage = analyze_pixel_inputs(
        effect,
        entry,
        bodies,
        structs,
        states,
        bridge.head.encode_targets,
    );
    let needs_color0 = has_depth24(bridge.head.encode_targets) || ps_usage.reads_svpos_zw;

    let first_struct_idx = body
        .locals
        .iter()
        .take(usize::from(body.arguments))
        .enumerate()
        .find_map(|(idx, arg)| {
            let is_out = arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0;
            (!is_out && struct_slot(arg).is_some_and(|s| structs.contains_key(&s))).then_some(idx)
        });

    let (mut struct_defs, mut params, mut preamble, mut call_args) =
        (String::new(), Vec::new(), String::new(), Vec::new());
    let (bare_interp_indices, bare_plan_opt) = build_bare_ps_plan(
        body,
        &ps_usage,
        needs_color0 && first_struct_idx.is_none(),
        &mut struct_defs,
        &mut params,
    )?;
    let svpos_zw_expr = resolve_svpos_zw_expr(
        body,
        first_struct_idx,
        bare_plan_opt.is_some(),
        needs_color0,
        &mut params,
    );

    let mut ps_params = PsParamAccum::default();
    for (idx, arg) in body
        .locals
        .iter()
        .take(usize::from(body.arguments))
        .enumerate()
    {
        collect_ps_arg(
            effect,
            body,
            bodies,
            structs,
            &ps_usage,
            bridge.paired_entry,
            &bare_interp_indices,
            needs_color0 && first_struct_idx == Some(idx),
            &svpos_zw_expr,
            idx,
            arg,
            &mut struct_defs,
            &mut params,
            &mut preamble,
            &mut call_args,
            &mut ps_params,
        )?;
    }
    if let Some(plan) = &bare_plan_opt {
        plan.emit_ps_reads(&mut preamble, "__bares.", "");
    }
    params.extend(ps_params.vpos);
    params.extend(ps_params.vface);
    params.extend(ps_params.out);
    let mut body_out = String::new();
    emit_ps_wrapper_body(
        out,
        &mut body_out,
        effect,
        body,
        structs,
        globals,
        &fn_name,
        &params,
        &preamble,
        &call_args,
        bridge.head.encode_targets,
        &svpos_zw_expr,
    );
    out.push_str(&struct_defs);
    out.push_str(&body_out);
    Ok(())
}

#[derive(Default)]
struct PsParamAccum {
    vpos: Vec<String>,
    vface: Vec<String>,
    out: Vec<String>,
}

fn resolve_svpos_zw_expr(
    body: &FunctionBody,
    first_struct_idx: Option<usize>,
    has_bare_plan: bool,
    needs_color0: bool,
    params: &mut Vec<String>,
) -> String {
    if let Some(s_idx) = first_struct_idx {
        let arg_name = body.locals[s_idx]
            .name
            .as_ref()
            .map_or_else(|| format!("__a{s_idx}"), text_of);
        format!("__in_{arg_name}.__svpos_zw")
    } else if has_bare_plan {
        "__bares.__svpos_zw".to_owned()
    } else {
        if needs_color0 {
            params.push("float2 __svpos_zw : COLOR0".to_owned());
        }
        "__svpos_zw".to_owned()
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "classifies and lowers one pixel shader entry parameter"
)]
fn collect_ps_arg(
    effect: &Effect,
    body: &FunctionBody,
    bodies: &BTreeMap<usize, Result<FunctionBody, Error>>,
    structs: &BTreeMap<usize, Vec<Variable>>,
    ps_usage: &PixelInputUsage,
    paired_entry: Option<usize>,
    bare_interp_indices: &[usize],
    place_color0_first: bool,
    svpos_zw_expr: &str,
    idx: usize,
    arg: &Variable,
    struct_defs: &mut String,
    params: &mut Vec<String>,
    preamble: &mut String,
    call_args: &mut Vec<String>,
    accum: &mut PsParamAccum,
) -> Result<(), Error> {
    let arg_name = arg
        .name
        .as_ref()
        .map_or_else(|| format!("__a{idx}"), text_of);
    let default = entry_default(arg);
    if arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0 {
        let mut out_pool = SemanticPool::new(SemanticRole::PixelOutput);
        let sem = semantic_with_pool(arg, &mut out_pool, structs);
        accum
            .out
            .push(format!("{}{sem}{default}", effect.declaration(arg)));
    } else if is_vpos_semantic(arg) {
        let raw = format!("__vpos_{arg_name}");
        accum.vpos.push(format!("float2 {raw} : VPOS{default}"));
        let ty = effect.variable_type(arg);
        let padded = widen_vpos_xy(
            &raw,
            scalar_cols(arg),
            ps_usage.reads_svpos_zw,
            svpos_zw_expr,
        );
        let _ = writeln!(preamble, "    {ty} {arg_name} = {padded};");
    } else if let Some(slot) = struct_slot(arg)
        && let Some(members) = structs.get(&slot)
    {
        let color0_slot = if place_color0_first {
            StructColor0::FirstField
        } else {
            StructColor0::Absent
        };
        emit_ps_struct_param(
            effect,
            body,
            bodies,
            slot,
            members,
            structs,
            idx,
            &arg_name,
            &default,
            ps_usage,
            paired_entry,
            color0_slot,
            svpos_zw_expr,
            struct_defs,
            params,
            preamble,
        )?;
    } else if is_vface_param(arg) {
        let raw = format!("__vface_{arg_name}");
        accum.vface.push(format!("float {raw} : VFACE"));
        let _ = writeln!(preamble, "    bool {arg_name} = ({raw} < 0.0);");
    } else if bare_interp_indices.contains(&idx) {
        let ty = effect.variable_type(arg);
        let elements = usize::try_from(arg.type_info >> 20).unwrap_or(1).max(1);
        if elements > 1 {
            let _ = writeln!(
                preamble,
                "    {ty} {arg_name}[{elements}] = ({ty}[{elements}])0;"
            );
        } else {
            let _ = writeln!(preamble, "    {ty} {arg_name} = ({ty})0;");
        }
    }
    call_args.push(arg_name);
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StructColor0 {
    Absent,
    FirstField,
}

#[expect(
    clippy::too_many_arguments,
    reason = "emits packed PS input struct and preamble unpacking"
)]
fn emit_ps_struct_param(
    effect: &Effect,
    body: &FunctionBody,
    bodies: &BTreeMap<usize, Result<FunctionBody, Error>>,
    slot: usize,
    members: &[Variable],
    structs: &BTreeMap<usize, Vec<Variable>>,
    arg_idx: usize,
    arg_name: &str,
    default: &str,
    ps_usage: &PixelInputUsage,
    paired_entry: Option<usize>,
    color0_slot: StructColor0,
    svpos_zw_expr: &str,
    struct_defs: &mut String,
    params: &mut Vec<String>,
    preamble: &mut String,
) -> Result<(), Error> {
    let orig_name = effect.object_name(u16::try_from(slot).unwrap_or(0));
    let arg_idx_u16 = u16::try_from(arg_idx).unwrap_or(0);
    let plan = build_ps_struct_plan(
        bodies,
        structs,
        body,
        ps_usage,
        arg_idx_u16,
        slot,
        members,
        paired_entry,
    )?;
    let has_vpos = members.iter().any(is_vpos_semantic);
    let has_interp = !plan.arrays.is_empty() || !plan.bins.is_empty();

    let _ = writeln!(preamble, "    {orig_name} {arg_name} = ({orig_name})0;");
    if !has_interp && !has_vpos && color0_slot == StructColor0::Absent {
        return Ok(());
    }
    let wrap_struct = format!("__BRIDGE_PS_{orig_name}");
    let _ = writeln!(struct_defs, "struct {wrap_struct}\n{{");
    if color0_slot == StructColor0::FirstField {
        struct_defs.push_str("    float2 __svpos_zw : COLOR0;\n");
    }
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
                svpos_zw_expr,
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
    helpers_out: &mut String,
    out: &mut String,
    effect: &Effect,
    body: &FunctionBody,
    structs: &BTreeMap<usize, Vec<Variable>>,
    globals: &mut Vec<Global>,
    fn_name: &str,
    params: &[String],
    preamble: &str,
    call_args: &[String],
    encode_targets: u32,
    svpos_zw_expr: &str,
) {
    let mut emitted_encodes = BTreeSet::new();
    let ret_ty = effect.variable_type(&body.ret);
    let scalar_enc = (ret_ty != "void" && body.ret.ctype != 5).then(|| {
        let rt = color_rt_index(&body.ret).unwrap_or(body.ret.sindex);
        let mode = encode_mode(encode_targets, rt);
        let enc = emit_encode_helper(helpers_out, effect, mode, &mut emitted_encodes, globals);
        (mode, enc)
    });
    let wrap_ret_ty = if scalar_enc.is_some_and(|(_, enc)| enc.is_some()) {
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
        for (rt, out_color) in find_out_color_params(body) {
            let mode = encode_mode(encode_targets, rt);
            if let Some(enc) =
                emit_encode_helper(helpers_out, effect, mode, &mut emitted_encodes, globals)
            {
                let arg = if mode == 0xa {
                    svpos_zw_expr
                } else {
                    &out_color
                };
                let _ = writeln!(out, "    {out_color} = {enc}({arg});");
            }
        }
    } else if let Some(slot) = struct_slot(&body.ret)
        && let Some(members) = structs.get(&slot)
    {
        let _ = writeln!(
            out,
            "    {ret_ty} __out = {IMPL_PREFIX}{fn_name}({});",
            call_args.join(", ")
        );
        for (rt, member_name) in find_color_members(members) {
            let mode = encode_mode(encode_targets, rt);
            if let Some(enc) =
                emit_encode_helper(helpers_out, effect, mode, &mut emitted_encodes, globals)
            {
                let arg = if mode == 0xa {
                    svpos_zw_expr.to_owned()
                } else {
                    format!("__out.{member_name}")
                };
                let _ = writeln!(out, "    __out.{member_name} = {enc}({arg});");
            }
        }
        out.push_str("    return __out;\n");
    } else if let Some((mode, Some(enc))) = scalar_enc {
        emit_ps_encoded_scalar(
            out,
            &ret_ty,
            fn_name,
            call_args,
            scalar_cols(&body.ret),
            mode,
            enc,
            svpos_zw_expr,
        );
    } else {
        let _ = writeln!(
            out,
            "    return {IMPL_PREFIX}{fn_name}({});",
            call_args.join(", ")
        );
    }
    out.push_str("}\n");
}

#[expect(
    clippy::too_many_arguments,
    reason = "emits scalar/vector PS return wrapped in FOutputEncode helper"
)]
fn emit_ps_encoded_scalar(
    out: &mut String,
    ret_ty: &str,
    fn_name: &str,
    call_args: &[String],
    cols: u8,
    mode: u8,
    enc: &str,
    svpos_zw_expr: &str,
) {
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
    if mode == 0xa {
        out.push_str("    float4 __dummy = __c;\n");
        let _ = writeln!(out, "    return {enc}({svpos_zw_expr});");
    } else {
        let _ = writeln!(out, "    return {enc}(__c);");
    }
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

fn widen_vpos_xy(raw: &str, cols: u8, has_zw: bool, svpos_zw: &str) -> String {
    let xy = format!("({raw} + 0.5)");
    match (cols, has_zw) {
        (2, _) => xy,
        (3, true) => format!("float3({xy}, {svpos_zw}.x)"),
        (3, false) => format!("float3({xy}, 0.0)"),
        (_, true) => format!("float4({xy}, {svpos_zw}.x, {svpos_zw}.y)"),
        (_, false) => format!("float4({xy}, 0.0, 1.0)"),
    }
}
