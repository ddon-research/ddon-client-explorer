//! Matrix-multiply idiom folding for row-major constant-table matrices: `mul(v, M)` over
//! `mul`/`mad` chains and `mul(M, v)` over `dp3`/`dp4` chains.

use super::super::sm3::Param;
use super::dag::{BlockDag, ChanRef, FoldedForm, NodeId, NodeOp};
use super::{MatrixRow, kind};
use std::collections::BTreeSet;

struct VecMulChain {
    mat: MatrixRow,
    rows: usize,
    has_const_one_w: bool,
    args: Vec<ChanRef>,
    elim: Vec<NodeId>,
}

struct DpCandidate {
    nid: NodeId,
    comp: usize,
    mat: MatrixRow,
    vec: Param,
    vec_deps: Vec<ChanRef>,
}

impl BlockDag<'_> {
    pub(super) fn try_vec_mul_mat_pass(&mut self) {
        for step in (0..self.step_nodes.len()).rev() {
            self.try_vec_mul_mat_at_step(step);
        }
    }

    fn try_vec_mul_mat_at_step(&mut self, step: usize) {
        let ordered = self.collect_ordered_step_nodes(step);
        let Some(ordered) = ordered else {
            return;
        };
        let width = ordered.len();
        let mut chains = Vec::with_capacity(width);
        for &(comp, nid) in &ordered {
            let Some(chain) = self.match_vec_mul_channel(nid, comp) else {
                return;
            };
            chains.push(chain);
        }
        let Some((head, mut elim)) = validate_vec_mul_chains(&chains, &ordered, width) else {
            return;
        };
        let first_inst = self.nodes[ordered[0].1].inst_idx;
        let earliest = elim
            .iter()
            .map(|&id| self.nodes[id].inst_idx)
            .min()
            .unwrap_or(first_inst);
        if elim
            .iter()
            .any(|&id| !self.is_dead_intermediate(id, earliest))
        {
            return;
        }
        let root_ids: Vec<NodeId> = ordered.iter().map(|&(_, nid)| nid).collect();
        if !head
            .args
            .iter()
            .all(|l| self.is_unclobbered(l, step, &elim))
            || self.has_sibling_raw_hazard(&root_ids, &head.args)
        {
            return;
        }
        let form = FoldedForm::VecMulMat {
            mat_expr: head.mat.expr.clone(),
            mat_rows: head.mat.rows,
            mat_cols: head.mat.cols,
            rows: head.rows,
            cols: width,
            args: head.args.clone(),
            has_const_one_w: head.has_const_one_w,
            dst_mask: (0..width).collect(),
        };
        elim.extend_from_slice(&root_ids[1..]);
        self.record_fold(root_ids[0], form, elim);
    }

    fn collect_ordered_step_nodes(&self, step: usize) -> Option<Vec<(usize, NodeId)>> {
        let nids = &self.step_nodes[step];
        if nids.len() < 2
            || nids
                .iter()
                .any(|nid| self.eliminated.contains(nid) || self.folded.contains_key(nid))
        {
            return None;
        }
        let first = &self.nodes[nids[0]];
        if first.shift != 0 || first.dst.relative.is_some() {
            return None;
        }
        let (dst_reg, sat) = (first.dst.register, first.sat);
        if nids.iter().any(|&nid| {
            let n = &self.nodes[nid];
            n.shift != 0 || n.sat != sat || n.dst.register != dst_reg
        }) {
            return None;
        }
        let mut ordered: Vec<(usize, NodeId)> = nids
            .iter()
            .map(|&nid| (self.nodes[nid].comp, nid))
            .collect();
        ordered.sort_by_key(|&(comp, _)| comp);
        ordered
            .iter()
            .enumerate()
            .all(|(i, &(c, _))| c == i)
            .then_some(ordered)
    }

    fn match_vec_mul_channel(&self, root_id: NodeId, col: usize) -> Option<VecMulChain> {
        let root = &self.nodes[root_id];
        match root.op {
            NodeOp::Add(a, b) => {
                let (mat, m2_ref) = self
                    .match_mat_chan(a, col, 3)
                    .map(|m| (m, b))
                    .or_else(|| self.match_mat_chan(b, col, 3).map(|m| (m, a)))?;
                let m2_id = self.dead_temp_producer(m2_ref, root_id)?;
                let (s2, m0_id) = self.match_mad_step(m2_id, &mat, col, 2)?;
                let (s0, mul1_id) = self.match_mad_step(m0_id, &mat, col, 0)?;
                let s1 = self.match_mul_step(mul1_id, &mat, col, 1)?;
                Some(VecMulChain {
                    mat,
                    rows: 4,
                    has_const_one_w: true,
                    args: vec![s0, s1, s2],
                    elim: vec![mul1_id, m0_id, m2_id],
                })
            }
            NodeOp::Mad(a, b, prev) => {
                let (mat, s_last) = self
                    .match_mat_chan(a, col, 3)
                    .map(|m| (m, b))
                    .or_else(|| self.match_mat_chan(b, col, 3).map(|m| (m, a)))
                    .or_else(|| {
                        self.match_mat_chan(a, col, 2)
                            .map(|m| (m, b))
                            .or_else(|| self.match_mat_chan(b, col, 2).map(|m| (m, a)))
                    })?;
                if !is_supported_scalar(s_last) {
                    return None;
                }
                let prev_id = self.dead_temp_producer(prev, root_id)?;
                if mat.row == 3 {
                    let (s2, m0_id) = self.match_mad_step(prev_id, &mat, col, 2)?;
                    let (s0, mul1_id) = self.match_mad_step(m0_id, &mat, col, 0)?;
                    let s1 = self.match_mul_step(mul1_id, &mat, col, 1)?;
                    Some(VecMulChain {
                        mat,
                        rows: 4,
                        has_const_one_w: false,
                        args: vec![s0, s1, s2, s_last],
                        elim: vec![mul1_id, m0_id, prev_id],
                    })
                } else {
                    let (s0, mul1_id) = self.match_mad_step(prev_id, &mat, col, 0)?;
                    let s1 = self.match_mul_step(mul1_id, &mat, col, 1)?;
                    Some(VecMulChain {
                        mat,
                        rows: 3,
                        has_const_one_w: false,
                        args: vec![s0, s1, s_last],
                        elim: vec![mul1_id, prev_id],
                    })
                }
            }
            _ => None,
        }
    }

    fn match_mad_step(
        &self,
        nid: NodeId,
        expected: &MatrixRow,
        col: usize,
        row: usize,
    ) -> Option<(ChanRef, NodeId)> {
        let node = &self.nodes[nid];
        let NodeOp::Mad(a, b, prev) = node.op else {
            return None;
        };
        let (mat, scalar) = self
            .match_mat_chan(a, col, row)
            .map(|m| (m, b))
            .or_else(|| self.match_mat_chan(b, col, row).map(|m| (m, a)))?;
        if mat.base_reg != expected.base_reg
            || mat.expr != expected.expr
            || !is_supported_scalar(scalar)
        {
            return None;
        }
        let prev_id = self.dead_temp_producer(prev, nid)?;
        Some((scalar, prev_id))
    }

    fn match_mul_step(
        &self,
        nid: NodeId,
        expected: &MatrixRow,
        col: usize,
        row: usize,
    ) -> Option<ChanRef> {
        let node = &self.nodes[nid];
        let NodeOp::Mul(a, b) = node.op else {
            return None;
        };
        let (mat, scalar) = self
            .match_mat_chan(a, col, row)
            .map(|m| (m, b))
            .or_else(|| self.match_mat_chan(b, col, row).map(|m| (m, a)))?;
        if mat.base_reg != expected.base_reg
            || mat.expr != expected.expr
            || !is_supported_scalar(scalar)
        {
            return None;
        }
        Some(scalar)
    }

    fn match_mat_chan(&self, ch: ChanRef, col: usize, row: usize) -> Option<MatrixRow> {
        if ch.src_mod != 0 || ch.param.relative.is_some() || ch.comp != col {
            return None;
        }
        let mat = self.program.matrix_row(ch.param.register)?;
        (mat.row == row && mat.cols > col).then_some(mat)
    }

    fn dead_temp_producer(&self, ch: ChanRef, consumer_id: NodeId) -> Option<NodeId> {
        if ch.src_mod != 0 {
            return None;
        }
        let nid = ch.node?;
        if self.eliminated.contains(&nid) || self.folded.contains_key(&nid) {
            return None;
        }
        let node = &self.nodes[nid];
        if node.dst.register.kind != kind::TEMP
            || node.sat
            || node.shift != 0
            || node.consumers != [consumer_id]
        {
            return None;
        }
        Some(nid)
    }

    pub(super) fn try_mat_mul_vec_pass(&mut self) {
        for seed_id in 0..self.nodes.len() {
            self.try_mat_mul_vec_at(seed_id);
        }
    }

    fn try_mat_mul_vec_at(&mut self, seed_id: NodeId) {
        if self.eliminated.contains(&seed_id) || self.folded.contains_key(&seed_id) {
            return;
        }
        let Some((width, seed_cand)) = self.dp_matrix_candidate(seed_id) else {
            return;
        };
        if seed_cand.mat.row != 0 || seed_cand.mat.cols < width {
            return;
        }
        let group = self.collect_dp_rows(seed_id, width, seed_cand);
        let Some(dst_mask) = verified_dp_mask(&group) else {
            return;
        };
        let s_min = group
            .iter()
            .map(|c| self.nodes[c.nid].step)
            .min()
            .unwrap_or(0);
        let Some(earliest_cand) = group.iter().find(|c| self.nodes[c.nid].step == s_min) else {
            return;
        };
        let root_nid = earliest_cand.nid;
        if !group[0]
            .vec_deps
            .iter()
            .all(|d| self.is_unclobbered(d, s_min, &[]))
            || self.has_dp_interleave_hazard(&group, s_min)
        {
            return;
        }
        let head = &group[0];
        let elim: Vec<NodeId> = group
            .iter()
            .map(|c| c.nid)
            .filter(|&nid| nid != root_nid)
            .collect();
        self.record_fold(
            root_nid,
            FoldedForm::MatMulVec {
                mat_expr: head.mat.expr.clone(),
                mat_rows: head.mat.rows,
                mat_cols: head.mat.cols,
                vec: head.vec,
                width,
                dst_mask,
            },
            elim,
        );
    }

    fn collect_dp_rows(
        &self,
        seed_id: NodeId,
        width: usize,
        seed_cand: DpCandidate,
    ) -> Vec<DpCandidate> {
        let seed = &self.nodes[seed_id];
        let (dst_reg, sat) = (seed.dst.register, seed.sat);
        let mut by_row: Vec<Option<DpCandidate>> = (0..seed_cand.mat.rows).map(|_| None).collect();
        by_row[0] = Some(seed_cand);
        for other_id in 0..self.nodes.len() {
            if other_id == seed_id
                || self.eliminated.contains(&other_id)
                || self.folded.contains_key(&other_id)
            {
                continue;
            }
            let other = &self.nodes[other_id];
            if other.dst.register != dst_reg || other.sat != sat {
                continue;
            }
            let Some((other_width, cand)) = self.dp_matrix_candidate(other_id) else {
                continue;
            };
            let Some(head) = by_row[0].as_ref() else {
                continue;
            };
            if other_width != width
                || cand.mat.base_reg != head.mat.base_reg
                || cand.mat.expr != head.mat.expr
                || !same_dp_vec(&cand, head, width)
            {
                continue;
            }
            let row = cand.mat.row;
            if row == 0 || row >= by_row.len() {
                continue;
            }
            let replace = match &by_row[row] {
                None => true,
                Some(prev) => {
                    other.step.abs_diff(seed.step) < self.nodes[prev.nid].step.abs_diff(seed.step)
                }
            };
            if replace {
                by_row[row] = Some(cand);
            }
        }
        by_row.into_iter().map_while(|c| c).collect()
    }

    fn has_dp_interleave_hazard(&self, group: &[DpCandidate], s_min: usize) -> bool {
        let dst_reg = self.nodes[group[0].nid].dst.register;
        let group_ids: BTreeSet<NodeId> = group.iter().map(|c| c.nid).collect();
        for cand in group {
            let k_step = self.nodes[cand.nid].step;
            if k_step == s_min {
                continue;
            }
            for other_id in 0..self.nodes.len() {
                if group_ids.contains(&other_id) || self.eliminated.contains(&other_id) {
                    continue;
                }
                let o_step = self.nodes[other_id].step;
                if o_step <= s_min || o_step >= k_step {
                    continue;
                }
                let other = &self.nodes[other_id];
                if (other.dst.register == dst_reg && other.comp == cand.comp)
                    || self.node_reads_slot(other_id, dst_reg, cand.comp)
                {
                    return true;
                }
            }
        }
        false
    }

    fn dp_matrix_candidate(&self, nid: NodeId) -> Option<(usize, DpCandidate)> {
        let node = &self.nodes[nid];
        if node.shift != 0 || node.dst.relative.is_some() || self.step_nodes[node.step].len() != 1 {
            return None;
        }
        let (width, s0, s1, deps0, deps1) = match &node.op {
            NodeOp::Dp3 {
                s0,
                s1,
                deps0,
                deps1,
            } => (3usize, *s0, *s1, deps0.as_slice(), deps1.as_slice()),
            NodeOp::Dp4 {
                s0,
                s1,
                deps0,
                deps1,
            } => (4usize, *s0, *s1, deps0.as_slice(), deps1.as_slice()),
            _ => return None,
        };
        let (mat, vec, vec_deps) = if let Some(mat) = self.dp_matrix_param(s0, width) {
            (mat, s1, deps1)
        } else {
            let mat = self.dp_matrix_param(s1, width)?;
            (mat, s0, deps0)
        };
        if vec.relative.is_some()
            || !matches!(vec.source_modifier(), 0 | 1 | 11 | 12)
            || (vec.register.kind == kind::CONST
                && self.program.literals.contains_key(&vec.register))
        {
            return None;
        }
        let swz = &vec.swizzle()[..width];
        if !swz.windows(2).all(|w| w[0] < w[1]) {
            return None;
        }
        Some((
            width,
            DpCandidate {
                nid,
                comp: node.comp,
                mat,
                vec,
                vec_deps: vec_deps.to_vec(),
            },
        ))
    }

    fn dp_matrix_param(&self, param: Param, width: usize) -> Option<MatrixRow> {
        if param.register.kind != kind::CONST
            || param.relative.is_some()
            || param.source_modifier() != 0
            || param.swizzle()[..width] != [0, 1, 2, 3][..width]
        {
            return None;
        }
        self.program.matrix_row(param.register)
    }
}

