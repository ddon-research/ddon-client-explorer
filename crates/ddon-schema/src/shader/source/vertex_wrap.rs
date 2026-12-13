//! Direct3D 9 vertex-entry wrapper emission: wide scalar-array input packing and output
//! struct trimming, packing (`TEXCOORD0..9` + `PSIZE`), and `POSITION` four-component widening.

use super::direct3d9::{SemanticPool, SemanticRole, semantic_with_pool};
use super::wrapper::{
    IMPL_PREFIX, emit_wrapper_body, entry_default, has_wide_scalar_array, is_position_semantic,
    scalar_cols, struct_slot,
};
use super::{Dialect, FunctionSource, Stage, text_of};
use crate::Error;
use crate::shader::{Effect, Expression, FunctionBody, Sequence, Statement, Variable};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

#[expect(
    clippy::too_many_arguments,
    reason = "wrapper emission needs entry signature, pool, bodies, structs, order, and wrap flags"
)]
pub(super) fn emit_vertex_wrapper(
    out: &mut String,
    effect: &Effect,
    entry: usize,
    body: &FunctionBody,
    bodies: &BTreeMap<usize, Result<FunctionBody, Error>>,
    structs: &BTreeMap<usize, Vec<Variable>>,
    order: &[(usize, FunctionSource)],
    in_pool: &mut SemanticPool,
    pack_inputs: bool,
    wrap_output: bool,
) -> Result<(), Error> {
    let fn_name = effect.name_of(entry);
    let (params, preamble, call_args) =
        collect_vertex_wrapper_inputs(effect, body, structs, in_pool, pack_inputs);

    if !wrap_output {
        let ret_ty = effect.variable_type(&body.ret);
        let ret_sem = if ret_ty == "void" || body.ret.ctype == 5 {
            String::new()
        } else {
            let mut out_pool = SemanticPool::new(SemanticRole::VertexOutput);
            semantic_with_pool(&body.ret, &mut out_pool, structs)
        };
        emit_wrapper_body(
            out, &ret_ty, &fn_name, &params, &ret_sem, &preamble, &call_args,
        );
        return Ok(());
    }

    let Some(ret_slot) = struct_slot(&body.ret) else {
        return Ok(());
    };
    let Some(members) = structs.get(&ret_slot) else {
        return Ok(());
    };
    let orig_ret_name = effect.object_name(u16::try_from(ret_slot).unwrap_or(0));
    let wrap_ret_name = format!("__OUT_{orig_ret_name}");

    let referenced = referenced_members(bodies, ret_slot, order);
    let total_slots: u16 = members
        .iter()
        .map(|m| super::direct3d9::semantic_slots(m, structs))
        .sum();
    let active_members: Vec<&Variable> = if total_slots > 11 && !referenced.is_empty() {
        members
            .iter()
            .enumerate()
            .filter(|(idx, m)| is_position_semantic(m) || referenced.contains(idx))
            .map(|(_, m)| m)
            .collect()
    } else {
        members.iter().collect()
    };

    let active_slots: u16 = active_members
        .iter()
        .map(|m| super::direct3d9::semantic_slots(m, structs))
        .sum();

    let mut struct_def = format!("struct {wrap_ret_name}\n{{\n");
    let mut assign_lines = String::new();
    if active_slots <= 11 {
        build_unpacked_output_struct(
            &active_members,
            effect,
            structs,
            &mut struct_def,
            &mut assign_lines,
        );
    } else {
        build_packed_output_struct(&active_members, structs, &mut struct_def, &mut assign_lines)?;
    }
    struct_def.push_str("};\n");
    out.push_str(&struct_def);
    let _ = writeln!(out, "{wrap_ret_name} {fn_name}({})\n{{", params.join(", "));
    out.push_str(&preamble);
    let _ = writeln!(
        out,
        "    {orig_ret_name} __o = {IMPL_PREFIX}{fn_name}({});",
        call_args.join(", ")
    );
    let _ = writeln!(out, "    {wrap_ret_name} __out = ({wrap_ret_name})0;");
    out.push_str(&assign_lines);
    out.push_str("    return __out;\n}\n");
    Ok(())
}

