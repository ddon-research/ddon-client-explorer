//! Statement emission and vector re-coalescing from a folded `BlockDag`.

use super::super::sm3::{Instruction, Param, Register};
use super::dag::{BlockDag, ChanRef, FloorArg, FoldedForm, NodeId, same_vec};
use super::schedule::BlockItem;
use super::statement::{LETTERS, indent, letters, saturated};
use super::{HlslError, Program, kind};
use std::collections::BTreeSet;

struct RootPiece {
    inst_idx: usize,
    dst: Param,
    comp: usize,
    sat: bool,
    shift: u32,
    whole_inst: bool,
    form: Option<FoldedForm>,
    orig_insts: Vec<Instruction>,
}

impl BlockDag<'_> {
    fn collect_root_pieces(&self) -> Vec<RootPiece> {
        let mut pieces = Vec::new();
        for step in 0..self.step_nodes.len() {
            let nids = &self.step_nodes[step];
            let surviving: Vec<NodeId> = nids
                .iter()
                .copied()
                .filter(|nid| !self.eliminated.contains(nid))
                .collect();
            if surviving.is_empty() {
                continue;
            }
            let any_folded = surviving.iter().any(|nid| self.folded.contains_key(nid));
            let all_survived = surviving.len() == nids.len();
            if !any_folded && all_survived {
                let first = &self.nodes[surviving[0]];
                pieces.push(RootPiece {
                    inst_idx: first.inst_idx,
                    dst: first.dst,
                    comp: first.comp,
                    sat: first.sat,
                    shift: first.shift,
                    whole_inst: true,
                    form: None,
                    orig_insts: vec![self.instructions[first.inst_idx].clone()],
                });
                continue;
            }
            for nid in surviving {
                let node = &self.nodes[nid];
                let mut orig_insts = Vec::new();
                if let Some(elims) = self.folded_sources.get(&nid) {
                    let mut inst_ids: Vec<usize> =
                        elims.iter().map(|&eid| self.nodes[eid].inst_idx).collect();
                    inst_ids.push(node.inst_idx);
                    inst_ids.sort_unstable();
                    inst_ids.dedup();
                    for id in inst_ids {
                        orig_insts.push(self.instructions[id].clone());
                    }
                } else {
                    orig_insts.push(self.instructions[node.inst_idx].clone());
                }
                pieces.push(RootPiece {
                    inst_idx: node.inst_idx,
                    dst: node.dst,
                    comp: node.comp,
                    sat: node.sat,
                    shift: node.shift,
                    whole_inst: false,
                    form: self.folded.get(&nid).cloned(),
                    orig_insts,
                });
            }
        }
        pieces
    }

    pub(super) fn emit_items(
        &self,
        depth: usize,
        literal_registers: &BTreeSet<Register>,
    ) -> Result<Vec<BlockItem>, HlslError> {
        let pieces = self.collect_root_pieces();
        let mut items = Vec::new();
        let mut i = 0;
        while i < pieces.len() {
            if pieces[i].form.is_none() {
                let mut end = i + 1;
                while end < pieces.len()
                    && pieces[end].form.is_none()
                    && pieces[end].inst_idx == pieces[i].inst_idx
                {
                    end += 1;
                }
                let mask: Vec<usize> = pieces[i..end].iter().map(|p| p.comp).collect();
                let inst = &self.instructions[pieces[i].inst_idx];
                let lines = if pieces[i].whole_inst
                    || mask == pieces[i].dst.mask()
                    || pieces[i].dst.register.kind == kind::DEPTHOUT
                {
                    let mut dummy_depth = super::statement::BlockState { depth, loops: 0 };
                    self.program.statement(inst, &mut dummy_depth)?
                } else {
                    self.program.statement_masked(inst, &mask, depth)?
                };
                items.push(BlockItem::from_instructions(
                    std::slice::from_ref(inst),
                    lines,
                    literal_registers,
                ));
                i = end;
                continue;
            }

            let mut end = i + 1;
            while end < pieces.len() && can_coalesce_group(&pieces[i..end], &pieces[end]) {
                end += 1;
            }
            let group = &pieces[i..end];
            items.push(self.emit_folded_group(group, depth, literal_registers)?);
            i = end;
        }
        Ok(items)
    }

    fn emit_folded_group(
        &self,
        group: &[RootPiece],
        depth: usize,
        literal_registers: &BTreeSet<Register>,
    ) -> Result<BlockItem, HlslError> {
        let mut sorted: Vec<&RootPiece> = group.iter().collect();
        sorted.sort_by_key(|p| p.comp);
        let first = sorted[0];
        let at = self.instructions[first.inst_idx].at;
        let mask: Vec<usize> = sorted.iter().map(|p| p.comp).collect();
        let target = self.program.target(first.dst, at)?;

        let mut merged_insts: Vec<Instruction> = Vec::new();
        let mut seen_at = BTreeSet::new();
        for piece in group {
            for inst in &piece.orig_insts {
                if seen_at.insert(inst.at) {
                    merged_insts.push(inst.clone());
                }
            }
        }
        merged_insts.sort_by_key(|inst| inst.at);

        let lines = self.emit_folded_lines(&sorted, &target, &mask, depth, at)?;
        Ok(BlockItem::from_instructions(
            &merged_insts,
            lines,
            literal_registers,
        ))
    }

    fn emit_folded_lines(
        &self,
        sorted: &[&RootPiece],
        target: &super::statement::Target,
        mask: &[usize],
        depth: usize,
        at: usize,
    ) -> Result<Vec<String>, HlslError> {
        let first = sorted[0];
        let assign = |expr: String| {
            Program::assign_mask(target, first.dst, mask, expr, depth, at).map(|line| vec![line])
        };
        match first.form.as_ref() {
            Some(FoldedForm::Sincos { angle }) => {
                self.emit_sincos_lines(*angle, target, first.dst, mask, depth, at)
            }
            Some(FoldedForm::Sqrt { .. }) => {
                let args: Vec<ChanRef> = sorted
                    .iter()
                    .filter_map(|p| match p.form {
                        Some(FoldedForm::Sqrt { arg }) => Some(arg),
                        _ => None,
                    })
                    .collect();
                assign(format!("sqrt({})", self.format_chan_vec(&args, at)?))
            }
            Some(FoldedForm::Length { vec, width }) => {
                let dims = &[0, 1, 2, 3][..*width];
                assign(format!("length({})", self.program.source(*vec, dims, at)?))
            }
            Some(FoldedForm::Normalize { vec, .. }) => {
                let mut expr = format!("normalize({})", self.program.source(*vec, &[0, 1, 2], at)?);
                if mask != [0, 1, 2] {
                    expr.push('.');
                    expr.push_str(&letters(mask));
                }
                assign(expr)
            }
            Some(FoldedForm::Floor { .. } | FoldedForm::Trunc { .. }) => {
                let is_trunc = matches!(first.form, Some(FoldedForm::Trunc { .. }));
                let args: Vec<FloorArg> = sorted
                    .iter()
                    .filter_map(|p| match p.form {
                        Some(FoldedForm::Floor { arg } | FoldedForm::Trunc { arg }) => Some(arg),
                        _ => None,
                    })
                    .collect();
                let fn_name = if is_trunc { "trunc" } else { "floor" };
                assign(format!("{fn_name}({})", self.format_floor_args(&args, at)?))
            }
            Some(FoldedForm::Pow { .. }) => {
                let (bases, exps): (Vec<ChanRef>, Vec<ChanRef>) = sorted
                    .iter()
                    .filter_map(|p| match p.form {
                        Some(FoldedForm::Pow { base, exp }) => Some((base, exp)),
                        _ => None,
                    })
                    .unzip();
                assign(format!(
                    "pow({}, {})",
                    self.format_chan_vec(&bases, at)?,
                    self.format_chan_vec(&exps, at)?
                ))
            }
            Some(FoldedForm::Div { den, .. }) => {
                let nums: Vec<ChanRef> = sorted
                    .iter()
                    .filter_map(|p| match p.form {
                        Some(FoldedForm::Div { num, .. }) => Some(num),
                        _ => None,
                    })
                    .collect();
                assign(format!(
                    "{} / {}",
                    self.format_chan_vec(&nums, at)?,
                    self.format_chan(*den, at)?
                ))
            }
            Some(form @ (FoldedForm::MatMulVec { .. } | FoldedForm::VecMulMat { .. })) => {
                self.emit_matrix_mul(form, target, first.dst, depth, at)
            }
            None => Ok(Vec::new()),
        }
    }

    fn emit_matrix_mul(
        &self,
        form: &FoldedForm,
        target: &super::statement::Target,
        dst_param: Param,
        depth: usize,
        at: usize,
    ) -> Result<Vec<String>, HlslError> {
        match form {
            FoldedForm::MatMulVec {
                mat_expr,
                mat_rows,
                mat_cols,
                vec,
                width,
                dst_mask,
            } => {
                let dims = &[0, 1, 2, 3][..*width];
                let vec_expr = self.program.source(*vec, dims, at)?;
                let mat_arg = if dst_mask.len() == *mat_rows && *width == *mat_cols {
                    mat_expr.clone()
                } else {
                    format!("(float{}x{width}){mat_expr}", dst_mask.len())
                };
                Program::assign_mask(
                    target,
                    dst_param,
                    dst_mask,
                    format!("mul({mat_arg}, {vec_expr})"),
                    depth,
                    at,
                )
                .map(|line| vec![line])
            }
            FoldedForm::VecMulMat {
                mat_expr,
                mat_rows,
                mat_cols,
                rows,
                cols,
                args,
                has_const_one_w,
                dst_mask,
            } => {
                let v_expr = if *has_const_one_w {
                    format!("float4({}, 1.0)", self.format_chan_vec(args, at)?)
                } else {
                    self.format_chan_vec(args, at)?
                };
                let mat_arg = if *rows == *mat_rows && *cols == *mat_cols {
                    mat_expr.clone()
                } else {
                    format!("(float{rows}x{cols}){mat_expr}")
                };
                Program::assign_mask(
                    target,
                    dst_param,
                    dst_mask,
                    format!("mul({v_expr}, {mat_arg})"),
                    depth,
                    at,
                )
                .map(|line| vec![line])
            }
            _ => Ok(Vec::new()),
        }
    }

    fn emit_sincos_lines(
        &self,
        angle: ChanRef,
        target: &super::statement::Target,
        dst_param: Param,
        mask: &[usize],
        depth: usize,
        at: usize,
    ) -> Result<Vec<String>, HlslError> {
        let val = self.format_chan(angle, at)?;
        if mask.contains(&0) && mask.contains(&1) && dst_param.result_modifier() == 0 {
            return Ok(vec![format!(
                "{}sincos({val}, {}.y, {}.x);",
                indent(depth),
                target.name,
                target.name
            )]);
        }
        let mut out = Vec::new();
        for (c, func) in [(0, "cos"), (1, "sin")] {
            if mask.contains(&c) {
                out.push(format!(
                    "{}{}.{} = {};",
                    indent(depth),
                    target.name,
                    LETTERS[c],
                    saturated(dst_param, format!("{func}({val})"), at)?
                ));
            }
        }
        Ok(out)
    }

    fn format_chan(&self, ch: ChanRef, at: usize) -> Result<String, HlslError> {
        let synth = Param::read(
            (ch.param.token & !(0xff << 16)) | (u32::try_from(ch.comp).unwrap_or(0) << 16),
            ch.param.relative,
        );
        self.program.source(synth, &[0], at)
    }

    fn format_chan_vec(&self, chans: &[ChanRef], at: usize) -> Result<String, HlslError> {
        if chans.len() == 1 {
            return self.format_chan(chans[0], at);
        }
        let first = chans[0];
        let same = chans.iter().all(|c| {
            c.param.register == first.param.register
                && c.src_mod == first.src_mod
                && c.param.relative == first.param.relative
        });
        if same {
            let mut swizzle = 0u32;
            for (slot, c) in chans.iter().enumerate() {
                swizzle |= u32::try_from(c.comp).unwrap_or(0) << (slot * 2);
            }
            let synth = Param::read(
                (first.param.token & !(0xff << 16)) | (swizzle << 16),
                first.param.relative,
            );
            let k: Vec<usize> = (0..chans.len()).collect();
            return self.program.source(synth, &k, at);
        }
        let mut parts = Vec::with_capacity(chans.len());
        for c in chans {
            parts.push(self.format_chan(*c, at)?);
        }
        Ok(format!(
            "{}({})",
            super::vector(parts.len()),
            parts.join(", ")
        ))
    }

    fn format_floor_args(&self, args: &[FloorArg], at: usize) -> Result<String, HlslError> {
        if args.len() == 1 {
            return match args[0] {
                FloorArg::Single(c) => self.format_chan(c, at),
                FloorArg::Mul(a, b) => Ok(format!(
                    "{} * {}",
                    self.format_chan(a, at)?,
                    self.format_chan(b, at)?
                )),
            };
        }
        if args.iter().all(|a| matches!(a, FloorArg::Single(_))) {
            let chans: Vec<ChanRef> = args
                .iter()
                .filter_map(|a| match a {
                    FloorArg::Single(c) => Some(*c),
                    FloorArg::Mul(..) => None,
                })
                .collect();
            return self.format_chan_vec(&chans, at);
        }
        if args.iter().all(|a| matches!(a, FloorArg::Mul(..))) {
            let (lefts, rights): (Vec<ChanRef>, Vec<ChanRef>) = args
                .iter()
                .filter_map(|a| match a {
                    FloorArg::Mul(l, r) => Some((*l, *r)),
                    FloorArg::Single(_) => None,
                })
                .unzip();
            return Ok(format!(
                "{} * {}",
                self.format_chan_vec(&lefts, at)?,
                self.format_chan_vec(&rights, at)?
            ));
        }
        let mut parts = Vec::with_capacity(args.len());
        for arg in args {
            parts.push(match *arg {
                FloorArg::Single(c) => self.format_chan(c, at)?,
                FloorArg::Mul(a, b) => format!(
                    "{} * {}",
                    self.format_chan(a, at)?,
                    self.format_chan(b, at)?
                ),
            });
        }
        Ok(format!(
            "{}({})",
            super::vector(parts.len()),
            parts.join(", ")
        ))
    }
}

