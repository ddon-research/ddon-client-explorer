//! Constant-integer evaluation and counted `for`-loop recognition for shader liveness.

use super::bridge_encode::{color_rt_index, encode_mode};
use super::bridge_liveness_expr::{ExprNode, MASK_ALL, MASK_ZW, VarDemand, mask_demand, step_node};
use super::wrapper::{is_vpos_semantic, struct_slot};
use crate::Error;
use crate::shader::{Effect, Expression, FunctionBody, Statement, Variable};
use crate::shader_package::key::States;
use std::collections::BTreeMap;

const MAX_CALL_DEPTH: usize = 32;
const MAX_UNROLL_ITERS: i64 = 64;

/// Context required to determine expression component widths and resolve constant calls.
pub(super) struct ExprTypeCtx<'a> {
    pub(super) effect: &'a Effect,
    pub(super) body: &'a FunctionBody,
    pub(super) bodies: &'a BTreeMap<usize, Result<FunctionBody, Error>>,
    pub(super) structs: &'a BTreeMap<usize, Vec<Variable>>,
    pub(super) states: &'a States,
}

/// Recognized constant-bounded `for` loop (`lo..hi_exclusive` with unit increment).
pub(super) struct CountedFor {
    pub(super) idx_var: u16,
    pub(super) lo: i64,
    pub(super) hi_exclusive: i64,
}

/// Lowers `expr` into an `ExprNode` forest with component widths attached.
pub(super) fn build_expr_nodes(expr: &Expression, ctx: &ExprTypeCtx<'_>) -> Vec<ExprNode> {
    let mut stack = Vec::new();
    for &seq in &expr.sequences {
        let node = step_node(seq, &mut stack, ctx);
        stack.push(node);
    }
    stack
}

/// Evaluates `node` to a constant integer using `const_env` and single-`return` constant helpers.
pub(super) fn eval_const_int(
    node: &ExprNode,
    const_env: &BTreeMap<u16, i64>,
    ctx: &ExprTypeCtx<'_>,
    depth: usize,
) -> Option<i64> {
    if depth > MAX_CALL_DEPTH {
        return None;
    }
    match node {
        ExprNode::ImmInt { val, .. } => Some(*val),
        ExprNode::Local {
            local,
            member: None,
            mask: None,
            is_array: false,
            ..
        } => const_env.get(local).copied(),
        ExprNode::Cast {
            operand: Some(inner),
            ..
        } => eval_const_int(inner, const_env, ctx, depth),
        ExprNode::Construct { args, .. } if args.len() == 1 => {
            eval_const_int(&args[0], const_env, ctx, depth)
        }
        ExprNode::Call { slot, args, .. } => eval_const_call(*slot, args, const_env, ctx, depth),
        ExprNode::Op { operator, args, .. } => {
            eval_const_op(*operator, args, const_env, ctx, depth)
        }
        _ => None,
    }
}

fn eval_const_call(
    slot: u16,
    args: &[ExprNode],
    const_env: &BTreeMap<u16, i64>,
    ctx: &ExprTypeCtx<'_>,
    depth: usize,
) -> Option<i64> {
    let callee_idx = ctx
        .effect
        .slot_function(usize::from(slot), ctx.states)
        .unwrap_or_else(|_| usize::from(slot));
    let callee_body = ctx.bodies.get(&callee_idx)?.as_ref().ok()?;
    let mut callee_env = BTreeMap::new();
    for (idx, arg) in args.iter().enumerate() {
        let param_idx = u16::try_from(idx).ok()?;
        let val = eval_const_int(arg, const_env, ctx, depth)?;
        callee_env.insert(param_idx, val);
    }
    let ret_expr = single_return_expr(callee_body.statement.as_ref()?)?;
    let callee_ctx = ExprTypeCtx {
        effect: ctx.effect,
        body: callee_body,
        bodies: ctx.bodies,
        structs: ctx.structs,
        states: ctx.states,
    };
    let nodes = build_expr_nodes(ret_expr, &callee_ctx);
    let [root] = nodes.as_slice() else {
        return None;
    };
    eval_const_int(root, &callee_env, &callee_ctx, depth + 1)
}

