//! Expression tree representation built from reverse-Polish shader sequences for liveness.

use super::bridge_liveness_const::ExprTypeCtx;
use crate::shader::{Sequence, Variable};
use std::collections::BTreeMap;

/// Component mask (`bit 0 = x, 1 = y, 2 = z, 3 = w`).
pub(super) const MASK_ALL: u8 = 0xf;
pub(super) const MASK_ZW: u8 = 0xc;

/// Live demand on a variable, struct, or array: `None` key = whole value / unknown-index mask,
/// `Some(idx)` = struct member or array element mask.
pub(super) type VarDemand = BTreeMap<Option<u16>, u8>;

/// Live demand per local index in a function.
pub(super) type LocalDemand = BTreeMap<u16, VarDemand>;

#[derive(Clone, Debug)]
pub(super) enum ExprNode {
    Local {
        local: u16,
        member: Option<u16>,
        mask: Option<u8>,
        cols: Option<u8>,
        is_array: bool,
    },
    Index {
        base: Box<ExprNode>,
        index: Box<ExprNode>,
        mask: Option<u8>,
        cols: Option<u8>,
        is_array: bool,
    },
    Assign {
        compound: bool,
        op: u16,
        lhs: Box<ExprNode>,
        rhs: Box<ExprNode>,
        cols: Option<u8>,
    },
    Call {
        slot: u16,
        args: Vec<ExprNode>,
        cols: Option<u8>,
    },
    Intrinsic {
        intrinsic: u16,
        args: Vec<ExprNode>,
        cols: Option<u8>,
    },
    Construct {
        cols: Option<u8>,
        args: Vec<ExprNode>,
    },
    Cast {
        cols: Option<u8>,
        operand: Option<Box<ExprNode>>,
    },
    ImmInt {
        val: i64,
        cols: Option<u8>,
    },
    Op {
        operator: u16,
        args: Vec<ExprNode>,
        cols: Option<u8>,
    },
    Other {
        cols: Option<u8>,
        is_array: Option<bool>,
        children: Vec<ExprNode>,
    },
}

impl ExprNode {
    pub(super) const fn cols(&self) -> Option<u8> {
        match self {
            Self::Local { cols, .. }
            | Self::Index { cols, .. }
            | Self::Assign { cols, .. }
            | Self::Call { cols, .. }
            | Self::Intrinsic { cols, .. }
            | Self::Construct { cols, .. }
            | Self::Cast { cols, .. }
            | Self::ImmInt { cols, .. }
            | Self::Op { cols, .. }
            | Self::Other { cols, .. } => *cols,
        }
    }

    pub(super) const fn is_array(&self) -> Option<bool> {
        match self {
            Self::Local { is_array, .. } | Self::Index { is_array, .. } => Some(*is_array),
            Self::Other { is_array, .. } => *is_array,
            Self::Assign { lhs, .. } => lhs.is_array(),
            Self::Call { cols, .. } => {
                if cols.is_some() {
                    Some(false)
                } else {
                    None
                }
            }
            Self::Intrinsic { .. }
            | Self::Construct { .. }
            | Self::Cast { .. }
            | Self::ImmInt { .. }
            | Self::Op { .. } => Some(false),
        }
    }
}

