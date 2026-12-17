//! Interprocedural backward liveness analysis over Direct3D 9 pixel shader ASTs.
//!
//! Determines which input parameters / struct members (and component masks of `SV_Position`)
//! reach pixel outputs, `clip`/`discard`, or control flow under a request's resolved `States`.

use super::bridge_liveness_expr::{ExprNode, step_node};
use super::wrapper::is_vpos_semantic;
use crate::Error;
use crate::shader::{Effect, Expression, FunctionBody, Statement, Variable};
use crate::shader_package::key::States;
use std::collections::BTreeMap;

const MAX_CALL_DEPTH: usize = 32;
const INTRINSIC_CLIP: u16 = 14;

/// Component mask (`bit 0 = x, 1 = y, 2 = z, 3 = w`).
pub(super) const MASK_ALL: u8 = 0xf;
pub(super) const MASK_ZW: u8 = 0xc;

/// Live demand on a variable or struct: `None` key = whole non-struct value mask,
/// `Some(member_idx)` = struct member mask.
pub(super) type VarDemand = BTreeMap<Option<u16>, u8>;

/// Live demand per local index in a function.
type LocalDemand = BTreeMap<u16, VarDemand>;

/// Summary of what a pixel shader entry reads from its input parameters.
#[derive(Clone, Debug, Default)]
pub(super) struct PixelInputUsage {
    /// For each entry parameter index `0..arguments`, demanded `(member_opt -> comp_mask)`.
    pub(super) params: BTreeMap<u16, VarDemand>,
    /// True if any `VPOS` / `SV_Position` input parameter or struct member reads `.z` or `.w`.
    pub(super) reads_svpos_zw: bool,
}

impl PixelInputUsage {
    /// Whether member `member_idx` of entry input struct parameter `arg_idx` is demanded.
    pub(super) fn is_struct_member_live(&self, arg_idx: u16, member_idx: u16) -> bool {
        let Some(demand) = self.params.get(&arg_idx) else {
            return false;
        };
        demand.get(&None).copied().unwrap_or(0) != 0
            || demand.get(&Some(member_idx)).copied().unwrap_or(0) != 0
    }

    /// Whether entry input parameter `arg_idx` has any live component demand.
    pub(super) fn is_param_live(&self, arg_idx: u16) -> bool {
        self.params
            .get(&arg_idx)
            .is_some_and(|demand| demand.values().any(|&mask| mask != 0))
    }
}

/// Analyzes `ps_entry` under `states` and returns its live input parameter/member usage.
pub(super) fn analyze_pixel_inputs(
    effect: &Effect,
    ps_entry: usize,
    bodies: &BTreeMap<usize, Result<FunctionBody, Error>>,
    structs: &BTreeMap<usize, Vec<Variable>>,
    states: &States,
) -> PixelInputUsage {
    let Some(Ok(body)) = bodies.get(&ps_entry) else {
        return PixelInputUsage::default();
    };
    let mut ret_demand = VarDemand::new();
    if body.ret.ctype != 1 {
        ret_demand.insert(None, MASK_ALL);
        if let Some(slot) = struct_slot(&body.ret)
            && let Some(members) = structs.get(&slot)
        {
            for idx in 0..members.len() {
                if let Ok(m) = u16::try_from(idx) {
                    ret_demand.insert(Some(m), MASK_ALL);
                }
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
            && let Ok(i) = u16::try_from(idx)
        {
            let mut vd = VarDemand::new();
            vd.insert(None, MASK_ALL);
            out_demands.insert(i, vd);
        }
    }
    let mut analyzer = Analyzer {
        effect,
        bodies,
        states,
        memo: BTreeMap::new(),
    };
    let res = analyzer.analyze_fn(ps_entry, &ret_demand, &out_demands, 0);
    let mut reads_svpos_zw = false;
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
        let Some(demand) = res.param_demands.get(&arg_idx) else {
            continue;
        };
        if is_vpos_semantic(arg) && (demand.get(&None).copied().unwrap_or(0) & MASK_ZW) != 0 {
            reads_svpos_zw = true;
        }
        if let Some(slot) = struct_slot(arg)
            && let Some(members) = structs.get(&slot)
        {
            let whole = demand.get(&None).copied().unwrap_or(0);
            for (m_idx, member) in members.iter().enumerate() {
                if is_vpos_semantic(member)
                    && let Ok(m_u16) = u16::try_from(m_idx)
                {
                    let mask = whole | demand.get(&Some(m_u16)).copied().unwrap_or(0);
                    if (mask & MASK_ZW) != 0 {
                        reads_svpos_zw = true;
                    }
                }
            }
        }
    }
    PixelInputUsage {
        params: res.param_demands,
        reads_svpos_zw,
    }
}

type MemoKey = (
    usize,
    Vec<(Option<u16>, u8)>,
    Vec<(u16, Vec<(Option<u16>, u8)>)>,
);

#[derive(Clone, Default)]
struct FnResult {
    param_demands: BTreeMap<u16, VarDemand>,
    has_side_effect: bool,
}

struct Analyzer<'a> {
    effect: &'a Effect,
    bodies: &'a BTreeMap<usize, Result<FunctionBody, Error>>,
    states: &'a States,
    memo: BTreeMap<MemoKey, FnResult>,
}

