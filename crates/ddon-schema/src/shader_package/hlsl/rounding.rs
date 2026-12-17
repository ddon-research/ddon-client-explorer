//! DAG idiom matchers on `BlockDag` for interleaved `sincos`, `sqrt`, `length`, `normalize`,
//! `trunc`, `floor`, `pow`, and multi-use `rcp` division.

use super::super::sm3::{Param, Register, opcode};
use super::dag::{
    BlockDag, ChanRef, FloorArg, FoldedForm, NodeId, NodeOp, mask_bits, read_components_mask,
    same_vec,
};
use super::dag_emit::{chan_reads_slot, form_reads_slot};
use super::idiom::{HALF, INV_TWO_PI, NEG_PI, PI, TWO_PI};
use super::kind;
use std::collections::BTreeMap;

impl BlockDag<'_> {
    pub(super) fn try_fold_at(&mut self, nid: NodeId) {
        match self.nodes[nid].op {
            NodeOp::Sincos { arg, comp } => self.try_sincos(nid, arg, comp),
            NodeOp::Rcp(src) => self.try_sqrt_or_length(nid, src),
            NodeOp::Mul(a, b) => self.try_normalize(nid, a, b),
            NodeOp::Mad(m0, m1, m2) => self.try_trunc(nid, m0, m1, m2),
            NodeOp::Add(a, b) => self.try_floor_add(nid, a, b),
            NodeOp::Sub(a, b) => self.try_floor_sub(nid, a, b),
            NodeOp::Exp2(arg) => self.try_pow(nid, arg),
            _ => {}
        }
    }

    fn try_sincos(&mut self, sc_id: NodeId, arg: ChanRef, _comp: usize) {
        let sc = &self.nodes[sc_id];
        if sc.shift != 0 || arg.src_mod != 0 {
            return;
        }
        let Some((m1_id, f_id, m2_id, angle)) = self.match_sincos_reduction(sc.inst_idx, arg)
        else {
            return;
        };
        let elim = vec![m1_id, f_id, m2_id];
        if !self.is_unclobbered(&angle, sc.step, &elim) {
            return;
        }
        let siblings: Vec<NodeId> = self.step_nodes[sc.step]
            .iter()
            .copied()
            .filter(|&sib| matches!(self.nodes[sib].op, NodeOp::Sincos { comp: 0 | 1, .. }))
            .collect();
        for (idx, sib) in siblings.iter().enumerate() {
            let own_elim = if idx == 0 { elim.clone() } else { Vec::new() };
            self.record_fold(*sib, FoldedForm::Sincos { angle }, own_elim);
        }
    }

    fn match_sincos_reduction(
        &self,
        sc_inst: usize,
        arg: ChanRef,
    ) -> Option<(NodeId, NodeId, NodeId, ChanRef)> {
        let m2_id = arg.node?;
        if self.eliminated.contains(&m2_id) || self.folded.contains_key(&m2_id) {
            return None;
        }
        let m2 = &self.nodes[m2_id];
        let NodeOp::Mad(a2, b2, c2) = m2.op else {
            return None;
        };
        if !m2
            .consumers
            .iter()
            .all(|&cid| self.nodes[cid].inst_idx == sc_inst)
        {
            return None;
        }
        let valid_neg_pi = matches!(self.program.literal_word(c2.param, c2.comp), Some((w, 0)) if w.abs_diff(NEG_PI) <= 1)
            || matches!(self.program.literal_word(c2.param, c2.comp), Some((w, 1)) if w.abs_diff(PI) <= 1);
        if !valid_neg_pi {
            return None;
        }
        let is_two_pi = |r: &ChanRef| matches!(self.program.literal_word(r.param, r.comp), Some((w, 0)) if w.abs_diff(TWO_PI) <= 1);
        let f_ref = if is_two_pi(&b2) && a2.src_mod == 0 {
            a2
        } else if is_two_pi(&a2) && b2.src_mod == 0 {
            b2
        } else {
            return None;
        };
        let f_id = f_ref.node?;
        if self.eliminated.contains(&f_id) || self.folded.contains_key(&f_id) {
            return None;
        }
        let f = &self.nodes[f_id];
        let NodeOp::Frc(m1_ref) = f.op else {
            return None;
        };
        if f.consumers != [m2_id] || m1_ref.src_mod != 0 {
            return None;
        }
        let m1_id = m1_ref.node?;
        if self.eliminated.contains(&m1_id) || self.folded.contains_key(&m1_id) {
            return None;
        }
        let m1 = &self.nodes[m1_id];
        let NodeOp::Mad(a1, b1, c1) = m1.op else {
            return None;
        };
        if m1.consumers != [f_id]
            || !matches!(
                self.program.literal_word(c1.param, c1.comp),
                Some((HALF, 0))
            )
        {
            return None;
        }
        let is_inv_two_pi = |r: &ChanRef| matches!(self.program.literal_word(r.param, r.comp), Some((w, 0)) if w.abs_diff(INV_TWO_PI) <= 1);
        let angle = if is_inv_two_pi(&b1) {
            a1
        } else if is_inv_two_pi(&a1) {
            b1
        } else {
            return None;
        };
        let earliest = m1.inst_idx.min(f.inst_idx).min(m2.inst_idx);
        if !self.is_dead_intermediate(m1_id, earliest)
            || !self.is_dead_intermediate(f_id, earliest)
            || !self.is_dead_intermediate(m2_id, earliest)
        {
            return None;
        }
        Some((m1_id, f_id, m2_id, angle))
    }

    fn try_sqrt_or_length(&mut self, rcp_id: NodeId, src: ChanRef) {
        let rcp = &self.nodes[rcp_id];
        if rcp.shift != 0 || src.src_mod != 0 {
            return;
        }
        let Some(rsq_id) = src.node else {
            return;
        };
        if self.eliminated.contains(&rsq_id) || self.folded.contains_key(&rsq_id) {
            return;
        }
        let rsq = &self.nodes[rsq_id];
        let NodeOp::Rsq(x_ref) = rsq.op else {
            return;
        };
        if rsq.consumers != [rcp_id] {
            return;
        }
        if x_ref.src_mod == 0
            && let Some(dp_id) = x_ref.node
            && !self.eliminated.contains(&dp_id)
            && !self.folded.contains_key(&dp_id)
        {
            let dp = &self.nodes[dp_id];
            let dp_match = match &dp.op {
                NodeOp::Dp3 { s0, s1, deps0, .. } if same_vec(*s0, *s1, 3) => {
                    Some((*s0, 3usize, deps0.as_slice()))
                }
                NodeOp::Dp4 { s0, s1, deps0, .. } if same_vec(*s0, *s1, 4) => {
                    Some((*s0, 4usize, deps0.as_slice()))
                }
                _ => None,
            };
            if let Some((vec_param, width, deps)) = dp_match
                && dp.consumers == [rsq_id]
                && vec_param.relative.is_none()
                && vec_param.source_modifier() == 0
            {
                let earliest = dp.inst_idx.min(rsq.inst_idx);
                if self.is_dead_intermediate(dp_id, earliest)
                    && self.is_dead_intermediate(rsq_id, earliest)
                {
                    let elim = vec![dp_id, rsq_id];
                    if deps.iter().all(|d| self.is_unclobbered(d, rcp.step, &elim)) {
                        self.record_fold(
                            rcp_id,
                            FoldedForm::Length {
                                vec: vec_param,
                                width,
                            },
                            elim,
                        );
                        return;
                    }
                }
            }
        }
        let earliest = rsq.inst_idx;
        if !self.is_dead_intermediate(rsq_id, earliest) {
            return;
        }
        let elim = vec![rsq_id];
        if !self.is_unclobbered(&x_ref, rcp.step, &elim) {
            return;
        }
        self.record_fold(rcp_id, FoldedForm::Sqrt { arg: x_ref }, elim);
    }

    fn try_normalize(&mut self, mul_id: NodeId, a: ChanRef, b: ChanRef) {
        let m = &self.nodes[mul_id];
        if m.shift != 0 || m.comp >= 3 {
            return;
        }
        let (rsq_ref, v_ref) = if a.src_mod == 0 && b.src_mod == 0 {
            if let Some(nid) = a.node
                && matches!(self.nodes[nid].op, NodeOp::Rsq(_))
            {
                (a, b)
            } else if let Some(nid) = b.node
                && matches!(self.nodes[nid].op, NodeOp::Rsq(_))
            {
                (b, a)
            } else {
                return;
            }
        } else {
            return;
        };
        let Some(rsq_id) = rsq_ref.node else {
            return;
        };
        if self.eliminated.contains(&rsq_id) || self.folded.contains_key(&rsq_id) {
            return;
        }
        let rsq = &self.nodes[rsq_id];
        let NodeOp::Rsq(dp_ref) = rsq.op else {
            return;
        };
        if dp_ref.src_mod != 0 {
            return;
        }
        let Some(dp_id) = dp_ref.node else {
            return;
        };
        if self.eliminated.contains(&dp_id) || self.folded.contains_key(&dp_id) {
            return;
        }
        let dp = &self.nodes[dp_id];
        let NodeOp::Dp3 { s0, s1, deps0, .. } = dp.op else {
            return;
        };
        if !same_vec(s0, s1, 3) {
            return;
        }
        if s0.relative.is_some()
            || s0.source_modifier() != 0
            || dp.consumers != [rsq_id]
            || v_ref.param.relative.is_some()
            || v_ref.param.register != s0.register
            || v_ref.comp != s0.swizzle()[m.comp]
        {
            return;
        }
        let earliest = dp.inst_idx.min(rsq.inst_idx);
        if !self.is_dead_intermediate(dp_id, earliest)
            || !self.is_dead_intermediate(rsq_id, earliest)
        {
            return;
        }
        let Some(group_muls) = self.collect_normalize_muls(rsq_id, s0) else {
            return;
        };
        let elim = vec![dp_id, rsq_id];
        for &cid in &group_muls {
            let cstep = self.nodes[cid].step;
            if !deps0.iter().all(|d| self.is_unclobbered(d, cstep, &elim)) {
                return;
            }
        }
        if self.has_sibling_raw_hazard(&group_muls, &deps0) {
            return;
        }
        for (idx, &cid) in group_muls.iter().enumerate() {
            let own_elim = if idx == 0 { elim.clone() } else { Vec::new() };
            self.record_fold(
                cid,
                FoldedForm::Normalize {
                    vec: s0,
                    rsq: rsq_id,
                },
                own_elim,
            );
        }
    }

    fn collect_normalize_muls(&self, rsq_id: NodeId, s0: Param) -> Option<Vec<NodeId>> {
        let mut group_muls = Vec::new();
        for &cid in &self.nodes[rsq_id].consumers {
            if self.eliminated.contains(&cid) || self.folded.contains_key(&cid) {
                return None;
            }
            let cnode = &self.nodes[cid];
            if cnode.shift != 0 || cnode.comp >= 3 {
                return None;
            }
            let NodeOp::Mul(ca, cb) = cnode.op else {
                return None;
            };
            let cv = if ca.node == Some(rsq_id) && ca.src_mod == 0 && cb.src_mod == 0 {
                cb
            } else if cb.node == Some(rsq_id) && cb.src_mod == 0 && ca.src_mod == 0 {
                ca
            } else {
                return None;
            };
            if cv.param.relative.is_some()
                || cv.param.register != s0.register
                || cv.comp != s0.swizzle()[cnode.comp]
            {
                return None;
            }
            group_muls.push(cid);
        }
        Some(group_muls)
    }

    fn try_trunc(&mut self, mad_id: NodeId, m0: ChanRef, m1: ChanRef, m2: ChanRef) {
        let mad = &self.nodes[mad_id];
        if mad.shift != 0 || m0.src_mod != 0 || m1.src_mod != 0 || m2.src_mod != 0 {
            return;
        }
        let Some((arg, mut elim, leaves)) = self.match_trunc_nodes(mad_id, m0, m1, m2) else {
            return;
        };
        let earliest = elim
            .iter()
            .map(|&id| self.nodes[id].inst_idx)
            .min()
            .unwrap_or(mad.inst_idx);
        if elim
            .iter()
            .any(|&id| !self.is_dead_intermediate(id, earliest))
            || !leaves
                .iter()
                .all(|l| self.is_unclobbered(l, mad.step, &elim))
        {
            return;
        }
        if self.has_sibling_raw_hazard(&[mad_id], &leaves) {
            return;
        }
        if matches!(arg, FloorArg::Single(_))
            && self.step_nodes[mad.step].len() > 1
            && has_loop_mad_coalesce_hazard(&self.instructions[self.bb_end..])
        {
            return;
        }
        elim.sort_unstable();
        elim.dedup();
        self.record_fold(mad_id, FoldedForm::Trunc { arg }, elim);
    }

    fn match_trunc_nodes(
        &self,
        mad_id: NodeId,
        m0: ChanRef,
        m1: ChanRef,
        m2: ChanRef,
    ) -> Option<(FloorArg, Vec<NodeId>, Vec<ChanRef>)> {
        let (s0_id, s1_id, int_id) = (m0.node?, m1.node?, m2.node?);
        if [s0_id, s1_id, int_id]
            .iter()
            .any(|id| self.eliminated.contains(id) || self.folded.contains_key(id))
        {
            return None;
        }
        let (n_s0, n_s1, n_int) = (&self.nodes[s0_id], &self.nodes[s1_id], &self.nodes[int_id]);
        if n_s0.consumers != [mad_id] || n_s1.consumers != [mad_id] || n_int.consumers != [mad_id] {
            return None;
        }
        let (NodeOp::Slt(s0a, s0b), NodeOp::Slt(s1a, s1b)) = (&n_s0.op, &n_s1.op) else {
            return None;
        };
        let (x_ref, frc_id) = match n_int.op {
            NodeOp::Add(a, b) if a.src_mod == 0 && b.src_mod == 1 => (a, b.node?),
            NodeOp::Add(a, b) if b.src_mod == 0 && a.src_mod == 1 => (b, a.node?),
            NodeOp::Sub(a, b) if a.src_mod == 0 && b.src_mod == 0 => (a, b.node?),
            _ => return None,
        };
        if self.eliminated.contains(&frc_id) || self.folded.contains_key(&frc_id) {
            return None;
        }
        let n_frc = &self.nodes[frc_id];
        let NodeOp::Frc(fx_ref) = n_frc.op else {
            return None;
        };
        if fx_ref.src_mod != 0 || !x_ref.same_value(&fx_ref) {
            return None;
        }
        let is_frc_slt = |a: &ChanRef, b: &ChanRef| {
            a.node == Some(frc_id) && b.node == Some(frc_id) && a.src_mod == 1 && b.src_mod == 0
        };
        let (x_slt_id, f_slt_id) = if same_x_slt(s0a, s0b, &x_ref) && is_frc_slt(s1a, s1b) {
            (s0_id, s1_id)
        } else if same_x_slt(s1a, s1b, &x_ref) && is_frc_slt(s0a, s0b) {
            (s1_id, s0_id)
        } else {
            return None;
        };
        if !n_frc
            .consumers
            .iter()
            .all(|&cid| cid == int_id || cid == f_slt_id)
        {
            return None;
        }
        Some(
            if let Some(mul_id) = x_ref.node
                && !self.eliminated.contains(&mul_id)
                && !self.folded.contains_key(&mul_id)
                && let NodeOp::Mul(ma, mb) = self.nodes[mul_id].op
                && self.nodes[mul_id]
                    .consumers
                    .iter()
                    .all(|&cid| cid == frc_id || cid == int_id || cid == x_slt_id)
            {
                (
                    FloorArg::Mul(ma, mb),
                    vec![mul_id, frc_id, int_id, s0_id, s1_id],
                    vec![ma, mb],
                )
            } else {
                (
                    FloorArg::Single(x_ref),
                    vec![frc_id, int_id, s0_id, s1_id],
                    vec![x_ref],
                )
            },
        )
    }

    fn try_floor_add(&mut self, add_id: NodeId, a: ChanRef, b: ChanRef) {
        if a.src_mod == 0 && b.src_mod == 1 {
            self.try_floor_common(add_id, a, b);
        } else if b.src_mod == 0 && a.src_mod == 1 {
            self.try_floor_common(add_id, b, a);
        }
    }

    fn try_floor_sub(&mut self, sub_id: NodeId, a: ChanRef, b: ChanRef) {
        if a.src_mod == 0 && b.src_mod == 0 {
            self.try_floor_common(sub_id, a, b);
        }
    }

    fn try_floor_common(&mut self, root_id: NodeId, x_ref: ChanRef, frc_ref: ChanRef) {
        let root = &self.nodes[root_id];
        if root.shift != 0 {
            return;
        }
        let Some(frc_id) = frc_ref.node else {
            return;
        };
        if self.eliminated.contains(&frc_id) || self.folded.contains_key(&frc_id) {
            return;
        }
        let n_frc = &self.nodes[frc_id];
        let NodeOp::Frc(fx_ref) = n_frc.op else {
            return;
        };
        if fx_ref.src_mod != 0 || n_frc.consumers != [root_id] || !x_ref.same_value(&fx_ref) {
            return;
        }
        let (arg, elim, leaves) = if let Some(mul_id) = x_ref.node
            && !self.eliminated.contains(&mul_id)
            && !self.folded.contains_key(&mul_id)
            && let NodeOp::Mul(ma, mb) = self.nodes[mul_id].op
            && self.nodes[mul_id]
                .consumers
                .iter()
                .all(|&cid| cid == frc_id || cid == root_id)
        {
            (FloorArg::Mul(ma, mb), vec![mul_id, frc_id], vec![ma, mb])
        } else {
            (FloorArg::Single(x_ref), vec![frc_id], vec![x_ref])
        };
        let earliest = elim
            .iter()
            .map(|&id| self.nodes[id].inst_idx)
            .min()
            .unwrap_or(root.inst_idx);
        if elim
            .iter()
            .any(|&id| !self.is_dead_intermediate(id, earliest))
        {
            return;
        }
        if !leaves
            .iter()
            .all(|l| self.is_unclobbered(l, root.step, &elim))
            || self.has_sibling_raw_hazard(&[root_id], &leaves)
        {
            return;
        }
        self.record_fold(root_id, FoldedForm::Floor { arg }, elim);
    }

    fn try_pow(&mut self, exp_id: NodeId, mul_ref: ChanRef) {
        if self.program.stage != super::Stage::Vertex {
            return;
        }
        let exp = &self.nodes[exp_id];
        if exp.sat || exp.shift != 0 || mul_ref.src_mod != 0 {
            return;
        }
        let Some(mul_id) = mul_ref.node else {
            return;
        };
        if self.eliminated.contains(&mul_id) || self.folded.contains_key(&mul_id) {
            return;
        }
        let mul = &self.nodes[mul_id];
        let NodeOp::Mul(ma, mb) = mul.op else {
            return;
        };
        if mul.consumers != [exp_id] {
            return;
        }
        let (log_ref, exp_arg) = if ma.src_mod == 0
            && let Some(lid) = ma.node
            && matches!(self.nodes[lid].op, NodeOp::Log2(_))
        {
            (ma, mb)
        } else if mb.src_mod == 0
            && let Some(lid) = mb.node
            && matches!(self.nodes[lid].op, NodeOp::Log2(_))
        {
            (mb, ma)
        } else {
            return;
        };
        let Some(log_id) = log_ref.node else {
            return;
        };
        if self.eliminated.contains(&log_id) || self.folded.contains_key(&log_id) {
            return;
        }
        let log = &self.nodes[log_id];
        let NodeOp::Log2(base_arg) = log.op else {
            return;
        };
        if log.consumers != [mul_id] || base_arg.src_mod != 0 {
            return;
        }
        let earliest = log.inst_idx.min(mul.inst_idx);
        if !self.is_dead_intermediate(log_id, earliest)
            || !self.is_dead_intermediate(mul_id, earliest)
        {
            return;
        }
        let elim = vec![log_id, mul_id];
        if !self.is_unclobbered(&base_arg, exp.step, &elim)
            || !self.is_unclobbered(&exp_arg, exp.step, &elim)
        {
            return;
        }
        self.record_fold(
            exp_id,
            FoldedForm::Pow {
                base: base_arg,
                exp: exp_arg,
            },
            elim,
        );
    }

    pub(super) fn try_fold_multi_rcp(&mut self, rcp_id: NodeId) {
        let rcp = &self.nodes[rcp_id];
        let NodeOp::Rcp(den) = rcp.op else {
            return;
        };
        if rcp.dst.register.kind != kind::TEMP
            || rcp.sat
            || rcp.shift != 0
            || den.src_mod != 0
            || rcp.consumers.is_empty()
            || !self.is_dead_intermediate(rcp_id, rcp.inst_idx)
        {
            return;
        }
        let mut mul_pairs = Vec::with_capacity(rcp.consumers.len());
        for &cid in &rcp.consumers {
            if self.eliminated.contains(&cid) || self.folded.contains_key(&cid) {
                return;
            }
            let cnode = &self.nodes[cid];
            if cnode.shift != 0 {
                return;
            }
            let NodeOp::Mul(ma, mb) = cnode.op else {
                return;
            };
            let num = if ma.node == Some(rcp_id) && ma.src_mod == 0 && mb.node != Some(rcp_id) {
                mb
            } else if mb.node == Some(rcp_id) && mb.src_mod == 0 && ma.node != Some(rcp_id) {
                ma
            } else {
                return;
            };
            if !self.is_unclobbered(&den, cnode.step, &[rcp_id]) {
                return;
            }
            mul_pairs.push((cid, num));
        }
        let cids: Vec<NodeId> = mul_pairs.iter().map(|&(cid, _)| cid).collect();
        let mut leaves: Vec<ChanRef> = mul_pairs.iter().map(|&(_, num)| num).collect();
        leaves.push(den);
        if self.has_sibling_raw_hazard(&cids, &leaves) {
            return;
        }
        let _ = opcode::RCP;
        for (idx, (cid, num)) in mul_pairs.into_iter().enumerate() {
            let own_elim = if idx == 0 { vec![rcp_id] } else { Vec::new() };
            self.record_fold(cid, FoldedForm::Div { num, den }, own_elim);
        }
    }

    /// Rejects partial-instruction folds when splitting the instruction introduces a RAW hazard
    /// with any surviving sibling lane in the same instruction.
    pub(super) fn has_sibling_raw_hazard(&self, cids: &[NodeId], leaves: &[ChanRef]) -> bool {
        let mut by_step: BTreeMap<usize, Vec<NodeId>> = BTreeMap::new();
        for &cid in cids {
            by_step.entry(self.nodes[cid].step).or_default().push(cid);
        }
        for (step, step_cids) in by_step {
            let nids = &self.step_nodes[step];
            if nids.len() <= step_cids.len() {
                continue;
            }
            for &sib in nids {
                if step_cids.contains(&sib) || self.eliminated.contains(&sib) {
                    continue;
                }
                let sib_slot = (self.nodes[sib].dst.register, self.nodes[sib].comp);
                if leaves
                    .iter()
                    .any(|leaf| chan_reads_slot(*leaf, sib_slot.0, sib_slot.1))
                {
                    return true;
                }
                for &cid in &step_cids {
                    let target_slot = (self.nodes[cid].dst.register, self.nodes[cid].comp);
                    if self.node_reads_slot(sib, target_slot.0, target_slot.1) {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub(super) fn node_reads_slot(&self, nid: NodeId, reg: Register, comp: usize) -> bool {
        if let Some(form) = self.folded.get(&nid) {
            return form_reads_slot(form, reg, comp);
        }
        match &self.nodes[nid].op {
            NodeOp::Mov(a)
            | NodeOp::Rcp(a)
            | NodeOp::Rsq(a)
            | NodeOp::Frc(a)
            | NodeOp::Exp2(a)
            | NodeOp::Log2(a)
            | NodeOp::Sincos { arg: a, .. } => chan_reads_slot(*a, reg, comp),
            NodeOp::Add(a, b) | NodeOp::Sub(a, b) | NodeOp::Mul(a, b) | NodeOp::Slt(a, b) => {
                chan_reads_slot(*a, reg, comp) || chan_reads_slot(*b, reg, comp)
            }
            NodeOp::Mad(a, b, c) => {
                chan_reads_slot(*a, reg, comp)
                    || chan_reads_slot(*b, reg, comp)
                    || chan_reads_slot(*c, reg, comp)
            }
            NodeOp::Dp3 { deps0, deps1, .. } => deps0
                .iter()
                .chain(deps1.iter())
                .any(|d| chan_reads_slot(*d, reg, comp)),
            NodeOp::Dp4 { deps0, deps1, .. } => deps0
                .iter()
                .chain(deps1.iter())
                .any(|d| chan_reads_slot(*d, reg, comp)),
            NodeOp::Opaque(_) => {
                let node = &self.nodes[nid];
                let inst = &self.instructions[node.inst_idx];
                let params = inst.params();
                let dst_mask = mask_bits(node.dst);
                params.iter().enumerate().skip(1).any(|(slot, &p)| {
                    p.register == reg
                        && (p.relative.is_some()
                            || (read_components_mask(inst, slot, p, dst_mask) & (1 << comp)) != 0)
                })
            }
        }
    }
}

/// Detects a `mul dst.y, x.y, x.y` + `mad tmp.yw, ...` + `mad dst.yw, dst.yy, tmp.yw, ...`
/// sequence inside a subsequent `rep` loop, where the shader compiler can drop the square.
fn has_loop_mad_coalesce_hazard(tail: &[super::super::sm3::Instruction]) -> bool {
    let mut rep_depth = 0usize;
    let mut sq_regs: Vec<super::super::sm3::Register> = Vec::new();
    let mut yw_mads: Vec<super::super::sm3::Register> = Vec::new();
    for inst in tail {
        match inst.opcode {
            opcode::REP => {
                rep_depth += 1;
                sq_regs.clear();
                yw_mads.clear();
            }
            opcode::ENDREP => {
                rep_depth = rep_depth.saturating_sub(1);
                if rep_depth == 0 {
                    sq_regs.clear();
                    yw_mads.clear();
                }
            }
            opcode::MUL if rep_depth > 0 => {
                let p = inst.params();
                if let [dst, a, b] = p.as_slice()
                    && dst.register.kind == kind::TEMP
                    && dst.mask() == [1]
                    && a.register == b.register
                    && a.swizzle()[1] == b.swizzle()[1]
                {
                    sq_regs.push(dst.register);
                }
            }
            opcode::MAD if rep_depth > 0 => {
                let p = inst.params();
                if let [dst, a, b, _] = p.as_slice()
                    && dst.register.kind == kind::TEMP
                    && dst.mask() == [1, 3]
                {
                    if sq_regs.contains(&dst.register)
                        && ((a.register == dst.register && yw_mads.contains(&b.register))
                            || (b.register == dst.register && yw_mads.contains(&a.register)))
                    {
                        return true;
                    }
                    yw_mads.push(dst.register);
                }
            }
            _ => {}
        }
    }
    false
}

fn same_x_slt(a: &ChanRef, b: &ChanRef, x_ref: &ChanRef) -> bool {
    a.src_mod == 0
        && b.src_mod == 1
        && a.node == x_ref.node
        && b.node == x_ref.node
        && a.param.register == x_ref.param.register
        && b.param.register == x_ref.param.register
        && a.comp == x_ref.comp
        && b.comp == x_ref.comp
        && a.write_seq == x_ref.write_seq
        && b.write_seq == x_ref.write_seq
}