fn collect_vertex_wrapper_inputs(
    effect: &Effect,
    body: &FunctionBody,
    structs: &BTreeMap<usize, Vec<Variable>>,
    in_pool: &mut SemanticPool,
    pack_inputs: bool,
) -> (Vec<String>, String, Vec<String>) {
    let mut params = Vec::new();
    let mut preamble = String::new();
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
        let is_out = arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0;
        if pack_inputs
            && !is_out
            && let Some(slot) = struct_slot(arg)
            && let Some(members) = structs.get(&slot)
            && has_wide_scalar_array(members)
        {
            unpack_vertex_struct_arg(
                effect,
                slot,
                members,
                &arg_name,
                &default,
                &mut params,
                &mut preamble,
            );
        } else {
            let sem = super::argument_semantic(
                arg,
                Dialect::Direct3D9,
                super::Role::Entry,
                Some(Stage::Vertex),
                Some(in_pool),
                structs,
            );
            params.push(format!("{}{sem}{default}", effect.declaration(arg)));
        }
        call_args.push(arg_name);
    }
    (params, preamble, call_args)
}

fn unpack_vertex_struct_arg(
    effect: &Effect,
    slot: usize,
    members: &[Variable],
    arg_name: &str,
    default: &str,
    params: &mut Vec<String>,
    preamble: &mut String,
) {
    let orig_name = effect.object_name(u16::try_from(slot).unwrap_or(0));
    let raw = format!("__in_{arg_name}");
    params.push(format!("__IN_{orig_name} {raw}{default}"));
    let _ = writeln!(preamble, "    {orig_name} {arg_name} = ({orig_name})0;");
    for member in members {
        let m_name = member.name.as_ref().map_or_else(String::new, text_of);
        let elements = usize::try_from(member.type_info >> 20).unwrap_or(1);
        if member.ctype == 2 && elements > 4 {
            for elem in 0..elements {
                let chunk_idx = elem / 4;
                let comp = ["x", "y", "z", "w"].get(elem % 4).copied().unwrap_or("x");
                let _ = writeln!(
                    preamble,
                    "    {arg_name}.{m_name}[{elem}] = {raw}.{m_name}__{chunk_idx}.{comp};"
                );
            }
        } else {
            let _ = writeln!(preamble, "    {arg_name}.{m_name} = {raw}.{m_name};");
        }
    }
}

fn build_unpacked_output_struct(
    active_members: &[&Variable],
    effect: &Effect,
    structs: &BTreeMap<usize, Vec<Variable>>,
    struct_def: &mut String,
    assign_lines: &mut String,
) {
    let mut out_pool = SemanticPool::new(SemanticRole::VertexOutput);
    for member in active_members {
        let m_name = member.name.as_ref().map_or_else(String::new, text_of);
        if is_position_semantic(member) && matches!(member.ctype, 2 | 3) && scalar_cols(member) < 4
        {
            let _ = out_pool.assign("POSITION", 0, 1);
            let _ = writeln!(struct_def, "    float4 {m_name} : POSITION;");
            let widened = widen_to_vec4(&format!("__o.{m_name}"), scalar_cols(member));
            let _ = writeln!(assign_lines, "    __out.{m_name} = {widened};");
        } else {
            let sem = semantic_with_pool(member, &mut out_pool, structs);
            let _ = writeln!(struct_def, "    {}{sem};", effect.declaration(member));
            let _ = writeln!(assign_lines, "    __out.{m_name} = __o.{m_name};");
        }
    }
}

fn build_packed_output_struct(
    active_members: &[&Variable],
    structs: &BTreeMap<usize, Vec<Variable>>,
    struct_def: &mut String,
    assign_lines: &mut String,
) -> Result<(), Error> {
    let mut pos_expr: Option<(String, u8)> = None;
    let mut scalars = Vec::new();
    for member in active_members {
        let m_name = member.name.as_ref().map_or_else(String::new, text_of);
        if pos_expr.is_none() && is_position_semantic(member) {
            pos_expr = Some((format!("__o.{m_name}"), scalar_cols(member)));
        } else {
            flatten_member_scalars(&format!("__o.{m_name}"), member, structs, &mut scalars);
        }
    }
    if let Some((expr, cols)) = pos_expr {
        let _ = writeln!(struct_def, "    float4 __pos : POSITION;");
        let rhs = if cols == 4 {
            expr
        } else {
            widen_to_vec4(&expr, cols)
        };
        let _ = writeln!(assign_lines, "    __out.__pos = {rhs};");
    }
    let mut reg = 0usize;
    for chunk in scalars.chunks(4) {
        if reg < 10 {
            let tc_sem = if reg == 0 {
                "TEXCOORD".to_owned()
            } else {
                format!("TEXCOORD{reg}")
            };
            let ty = match chunk.len() {
                1 => "float",
                2 => "float2",
                3 => "float3",
                _ => "float4",
            };
            let _ = writeln!(struct_def, "    {ty} __tc{reg} : {tc_sem};");
            let rhs = if chunk.len() == 1 {
                chunk[0].clone()
            } else {
                format!("{ty}({})", chunk.join(", "))
            };
            let _ = writeln!(assign_lines, "    __out.__tc{reg} = {rhs};");
            reg += 1;
        } else if reg == 10 && chunk.len() == 1 {
            let _ = writeln!(struct_def, "    float __psize : PSIZE;");
            let _ = writeln!(assign_lines, "    __out.__psize = {};", chunk[0]);
            reg += 1;
        } else {
            return Err(Error::Invalid {
                what: "vertex shader output",
                why: "exceeds shader model 3 output register capacity",
            });
        }
    }
    Ok(())
}