pub(super) fn step_node(
    seq: Sequence,
    stack: &mut Vec<ExprNode>,
    ctx: &ExprTypeCtx<'_>,
) -> ExprNode {
    match seq {
        Sequence::Variable {
            cbuffer: 0,
            variable,
        } => {
            let var = ctx.body.locals.get(usize::from(variable));
            ExprNode::Local {
                local: variable,
                member: None,
                mask: None,
                cols: var.and_then(var_scalar_cols),
                is_array: var.is_some_and(is_array_var),
            }
        }
        Sequence::Variable { cbuffer, variable } => {
            let (cols, is_array) = cbuffer_var_info(ctx, cbuffer, variable);
            ExprNode::Other {
                cols,
                is_array,
                children: Vec::new(),
            }
        }
        Sequence::Immediate { value, offset } => step_immediate(value, offset, ctx),
        Sequence::System { kind, .. } => ExprNode::Other {
            cols: matches!(kind, 11 | 12).then_some(1),
            is_array: matches!(kind, 11 | 12).then_some(false),
            children: Vec::new(),
        },
        Sequence::DefaultArgument { .. } => ExprNode::Other {
            cols: None,
            is_array: None,
            children: Vec::new(),
        },
        Sequence::Subscript {
            count,
            components,
            rows,
            ..
        } => step_subscript(stack.pop(), count, components, rows),
        Sequence::Member { member, hstruct } => step_member(stack.pop(), member, hstruct, ctx),
        Sequence::Operator {
            arguments,
            operator,
        } => step_operator(stack, operator, arguments),
        Sequence::Function {
            arguments,
            function,
        } => step_function(stack, function, arguments, ctx),
        Sequence::Intrinsic {
            arguments,
            intrinsic,
        } => {
            let args = pop_nodes(stack, usize::from(arguments));
            let cols = intrinsic_cols(intrinsic, &args);
            ExprNode::Intrinsic {
                intrinsic,
                args,
                cols,
            }
        }
        Sequence::Method {
            arguments,
            function,
        } => step_method(stack, function, arguments),
        Sequence::Cast(value) => ExprNode::Cast {
            cols: value_scalar_cols(value.class, value.cols),
            operand: stack.pop().map(Box::new),
        },
        Sequence::StructCast { .. } => ExprNode::Other {
            cols: None,
            is_array: None,
            children: stack.pop().into_iter().collect(),
        },
        Sequence::Construct { arguments, value } => ExprNode::Construct {
            cols: value_scalar_cols(value.class, value.cols),
            args: pop_nodes(stack, usize::from(arguments)),
        },
        Sequence::ImmediateConstruct { arguments, .. } => ExprNode::Other {
            cols: None,
            is_array: None,
            children: pop_nodes(stack, usize::from(arguments)),
        },
    }
}

fn step_function(
    stack: &mut Vec<ExprNode>,
    function: u16,
    arguments: u16,
    ctx: &ExprTypeCtx<'_>,
) -> ExprNode {
    let args = pop_nodes(stack, usize::from(arguments));
    let callee_idx = ctx
        .effect
        .slot_function(usize::from(function), ctx.states)
        .unwrap_or_else(|_| usize::from(function));
    let cols = ctx
        .bodies
        .get(&callee_idx)
        .and_then(|res| res.as_ref().ok())
        .and_then(|b| var_scalar_cols(&b.ret));
    ExprNode::Call {
        slot: function,
        args,
        cols,
    }
}

fn step_method(stack: &mut Vec<ExprNode>, function: u16, arguments: u16) -> ExprNode {
    let args = pop_nodes(stack, usize::from(arguments.saturating_add(1)));
    let cols = match function {
        96 | 97 | 98 | 100 | 101 | 102 => Some(4),
        99 => Some(1),
        _ => None,
    };
    ExprNode::Other {
        cols,
        is_array: cols.map(|_| false),
        children: args,
    }
}

fn step_immediate(value: crate::shader::ValueType, offset: u16, ctx: &ExprTypeCtx<'_>) -> ExprNode {
    let cols = value_scalar_cols(value.class, value.cols);
    if value.class == 2
        && matches!(value.data, 3..=5)
        && let Some(&word) = ctx.body.immediates.get(usize::from(offset))
    {
        let val = match value.data {
            4 => i64::from(word.cast_signed()),
            5 => i64::from(word),
            _ => i64::from(word != 0),
        };
        return ExprNode::ImmInt { val, cols };
    }
    ExprNode::Other {
        cols,
        is_array: cols.map(|_| false),
        children: Vec::new(),
    }
}

