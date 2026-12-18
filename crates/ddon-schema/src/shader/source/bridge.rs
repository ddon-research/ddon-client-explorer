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

/// Shared inputs and output buffers for Direct3D 9 shader-bridge wrapper emission.
pub(super) struct BridgeEmitCtx<'a> {
    pub(super) out: &'a mut String,
    pub(super) effect: &'a Effect,
    pub(super) bodies: &'a BTreeMap<usize, Result<FunctionBody, Error>>,
    pub(super) structs: &'a BTreeMap<usize, Vec<Variable>>,
    pub(super) states: &'a States,
    pub(super) bridge: &'a BridgeRequest<'a>,
    pub(super) globals: &'a mut Vec<Global>,
}

struct WrapperCall<'a> {
    fn_name: &'a str,
    params: &'a [String],
    preamble: &'a str,
    call_args: &'a [String],
}

#[derive(Clone, Copy)]
struct VsOutputFlags {
    needs_color0: bool,
    depth24: bool,
}

#[derive(Clone, Copy)]
struct HalfPixelVars<'a> {
    x: &'a str,
    y: &'a str,
}

struct PsArgContext<'a> {
    body: &'a FunctionBody,
    ps_usage: &'a PixelInputUsage,
    bare_interp_indices: &'a [usize],
    first_struct_idx: Option<usize>,
    needs_color0: bool,
    svpos_zw_expr: &'a str,
}

#[derive(Default)]
struct PsArgState {
    struct_defs: String,
    params: Vec<String>,
    preamble: String,
    call_args: Vec<String>,
    accum: PsParamAccum,
}

/// Emits the Direct3D 9 bridge entry wrapper for vertex or pixel `stage`.
pub(super) fn emit_bridge_entry(
    mut ctx: BridgeEmitCtx<'_>,
    entry: usize,
    stage: Option<Stage>,
    body: &FunctionBody,
) -> Result<(), Error> {
    match stage {
        Some(Stage::Vertex) => {
            let half_pixel = ensure_half_pixel_global(ctx.effect, ctx.globals);
            ctx.emit_bridge_vertex_wrapper(
                entry,
                body,
                HalfPixelVars {
                    x: &half_pixel.0,
                    y: &half_pixel.1,
                },
            )
        }
        Some(Stage::Pixel) => ctx.emit_bridge_pixel_wrapper(entry, body),
        None => Ok(()),
    }
}

