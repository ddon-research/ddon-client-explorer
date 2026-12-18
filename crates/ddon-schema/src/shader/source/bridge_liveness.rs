//! Interprocedural backward liveness analysis over Direct3D 9 pixel shader ASTs.
//!
//! Determines which input parameters / struct members (and component masks of `SV_Position`)
//! reach pixel outputs, `clip`/`discard`, or control flow under a request's resolved `States`.

use super::bridge_liveness_const::{
    ExprTypeCtx, SwitchArmExit, build_expr_nodes, detect_reads_svpos_zw, eval_const_int,
    parse_counted_for, partition_switch_arms, seed_entry_demands,
};
use super::bridge_liveness_expr::{
    ExprNode, LocalDemand, MASK_ALL, VarDemand, cols_mask, const_comp_mask, kill_lvalue,
    lvalue_demand, mask_demand, merge_local_demand, merge_var_demand, record_local_demand,
};
use crate::Error;
use crate::shader::{Effect, Expression, FunctionBody, Statement, Variable};
use crate::shader_package::key::States;
use std::collections::BTreeMap;

const MAX_CALL_DEPTH: usize = 32;
const INTRINSIC_CLIP: u16 = 14;

/// Summary of what a pixel shader entry reads from its input parameters.
#[derive(Clone, Debug, Default)]
pub(super) struct PixelInputUsage {
    /// For each entry parameter index `0..arguments`, demanded `(member_or_elem_opt -> comp_mask)`.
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

    /// Live prefix length `max_live_elem + 1` for array entry parameter `arg_idx`
    /// (`0` if dead; `decl_elements` if a whole-array / non-constant index `None` mask is set).
    pub(super) fn live_array_elements(&self, arg_idx: u16, decl_elements: usize) -> usize {
        let Some(demand) = self.params.get(&arg_idx) else {
            return 0;
        };
        if demand.get(&None).copied().unwrap_or(0) != 0 {
            return decl_elements;
        }
        let mut max_elem: Option<usize> = None;
        for (&key, &mask) in demand {
            if mask != 0
                && let Some(elem) = key
            {
                let idx = usize::from(elem);
                if idx < decl_elements {
                    max_elem = Some(max_elem.map_or(idx, |m| m.max(idx)));
                } else {
                    return decl_elements;
                }
            }
        }
        max_elem.map_or(0, |m| (m + 1).min(decl_elements))
    }
}