fn single_return_expr(mut stmt: &Statement) -> Option<&Expression> {
    loop {
        match stmt {
            Statement::Return(Some(expr)) => return Some(expr),
            Statement::Block { statements, .. } if statements.len() == 1 => {
                stmt = &statements[0];
            }
            _ => return None,
        }
    }
}

fn eval_const_op(
    operator: u16,
    args: &[ExprNode],
    const_env: &BTreeMap<u16, i64>,
    ctx: &ExprTypeCtx<'_>,
    depth: usize,
) -> Option<i64> {
    if let [arg] = args {
        let v = eval_const_int(arg, const_env, ctx, depth)?;
        return match operator {
            151 => Some(v),
            152 => v.checked_neg(),
            126 => Some(!v),
            33 => Some(i64::from(v == 0)),
            _ => None,
        };
    }
    if operator == 63
        && let [cond, choices] = args
        && let ExprNode::Op {
            operator: 58,
            args: branch_args,
            ..
        } = choices
        && let [then_expr, else_expr] = branch_args.as_slice()
    {
        let c = eval_const_int(cond, const_env, ctx, depth)?;
        return if c != 0 {
            eval_const_int(then_expr, const_env, ctx, depth)
        } else {
            eval_const_int(else_expr, const_env, ctx, depth)
        };
    }
    let [lhs, rhs] = args else {
        return None;
    };
    let lv = eval_const_int(lhs, const_env, ctx, depth)?;
    let rv = eval_const_int(rhs, const_env, ctx, depth)?;
    match operator {
        43 => lv.checked_add(rv),
        45 => lv.checked_sub(rv),
        42 => lv.checked_mul(rv),
        47 => (rv != 0).then(|| lv.checked_div(rv)).flatten(),
        37 => (rv != 0).then(|| lv.checked_rem(rv)).flatten(),
        146 => u32::try_from(rv)
            .ok()
            .filter(|&s| s < 64)
            .and_then(|s| lv.checked_shl(s)),
        147 => u32::try_from(rv)
            .ok()
            .filter(|&s| s < 64)
            .and_then(|s| lv.checked_shr(s)),
        60 => Some(i64::from(lv < rv)),
        62 => Some(i64::from(lv > rv)),
        139 => Some(i64::from(lv <= rv)),
        138 => Some(i64::from(lv >= rv)),
        136 => Some(i64::from(lv == rv)),
        137 => Some(i64::from(lv != rv)),
        38 => Some(lv & rv),
        94 => Some(lv ^ rv),
        124 => Some(lv | rv),
        140 => Some(i64::from(lv != 0 && rv != 0)),
        141 => Some(i64::from(lv != 0 || rv != 0)),
        _ => None,
    }
}