impl BridgeEmitCtx<'_> {
    /// Emits the bridge vertex entry wrapper covering `playout` input unpacking,
    /// `fScreenHalfPixelOffset`, `o1.xy : COLOR0 = o0.zw`, and `TEXCOORD0..8` interpolator packing.
    fn emit_bridge_vertex_wrapper(
        &mut self,
        entry: usize,
        body: &FunctionBody,
        half_pixel: HalfPixelVars<'_>,
    ) -> Result<(), Error> {
        let fn_name = self.effect.name_of(entry);
        let (params, preamble, call_args) = if let Some(packed) =
            PackedVertexInputs::build(self.effect, self.bridge.head.layouts)
        {
            packed.emit_wrapper_inputs(self.out, self.effect, body, self.structs)
        } else {
            let mut in_pool = SemanticPool::new(SemanticRole::VertexInput);
            collect_unpacked_vs_inputs(self.effect, body, self.structs, &mut in_pool)
        };

        let ps_usage = self.bridge.paired_entry.map(|ps_idx| {
            analyze_pixel_inputs(
                self.effect,
                ps_idx,
                self.bodies,
                self.structs,
                self.states,
                self.bridge.head.encode_targets,
            )
        });
        let depth24 = has_depth24(self.bridge.head.encode_targets);
        let needs_color0 = depth24 || ps_usage.as_ref().is_some_and(|u| u.reads_svpos_zw);
        let vs_flags = VsOutputFlags {
            needs_color0,
            depth24,
        };
        let call = WrapperCall {
            fn_name: &fn_name,
            params: &params,
            preamble: &preamble,
            call_args: &call_args,
        };

        let Some(ret_slot) = struct_slot(&body.ret) else {
            self.emit_nonstruct_vs_wrapper(body, &call, vs_flags, half_pixel);
            return Ok(());
        };
        let Some(members) = self.structs.get(&ret_slot) else {
            return Ok(());
        };
        self.emit_struct_vs_wrapper(
            &call,
            ret_slot,
            members,
            ps_usage.as_ref(),
            vs_flags,
            half_pixel,
        )
    }

    fn emit_nonstruct_vs_wrapper(
        &mut self,
        body: &FunctionBody,
        call: &WrapperCall<'_>,
        vs_flags: VsOutputFlags,
        half_pixel: HalfPixelVars<'_>,
    ) {
        let ret_ty = self.effect.variable_type(&body.ret);
        if ret_ty == "void" {
            let _ = writeln!(
                self.out,
                "void {}({})\n{{",
                call.fn_name,
                call.params.join(", ")
            );
            self.out.push_str(call.preamble);
            let _ = writeln!(
                self.out,
                "    {IMPL_PREFIX}{}({});",
                call.fn_name,
                call.call_args.join(", ")
            );
            self.out.push_str("}\n");
            return;
        }
        let widened = widen_pos_expr("__raw_pos", scalar_cols(&body.ret));
        if vs_flags.needs_color0 {
            self.out.push_str(
                "struct __BRIDGE_VS_OUT\n{\n    float4 __pos : POSITION;\n    float2 __svpos_zw : COLOR0;\n};\n",
            );
            let _ = writeln!(
                self.out,
                "__BRIDGE_VS_OUT {}({})\n{{",
                call.fn_name,
                call.params.join(", ")
            );
            self.out.push_str(call.preamble);
            let _ = writeln!(
                self.out,
                "    {ret_ty} __raw_pos = {IMPL_PREFIX}{}({});",
                call.fn_name,
                call.call_args.join(", ")
            );
            self.out
                .push_str("    __BRIDGE_VS_OUT __out = (__BRIDGE_VS_OUT)0;\n");
            let _ = writeln!(self.out, "    __out.__pos = {widened};");
            self.out
                .push_str("    __out.__svpos_zw = __out.__pos.zw;\n");
            if vs_flags.depth24 {
                let depth_bias = resolve_cbuffer_scalar(self.effect, "fDepthBias", self.globals);
                let _ = writeln!(self.out, "    __out.__pos.z += {depth_bias};");
            }
            emit_half_pixel_adjust(self.out, "__out.__pos", half_pixel);
            self.out.push_str("    return __out;\n}\n");
        } else {
            let _ = writeln!(
                self.out,
                "float4 {}({}) : POSITION\n{{",
                call.fn_name,
                call.params.join(", ")
            );
            self.out.push_str(call.preamble);
            let _ = writeln!(
                self.out,
                "    {ret_ty} __raw_pos = {IMPL_PREFIX}{}({});",
                call.fn_name,
                call.call_args.join(", ")
            );
            let _ = writeln!(self.out, "    float4 __pos = {widened};");
            emit_half_pixel_adjust(self.out, "__pos", half_pixel);
            self.out.push_str("    return __pos;\n}\n");
        }
    }

    fn emit_struct_vs_wrapper(
        &mut self,
        call: &WrapperCall<'_>,
        ret_slot: usize,
        members: &[Variable],
        ps_usage: Option<&PixelInputUsage>,
        vs_flags: VsOutputFlags,
        half_pixel: HalfPixelVars<'_>,
    ) -> Result<(), Error> {
        let orig_ret_name = self
            .effect
            .object_name(u16::try_from(ret_slot).unwrap_or(0));
        let wrap_ret_name = format!("__OUT_{orig_ret_name}");
        let ps_body = self
            .bridge
            .paired_entry
            .and_then(|ps_idx| self.bodies.get(&ps_idx))
            .and_then(|r| r.as_ref().ok());

        let pos_member = members.iter().find(|m| is_position_semantic(m));
        let fields =
            collect_struct_interpolators(ret_slot, members, self.structs, ps_body, ps_usage);
        let plan = InterpPlan::build(fields)?;

        let _ = writeln!(self.out, "struct {wrap_ret_name}\n{{");
        if pos_member.is_some() {
            self.out.push_str("    float4 __pos : POSITION;\n");
            if vs_flags.needs_color0 {
                self.out.push_str("    float2 __svpos_zw : COLOR0;\n");
            }
        }
        plan.emit_vs_struct_fields(self.out);
        self.out.push_str("};\n");

        let _ = writeln!(
            self.out,
            "{wrap_ret_name} {}({})\n{{",
            call.fn_name,
            call.params.join(", ")
        );
        self.out.push_str(call.preamble);
        let _ = writeln!(
            self.out,
            "    {orig_ret_name} __o = {IMPL_PREFIX}{}({});",
            call.fn_name,
            call.call_args.join(", ")
        );
        let _ = writeln!(self.out, "    {wrap_ret_name} __out = ({wrap_ret_name})0;");
        if let Some(pos) = pos_member {
            let m_name = pos.name.as_ref().map_or_else(String::new, text_of);
            let widened = widen_pos_expr(&format!("__o.{m_name}"), scalar_cols(pos));
            let _ = writeln!(self.out, "    __out.__pos = {widened};");
            if vs_flags.needs_color0 {
                self.out
                    .push_str("    __out.__svpos_zw = __out.__pos.zw;\n");
            }
            if vs_flags.depth24 {
                let depth_bias = resolve_cbuffer_scalar(self.effect, "fDepthBias", self.globals);
                let _ = writeln!(self.out, "    __out.__pos.z += {depth_bias};");
            }
            emit_half_pixel_adjust(self.out, "__out.__pos", half_pixel);
        }
        plan.emit_vs_writes(self.out, "__o.", "__out.");
        self.out.push_str("    return __out;\n}\n");
        Ok(())
    }

    /// Emits the bridge pixel entry wrapper covering `VPOS + 0.5`, `COLOR0` `.zw` recovery,
    /// packed `TEXCOORD0..8` unpacking, and `encode_targets` (`FOutputEncode*`).
    fn emit_bridge_pixel_wrapper(
        &mut self,
        entry: usize,
        body: &FunctionBody,
    ) -> Result<(), Error> {
        let fn_name = self.effect.name_of(entry);
        let ps_usage = analyze_pixel_inputs(
            self.effect,
            entry,
            self.bodies,
            self.structs,
            self.states,
            self.bridge.head.encode_targets,
        );
        let needs_color0 = has_depth24(self.bridge.head.encode_targets) || ps_usage.reads_svpos_zw;

        let first_struct_idx = body
            .locals
            .iter()
            .take(usize::from(body.arguments))
            .enumerate()
            .find_map(|(idx, arg)| {
                let is_out = arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0;
                (!is_out && struct_slot(arg).is_some_and(|s| self.structs.contains_key(&s)))
                    .then_some(idx)
            });

        let mut arg_state = PsArgState::default();
        let (bare_interp_indices, bare_plan_opt) = build_bare_ps_plan(
            body,
            &ps_usage,
            needs_color0 && first_struct_idx.is_none(),
            &mut arg_state.struct_defs,
            &mut arg_state.params,
        )?;
        let svpos_zw_expr = resolve_svpos_zw_expr(
            body,
            first_struct_idx,
            bare_plan_opt.is_some(),
            needs_color0,
            &mut arg_state.params,
        );

        let ps_ctx = PsArgContext {
            body,
            ps_usage: &ps_usage,
            bare_interp_indices: &bare_interp_indices,
            first_struct_idx,
            needs_color0,
            svpos_zw_expr: &svpos_zw_expr,
        };
        for (idx, arg) in body
            .locals
            .iter()
            .take(usize::from(body.arguments))
            .enumerate()
        {
            self.collect_ps_arg(&ps_ctx, idx, arg, &mut arg_state)?;
        }
        if let Some(plan) = &bare_plan_opt {
            plan.emit_ps_reads(&mut arg_state.preamble, "__bares.", "");
        }
        arg_state.params.extend(arg_state.accum.vpos);
        arg_state.params.extend(arg_state.accum.vface);
        arg_state.params.extend(arg_state.accum.out);
        let call = WrapperCall {
            fn_name: &fn_name,
            params: &arg_state.params,
            preamble: &arg_state.preamble,
            call_args: &arg_state.call_args,
        };
        let mut body_out = String::new();
        self.emit_ps_wrapper_body(&mut body_out, body, &call, &svpos_zw_expr);
        self.out.push_str(&arg_state.struct_defs);
        self.out.push_str(&body_out);
        Ok(())
    }

    fn collect_ps_arg(
        &self,
        ps_ctx: &PsArgContext<'_>,
        idx: usize,
        arg: &Variable,
        out_state: &mut PsArgState,
    ) -> Result<(), Error> {
        let arg_name = arg
            .name
            .as_ref()
            .map_or_else(|| format!("__a{idx}"), text_of);
        let default = entry_default(arg);
        if arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0 {
            let mut out_pool = SemanticPool::new(SemanticRole::PixelOutput);
            let sem = semantic_with_pool(arg, &mut out_pool, self.structs);
            out_state
                .accum
                .out
                .push(format!("{}{sem}{default}", self.effect.declaration(arg)));
        } else if is_vpos_semantic(arg) {
            let raw = format!("__vpos_{arg_name}");
            out_state
                .accum
                .vpos
                .push(format!("float2 {raw} : VPOS{default}"));
            let ty = self.effect.variable_type(arg);
            let padded = widen_vpos_xy(
                &raw,
                scalar_cols(arg),
                ps_ctx.ps_usage.reads_svpos_zw,
                ps_ctx.svpos_zw_expr,
            );
            let _ = writeln!(out_state.preamble, "    {ty} {arg_name} = {padded};");
        } else if let Some(slot) = struct_slot(arg)
            && let Some(members) = self.structs.get(&slot)
        {
            let color0_slot = if ps_ctx.needs_color0 && ps_ctx.first_struct_idx == Some(idx) {
                StructColor0::FirstField
            } else {
                StructColor0::Absent
            };
            self.emit_ps_struct_param(
                ps_ctx,
                PsStructArg {
                    slot,
                    members,
                    arg_idx: idx,
                    arg_name: &arg_name,
                    default: &default,
                    color0_slot,
                },
                out_state,
            )?;
        } else if is_vface_param(arg) {
            let raw = format!("__vface_{arg_name}");
            out_state.accum.vface.push(format!("float {raw} : VFACE"));
            let _ = writeln!(out_state.preamble, "    bool {arg_name} = ({raw} < 0.0);");
        } else if ps_ctx.bare_interp_indices.contains(&idx) {
            let ty = self.effect.variable_type(arg);
            let elements = usize::try_from(arg.type_info >> 20).unwrap_or(1).max(1);
            if elements > 1 {
                let _ = writeln!(
                    out_state.preamble,
                    "    {ty} {arg_name}[{elements}] = ({ty}[{elements}])0;"
                );
            } else {
                let _ = writeln!(out_state.preamble, "    {ty} {arg_name} = ({ty})0;");
            }
        }
        out_state.call_args.push(arg_name);
        Ok(())
    }

    fn emit_ps_struct_param(
        &self,
        ps_ctx: &PsArgContext<'_>,
        arg: PsStructArg<'_>,
        out_state: &mut PsArgState,
    ) -> Result<(), Error> {
        let orig_name = self
            .effect
            .object_name(u16::try_from(arg.slot).unwrap_or(0));
        let arg_idx_u16 = u16::try_from(arg.arg_idx).unwrap_or(0);
        let plan = build_ps_struct_plan(
            self.bodies,
            self.structs,
            ps_ctx.body,
            ps_ctx.ps_usage,
            arg_idx_u16,
            arg.slot,
            arg.members,
            self.bridge.paired_entry,
        )?;
        let has_vpos = arg.members.iter().any(is_vpos_semantic);
        let has_interp = !plan.arrays.is_empty() || !plan.bins.is_empty();

        let _ = writeln!(
            out_state.preamble,
            "    {orig_name} {} = ({orig_name})0;",
            arg.arg_name
        );
        if !has_interp && !has_vpos && arg.color0_slot == StructColor0::Absent {
            return Ok(());
        }
        let wrap_struct = format!("__BRIDGE_PS_{orig_name}");
        let _ = writeln!(out_state.struct_defs, "struct {wrap_struct}\n{{");
        if arg.color0_slot == StructColor0::FirstField {
            out_state
                .struct_defs
                .push_str("    float2 __svpos_zw : COLOR0;\n");
        }
        plan.emit_struct_fields(&mut out_state.struct_defs);
        for member in arg.members {
            if is_vpos_semantic(member) {
                let m_name = member.name.as_ref().map_or_else(String::new, text_of);
                let _ = writeln!(out_state.struct_defs, "    float2 {m_name} : VPOS;");
            }
        }
        out_state.struct_defs.push_str("};\n");
        let raw = format!("__in_{}", arg.arg_name);
        out_state
            .params
            .push(format!("{wrap_struct} {raw}{}", arg.default));
        plan.emit_ps_reads(
            &mut out_state.preamble,
            &format!("{raw}."),
            &format!("{}.", arg.arg_name),
        );
        for member in arg.members {
            if is_vpos_semantic(member) {
                let m_name = member.name.as_ref().map_or_else(String::new, text_of);
                let padded = widen_vpos_xy(
                    &format!("{raw}.{m_name}"),
                    scalar_cols(member),
                    ps_ctx.ps_usage.reads_svpos_zw,
                    ps_ctx.svpos_zw_expr,
                );
                let _ = writeln!(
                    out_state.preamble,
                    "    {}.{m_name} = {padded};",
                    arg.arg_name
                );
            }
        }
        Ok(())
    }

    fn emit_ps_wrapper_body(
        &mut self,
        body_out: &mut String,
        body: &FunctionBody,
        call: &WrapperCall<'_>,
        svpos_zw_expr: &str,
    ) {
        let mut emitted_encodes = BTreeSet::new();
        let ret_ty = self.effect.variable_type(&body.ret);
        let encode_targets = self.bridge.head.encode_targets;
        let scalar_enc = (ret_ty != "void" && body.ret.ctype != 5).then(|| {
            let rt = color_rt_index(&body.ret).unwrap_or(body.ret.sindex);
            let mode = encode_mode(encode_targets, rt);
            let enc = emit_encode_helper(
                self.out,
                self.effect,
                mode,
                &mut emitted_encodes,
                self.globals,
            );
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
            semantic_with_pool(&body.ret, &mut out_pool, self.structs)
        };
        let _ = writeln!(
            body_out,
            "{wrap_ret_ty} {}({}){ret_sem}\n{{",
            call.fn_name,
            call.params.join(", ")
        );
        body_out.push_str(call.preamble);

        if ret_ty == "void" {
            let _ = writeln!(
                body_out,
                "    {IMPL_PREFIX}{}({});",
                call.fn_name,
                call.call_args.join(", ")
            );
            self.emit_ps_target_encodes(
                body_out,
                find_out_color_params(body),
                "",
                &mut emitted_encodes,
                svpos_zw_expr,
            );
        } else if let Some(slot) = struct_slot(&body.ret)
            && let Some(members) = self.structs.get(&slot)
        {
            let _ = writeln!(
                body_out,
                "    {ret_ty} __out = {IMPL_PREFIX}{}({});",
                call.fn_name,
                call.call_args.join(", ")
            );
            self.emit_ps_target_encodes(
                body_out,
                find_color_members(members),
                "__out.",
                &mut emitted_encodes,
                svpos_zw_expr,
            );
            body_out.push_str("    return __out;\n");
        } else if let Some((mode, Some(enc))) = scalar_enc {
            emit_ps_encoded_scalar(
                body_out,
                &ret_ty,
                call,
                scalar_cols(&body.ret),
                (mode, enc),
                svpos_zw_expr,
            );
        } else {
            let _ = writeln!(
                body_out,
                "    return {IMPL_PREFIX}{}({});",
                call.fn_name,
                call.call_args.join(", ")
            );
        }
        body_out.push_str("}\n");
    }

    fn emit_ps_target_encodes(
        &mut self,
        body_out: &mut String,
        targets: Vec<(u8, String)>,
        prefix: &str,
        emitted_encodes: &mut BTreeSet<u8>,
        svpos_zw_expr: &str,
    ) {
        let encode_targets = self.bridge.head.encode_targets;
        for (rt, name) in targets {
            let mode = encode_mode(encode_targets, rt);
            if let Some(enc) =
                emit_encode_helper(self.out, self.effect, mode, emitted_encodes, self.globals)
            {
                let target = format!("{prefix}{name}");
                let arg = if mode == 0xa { svpos_zw_expr } else { &target };
                let _ = writeln!(body_out, "    {target} = {enc}({arg});");
            }
        }
    }
}