fn step_member(
    base: Option<ExprNode>,
    member: u16,
    hstruct: u16,
    ctx: &ExprTypeCtx<'_>,
) -> ExprNode {
    let m_var = ctx
        .structs
        .get(&usize::from(hstruct))
        .and_then(|ms| ms.get(usize::from(member)));
    let cols = m_var.and_then(var_scalar_cols);
    let is_array = m_var.map(is_array_var);
    if let Some(ExprNode::Local {
        local,
        member: None,
        mask: None,
        is_array: false,
        ..
    }) = base
    {
        ExprNode::Local {
            local,
            member: Some(member),
            mask: None,
            cols,
            is_array: is_array.unwrap_or(false),
        }
    } else {
        ExprNode::Other {
            cols,
            is_array,
            children: base.into_iter().collect(),
        }
    }
}

fn step_subscript(base: Option<ExprNode>, count: u8, components: [u8; 4], rows: u8) -> ExprNode {
    let out_cols = (count > 0).then(|| count.min(4));
    if rows <= 1 {
        match base {
            Some(ExprNode::Local {
                local,
                member,
                mask: prev_mask,
                is_array: false,
                ..
            }) => {
                let m = compose_swizzle_mask(prev_mask, count, components);
                return ExprNode::Local {
                    local,
                    member,
                    mask: Some(m),
                    cols: out_cols,
                    is_array: false,
                };
            }
            Some(ExprNode::Index {
                base: inner_base,
                index,
                mask: prev_mask,
                ..
            }) => {
                let m = compose_swizzle_mask(prev_mask, count, components);
                return ExprNode::Index {
                    base: inner_base,
                    index,
                    mask: Some(m),
                    cols: out_cols,
                    is_array: false,
                };
            }
            _ => {}
        }
    }
    ExprNode::Other {
        cols: out_cols,
        is_array: out_cols.map(|_| false),
        children: base.into_iter().collect(),
    }
}

fn compose_swizzle_mask(prev_mask: Option<u8>, count: u8, components: [u8; 4]) -> u8 {
    let mut m = 0u8;
    for &c in components.iter().take(usize::from(count.min(4))) {
        let bit = prev_mask.map_or(c & 3, |pm| nth_set_bit(pm, c & 3));
        m |= 1u8 << (bit & 3);
    }
    m
}

fn step_operator(stack: &mut Vec<ExprNode>, operator: u16, arguments: u16) -> ExprNode {
    let arity = operator_arity(operator, arguments);
    let mut ops = pop_nodes(stack, usize::from(arity));
    if operator == 91 && ops.len() == 2 {
        let index = ops.pop();
        let base = ops.pop();
        if let (Some(base), Some(index)) = (base, index) {
            let elem_cols = match (base.is_array(), base.cols()) {
                (Some(true), Some(c)) => Some(c),
                (Some(false), Some(_)) => Some(1),
                _ => None,
            };
            return ExprNode::Index {
                base: Box::new(base),
                index: Box::new(index),
                mask: None,
                cols: elem_cols,
                is_array: false,
            };
        }
        return ExprNode::Other {
            cols: None,
            is_array: None,
            children: Vec::new(),
        };
    }
    if (operator == 61 || is_compound_assign(operator)) && ops.len() == 2 {
        let mut it = ops.into_iter();
        if let (Some(lhs), Some(rhs)) = (it.next(), it.next()) {
            let cols = lhs.cols();
            return ExprNode::Assign {
                compound: operator != 61,
                op: operator,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                cols,
            };
        }
        return ExprNode::Other {
            cols: None,
            is_array: None,
            children: Vec::new(),
        };
    }
    let cols = operator_cols(operator, &ops);
    ExprNode::Op {
        operator,
        args: ops,
        cols,
    }
}

fn operator_cols(operator: u16, args: &[ExprNode]) -> Option<u8> {
    match operator {
        151 | 152 | 126 | 33 | 142 | 143 | 144 | 145 => args.first().and_then(ExprNode::cols),
        42 | 47 | 37 | 43 | 45 | 146 | 147 | 60 | 62 | 139 | 138 | 136 | 137 | 38 | 94 | 124
        | 140 | 141 => match (
            args.first().and_then(ExprNode::cols),
            args.get(1).and_then(ExprNode::cols),
        ) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (Some(a), None) if a > 1 => Some(a),
            (None, Some(b)) if b > 1 => Some(b),
            _ => None,
        },
        58 => match (
            args.first().and_then(ExprNode::cols),
            args.get(1).and_then(ExprNode::cols),
        ) {
            (Some(a), Some(b)) => Some(a.max(b)),
            _ => None,
        },
        63 => args.get(1).and_then(ExprNode::cols),
        _ => None,
    }
}