fn validate_vec_mul_chains<'a>(
    chains: &'a [VecMulChain],
    ordered: &[(usize, NodeId)],
    width: usize,
) -> Option<(&'a VecMulChain, Vec<NodeId>)> {
    let head = &chains[0];
    if head.mat.cols < width {
        return None;
    }
    let first_arg = head.args[0];
    if !head.args.iter().all(|a| {
        a.param.register == first_arg.param.register
            && a.src_mod == first_arg.src_mod
            && a.param.relative.is_none()
    }) {
        return None;
    }
    let consistent = chains.iter().all(|c| {
        c.mat.base_reg == head.mat.base_reg
            && c.mat.expr == head.mat.expr
            && c.mat.rows == head.mat.rows
            && c.mat.cols == head.mat.cols
            && c.rows == head.rows
            && c.has_const_one_w == head.has_const_one_w
            && c.args.len() == head.args.len()
            && c.args.iter().zip(&head.args).all(|(a, b)| a.same_value(b))
    });
    if !consistent {
        return None;
    }
    let mut elim = Vec::new();
    let mut seen = BTreeSet::new();
    for chain in chains {
        for &id in &chain.elim {
            if !seen.insert(id) {
                return None;
            }
            elim.push(id);
        }
    }
    let root_ids: Vec<NodeId> = ordered.iter().map(|&(_, nid)| nid).collect();
    if head.args.iter().any(|arg| {
        arg.node
            .is_some_and(|n| seen.contains(&n) || root_ids.contains(&n))
    }) {
        return None;
    }
    Some((head, elim))
}