fn emit_half_pixel_adjust(out: &mut String, pos: &str, half_pixel: HalfPixelVars<'_>) {
    let _ = writeln!(out, "    {pos}.x -= {} * {pos}.w;", half_pixel.x);
    let _ = writeln!(out, "    {pos}.y += {} * {pos}.w;", half_pixel.y);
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum StructColor0 {
    Absent,
    FirstField,
}

#[derive(Clone, Copy)]
struct PsStructArg<'a> {
    slot: usize,
    members: &'a [Variable],
    arg_idx: usize,
    arg_name: &'a str,
    default: &'a str,
    color0_slot: StructColor0,
}

fn emit_ps_encoded_scalar(
    out: &mut String,
    ret_ty: &str,
    call: &WrapperCall<'_>,
    cols: u8,
    (mode, enc): (u8, &str),
    svpos_zw_expr: &str,
) {
    if cols < 4 {
        let _ = writeln!(
            out,
            "    {ret_ty} __res = {IMPL_PREFIX}{}({});",
            call.fn_name,
            call.call_args.join(", ")
        );
        let widened = widen_pos_expr("__res", cols);
        let _ = writeln!(out, "    float4 __c = {widened};");
    } else {
        let _ = writeln!(
            out,
            "    float4 __c = {IMPL_PREFIX}{}({});",
            call.fn_name,
            call.call_args.join(", ")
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
