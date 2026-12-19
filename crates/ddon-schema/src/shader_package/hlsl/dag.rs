//! Per-basic-block per-channel def-use DAG for interleaved SM3 idiom recovery and clobber-safe
//! folding.

use super::super::sm3::{Instruction, Param, Register, opcode};
use super::dag_live::live_temp_masks_after;
use super::schedule::{BlockItem, temps_dead_after};
use super::{HlslError, Program, kind};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type NodeId = usize;

/// A scalar channel reference into either a preceding DAG node or a register slot.
#[derive(Clone, Copy)]
pub(super) struct ChanRef {
    pub(super) node: Option<NodeId>,
    pub(super) param: Param,
    pub(super) comp: usize,
    pub(super) src_mod: u32,
    pub(super) write_seq: usize,
}

impl ChanRef {
    pub(super) fn same_value(&self, other: &Self) -> bool {
        self.node == other.node
            && self.param.register == other.param.register
            && self.param.relative == other.param.relative
            && self.comp == other.comp
            && self.src_mod == other.src_mod
            && self.write_seq == other.write_seq
    }
}

pub(super) enum NodeOp {
    Mov(ChanRef),
    Add(ChanRef, ChanRef),
    Sub(ChanRef, ChanRef),
    Mul(ChanRef, ChanRef),
    Mad(ChanRef, ChanRef, ChanRef),
    Rcp(ChanRef),
    Rsq(ChanRef),
    Dp3 {
        s0: Param,
        s1: Param,
        deps0: [ChanRef; 3],
        deps1: [ChanRef; 3],
    },
    Dp4 {
        s0: Param,
        s1: Param,
        deps0: [ChanRef; 4],
        deps1: [ChanRef; 4],
    },
    Frc(ChanRef),
    Slt(ChanRef, ChanRef),
    Exp2(ChanRef),
    Log2(ChanRef),
    Sincos {
        arg: ChanRef,
        comp: usize,
    },
    Opaque(Vec<NodeId>),
}

pub(super) struct Node {
    pub(super) step: usize,
    pub(super) inst_idx: usize,
    pub(super) dst: Param,
    pub(super) comp: usize,
    pub(super) sat: bool,
    pub(super) shift: u32,
    pub(super) op: NodeOp,
    pub(super) consumers: Vec<NodeId>,
    pub(super) live_out: bool,
}

#[derive(Clone)]
pub(super) enum FoldedForm {
    Div {
        num: ChanRef,
        den: ChanRef,
    },
    Sqrt {
        arg: ChanRef,
    },
    Length {
        vec: Param,
        width: usize,
    },
    Normalize {
        vec: Param,
        rsq: NodeId,
    },
    Floor {
        arg: FloorArg,
    },
    Trunc {
        arg: FloorArg,
    },
    Pow {
        base: ChanRef,
        exp: ChanRef,
    },
    Sincos {
        angle: ChanRef,
    },
    MatMulVec {
        mat_expr: String,
        mat_rows: usize,
        mat_cols: usize,
        vec: Param,
        width: usize,
        dst_mask: Vec<usize>,
    },
    VecMulMat {
        mat_expr: String,
        mat_rows: usize,
        mat_cols: usize,
        rows: usize,
        cols: usize,
        args: Vec<ChanRef>,
        has_const_one_w: bool,
        dst_mask: Vec<usize>,
    },
}

#[derive(Clone, Copy)]
pub(super) enum FloorArg {
    Single(ChanRef),
    Mul(ChanRef, ChanRef),
}