pub(super) fn chan_reads_slot(ch: ChanRef, reg: Register, comp: usize) -> bool {
    ch.param.register == reg && (ch.param.relative.is_some() || ch.comp == comp)
}

pub(super) fn form_reads_slot(form: &FoldedForm, reg: Register, comp: usize) -> bool {
    match form {
        FoldedForm::Sqrt { arg } | FoldedForm::Sincos { angle: arg } => {
            chan_reads_slot(*arg, reg, comp)
        }
        FoldedForm::Pow { base, exp } => {
            chan_reads_slot(*base, reg, comp) || chan_reads_slot(*exp, reg, comp)
        }
        FoldedForm::Div { num, den } => {
            chan_reads_slot(*num, reg, comp) || chan_reads_slot(*den, reg, comp)
        }
        FoldedForm::Floor { arg } | FoldedForm::Trunc { arg } => match arg {
            FloorArg::Single(a) => chan_reads_slot(*a, reg, comp),
            FloorArg::Mul(a, b) => chan_reads_slot(*a, reg, comp) || chan_reads_slot(*b, reg, comp),
        },
        FoldedForm::Normalize { vec, .. } => {
            vec.register == reg && (vec.relative.is_some() || vec.swizzle()[..3].contains(&comp))
        }
        FoldedForm::Length { vec, width } | FoldedForm::MatMulVec { vec, width, .. } => {
            vec.register == reg
                && (vec.relative.is_some() || vec.swizzle()[..*width].contains(&comp))
        }
        FoldedForm::VecMulMat { args, .. } => {
            args.iter().any(|arg| chan_reads_slot(*arg, reg, comp))
        }
    }
}