fn intrinsic_cols(intrinsic: u16, args: &[ExprNode]) -> Option<u8> {
    match intrinsic {
        3 | 4 | 21 | 22 | 23 | 38 => Some(1),
        16 => Some(3),
        72..=91 => Some(4),
        1
        | 2
        | 6
        | 9
        | 11
        | 14
        | 15
        | 18
        | 19
        | 20
        | 24
        | 25
        | 27
        | 29
        | 31
        | 41..=43
        | 49
        | 51
        | 54..=58
        | 60
        | 62
        | 64
        | 65
        | 68..=71
        | 93 => args.first().and_then(ExprNode::cols),
        10 | 12 | 28 | 39 | 44 | 45 | 50 | 61 | 63 | 66 | 67 => {
            if args.iter().all(|a| a.cols().is_some()) {
                args.iter().filter_map(ExprNode::cols).max()
            } else {
                None
            }
        }
        _ => None,
    }
}

fn var_scalar_cols(var: &Variable) -> Option<u8> {
    value_scalar_cols(
        var.ctype,
        u8::try_from((var.type_info >> 4) & 0xf).unwrap_or(1),
    )
}

const fn value_scalar_cols(class: u8, cols: u8) -> Option<u8> {
    match class {
        2 => Some(1),
        3 => Some(if cols == 0 {
            1
        } else if cols > 4 {
            4
        } else {
            cols
        }),
        _ => None,
    }
}

const fn is_array_var(var: &Variable) -> bool {
    var.ctype != 5 && (var.type_info >> 20) > 1
}

fn cbuffer_var_info(
    ctx: &ExprTypeCtx<'_>,
    cbuffer: u16,
    variable: u16,
) -> (Option<u8>, Option<bool>) {
    let Some(obj) = ctx.effect.object(usize::from(cbuffer)) else {
        return (None, None);
    };
    if obj.kind != crate::shader::CBUFFER {
        return (None, None);
    }
    let Some(cb) = obj.constant_buffer() else {
        return (None, None);
    };
    let Some(var) = cb.variables.get(usize::from(variable)) else {
        return (None, None);
    };
    (var_scalar_cols(var), Some(is_array_var(var)))
}

fn pop_nodes(stack: &mut Vec<ExprNode>, count: usize) -> Vec<ExprNode> {
    let from = stack.len().saturating_sub(count);
    stack.split_off(from)
}

const fn operator_arity(optype: u16, arguments: u16) -> u16 {
    if arguments != 0 {
        return arguments;
    }
    match optype {
        143 | 142 | 145 | 144 | 126 | 33 | 151 | 152 => 1,
        _ => 2,
    }
}

const fn is_compound_assign(op: u16) -> bool {
    matches!(
        op,
        128 | 129 | 130 | 131 | 132 | 133 | 134 | 135 | 148 | 149
    )
}

fn nth_set_bit(mask: u8, n: u8) -> u8 {
    let mut seen = 0u8;
    for bit in 0..4u8 {
        if (mask >> bit) & 1 != 0 {
            if seen == n {
                return bit;
            }
            seen += 1;
        }
    }
    n
}

pub(super) const fn const_comp_mask(const_idx: Option<i64>) -> u8 {
    match const_idx {
        Some(c) if c >= 0 && c < 4 => 1u8 << c,
        _ => MASK_ALL,
    }
}

pub(super) const fn cols_mask(cols: u8) -> u8 {
    match cols {
        0 => 0,
        1 => 0x1,
        2 => 0x3,
        3 => 0x7,
        _ => MASK_ALL,
    }
}