/// Recognizes a counted `for (i = lo; i < hi; i++)` (or `<= hi`, `+= 1`, `i = i + 1`) loop
/// with constant integer bounds `hi - lo <= 64` and an unmodified induction variable.
pub(super) fn parse_counted_for(
    initializers: &[Statement],
    condition: Option<&Expression>,
    iterators: &[Statement],
    loop_body: &Statement,
    const_env: &BTreeMap<u16, i64>,
    ctx: &ExprTypeCtx<'_>,
    depth: usize,
) -> Option<CountedFor> {
    let [init] = initializers else {
        return None;
    };
    let (idx_var, lo) = match init {
        Statement::Declaration {
            variable,
            initializer: Some(init_expr),
        } => {
            let nodes = build_expr_nodes(init_expr, ctx);
            let [root] = nodes.as_slice() else {
                return None;
            };
            (*variable, eval_const_int(root, const_env, ctx, depth)?)
        }
        Statement::Expression(init_expr) => {
            let nodes = build_expr_nodes(init_expr, ctx);
            let [
                ExprNode::Assign {
                    compound: false,
                    lhs,
                    rhs,
                    ..
                },
            ] = nodes.as_slice()
            else {
                return None;
            };
            let var = plain_local(lhs)?;
            (var, eval_const_int(rhs, const_env, ctx, depth)?)
        }
        _ => return None,
    };

    let cond_expr = condition?;
    let cond_nodes = build_expr_nodes(cond_expr, ctx);
    let [
        ExprNode::Op {
            operator,
            args: cond_args,
            ..
        },
    ] = cond_nodes.as_slice()
    else {
        return None;
    };
    let [cond_lhs, cond_rhs] = cond_args.as_slice() else {
        return None;
    };
    let hi_exclusive = if plain_local(cond_lhs) == Some(idx_var) {
        let bound = eval_const_int(cond_rhs, const_env, ctx, depth)?;
        match *operator {
            60 => bound,
            139 => bound.checked_add(1)?,
            _ => return None,
        }
    } else if plain_local(cond_rhs) == Some(idx_var) {
        let bound = eval_const_int(cond_lhs, const_env, ctx, depth)?;
        match *operator {
            62 => bound,
            138 => bound.checked_add(1)?,
            _ => return None,
        }
    } else {
        return None;
    };

    let [iter_stmt] = iterators else {
        return None;
    };
    if !is_unit_increment(iter_stmt, idx_var, const_env, ctx, depth) {
        return None;
    }

    if hi_exclusive > lo && hi_exclusive.saturating_sub(lo) > MAX_UNROLL_ITERS {
        return None;
    }
    if stmt_assigns_var(loop_body, idx_var, ctx) || stmt_has_loop_jump(loop_body, false) {
        return None;
    }

    Some(CountedFor {
        idx_var,
        lo,
        hi_exclusive,
    })
}

fn is_unit_increment(
    stmt: &Statement,
    idx_var: u16,
    const_env: &BTreeMap<u16, i64>,
    ctx: &ExprTypeCtx<'_>,
    depth: usize,
) -> bool {
    let Statement::Expression(expr) = stmt else {
        return false;
    };
    let nodes = build_expr_nodes(expr, ctx);
    match nodes.as_slice() {
        [
            ExprNode::Op {
                operator: 143 | 145,
                args,
                ..
            },
        ] => args.len() == 1 && plain_local(&args[0]) == Some(idx_var),
        [
            ExprNode::Assign {
                compound: true,
                op: 131,
                lhs,
                rhs,
                ..
            },
        ] => {
            plain_local(lhs) == Some(idx_var)
                && eval_const_int(rhs, const_env, ctx, depth) == Some(1)
        }
        [
            ExprNode::Assign {
                compound: false,
                lhs,
                rhs,
                ..
            },
        ] => {
            plain_local(lhs) == Some(idx_var)
                && matches!(
                    rhs.as_ref(),
                    ExprNode::Op { operator: 43, args, .. }
                        if args.len() == 2
                            && ((plain_local(&args[0]) == Some(idx_var)
                                && eval_const_int(&args[1], const_env, ctx, depth) == Some(1))
                                || (plain_local(&args[1]) == Some(idx_var)
                                    && eval_const_int(&args[0], const_env, ctx, depth) == Some(1)))
                )
        }
        _ => false,
    }
}

const fn plain_local(node: &ExprNode) -> Option<u16> {
    match node {
        ExprNode::Local {
            local,
            member: None,
            mask: None,
            is_array: false,
            ..
        } => Some(*local),
        _ => None,
    }
}

fn stmt_has_loop_jump(stmt: &Statement, in_switch: bool) -> bool {
    match stmt {
        Statement::Break => !in_switch,
        Statement::Continue => true,
        Statement::Block { statements, .. } => {
            statements.iter().any(|s| stmt_has_loop_jump(s, in_switch))
        }
        Statement::If {
            then, otherwise, ..
        } => {
            stmt_has_loop_jump(then, in_switch)
                || otherwise
                    .as_deref()
                    .is_some_and(|o| stmt_has_loop_jump(o, in_switch))
        }
        Statement::Switch { body, .. } => stmt_has_loop_jump(body, true),
        Statement::For { .. }
        | Statement::While { .. }
        | Statement::Do { .. }
        | Statement::Declaration { .. }
        | Statement::Expression(_)
        | Statement::Case(_)
        | Statement::Return(_)
        | Statement::Discard
        | Statement::Empty => false,
    }
}