/// Analyzes `ps_entry` under `states` and `encode_targets`, returning its live input usage.
pub(super) fn analyze_pixel_inputs(
    effect: &Effect,
    ps_entry: usize,
    bodies: &BTreeMap<usize, Result<FunctionBody, Error>>,
    structs: &BTreeMap<usize, Vec<Variable>>,
    states: &States,
    encode_targets: u32,
) -> PixelInputUsage {
    let Some(Ok(body)) = bodies.get(&ps_entry) else {
        return PixelInputUsage::default();
    };
    let (ret_demand, out_demands) = seed_entry_demands(body, structs, encode_targets);
    let mut analyzer = Analyzer {
        effect,
        bodies,
        structs,
        states,
        memo: BTreeMap::new(),
    };
    let res = analyzer.analyze_fn(ps_entry, &ret_demand, &out_demands, 0);
    let reads_svpos_zw = detect_reads_svpos_zw(body, structs, &res.param_demands);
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
    structs: &'a BTreeMap<usize, Vec<Variable>>,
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
        self.memo.insert(key.clone(), FnResult::default());

        let mut live: LocalDemand = BTreeMap::new();
        for (&p, vd) in out_demands {
            merge_var_demand(live.entry(p).or_default(), vd);
        }
        let mut walk = BodyWalk {
            analyzer: self,
            body,
            ret_demand,
            out_demands,
            live,
            return_observed: false,
            const_env: BTreeMap::new(),
            switch_break_live: None,
            depth,
        };
        let has_side_effect = body
            .statement
            .as_ref()
            .is_some_and(|stmt| walk.backward_stmt(stmt));

        let mut param_demands = BTreeMap::new();
        for idx in 0..usize::from(body.arguments) {
            if let Ok(p) = u16::try_from(idx)
                && let Some(arg) = body.locals.get(idx)
            {
                let is_out_only = arg.attr & 0x400 != 0 && arg.attr & 0x800 == 0;
                if !is_out_only && let Some(vd) = walk.live.remove(&p) {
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
}

struct BodyWalk<'a, 'b> {
    analyzer: &'a mut Analyzer<'b>,
    body: &'b FunctionBody,
    ret_demand: &'a VarDemand,
    out_demands: &'a BTreeMap<u16, VarDemand>,
    live: LocalDemand,
    return_observed: bool,
    const_env: BTreeMap<u16, i64>,
    switch_break_live: Option<LocalDemand>,
    depth: usize,
}

impl BodyWalk<'_, '_> {
    fn type_ctx(&self) -> ExprTypeCtx<'_> {
        ExprTypeCtx {
            effect: self.analyzer.effect,
            body: self.body,
            bodies: self.analyzer.bodies,
            structs: self.analyzer.structs,
            states: self.analyzer.states,
        }
    }

    fn backward_stmt(&mut self, stmt: &Statement) -> bool {
        match stmt {
            Statement::Block { statements, .. } => statements
                .iter()
                .rev()
                .fold(false, |eff, s| eff | self.backward_stmt(s)),
            Statement::Declaration {
                variable,
                initializer,
            } => {
                let target_demand = self.live.remove(variable).unwrap_or_default();
                initializer.as_ref().is_some_and(|init| {
                    self.eval_expr(init, &target_demand, !target_demand.is_empty())
                })
            }
            Statement::Expression(expr) => self.eval_expr(expr, &VarDemand::new(), false),
            Statement::Return(opt_expr) => {
                self.live.clear();
                for (&p, vd) in self.out_demands {
                    merge_var_demand(self.live.entry(p).or_default(), vd);
                }
                if !self.out_demands.is_empty()
                    || (opt_expr.is_some() && !self.ret_demand.is_empty())
                {
                    self.return_observed = true;
                }
                opt_expr.as_ref().is_some_and(|expr| {
                    self.eval_expr(expr, self.ret_demand, !self.ret_demand.is_empty())
                })
            }
            Statement::Discard => {
                self.return_observed = true;
                true
            }
            Statement::If {
                condition,
                then,
                otherwise,
                ..
            } => self.backward_if(condition, then, otherwise.as_deref()),
            Statement::While {
                condition,
                body: loop_body,
                ..
            }
            | Statement::Do {
                condition,
                body: loop_body,
                ..
            } => self.backward_while(condition, loop_body),
            Statement::For {
                initializers,
                condition,
                iterators,
                body: loop_body,
                ..
            } => self.backward_for(initializers, condition.as_ref(), iterators, loop_body),
            Statement::Switch {
                selector,
                body: sw_body,
                ..
            } => self.backward_switch(selector, sw_body),
            Statement::Break => {
                if let Some(break_live) = &self.switch_break_live {
                    self.live = break_live.clone();
                }
                false
            }
            Statement::Case(_) | Statement::Continue | Statement::Empty => false,
        }
    }

    fn backward_switch(&mut self, selector: &Expression, sw_body: &Statement) -> bool {
        let Statement::Block { statements, .. } = sw_body else {
            let saved_live = self.live.clone();
            let saved_ret = std::mem::replace(&mut self.return_observed, false);
            let eff = self.backward_stmt(sw_body);
            let arm_ret = self.return_observed;
            self.return_observed = saved_ret || arm_ret;
            let sel_needed = eff || arm_ret || self.live != saved_live;
            return eff | self.eval_expr(selector, &mask_demand(MASK_ALL), sel_needed);
        };
        let parts = partition_switch_arms(statements);
        if parts.arms.is_empty() {
            return self.eval_expr(selector, &mask_demand(MASK_ALL), false);
        }
        let saved_live = self.live.clone();
        let saved_ret = std::mem::replace(&mut self.return_observed, false);
        let prev_break = self.switch_break_live.replace(saved_live.clone());
        let mut joined_live = if parts.has_default {
            LocalDemand::new()
        } else {
            saved_live.clone()
        };
        let mut fallthrough_live = saved_live.clone();
        let mut eff = false;
        let mut any_arm_changed = false;
        let mut any_arm_ret = false;
        for arm in parts.arms.iter().rev() {
            self.live = match arm.exit {
                SwitchArmExit::Break => saved_live.clone(),
                SwitchArmExit::UnconditionalExit => LocalDemand::new(),
                SwitchArmExit::Fallthrough => fallthrough_live.clone(),
            };
            self.return_observed = false;
            for stmt in arm.statements.iter().rev() {
                eff |= self.backward_stmt(stmt);
            }
            any_arm_ret |= self.return_observed;
            any_arm_changed |= self.live != saved_live;
            merge_local_demand(&mut joined_live, &self.live);
            fallthrough_live = std::mem::take(&mut self.live);
        }
        self.switch_break_live = prev_break;
        self.return_observed = saved_ret || any_arm_ret;
        self.live = joined_live;
        for stmt in parts.preamble {
            if let Statement::Declaration { variable, .. } = stmt {
                self.live.remove(variable);
            }
        }
        let sel_needed = eff || any_arm_changed || any_arm_ret;
        eff | self.eval_expr(selector, &mask_demand(MASK_ALL), sel_needed)
    }

    fn backward_if(
        &mut self,
        condition: &Expression,
        then: &Statement,
        otherwise: Option<&Statement>,
    ) -> bool {
        let entry_live = self.live.clone();
        let saved_ret = std::mem::replace(&mut self.return_observed, false);
        let e1 = self.backward_stmt(then);
        let then_ret = std::mem::replace(&mut self.return_observed, false);
        let then_live = std::mem::replace(&mut self.live, entry_live.clone());
        let e2 = otherwise.is_some_and(|o| self.backward_stmt(o));
        let else_ret = self.return_observed;
        self.return_observed = saved_ret || then_ret || else_ret;
        let cond_needed =
            e1 || e2 || then_ret || else_ret || then_live != entry_live || self.live != entry_live;
        merge_local_demand(&mut self.live, &then_live);
        e1 | e2 | self.eval_expr(condition, &mask_demand(MASK_ALL), cond_needed)
    }

    fn backward_while(&mut self, condition: &Expression, loop_body: &Statement) -> bool {
        let prev_break = self.switch_break_live.take();
        let saved_ret = self.return_observed;
        let mut any_ret = false;
        let mut eff = false;
        let mut iter = 0usize;
        loop {
            let prev = self.live.clone();
            self.return_observed = false;
            eff |= self.backward_stmt(loop_body);
            let iter_ret = self.return_observed;
            any_ret |= iter_ret;
            eff |= self.eval_expr(
                condition,
                &mask_demand(MASK_ALL),
                eff || iter_ret || self.live != prev,
            );
            merge_local_demand(&mut self.live, &prev);
            if self.live == prev {
                break;
            }
            iter += 1;
            if iter >= self.live.len().saturating_mul(16).saturating_add(64) {
                break;
            }
        }
        self.return_observed = saved_ret || any_ret;
        self.switch_break_live = prev_break;
        eff
    }

    fn backward_for(
        &mut self,
        initializers: &[Statement],
        condition: Option<&Expression>,
        iterators: &[Statement],
        loop_body: &Statement,
    ) -> bool {
        let counted = {
            let ctx = self.type_ctx();
            parse_counted_for(
                initializers,
                condition,
                iterators,
                loop_body,
                &self.const_env,
                &ctx,
                0,
            )
        };
        let prev_break = self.switch_break_live.take();
        let saved_ret = self.return_observed;
        if let Some(cf) = counted {
            let mut eff = false;
            let mut any_ret = false;
            let saved = self.const_env.get(&cf.idx_var).copied();
            if cf.hi_exclusive > cf.lo {
                for val in (cf.lo..cf.hi_exclusive).rev() {
                    self.const_env.insert(cf.idx_var, val);
                    let prev = self.live.clone();
                    self.return_observed = false;
                    for it in iterators.iter().rev() {
                        eff |= self.backward_stmt(it);
                    }
                    eff |= self.backward_stmt(loop_body);
                    let iter_ret = self.return_observed;
                    any_ret |= iter_ret;
                    if let Some(cond) = condition {
                        eff |= self.eval_expr(
                            cond,
                            &mask_demand(MASK_ALL),
                            eff || iter_ret || self.live != prev,
                        );
                    }
                }
            }
            if let Some(prev_val) = saved {
                self.const_env.insert(cf.idx_var, prev_val);
            } else {
                self.const_env.remove(&cf.idx_var);
            }
            for init in initializers.iter().rev() {
                eff |= self.backward_stmt(init);
            }
            self.return_observed = saved_ret || any_ret;
            self.switch_break_live = prev_break;
            return eff;
        }

        let mut eff = false;
        let mut any_ret = false;
        let mut iter = 0usize;
        loop {
            let prev = self.live.clone();
            self.return_observed = false;
            for it in iterators.iter().rev() {
                eff |= self.backward_stmt(it);
            }
            eff |= self.backward_stmt(loop_body);
            let iter_ret = self.return_observed;
            any_ret |= iter_ret;
            if let Some(cond) = condition {
                eff |= self.eval_expr(
                    cond,
                    &mask_demand(MASK_ALL),
                    eff || iter_ret || self.live != prev,
                );
            }
            merge_local_demand(&mut self.live, &prev);
            if self.live == prev {
                break;
            }
            iter += 1;
            if iter >= self.live.len().saturating_mul(16).saturating_add(64) {
                break;
            }
        }
        for init in initializers.iter().rev() {
            eff |= self.backward_stmt(init);
        }
        self.return_observed = saved_ret || any_ret;
        self.switch_break_live = prev_break;
        eff
    }

    fn eval_expr(&mut self, expr: &Expression, demand: &VarDemand, is_demanded: bool) -> bool {
        let mut stack = build_expr_nodes(expr, &self.type_ctx());
        if stack.len() == 1
            && let Some(root) = stack.pop()
        {
            return self.demand_node(&root, demand, is_demanded);
        }
        stack.iter().fold(false, |eff, root| {
            eff | self.demand_node(root, demand, is_demanded)
        })
    }

    fn demand_node(&mut self, node: &ExprNode, demand: &VarDemand, is_demanded: bool) -> bool {
        match node {
            ExprNode::Local {
                local,
                member,
                mask,
                ..
            } => {
                record_local_demand(*local, *member, *mask, demand, is_demanded, &mut self.live);
                false
            }
            ExprNode::Index {
                base, index, mask, ..
            } => self.demand_index(base, index, *mask, demand, is_demanded),
            ExprNode::Assign {
                lhs, rhs, compound, ..
            } => self.demand_assign(lhs, rhs, *compound, demand, is_demanded),
            ExprNode::Call { slot, args, .. } => self.demand_call(*slot, args, demand, is_demanded),
            ExprNode::Intrinsic {
                intrinsic, args, ..
            } => {
                let is_clip = *intrinsic == INTRINSIC_CLIP;
                let needed = is_demanded || is_clip;
                args.iter().fold(is_clip, |eff, a| {
                    eff | self.demand_node(a, &mask_demand(MASK_ALL), needed)
                })
            }
            ExprNode::Construct { cols, args } => {
                self.demand_construct(*cols, args, demand, is_demanded)
            }
            ExprNode::Cast { operand, .. } => {
                self.demand_cast(operand.as_deref(), demand, is_demanded)
            }
            ExprNode::ImmInt { .. } => false,
            ExprNode::Op { args, .. } | ExprNode::Other { children: args, .. } => {
                args.iter().fold(false, |eff, c| {
                    eff | self.demand_node(c, &mask_demand(MASK_ALL), is_demanded)
                })
            }
        }
    }

    fn demand_assign(
        &mut self,
        lhs: &ExprNode,
        rhs: &ExprNode,
        compound: bool,
        demand: &VarDemand,
        is_demanded: bool,
    ) -> bool {
        let (lhs_live, lhs_demand) = lvalue_demand(lhs, &self.live, demand, is_demanded);
        if !compound {
            kill_lvalue(lhs, &mut self.live);
        }
        let mut eff = false;
        if lhs_live && (compound || !matches!(lhs, ExprNode::Local { .. })) {
            eff |= self.demand_node(lhs, &lhs_demand, true);
        }
        eff | self.demand_node(rhs, &lhs_demand, lhs_live)
    }

    fn demand_cast(
        &mut self,
        operand: Option<&ExprNode>,
        demand: &VarDemand,
        is_demanded: bool,
    ) -> bool {
        let Some(inner) = operand else {
            return false;
        };
        if !is_demanded {
            return self.demand_node(inner, &VarDemand::new(), false);
        }
        let m = demand.get(&None).copied().unwrap_or(MASK_ALL);
        let inner_mask = match inner.cols() {
            Some(1) | None => {
                if m != 0 {
                    MASK_ALL
                } else {
                    0
                }
            }
            Some(c) => m & cols_mask(c),
        };
        self.demand_node(inner, &mask_demand(inner_mask), inner_mask != 0)
    }

    fn demand_index(
        &mut self,
        base: &ExprNode,
        index: &ExprNode,
        mask: Option<u8>,
        demand: &VarDemand,
        is_demanded: bool,
    ) -> bool {
        if !is_demanded {
            return self.demand_node(base, &VarDemand::new(), false)
                | self.demand_node(index, &VarDemand::new(), false);
        }
        let mut eff = self.demand_node(index, &mask_demand(MASK_ALL), true);
        let comp_mask = mask.unwrap_or_else(|| demand.get(&None).copied().unwrap_or(MASK_ALL));
        if comp_mask == 0 {
            return eff;
        }
        let const_idx = {
            let ctx = self.type_ctx();
            eval_const_int(index, &self.const_env, &ctx, 0)
        };
        match base {
            ExprNode::Local {
                local,
                member: None,
                mask: None,
                is_array: true,
                ..
            } => {
                let entry = self.live.entry(*local).or_default();
                if let Some(elem) = const_idx.and_then(|v| u16::try_from(v).ok()) {
                    *entry.entry(Some(elem)).or_default() |= comp_mask;
                } else {
                    *entry.entry(None).or_default() |= MASK_ALL;
                }
            }
            ExprNode::Local {
                local,
                member: None,
                mask: None,
                is_array: false,
                ..
            } => {
                let elem_mask = const_comp_mask(const_idx);
                record_local_demand(
                    *local,
                    None,
                    Some(elem_mask),
                    &mask_demand(MASK_ALL),
                    true,
                    &mut self.live,
                );
            }
            ExprNode::Index { .. } => {
                eff |= self.demand_node(base, &mask_demand(const_comp_mask(const_idx)), true);
            }
            _ => {
                eff |= self.demand_node(base, &mask_demand(comp_mask), true);
            }
        }
        eff
    }

    fn demand_construct(
        &mut self,
        cols: Option<u8>,
        args: &[ExprNode],
        demand: &VarDemand,
        is_demanded: bool,
    ) -> bool {
        if !is_demanded {
            return args.iter().fold(false, |eff, a| {
                eff | self.demand_node(a, &VarDemand::new(), false)
            });
        }
        let m = demand.get(&None).copied().unwrap_or(MASK_ALL);
        if cols.is_none() {
            return args.iter().fold(false, |eff, arg| {
                eff | self.demand_node(arg, &mask_demand(MASK_ALL), m != 0)
            });
        }
        if args.len() == 1 {
            let arg = &args[0];
            let (arg_mask, needed) = match arg.cols() {
                Some(1) | None => (MASK_ALL, m != 0),
                Some(c) => {
                    let hit = m & cols_mask(c);
                    (hit, hit != 0)
                }
            };
            return self.demand_node(arg, &mask_demand(arg_mask), needed);
        }
        let mut eff = false;
        let mut lane_start = 0u8;
        let mut unknown_seen = false;
        for arg in args {
            if unknown_seen {
                eff |= self.demand_node(arg, &mask_demand(MASK_ALL), m != 0);
                continue;
            }
            if let Some(c) = arg.cols() {
                let width = c.clamp(1, 4);
                let hit = if lane_start < 4 {
                    let lane_mask = cols_mask(width)
                        .checked_shl(u32::from(lane_start))
                        .unwrap_or(0)
                        & MASK_ALL;
                    (m & lane_mask) >> lane_start
                } else {
                    0
                };
                eff |= self.demand_node(arg, &mask_demand(hit), hit != 0);
                lane_start = lane_start.saturating_add(width);
            } else {
                unknown_seen = true;
                eff |= self.demand_node(arg, &mask_demand(MASK_ALL), m != 0);
            }
        }
        eff
    }

    fn demand_call(
        &mut self,
        slot: u16,
        args: &[ExprNode],
        demand: &VarDemand,
        is_demanded: bool,
    ) -> bool {
        let callee_idx = self
            .analyzer
            .effect
            .slot_function(usize::from(slot), self.analyzer.states)
            .unwrap_or_else(|_| usize::from(slot));
        let Some(Ok(callee_body)) = self.analyzer.bodies.get(&callee_idx) else {
            return args.iter().fold(false, |eff, a| {
                eff | self.demand_node(a, &mask_demand(MASK_ALL), is_demanded)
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
                let (is_out_live, vd) =
                    lvalue_demand(arg_node, &self.live, &VarDemand::new(), false);
                if is_out_live {
                    any_out_live = true;
                    out_demands.insert(pi, vd);
                }
                if param.attr & 0x800 == 0 {
                    kill_lvalue(arg_node, &mut self.live);
                }
            }
        }
        let call_ret = if is_demanded {
            demand.clone()
        } else {
            VarDemand::new()
        };
        let fn_res = self
            .analyzer
            .analyze_fn(callee_idx, &call_ret, &out_demands, self.depth + 1);
        let mut eff = fn_res.has_side_effect;
        let needed = is_demanded || any_out_live || fn_res.has_side_effect;
        for (i, arg_node) in args.iter().enumerate() {
            let arg_d = u16::try_from(i)
                .ok()
                .and_then(|pi| fn_res.param_demands.get(&pi));
            if let Some(vd) = arg_d {
                eff |= self.demand_node(arg_node, vd, needed);
            }
        }
        eff
    }
}