pub(super) fn record_local_demand(
    local: u16,
    member: Option<u16>,
    mask: Option<u8>,
    demand: &VarDemand,
    is_demanded: bool,
    live: &mut LocalDemand,
) {
    if !is_demanded {
        return;
    }
    let entry = live.entry(local).or_default();
    if let Some(m) = member {
        let bits = mask.unwrap_or_else(|| {
            demand.get(&Some(m)).copied().unwrap_or(0) | demand.get(&None).copied().unwrap_or(0)
        });
        *entry.entry(Some(m)).or_default() |= if bits == 0 { MASK_ALL } else { bits };
    } else if let Some(sub) = mask {
        *entry.entry(None).or_default() |= sub;
    } else {
        merge_var_demand(entry, demand);
        if demand.is_empty() {
            *entry.entry(None).or_default() |= MASK_ALL;
        }
    }
}

pub(super) fn lvalue_demand(
    lhs: &ExprNode,
    live: &LocalDemand,
    expr_demand: &VarDemand,
    expr_is_demanded: bool,
) -> (bool, VarDemand) {
    match lhs {
        ExprNode::Local {
            local,
            member: Some(m),
            mask,
            ..
        } => {
            let stored = live.get(local).map_or(0, |vd| {
                vd.get(&Some(*m)).copied().unwrap_or(0) | vd.get(&None).copied().unwrap_or(0)
            });
            let expr_bits = if expr_is_demanded {
                expr_demand.get(&None).copied().unwrap_or(MASK_ALL)
            } else {
                0
            };
            let wanted = if let Some(sub) = mask {
                (stored | expr_bits) & *sub
            } else {
                stored | expr_bits
            };
            let rhs_mask = if mask.is_some() {
                if wanted == 0 { 0 } else { MASK_ALL }
            } else {
                wanted
            };
            (wanted != 0, mask_demand(rhs_mask))
        }
        ExprNode::Local {
            local,
            member: None,
            mask,
            ..
        } => {
            let mut out = live.get(local).cloned().unwrap_or_default();
            if expr_is_demanded {
                merge_var_demand(&mut out, expr_demand);
            }
            if let Some(sub) = mask {
                let stored = out.get(&None).copied().unwrap_or(0) & *sub;
                return (
                    stored != 0,
                    mask_demand(if stored == 0 { 0 } else { MASK_ALL }),
                );
            }
            let non_empty = out.values().any(|&v| v != 0);
            (non_empty, out)
        }
        _ => (true, mask_demand(MASK_ALL)),
    }
}

pub(super) fn kill_lvalue(lhs: &ExprNode, live: &mut LocalDemand) {
    if let ExprNode::Local {
        local,
        member,
        mask,
        ..
    } = lhs
        && let Some(vd) = live.get_mut(local)
    {
        match (member, mask) {
            (Some(m), None) => {
                vd.remove(&Some(*m));
            }
            (Some(m), Some(sub)) => {
                if let Some(bits) = vd.get_mut(&Some(*m)) {
                    *bits &= !*sub;
                    if *bits == 0 {
                        vd.remove(&Some(*m));
                    }
                }
            }
            (None, None) => {
                live.remove(local);
            }
            (None, Some(sub)) => {
                if let Some(bits) = vd.get_mut(&None) {
                    *bits &= !*sub;
                    if *bits == 0 {
                        vd.remove(&None);
                    }
                }
            }
        }
    }
}

pub(super) fn mask_demand(mask: u8) -> VarDemand {
    let mut vd = VarDemand::new();
    if mask != 0 {
        vd.insert(None, mask);
    }
    vd
}

pub(super) fn merge_var_demand(dst: &mut VarDemand, src: &VarDemand) {
    for (&k, &v) in src {
        *dst.entry(k).or_default() |= v;
    }
}

pub(super) fn merge_local_demand(dst: &mut LocalDemand, src: &LocalDemand) {
    for (&k, vd) in src {
        merge_var_demand(dst.entry(k).or_default(), vd);
    }
}