fn can_coalesce_group(group: &[RootPiece], cand: &RootPiece) -> bool {
    let Some(first) = group.first() else {
        return false;
    };
    if first.dst.register != cand.dst.register
        || first.sat != cand.sat
        || first.shift != cand.shift
        || group.iter().any(|p| p.comp == cand.comp)
    {
        return false;
    }
    let compatible = match (first.form.as_ref(), cand.form.as_ref()) {
        (Some(FoldedForm::Sqrt { .. }), Some(FoldedForm::Sqrt { .. }))
        | (Some(FoldedForm::Pow { .. }), Some(FoldedForm::Pow { .. })) => true,
        (
            Some(FoldedForm::Normalize { vec: va, rsq: ra }),
            Some(FoldedForm::Normalize { vec: vb, rsq: rb }),
        ) => ra == rb && same_vec(*va, *vb, 3),
        (Some(FoldedForm::Sincos { angle: aa }), Some(FoldedForm::Sincos { angle: ab })) => {
            first.inst_idx == cand.inst_idx && aa.same_value(ab)
        }
        (Some(FoldedForm::Floor { .. }), Some(FoldedForm::Floor { .. }))
        | (Some(FoldedForm::Trunc { .. }), Some(FoldedForm::Trunc { .. })) => {
            first.inst_idx == cand.inst_idx
        }
        (Some(FoldedForm::Div { den: da, .. }), Some(FoldedForm::Div { den: db, .. })) => {
            first.inst_idx == cand.inst_idx && da.same_value(db)
        }
        _ => false,
    };
    if !compatible {
        return false;
    }
    if let Some(form) = cand.form.as_ref()
        && group.iter().any(|earlier| {
            earlier.inst_idx != cand.inst_idx
                && form_reads_slot(form, earlier.dst.register, earlier.comp)
        })
    {
        return false;
    }
    true
}
