//! Direct3D 9 shader model 3 entry wrappers: pixel-entry `VPOS` input narrowing (`float2`
//! packed to `(xy, 0, 1)`) and vertex-entry input/output wrapper dispatch.

use super::direct3d9::{SemanticPool, SemanticRole, semantic_with_pool, write_struct};
use super::vertex_wrap::emit_vertex_wrapper;
use super::{Dialect, FunctionSource, Stage, text_of};
use crate::Error;
use crate::shader::{Effect, FunctionBody, Variable};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Prefix applied to inner entry implementations wrapped for Direct3D 9 signature adaptation.
pub(super) const IMPL_PREFIX: &str = "__impl_";

/// What Direct3D 9 entry wrapping a program needs, if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EntryWrap {
    None,
    PixelVpos,
    Vertex {
        pack_inputs: bool,
        wrap_output: bool,
    },
}

impl EntryWrap {
    pub(super) fn detect(
        stage: Option<Stage>,
        body: &FunctionBody,
        structs: &BTreeMap<usize, Vec<Variable>>,
    ) -> Self {
        match stage {
            Some(Stage::Pixel) if pixel_needs_vpos_wrap(body, structs) => Self::PixelVpos,
            Some(Stage::Vertex) => {
                let pack_inputs = vertex_needs_input_pack(body, structs);
                let wrap_output = vertex_needs_output_wrap(body, structs);
                if pack_inputs || wrap_output {
                    Self::Vertex {
                        pack_inputs,
                        wrap_output,
                    }
                } else {
                    Self::None
                }
            }
            _ => Self::None,
        }
    }

    pub(super) const fn is_wrapped(self) -> bool {
        !matches!(self, Self::None)
    }

    pub(super) const fn wraps_vertex_output(self) -> bool {
        matches!(
            self,
            Self::Vertex {
                wrap_output: true,
                ..
            }
        )
    }
}

pub(super) fn render_entry_in_struct(
    effect: &Effect,
    slot: usize,
    members: &[Variable],
    in_pool: &mut SemanticPool,
    wrap: EntryWrap,
    structs: &BTreeMap<usize, Vec<Variable>>,
) -> String {
    match wrap {
        EntryWrap::PixelVpos => write_inner_pixel_struct(effect, slot, members, in_pool, structs),
        EntryWrap::Vertex {
            pack_inputs: true, ..
        } if has_wide_scalar_array(members) => {
            write_packed_vertex_input_struct(effect, slot, members, in_pool, structs)
        }
        _ => write_struct(
            effect,
            slot,
            members,
            Dialect::Direct3D9,
            Some(in_pool),
            structs,
        ),
    }
}

pub(super) fn render_entry_out_struct(
    effect: &Effect,
    slot: usize,
    members: &[Variable],
    out_pool: &mut SemanticPool,
    wrap: EntryWrap,
    structs: &BTreeMap<usize, Vec<Variable>>,
) -> String {
    let (dialect, pool) = if wrap.wraps_vertex_output() {
        (Dialect::Tree, None)
    } else {
        (Dialect::Direct3D9, Some(out_pool))
    };
    write_struct(effect, slot, members, dialect, pool, structs)
}

pub(super) fn is_vpos_semantic(variable: &Variable) -> bool {
    let Some(sname) = &variable.sname else {
        return false;
    };
    let upper = text_of(sname).to_ascii_uppercase();
    matches!(upper.as_str(), "SV_POSITION" | "SVPOSITION" | "VPOS")
        || (upper == "POSITION" && variable.sindex == 0)
}

pub(super) fn is_position_semantic(variable: &Variable) -> bool {
    let Some(sname) = &variable.sname else {
        return false;
    };
    let upper = text_of(sname).to_ascii_uppercase();
    matches!(upper.as_str(), "SV_POSITION" | "SVPOSITION")
        || (upper == "POSITION" && variable.sindex == 0)
}

pub(super) fn scalar_cols(variable: &Variable) -> u8 {
    if variable.ctype == 2 {
        1
    } else if variable.ctype == 3 {
        u8::try_from((variable.type_info >> 4) & 0xf).unwrap_or(1)
    } else {
        4
    }
}

pub(super) fn struct_slot(variable: &Variable) -> Option<usize> {
    if variable.ctype == 5 {
        usize::try_from(variable.type_info & 0xfff).ok()
    } else {
        None
    }
}