impl Analyzer<'_> {
    fn analyze_fn(
        &mut self,
        fn_idx: usize,
        ret_demand: &VarDemand,
        out_demands: &BTreeMap<u16, VarDemand>,
        depth: usize,
    ) -> FnResult {
        if depth > MAX_CALL_DEPTH {
            return FnResult::default();
        }
        let key: MemoKey = (
            fn_idx,
            ret_demand.iter().map(|(&k, &v)| (k, v)).collect(),
            out_demands
                .iter()
                .map(|(&p, vd)| (p, vd.iter().map(|(&k, &v)| (k, v)).collect()))
                .collect(),
        );
        if let Some(cached) = self.memo.get(&key) {
            return cached.clone();
        }
        let Some(Ok(body)) = self.bodies.get(&fn_idx) else {
            return FnResult::default();
        };
        // Insert conservative empty entry to break any hypothetical cycle.
        self.memo.insert(key.clone(), FnResult::default());

        let mut live: LocalDemand = BTreeMap::new();
        for (&p, vd) in out_demands {
            merge_var_demand(live.entry(p).or_default(), vd);
        }
        let mut has_side_effect = false;
        if let Some(stmt) = &body.statement {
            has_side_effect = self.backward_stmt(stmt, ret_demand, &mut live, depth);
        }

        let mut param_demands = BTreeMap::new();
        for idx in 0..usize::from(body.arguments) {
            if let Ok(p) = u16::try_from(idx)
                && let Some(arg) = body.locals.get(idx)
            {
                let is_out_only = arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0;
                if !is_out_only && let Some(vd) = live.remove(&p) {
                    param_demands.insert(p, vd);
                }
            }
        }
        let result = FnResult {
            param_demands,
            has_side_effect,
        };
        self.memo.insert(key, result.clone());
        result
    }

    fn backward_stmt(
        &mut self,
        stmt: &Statement,
        ret_demand: &VarDemand,
        live: &mut LocalDemand,
        depth: usize,
    ) -> bool {
        match stmt {
            Statement::Block { statements, .. } => statements.iter().rev().fold(false, |eff, s| {
                eff | self.backward_stmt(s, ret_demand, live, depth)
            }),
            Statement::Declaration {
                variable,
                initializer,
            } => {
                let target_demand = live.remove(variable).unwrap_or_default();
                initializer.as_ref().is_some_and(|init| {
                    self.eval_expr(init, &target_demand, !target_demand.is_empty(), live, depth)
                })
            }
            Statement::Expression(expr) => {
                self.eval_expr(expr, &VarDemand::new(), false, live, depth)
            }
            Statement::Return(Some(expr)) => {
                self.eval_expr(expr, ret_demand, !ret_demand.is_empty(), live, depth)
            }
            Statement::Discard => true,
            Statement::If {
                condition,
                then,
                otherwise,
                ..
            } => self.backward_if(
                condition,
                then,
                otherwise.as_deref(),
                ret_demand,
                live,
                depth,
            ),
            Statement::While {
                condition,
                body: loop_body,
                ..
            }
            | Statement::Do {
                condition,
                body: loop_body,
                ..
            } => self.backward_while(condition, loop_body, ret_demand, live, depth),
            Statement::For {
                initializers,
                condition,
                iterators,
                body: loop_body,
                ..
            } => self.backward_for(
                initializers,
                condition.as_ref(),
                iterators,
                loop_body,
                ret_demand,
                live,
                depth,
            ),
            Statement::Switch {
                selector,
                body: sw_body,
                ..
            } => {
                let mut sw_live = live.clone();
                let eff = self.backward_stmt(sw_body, ret_demand, &mut sw_live, depth);
                let sel_needed = eff || sw_live != *live;
                *live = sw_live;
                eff | self.eval_expr(selector, &mask_demand(MASK_ALL), sel_needed, live, depth)
            }
            Statement::Return(None)
            | Statement::Case(_)
            | Statement::Break
            | Statement::Continue
            | Statement::Empty => false,
        }
    }

    fn backward_if(
        &mut self,
        condition: &Expression,
        then: &Statement,
        otherwise: Option<&Statement>,
        ret_demand: &VarDemand,
        live: &mut LocalDemand,
        depth: usize,
    ) -> bool {
        let mut then_live = live.clone();
        let e1 = self.backward_stmt(then, ret_demand, &mut then_live, depth);
        let mut else_live = live.clone();
        let e2 =
            otherwise.is_some_and(|o| self.backward_stmt(o, ret_demand, &mut else_live, depth));
        let cond_needed = e1 || e2 || then_live != *live || else_live != *live;
        *live = then_live;
        merge_local_demand(live, &else_live);
        e1 | e2 | self.eval_expr(condition, &mask_demand(MASK_ALL), cond_needed, live, depth)
    }

    fn backward_while(
        &mut self,
        condition: &Expression,
        loop_body: &Statement,
        ret_demand: &VarDemand,
        live: &mut LocalDemand,
        depth: usize,
    ) -> bool {
        let mut eff = false;
        let mut iter = 0usize;
        loop {
            let prev = live.clone();
            eff |= self.backward_stmt(loop_body, ret_demand, live, depth);
            eff |= self.eval_expr(
                condition,
                &mask_demand(MASK_ALL),
                eff || *live != prev,
                live,
                depth,
            );
            merge_local_demand(live, &prev);
            if *live == prev {
                break;
            }
            iter += 1;
            if iter >= live.len().saturating_mul(16).saturating_add(64) {
                break;
            }
        }
        eff
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "for-loop backward pass carries init/cond/iter/body components"
    )]
    fn backward_for(
        &mut self,
        initializers: &[Statement],
        condition: Option<&Expression>,
        iterators: &[Statement],
        loop_body: &Statement,
        ret_demand: &VarDemand,
        live: &mut LocalDemand,
        depth: usize,
    ) -> bool {
        let mut eff = false;
        let mut iter = 0usize;
        loop {
            let prev = live.clone();
            for it in iterators.iter().rev() {
                eff |= self.backward_stmt(it, ret_demand, live, depth);
            }
            eff |= self.backward_stmt(loop_body, ret_demand, live, depth);
            if let Some(cond) = condition {
                eff |= self.eval_expr(
                    cond,
                    &mask_demand(MASK_ALL),
                    eff || *live != prev,
                    live,
                    depth,
                );
            }
            merge_local_demand(live, &prev);
            if *live == prev {
                break;
            }
            iter += 1;
            if iter >= live.len().saturating_mul(16).saturating_add(64) {
                break;
            }
        }
        for init in initializers.iter().rev() {
            eff |= self.backward_stmt(init, ret_demand, live, depth);
        }
        eff
    }

    fn eval_expr(
        &mut self,
        expr: &Expression,
        demand: &VarDemand,
        is_demanded: bool,
        live: &mut LocalDemand,
        depth: usize,
    ) -> bool {
        let mut stack: Vec<ExprNode> = Vec::new();
        for &seq in &expr.sequences {
            let node = step_node(seq, &mut stack);
            stack.push(node);
        }
        if stack.len() == 1
            && let Some(root) = stack.pop()
        {
            return self.demand_node(&root, demand, is_demanded, live, depth);
        }
        stack.iter().fold(false, |eff, root| {
            eff | self.demand_node(root, demand, is_demanded, live, depth)
        })
    }

    fn demand_node(
        &mut self,
        node: &ExprNode,
        demand: &VarDemand,
        is_demanded: bool,
        live: &mut LocalDemand,
        depth: usize,
    ) -> bool {
        match node {
            ExprNode::Local {
                local,
                member,
                mask,
            } => {
                record_local_demand(*local, *member, *mask, demand, is_demanded, live);
                false
            }
            ExprNode::Assign { compound, lhs, rhs } => {
                let (lhs_live, lhs_demand) = lvalue_demand(lhs, live, demand, is_demanded);
                if !*compound {
                    kill_lvalue(lhs, live);
                }
                if lhs_live && (*compound || !matches!(lhs.as_ref(), ExprNode::Local { .. })) {
                    self.demand_node(lhs, &lhs_demand, true, live, depth);
                }
                self.demand_node(rhs, &lhs_demand, lhs_live, live, depth)
            }
            ExprNode::Call { slot, args } => {
                self.demand_call(*slot, args, demand, is_demanded, live, depth)
            }
            ExprNode::Intrinsic { intrinsic, args } => {
                let is_clip = *intrinsic == INTRINSIC_CLIP;
                let needed = is_demanded || is_clip;
                args.iter().fold(is_clip, |eff, a| {
                    eff | self.demand_node(a, &mask_demand(MASK_ALL), needed, live, depth)
                })
            }
            ExprNode::Other(children) => children.iter().fold(false, |eff, c| {
                eff | self.demand_node(c, &mask_demand(MASK_ALL), is_demanded, live, depth)
            }),
        }
    }

    fn demand_call(
        &mut self,
        slot: u16,
        args: &[ExprNode],
        demand: &VarDemand,
        is_demanded: bool,
        live: &mut LocalDemand,
        depth: usize,
    ) -> bool {
        let callee_idx = self
            .effect
            .slot_function(usize::from(slot), self.states)
            .unwrap_or_else(|_| usize::from(slot));
        let Some(Ok(callee_body)) = self.bodies.get(&callee_idx) else {
            return args.iter().fold(false, |eff, a| {
                eff | self.demand_node(a, &mask_demand(MASK_ALL), is_demanded, live, depth)
            });
        };
        let mut out_demands = BTreeMap::new();
        let mut any_out_live = false;
        for (i, arg_node) in args.iter().enumerate() {
            let Some(param) = callee_body.locals.get(i) else {
                continue;
            };
            if param.attr & 0x400 != 0
                && let Ok(pi) = u16::try_from(i)
            {
                let (is_out_live, vd) = lvalue_demand(arg_node, live, &VarDemand::new(), false);
                if is_out_live {
                    any_out_live = true;
                    out_demands.insert(pi, vd);
                }
                if param.attr & 0x800 == 0 {
                    kill_lvalue(arg_node, live);
                }
            }
        }
        let call_ret = if is_demanded {
            demand.clone()
        } else {
            VarDemand::new()
        };
        let fn_res = self.analyze_fn(callee_idx, &call_ret, &out_demands, depth + 1);
        let mut eff = fn_res.has_side_effect;
        let needed = is_demanded || any_out_live || fn_res.has_side_effect;
        for (i, arg_node) in args.iter().enumerate() {
            let arg_d = u16::try_from(i)
                .ok()
                .and_then(|pi| fn_res.param_demands.get(&pi));
            if let Some(vd) = arg_d {
                eff |= self.demand_node(arg_node, vd, needed, live, depth);
            }
        }
        eff
    }
}

fn record_local_demand(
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

fn lvalue_demand(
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

fn kill_lvalue(lhs: &ExprNode, live: &mut LocalDemand) {
    if let ExprNode::Local {
        local,
        member,
        mask,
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

fn mask_demand(mask: u8) -> VarDemand {
    let mut vd = VarDemand::new();
    if mask != 0 {
        vd.insert(None, mask);
    }
    vd
}

fn merge_var_demand(dst: &mut VarDemand, src: &VarDemand) {
    for (&k, &v) in src {
        *dst.entry(k).or_default() |= v;
    }
}

fn merge_local_demand(dst: &mut LocalDemand, src: &LocalDemand) {
    for (&k, vd) in src {
        merge_var_demand(dst.entry(k).or_default(), vd);
    }
}

fn struct_slot(variable: &Variable) -> Option<usize> {
    if variable.ctype == 5 {
        usize::try_from(variable.type_info & 0xfff).ok()
    } else {
        None
    }
}