fn stmt_assigns_var(stmt: &Statement, var: u16, ctx: &ExprTypeCtx<'_>) -> bool {
    match stmt {
        Statement::Block { statements, .. } => {
            statements.iter().any(|s| stmt_assigns_var(s, var, ctx))
        }
        Statement::Declaration { variable, .. } => *variable == var,
        Statement::Expression(expr) => build_expr_nodes(expr, ctx)
            .iter()
            .any(|node| node_assigns_var(node, var)),
        Statement::If {
            then, otherwise, ..
        } => {
            stmt_assigns_var(then, var, ctx)
                || otherwise
                    .as_deref()
                    .is_some_and(|o| stmt_assigns_var(o, var, ctx))
        }
        Statement::While { body, .. } | Statement::Do { body, .. } => {
            stmt_assigns_var(body, var, ctx)
        }
        Statement::For {
            initializers,
            iterators,
            body,
            ..
        } => {
            initializers.iter().any(|s| stmt_assigns_var(s, var, ctx))
                || iterators.iter().any(|s| stmt_assigns_var(s, var, ctx))
                || stmt_assigns_var(body, var, ctx)
        }
        Statement::Switch { body, .. } => stmt_assigns_var(body, var, ctx),
        _ => false,
    }
}

fn node_assigns_var(node: &ExprNode, var: u16) -> bool {
    match node {
        ExprNode::Assign { lhs, rhs, .. } => {
            lvalue_mentions_var(lhs, var)
                || node_assigns_var(lhs, var)
                || node_assigns_var(rhs, var)
        }
        ExprNode::Op {
            operator: 142..=145,
            args,
            ..
        } => args
            .iter()
            .any(|a| lvalue_mentions_var(a, var) || node_assigns_var(a, var)),
        ExprNode::Op { args, .. }
        | ExprNode::Call { args, .. }
        | ExprNode::Intrinsic { args, .. }
        | ExprNode::Construct { args, .. } => args.iter().any(|a| node_assigns_var(a, var)),
        ExprNode::Index { base, index, .. } => {
            node_assigns_var(base, var) || node_assigns_var(index, var)
        }
        ExprNode::Cast { operand, .. } => {
            operand.as_deref().is_some_and(|o| node_assigns_var(o, var))
        }
        ExprNode::Other { children, .. } => children.iter().any(|c| node_assigns_var(c, var)),
        ExprNode::Local { .. } | ExprNode::ImmInt { .. } => false,
    }
}

fn lvalue_mentions_var(node: &ExprNode, var: u16) -> bool {
    match node {
        ExprNode::Local { local, .. } => *local == var,
        ExprNode::Index { base, .. } => lvalue_mentions_var(base, var),
        _ => false,
    }
}

/// How control exits the top-level statements of one `switch` arm.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SwitchArmExit {
    Fallthrough,
    Break,
    UnconditionalExit,
}

/// One `case` or `default` arm inside a `Statement::Switch` block.
pub(super) struct SwitchArm<'a> {
    pub(super) statements: &'a [Statement],
    pub(super) exit: SwitchArmExit,
}

/// Partitioned `Statement::Switch` block: optional statements before the first label,
/// each `case` / `default` arm slice, and whether any `default` label is present.
pub(super) struct SwitchParts<'a> {
    pub(super) preamble: &'a [Statement],
    pub(super) arms: Vec<SwitchArm<'a>>,
    pub(super) has_default: bool,
}

/// Partitions a `Statement::Switch` block's statement slice at `Statement::Case` boundaries.
pub(super) fn partition_switch_arms(statements: &[Statement]) -> SwitchParts<'_> {
    let mut case_indices = Vec::new();
    let mut has_default = false;
    for (idx, stmt) in statements.iter().enumerate() {
        if let Statement::Case(label) = stmt {
            case_indices.push(idx);
            if label.is_none() {
                has_default = true;
            }
        }
    }
    let Some(&first_case) = case_indices.first() else {
        return SwitchParts {
            preamble: statements,
            arms: Vec::new(),
            has_default: false,
        };
    };
    let mut arms = Vec::with_capacity(case_indices.len());
    for (pos, &case_idx) in case_indices.iter().enumerate() {
        let start = case_idx + 1;
        let end = case_indices
            .get(pos + 1)
            .copied()
            .unwrap_or(statements.len());
        let slice = &statements[start..end];
        let exit = slice
            .iter()
            .find_map(stmt_arm_exit)
            .unwrap_or(SwitchArmExit::Fallthrough);
        arms.push(SwitchArm {
            statements: slice,
            exit,
        });
    }
    SwitchParts {
        preamble: &statements[..first_case],
        arms,
        has_default,
    }
}