fn pixel_needs_vpos_wrap(body: &FunctionBody, structs: &BTreeMap<usize, Vec<Variable>>) -> bool {
    for arg in body.locals.iter().take(usize::from(body.arguments)) {
        if arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0 {
            continue;
        }
        if is_vpos_semantic(arg) && matches!(arg.ctype, 3) && scalar_cols(arg) > 2 {
            return true;
        }
        if let Some(slot) = struct_slot(arg)
            && let Some(members) = structs.get(&slot)
            && has_wide_vpos(members)
        {
            return true;
        }
    }
    false
}

pub(super) fn has_wide_scalar_array(members: &[Variable]) -> bool {
    members
        .iter()
        .any(|m| m.ctype == 2 && (m.type_info >> 20) > 4)
}

fn vertex_needs_input_pack(body: &FunctionBody, structs: &BTreeMap<usize, Vec<Variable>>) -> bool {
    let mut total_slots = 0u16;
    let mut has_wide_array = false;
    for arg in body.locals.iter().take(usize::from(body.arguments)) {
        if arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0 {
            continue;
        }
        total_slots = total_slots.saturating_add(super::direct3d9::semantic_slots(arg, structs));
        if let Some(slot) = struct_slot(arg)
            && let Some(members) = structs.get(&slot)
            && has_wide_scalar_array(members)
        {
            has_wide_array = true;
        }
    }
    has_wide_array && total_slots > 16
}

fn vertex_needs_output_wrap(body: &FunctionBody, structs: &BTreeMap<usize, Vec<Variable>>) -> bool {
    let Some(slot) = struct_slot(&body.ret) else {
        return false;
    };
    let Some(members) = structs.get(&slot) else {
        return false;
    };
    let slots: u16 = members
        .iter()
        .map(|m| super::direct3d9::semantic_slots(m, structs))
        .sum();
    let short_position = members
        .iter()
        .any(|m| is_position_semantic(m) && matches!(m.ctype, 2 | 3) && scalar_cols(m) < 4);
    slots > 11 || short_position
}

/// Renames `fn_name(` in a generated `FunctionSource` to `__impl_{fn_name}(` and drops any
/// trailing return semantic so it serves as an internal helper called by a wrapper entry.
pub(super) fn into_impl(mut source: FunctionSource, fn_name: &str) -> FunctionSource {
    let sig_pat = format!("{fn_name}(");
    if let Some(at) = source.text.find(&sig_pat) {
        let impl_name = format!("{IMPL_PREFIX}{fn_name}(");
        source
            .text
            .replace_range(at..at + sig_pat.len(), &impl_name);
        if let Some(nl) = source.text[at..].find('\n') {
            let line_end = at + nl;
            if let Some(close) = source.text[at..line_end].rfind(')') {
                let after_close = at + close + 1;
                source.text.replace_range(after_close..line_end, "");
            }
        }
    }
    source
}

/// Emits the inner `struct` (without semantics) and its `__IN_<name>` wrapper struct
/// (with `float[>4]` arrays packed into `float4` chunks) using `pool`.
pub(super) fn write_packed_vertex_input_struct(
    effect: &Effect,
    slot: usize,
    members: &[Variable],
    pool: &mut SemanticPool,
    structs: &BTreeMap<usize, Vec<Variable>>,
) -> String {
    let name = u16::try_from(slot).map_or_else(|_| String::new(), |s| effect.object_name(s));
    let mut text =
        super::direct3d9::write_struct(effect, slot, members, Dialect::Tree, None, structs);
    let _ = writeln!(text, "struct __IN_{name}\n{{");
    for member in members {
        let m_name = member.name.as_ref().map_or_else(String::new, text_of);
        let elements = usize::try_from(member.type_info >> 20).unwrap_or(1);
        if member.ctype == 2 && elements > 4 {
            let sname = member
                .sname
                .as_ref()
                .map_or_else(|| "TEXCOORD".to_owned(), text_of);
            let chunks = elements.div_ceil(4);
            for chunk_idx in 0..chunks {
                let count = (elements - chunk_idx * 4).min(4);
                let ty = match count {
                    1 => "float",
                    2 => "float2",
                    3 => "float3",
                    _ => "float4",
                };
                let (base, sem_idx) = pool.assign(
                    &sname,
                    member
                        .sindex
                        .saturating_add(u8::try_from(chunk_idx).unwrap_or(0)),
                    1,
                );
                let sem = match sem_idx {
                    Some(i) => format!(" : {base}{i}"),
                    None => format!(" : {base}"),
                };
                let _ = writeln!(text, "    {ty} {m_name}__{chunk_idx}{sem};");
            }
        } else {
            let sem = semantic_with_pool(member, pool, structs);
            let _ = writeln!(text, "    {}{sem};", effect.declaration(member));
        }
    }
    text.push_str("};\n");
    text
}