fn referenced_members(
    bodies: &BTreeMap<usize, Result<FunctionBody, Error>>,
    target_struct: usize,
    order: &[(usize, FunctionSource)],
) -> BTreeSet<usize> {
    let mut used = BTreeSet::new();
    for (fn_idx, _) in order {
        let Some(Ok(body)) = bodies.get(fn_idx) else {
            continue;
        };
        if let Some(stmt) = &body.statement {
            collect_stmt_member_refs(stmt, target_struct, &mut used);
        }
    }
    used
}

fn collect_stmt_member_refs(
    statement: &Statement,
    target_struct: usize,
    used: &mut BTreeSet<usize>,
) {
    let mut stack = vec![statement];
    while let Some(stmt) = stack.pop() {
        match stmt {
            Statement::Block { statements, .. } => stack.extend(statements.iter()),
            Statement::Declaration {
                initializer: Some(expr),
                ..
            }
            | Statement::Expression(expr)
            | Statement::Return(Some(expr)) => collect_expr_member_refs(expr, target_struct, used),
            Statement::If {
                condition,
                then,
                otherwise,
                ..
            } => {
                collect_expr_member_refs(condition, target_struct, used);
                stack.push(then);
                if let Some(other) = otherwise {
                    stack.push(other);
                }
            }
            Statement::While {
                condition, body, ..
            }
            | Statement::Do {
                condition, body, ..
            }
            | Statement::Switch {
                selector: condition,
                body,
                ..
            } => {
                collect_expr_member_refs(condition, target_struct, used);
                stack.push(body);
            }
            Statement::For {
                initializers,
                condition,
                iterators,
                body,
                ..
            } => {
                if let Some(expr) = condition {
                    collect_expr_member_refs(expr, target_struct, used);
                }
                stack.extend(initializers.iter());
                stack.extend(iterators.iter());
                stack.push(body);
            }
            Statement::Declaration {
                initializer: None, ..
            }
            | Statement::Case(_)
            | Statement::Break
            | Statement::Continue
            | Statement::Discard
            | Statement::Return(None)
            | Statement::Empty => {}
        }
    }
}

fn collect_expr_member_refs(
    expression: &Expression,
    target_struct: usize,
    used: &mut BTreeSet<usize>,
) {
    for seq in &expression.sequences {
        if let Sequence::Member { member, hstruct } = *seq
            && usize::from(hstruct) == target_struct
        {
            used.insert(usize::from(member));
        }
    }
}

fn flatten_member_scalars(
    prefix: &str,
    variable: &Variable,
    structs: &BTreeMap<usize, Vec<Variable>>,
    out: &mut Vec<String>,
) {
    let elements = usize::try_from(variable.type_info >> 20)
        .unwrap_or(1)
        .max(1);
    for elem in 0..elements {
        let base = if elements > 1 {
            format!("{prefix}[{elem}]")
        } else {
            prefix.to_owned()
        };
        if let Some(slot) = struct_slot(variable) {
            if let Some(members) = structs.get(&slot) {
                for member in members {
                    let m_name = member.name.as_ref().map_or_else(String::new, text_of);
                    flatten_member_scalars(&format!("{base}.{m_name}"), member, structs, out);
                }
            }
            continue;
        }
        let cols = scalar_cols(variable);
        let rows = if variable.ctype == 4 {
            u8::try_from((variable.type_info >> 8) & 0xf)
                .unwrap_or(1)
                .max(1)
        } else {
            1
        };
        if rows > 1 {
            for r in 0..rows {
                for c in 0..cols {
                    out.push(format!("{base}._m{r}{c}"));
                }
            }
        } else if cols <= 1 {
            out.push(base);
        } else {
            for c in 0..cols {
                let comp = ["x", "y", "z", "w"]
                    .get(usize::from(c))
                    .copied()
                    .unwrap_or("x");
                out.push(format!("{base}.{comp}"));
            }
        }
    }
}

fn widen_to_vec4(expr: &str, cols: u8) -> String {
    match cols {
        1 => format!("float4({expr}, 0.0, 0.0, 1.0)"),
        2 => format!("float4({expr}, 0.0, 1.0)"),
        3 => format!("float4({expr}, 1.0)"),
        _ => expr.to_owned(),
    }
}