fn stmt_arm_exit(stmt: &Statement) -> Option<SwitchArmExit> {
    match stmt {
        Statement::Break | Statement::Continue => Some(SwitchArmExit::Break),
        Statement::Return(_) | Statement::Discard => Some(SwitchArmExit::UnconditionalExit),
        Statement::Block { statements, .. } => statements.iter().find_map(stmt_arm_exit),
        _ => None,
    }
}

pub(super) fn seed_entry_demands(
    body: &FunctionBody,
    structs: &BTreeMap<usize, Vec<Variable>>,
    encode_targets: u32,
) -> (VarDemand, BTreeMap<u16, VarDemand>) {
    let mut ret_demand = VarDemand::new();
    if body.ret.ctype != 1 {
        if let Some(slot) = struct_slot(&body.ret) {
            if let Some(members) = structs.get(&slot) {
                for (idx, member) in members.iter().enumerate() {
                    if !is_dead_rt_var(member, encode_targets)
                        && let Ok(m) = u16::try_from(idx)
                    {
                        ret_demand.insert(Some(m), MASK_ALL);
                    }
                }
            }
        } else {
            let rt = color_rt_index(&body.ret).unwrap_or(body.ret.sindex);
            if !matches!(encode_mode(encode_targets, rt), 0xa | 0xd) {
                ret_demand.insert(None, MASK_ALL);
            }
        }
    }
    let mut out_demands = BTreeMap::new();
    for (idx, arg) in body
        .locals
        .iter()
        .take(usize::from(body.arguments))
        .enumerate()
    {
        if arg.attr & 0x400 != 0
            && !is_dead_rt_var(arg, encode_targets)
            && let Ok(i) = u16::try_from(idx)
        {
            out_demands.insert(i, mask_demand(MASK_ALL));
        }
    }
    (ret_demand, out_demands)
}

pub(super) fn detect_reads_svpos_zw(
    body: &FunctionBody,
    structs: &BTreeMap<usize, Vec<Variable>>,
    param_demands: &BTreeMap<u16, VarDemand>,
) -> bool {
    for (idx, arg) in body
        .locals
        .iter()
        .take(usize::from(body.arguments))
        .enumerate()
    {
        if arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0 {
            continue;
        }
        let Ok(arg_idx) = u16::try_from(idx) else {
            continue;
        };
        let Some(demand) = param_demands.get(&arg_idx) else {
            continue;
        };
        if is_vpos_semantic(arg) && (demand.get(&None).copied().unwrap_or(0) & MASK_ZW) != 0 {
            return true;
        }
        if let Some(slot) = struct_slot(arg)
            && let Some(members) = structs.get(&slot)
            && struct_reads_svpos_zw(members, demand)
        {
            return true;
        }
    }
    false
}

fn struct_reads_svpos_zw(members: &[Variable], demand: &VarDemand) -> bool {
    let whole = demand.get(&None).copied().unwrap_or(0);
    for (m_idx, member) in members.iter().enumerate() {
        if is_vpos_semantic(member)
            && let Ok(m_u16) = u16::try_from(m_idx)
        {
            let mask = whole | demand.get(&Some(m_u16)).copied().unwrap_or(0);
            if (mask & MASK_ZW) != 0 {
                return true;
            }
        }
    }
    false
}

fn is_dead_rt_var(var: &Variable, encode_targets: u32) -> bool {
    color_rt_index(var).is_some_and(|rt| matches!(encode_mode(encode_targets, rt), 0xa | 0xd))
}