/// Emits a `struct` definition for a wrapped pixel input struct with `: VPOS` omitted from
/// `float3`/`float4` VPOS members (keeping the struct usable inside helper functions).
pub(super) fn write_inner_pixel_struct(
    effect: &Effect,
    slot: usize,
    members: &[Variable],
    pool: &mut SemanticPool,
    structs: &BTreeMap<usize, Vec<Variable>>,
) -> String {
    let name = u16::try_from(slot).map_or_else(|_| String::new(), |s| effect.object_name(s));
    let mut text = format!("struct {name}\n{{\n");
    for member in members {
        let sem =
            if is_vpos_semantic(member) && matches!(member.ctype, 3) && scalar_cols(member) > 2 {
                String::new()
            } else {
                semantic_with_pool(member, pool, structs)
            };
        let _ = writeln!(text, "    {}{sem};", effect.declaration(member));
    }
    text.push_str("};\n");
    text
}

/// Appends the entry wrapper (and any wrapper input/output structs) for a wrapped program.
#[expect(
    clippy::too_many_arguments,
    reason = "wrapper emission needs entry signature, pools, bodies, structs, order, and wrap kind"
)]
pub(super) fn emit_entry_wrapper(
    out: &mut String,
    effect: &Effect,
    entry: usize,
    body: &FunctionBody,
    bodies: &BTreeMap<usize, Result<FunctionBody, Error>>,
    structs: &BTreeMap<usize, Vec<Variable>>,
    order: &[(usize, FunctionSource)],
    in_pool: &mut SemanticPool,
    wrap: EntryWrap,
) -> Result<(), Error> {
    match wrap {
        EntryWrap::None => Ok(()),
        EntryWrap::PixelVpos => {
            emit_pixel_vpos_wrapper(out, effect, entry, body, structs);
            Ok(())
        }
        EntryWrap::Vertex {
            pack_inputs,
            wrap_output,
        } => emit_vertex_wrapper(
            out,
            effect,
            entry,
            body,
            bodies,
            structs,
            order,
            in_pool,
            pack_inputs,
            wrap_output,
        ),
    }
}

fn emit_pixel_vpos_wrapper(
    out: &mut String,
    effect: &Effect,
    entry: usize,
    body: &FunctionBody,
    structs: &BTreeMap<usize, Vec<Variable>>,
) {
    let fn_name = effect.name_of(entry);
    let mut wrapper_structs = String::new();
    let mut params = Vec::new();
    let mut preamble = String::new();
    let mut call_args = Vec::new();
    let mut pool = SemanticPool::new(SemanticRole::PixelInput);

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
        let is_out = arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0;
        let default = entry_default(arg);
        if !is_out && is_vpos_semantic(arg) && matches!(arg.ctype, 3) && scalar_cols(arg) > 2 {
            let _ = pool.assign("VPOS", 0, 1);
            let raw = format!("__vpos_{arg_name}");
            params.push(format!("float2 {raw} : VPOS{default}"));
            let ty = effect.variable_type(arg);
            let padded = widen_xy(&raw, scalar_cols(arg));
            let _ = writeln!(preamble, "    {ty} {arg_name} = {padded};");
        } else if !is_out
            && let Some(slot) = struct_slot(arg)
            && let Some(members) = structs.get(&slot)
            && has_wide_vpos(members)
        {
            append_vpos_struct_param(
                effect,
                slot,
                members,
                &arg_name,
                &default,
                &mut pool,
                structs,
                &mut wrapper_structs,
                &mut params,
                &mut preamble,
            );
        } else {
            let sem = if is_out {
                let mut out_pool = SemanticPool::new(SemanticRole::PixelOutput);
                semantic_with_pool(arg, &mut out_pool, structs)
            } else {
                super::argument_semantic(
                    arg,
                    Dialect::Direct3D9,
                    super::Role::Entry,
                    Some(Stage::Pixel),
                    Some(&mut pool),
                    structs,
                )
            };
            params.push(format!("{}{sem}{default}", effect.declaration(arg)));
        }
        call_args.push(arg_name);
    }

    let ret_ty = effect.variable_type(&body.ret);
    let ret_sem = if ret_ty == "void" || body.ret.ctype == 5 {
        String::new()
    } else {
        let mut out_pool = SemanticPool::new(SemanticRole::PixelOutput);
        semantic_with_pool(&body.ret, &mut out_pool, structs)
    };
    out.push_str(&wrapper_structs);
    emit_wrapper_body(
        out, &ret_ty, &fn_name, &params, &ret_sem, &preamble, &call_args,
    );
}