/// Returns `true` if `inst` starts or ends a basic block (control flow, barriers, predicates,
/// declarations, or relative-addressed destinations).
pub(super) fn is_dag_barrier(inst: &Instruction) -> bool {
    if inst.predicated {
        return true;
    }
    if matches!(
        inst.opcode,
        opcode::NOP
            | opcode::DCL
            | opcode::DEF
            | opcode::DEFI
            | opcode::DEFB
            | opcode::IF
            | opcode::IFC
            | opcode::ELSE
            | opcode::ENDIF
            | opcode::REP
            | opcode::ENDREP
            | opcode::LOOP
            | opcode::ENDLOOP
            | opcode::BREAK
            | opcode::BREAKC
            | opcode::BREAKP
            | opcode::CALL
            | opcode::CALLNZ
            | opcode::RET
            | opcode::LABEL
            | opcode::TEXKILL
            | opcode::MOVA
            | opcode::SETP
    ) {
        return true;
    }
    inst.params()
        .first()
        .is_some_and(|dst| dst.relative.is_some())
}

pub(super) struct BlockDag<'a> {
    pub(super) program: &'a Program<'a>,
    pub(super) instructions: &'a [Instruction],
    bb_start: usize,
    pub(super) bb_end: usize,
    pub(super) nodes: Vec<Node>,
    pub(super) step_nodes: Vec<Vec<NodeId>>,
    current_def: BTreeMap<(Register, usize), NodeId>,
    last_write_seq: BTreeMap<(Register, usize), usize>,
    writes_by_slot: BTreeMap<(Register, usize), Vec<(usize, NodeId)>>,
    unmatched_endrep: bool,
    pub(super) eliminated: BTreeSet<NodeId>,
    pub(super) folded: BTreeMap<NodeId, FoldedForm>,
    pub(super) folded_sources: BTreeMap<NodeId, Vec<NodeId>>,
}

impl<'a> BlockDag<'a> {
    fn build(
        program: &'a Program<'a>,
        instructions: &'a [Instruction],
        bb_start: usize,
        bb_end: usize,
    ) -> Self {
        let mut dag = Self {
            program,
            instructions,
            bb_start,
            bb_end,
            nodes: Vec::new(),
            step_nodes: vec![Vec::new(); bb_end - bb_start],
            current_def: BTreeMap::new(),
            last_write_seq: BTreeMap::new(),
            writes_by_slot: BTreeMap::new(),
            unmatched_endrep: false,
            eliminated: BTreeSet::new(),
            folded: BTreeMap::new(),
            folded_sources: BTreeMap::new(),
        };
        for step in 0..(bb_end - bb_start) {
            dag.add_instruction(step);
        }
        dag.compute_live_out();
        dag
    }

    fn capture(&self, param: Param, comp: usize) -> ChanRef {
        let writable = param.register.kind == kind::TEMP && param.relative.is_none();
        let node = writable
            .then(|| self.current_def.get(&(param.register, comp)).copied())
            .flatten();
        let write_seq = if writable {
            self.last_write_seq
                .get(&(param.register, comp))
                .copied()
                .unwrap_or(0)
        } else {
            0
        };
        ChanRef {
            node,
            param,
            comp,
            src_mod: param.source_modifier(),
            write_seq,
        }
    }

    fn add_instruction(&mut self, step: usize) {
        let inst_idx = self.bb_start + step;
        let inst = &self.instructions[inst_idx];
        let params = inst.params();
        let Some(&dst) = params.first() else {
            return;
        };
        let mask = if dst.register.kind == kind::DEPTHOUT {
            vec![0]
        } else {
            dst.mask()
        };
        if mask.is_empty() {
            return;
        }
        let sat = dst.result_modifier() & 1 != 0;
        let shift = dst.shift();
        let dst_mask = mask_bits(dst);

        let mut created: Vec<(usize, NodeOp)> = Vec::with_capacity(mask.len());
        for &c in &mask {
            let op = self.build_op(inst, &params, c, dst_mask);
            created.push((c, op));
        }

        for (c, op) in created {
            let nid = self.nodes.len();
            let deps = op_node_deps(&op);
            self.nodes.push(Node {
                step,
                inst_idx,
                dst,
                comp: c,
                sat,
                shift,
                op,
                consumers: Vec::new(),
                live_out: false,
            });
            for dep in deps {
                self.nodes[dep].consumers.push(nid);
            }
            self.step_nodes[step].push(nid);
            let slot = (dst.register, c);
            self.current_def.insert(slot, nid);
            self.last_write_seq.insert(slot, step + 1);
            self.writes_by_slot
                .entry(slot)
                .or_default()
                .push((step, nid));
        }
    }