fn verified_dp_mask(group: &[DpCandidate]) -> Option<Vec<usize>> {
    if group.len() < 2 {
        return None;
    }
    let mut sorted_comps: Vec<(usize, usize)> = group
        .iter()
        .enumerate()
        .map(|(row, c)| (c.comp, row))
        .collect();
    sorted_comps.sort_by_key(|&(comp, _)| comp);
    let ordered = sorted_comps
        .iter()
        .enumerate()
        .all(|(i, &(comp, row))| row == i && (i == 0 || comp > sorted_comps[i - 1].0));
    ordered.then(|| sorted_comps.into_iter().map(|(comp, _)| comp).collect())
}

fn is_supported_scalar(ch: ChanRef) -> bool {
    ch.param.relative.is_none() && matches!(ch.src_mod, 0 | 1 | 11 | 12)
}

fn same_dp_vec(a: &DpCandidate, b: &DpCandidate, width: usize) -> bool {
    a.vec.register == b.vec.register
        && a.vec.source_modifier() == b.vec.source_modifier()
        && a.vec.swizzle()[..width] == b.vec.swizzle()[..width]
        && a.vec_deps.len() == b.vec_deps.len()
        && a.vec_deps
            .iter()
            .zip(&b.vec_deps)
            .all(|(x, y)| x.same_value(y))
}