fn has_wide_vpos(members: &[Variable]) -> bool {
    members
        .iter()
        .any(|m| is_vpos_semantic(m) && matches!(m.ctype, 3) && scalar_cols(m) > 2)
}

#[expect(
    clippy::too_many_arguments,
    reason = "emits one __VPOS_ wrapper struct, parameter, and preamble unpacking lines"
)]
fn append_vpos_struct_param(
    effect: &Effect,
    slot: usize,
    members: &[Variable],
    arg_name: &str,
    default: &str,
    pool: &mut SemanticPool,
    structs: &BTreeMap<usize, Vec<Variable>>,
    wrapper_structs: &mut String,
    params: &mut Vec<String>,
    preamble: &mut String,
) {
    let orig_name = effect.object_name(u16::try_from(slot).unwrap_or(0));
    let wrap_struct = format!("__VPOS_{orig_name}");
    let _ = writeln!(wrapper_structs, "struct {wrap_struct}\n{{");
    for member in members {
        let m_name = member.name.as_ref().map_or_else(String::new, text_of);
        if is_vpos_semantic(member) && matches!(member.ctype, 3) && scalar_cols(member) > 2 {
            let _ = pool.assign("VPOS", 0, 1);
            let _ = writeln!(wrapper_structs, "    float2 {m_name} : VPOS;");
        } else {
            let sem = semantic_with_pool(member, pool, structs);
            let _ = writeln!(wrapper_structs, "    {}{sem};", effect.declaration(member));
        }
    }
    wrapper_structs.push_str("};\n");
    let raw = format!("__in_{arg_name}");
    params.push(format!("{wrap_struct} {raw}{default}"));
    let _ = writeln!(preamble, "    {orig_name} {arg_name} = ({orig_name})0;");
    for member in members {
        let m_name = member.name.as_ref().map_or_else(String::new, text_of);
        if is_vpos_semantic(member) && matches!(member.ctype, 3) && scalar_cols(member) > 2 {
            let padded = widen_xy(&format!("{raw}.{m_name}"), scalar_cols(member));
            let _ = writeln!(preamble, "    {arg_name}.{m_name} = {padded};");
        } else {
            let _ = writeln!(preamble, "    {arg_name}.{m_name} = {raw}.{m_name};");
        }
    }
}

pub(super) fn emit_wrapper_body(
    out: &mut String,
    ret_ty: &str,
    fn_name: &str,
    params: &[String],
    ret_sem: &str,
    preamble: &str,
    call_args: &[String],
) {
    let _ = writeln!(
        out,
        "{ret_ty} {fn_name}({}){ret_sem}\n{{",
        params.join(", ")
    );
    out.push_str(preamble);
    if ret_ty == "void" {
        let _ = writeln!(out, "    {IMPL_PREFIX}{fn_name}({});", call_args.join(", "));
    } else {
        let _ = writeln!(
            out,
            "    return {IMPL_PREFIX}{fn_name}({});",
            call_args.join(", ")
        );
    }
    out.push_str("}\n");
}

fn widen_xy(raw: &str, cols: u8) -> String {
    match cols {
        3 => format!("float3({raw}, 0.0)"),
        _ => format!("float4({raw}, 0.0, 1.0)"),
    }
}

pub(super) fn entry_default(argument: &Variable) -> String {
    let Some(words) = &argument.initial_values else {
        return String::new();
    };
    let info = argument.type_info;
    let nibble = |from: u32| u8::try_from((info >> from) & 0xf).unwrap_or_default();
    let value = crate::shader::ValueType {
        class: argument.ctype,
        data: nibble(0),
        cols: nibble(4),
        rows: nibble(8),
    };
    if !matches!(value.class, 2..=4) || info >> 20 > 1 {
        return String::new();
    }
    let count = usize::from(value.cols.max(1)) * usize::from(value.rows.max(1));
    let Some(words) = words.get(..count) else {
        return String::new();
    };
    let literals: Vec<String> = words
        .iter()
        .map(|w| super::literal(value.data, *w))
        .collect();
    match literals.as_slice() {
        [one] if value.class == 2 => format!(" = {one}"),
        _ => format!(
            " = {}({})",
            super::value_type_name(value),
            literals.join(", ")
        ),
    }
}