    fn build_op(&self, inst: &Instruction, params: &[Param], c: usize, dst_mask: u8) -> NodeOp {
        let opaque = || -> NodeOp {
            let mut deps = Vec::new();
            for (slot, &p) in params.iter().enumerate().skip(1) {
                if p.register.kind == kind::TEMP && p.relative.is_none() {
                    let comps = read_components_mask(inst, slot, p, dst_mask);
                    for comp in 0..4usize {
                        if (comps & (1 << comp)) != 0
                            && let Some(&nid) = self.current_def.get(&(p.register, comp))
                        {
                            deps.push(nid);
                        }
                    }
                }
            }
            NodeOp::Opaque(deps)
        };
        let chan = |slot: usize, lane: usize| -> Option<ChanRef> {
            let p = *params.get(slot)?;
            let comp = p.swizzle().get(lane).copied().unwrap_or(0);
            Some(self.capture(p, comp))
        };
        match inst.opcode {
            opcode::MOV => chan(1, c).map_or_else(opaque, NodeOp::Mov),
            opcode::ADD => match (chan(1, c), chan(2, c)) {
                (Some(a), Some(b)) => NodeOp::Add(a, b),
                _ => opaque(),
            },
            opcode::SUB => match (chan(1, c), chan(2, c)) {
                (Some(a), Some(b)) => NodeOp::Sub(a, b),
                _ => opaque(),
            },
            opcode::MUL => match (chan(1, c), chan(2, c)) {
                (Some(a), Some(b)) => NodeOp::Mul(a, b),
                _ => opaque(),
            },
            opcode::MAD => match (chan(1, c), chan(2, c), chan(3, c)) {
                (Some(a), Some(b), Some(d)) => NodeOp::Mad(a, b, d),
                _ => opaque(),
            },
            opcode::RCP => chan(1, 3).map_or_else(opaque, NodeOp::Rcp),
            opcode::RSQ => chan(1, 3).map_or_else(opaque, NodeOp::Rsq),
            opcode::DP3 => {
                if let (Some(&s0), Some(&s1)) = (params.get(1), params.get(2))
                    && let (Some(d0), Some(d1), Some(d2)) = (chan(1, 0), chan(1, 1), chan(1, 2))
                    && let (Some(e0), Some(e1), Some(e2)) = (chan(2, 0), chan(2, 1), chan(2, 2))
                {
                    NodeOp::Dp3 {
                        s0,
                        s1,
                        deps0: [d0, d1, d2],
                        deps1: [e0, e1, e2],
                    }
                } else {
                    opaque()
                }
            }
            opcode::DP4 => {
                if let (Some(&s0), Some(&s1)) = (params.get(1), params.get(2))
                    && let (Some(d0), Some(d1), Some(d2), Some(d3)) =
                        (chan(1, 0), chan(1, 1), chan(1, 2), chan(1, 3))
                    && let (Some(e0), Some(e1), Some(e2), Some(e3)) =
                        (chan(2, 0), chan(2, 1), chan(2, 2), chan(2, 3))
                {
                    NodeOp::Dp4 {
                        s0,
                        s1,
                        deps0: [d0, d1, d2, d3],
                        deps1: [e0, e1, e2, e3],
                    }
                } else {
                    opaque()
                }
            }
            opcode::FRC => chan(1, c).map_or_else(opaque, NodeOp::Frc),
            opcode::SLT => match (chan(1, c), chan(2, c)) {
                (Some(a), Some(b)) => NodeOp::Slt(a, b),
                _ => opaque(),
            },
            opcode::EXP => chan(1, 3).map_or_else(opaque, NodeOp::Exp2),
            opcode::LOG => chan(1, 3).map_or_else(opaque, NodeOp::Log2),
            opcode::SINCOS if c < 2 => {
                chan(1, 3).map_or_else(opaque, |arg| NodeOp::Sincos { arg, comp: c })
            }
            _ => opaque(),
        }
    }

    fn compute_live_out(&mut self) {
        let mut last_defs: BTreeMap<(Register, usize), NodeId> = BTreeMap::new();
        let mut watched = [0u8; 32];
        for (nid, node) in self.nodes.iter_mut().enumerate() {
            if node.dst.register.kind == kind::TEMP {
                last_defs.insert((node.dst.register, node.comp), nid);
                if let Ok(reg_idx) = usize::try_from(node.dst.register.number)
                    && reg_idx < watched.len()
                    && node.comp < 4
                {
                    watched[reg_idx] |= 1u8 << node.comp;
                }
            } else {
                node.live_out = true;
            }
        }
        let after = live_temp_masks_after(self.instructions, self.bb_end, watched);
        self.unmatched_endrep = after.unmatched_endrep;
        for ((reg, comp), nid) in last_defs {
            let reg_idx = usize::try_from(reg.number).ok().filter(|&i| i < 32);
            if let Some(i) = reg_idx
                && comp < 4
            {
                let bit = 1u8 << comp;
                if (after.live[i] & bit) != 0 {
                    self.nodes[nid].live_out = true;
                    continue;
                }
                if (after.fallback[i] & bit) == 0 {
                    continue;
                }
            }
            let mut single = BTreeSet::new();
            single.insert((reg, comp));
            let start = self.nodes[nid].inst_idx;
            if !temps_dead_after(self.instructions, start, self.bb_end, &single) {
                self.nodes[nid].live_out = true;
            }
        }
    }

    pub(super) fn is_unclobbered(
        &self,
        leaf: &ChanRef,
        target_step: usize,
        extra_elim: &[NodeId],
    ) -> bool {
        if leaf.param.register.kind != kind::TEMP || leaf.param.relative.is_some() {
            return true;
        }
        let Some(writes) = self.writes_by_slot.get(&(leaf.param.register, leaf.comp)) else {
            return true;
        };
        for &(w_step, w_nid) in writes {
            if w_step >= leaf.write_seq
                && w_step < target_step
                && !self.eliminated.contains(&w_nid)
                && !extra_elim.contains(&w_nid)
            {
                return false;
            }
        }
        true
    }

    pub(super) fn is_dead_intermediate(&self, nid: NodeId, earliest_inst_idx: usize) -> bool {
        let node = &self.nodes[nid];
        if node.dst.register.kind != kind::TEMP || node.sat || node.shift != 0 {
            return false;
        }
        if !node.live_out {
            return true;
        }
        let slot = (node.dst.register, node.comp);
        if self.current_def.get(&slot).copied() == Some(nid)
            && earliest_inst_idx < node.inst_idx
            && (self.unmatched_endrep || node.dst.register.number >= 32)
        {
            let mut watched = BTreeSet::new();
            watched.insert(slot);
            return temps_dead_after(self.instructions, earliest_inst_idx, self.bb_end, &watched);
        }
        false
    }

    fn run_idiom_passes(&mut self) {
        loop {
            let prev_elim = self.eliminated.len();
            for nid in 0..self.nodes.len() {
                if self.eliminated.contains(&nid) || self.folded.contains_key(&nid) {
                    continue;
                }
                self.try_fold_at(nid);
            }
            if self.eliminated.len() == prev_elim {
                break;
            }
        }
        for nid in 0..self.nodes.len() {
            if !self.eliminated.contains(&nid) && !self.folded.contains_key(&nid) {
                self.try_fold_multi_rcp(nid);
            }
        }
        self.try_vec_mul_mat_pass();
        self.try_mat_mul_vec_pass();
    }

    pub(super) fn record_fold(&mut self, root: NodeId, form: FoldedForm, elim: Vec<NodeId>) {
        for &e in &elim {
            self.eliminated.insert(e);
        }
        self.folded.insert(root, form);
        self.folded_sources.insert(root, elim);
    }
}

/// Decompiles straight-line basic block `instructions[bb_start..bb_end]` into `BlockItem`s.
pub(super) fn emit_basic_block(
    program: &Program<'_>,
    instructions: &[Instruction],
    bb_start: usize,
    bb_end: usize,
    depth: usize,
    literal_registers: &BTreeSet<Register>,
) -> Result<Vec<BlockItem>, HlslError> {
    let mut dag = BlockDag::build(program, instructions, bb_start, bb_end);
    dag.run_idiom_passes();
    dag.emit_items(depth, literal_registers)
}

pub(super) fn same_vec(a: Param, b: Param, width: usize) -> bool {
    a.register == b.register
        && a.source_modifier() == 0
        && b.source_modifier() == 0
        && a.relative.is_none()
        && b.relative.is_none()
        && a.swizzle()[0..width] == b.swizzle()[0..width]
}

fn op_node_deps(op: &NodeOp) -> Vec<NodeId> {
    let mut deps = Vec::new();
    let mut push = |c: &ChanRef| {
        if let Some(id) = c.node {
            deps.push(id);
        }
    };
    match op {
        NodeOp::Mov(a)
        | NodeOp::Rcp(a)
        | NodeOp::Rsq(a)
        | NodeOp::Frc(a)
        | NodeOp::Exp2(a)
        | NodeOp::Log2(a)
        | NodeOp::Sincos { arg: a, .. } => push(a),
        NodeOp::Add(a, b) | NodeOp::Sub(a, b) | NodeOp::Mul(a, b) | NodeOp::Slt(a, b) => {
            push(a);
            push(b);
        }
        NodeOp::Mad(a, b, c) => {
            push(a);
            push(b);
            push(c);
        }
        NodeOp::Dp3 { deps0, deps1, .. } => {
            for d in deps0.iter().chain(deps1.iter()) {
                push(d);
            }
        }
        NodeOp::Dp4 { deps0, deps1, .. } => {
            for d in deps0.iter().chain(deps1.iter()) {
                push(d);
            }
        }
        NodeOp::Opaque(ids) => {
            deps.extend_from_slice(ids);
        }
    }
    deps.sort_unstable();
    deps.dedup();
    deps
}

pub(super) fn mask_bits(param: Param) -> u8 {
    param
        .mask()
        .into_iter()
        .fold(0u8, |bits, comp| bits | (1 << comp))
}

/// Which components of source `param` at operand `slot` `inst` reads, as a 4-bit mask.
pub(super) fn read_components_mask(
    inst: &Instruction,
    slot: usize,
    param: Param,
    dst_mask: u8,
) -> u8 {
    let swizzle = param.swizzle();
    match inst.opcode {
        opcode::IF | opcode::REP | opcode::IFC | opcode::BREAKC => 1 << swizzle[0],
        opcode::RCP | opcode::RSQ | opcode::EXP | opcode::LOG | opcode::SINCOS | opcode::POW => {
            1 << swizzle[3]
        }
        opcode::DP3 | opcode::CRS | opcode::NRM => {
            (1 << swizzle[0]) | (1 << swizzle[1]) | (1 << swizzle[2])
        }
        opcode::DP4 | opcode::TEXLD | opcode::TEXLDL | opcode::TEXLDD | opcode::TEXKILL => {
            (1 << swizzle[0]) | (1 << swizzle[1]) | (1 << swizzle[2]) | (1 << swizzle[3])
        }
        opcode::DP2ADD => {
            if slot == 3 {
                1 << swizzle[3]
            } else {
                (1 << swizzle[0]) | (1 << swizzle[1])
            }
        }
        _ => {
            let mut bits = 0u8;
            for (comp, &swiz) in swizzle.iter().enumerate() {
                if (dst_mask & (1 << comp)) != 0 {
                    bits |= 1 << swiz;
                }
            }
            bits
        }
    }
}
