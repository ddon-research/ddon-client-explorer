//! Integer induction recovery for `rep`+`breakc` loops driving `mova a0` and relative constant
//! reads.

use super::super::sm3::{Instruction, Param, Register, opcode};
use super::dag::{mask_bits, read_components_mask};
use super::schedule::{matching_endif, matching_rep_before, temps_dead_after};
use super::{Program, kind};
use std::collections::BTreeSet;

pub(super) struct ActiveInducedLoop {
    pub(super) endrep_idx: usize,
    pub(super) addr_comp: usize,
    pub(super) prev_alias: Option<String>,
    pub(super) mova_indices: BTreeSet<usize>,
    pub(super) step_idx: usize,
}

pub(super) struct InducedLoop {
    pub(super) endrep_idx: usize,
    pub(super) idx_reg: Register,
    pub(super) idx_comp: usize,
    pub(super) addr_comp: usize,
    pub(super) mova_indices: BTreeSet<usize>,
    pub(super) step_idx: usize,
}

impl Program<'_> {
    pub(super) fn int_literal_word(&self, param: Param, comp: usize) -> Option<i32> {
        if param.relative.is_some()
            || param.register.kind != kind::CONSTINT
            || param.source_modifier() != 0
        {
            return None;
        }
        let words = self.literal_bits.get(&param.register)?;
        let lane = param.swizzle().get(comp).copied().unwrap_or(0);
        words
            .get(lane)
            .map(|&w| i32::from_le_bytes(w.to_le_bytes()))
    }

    pub(super) fn analyze_induced_loop(
        &self,
        instructions: &[Instruction],
        start: usize,
        count_param: Param,
        p0: Param,
        p1: Param,
    ) -> Option<InducedLoop> {
        if p0.relative.is_some() || p1.relative.is_some() {
            return None;
        }
        if self.int_literal_word(count_param, 0) != Some(255) {
            return None;
        }
        let endrep_idx = matching_endrep(instructions, start + 1)?;
        if endrep_idx <= start + 3 {
            return None;
        }
        let step_idx = endrep_idx - 1;
        let (idx_reg, idx_comp) = self.match_induced_step(&instructions[step_idx], p0, p1)?;
        let (addr_comp, mova_indices) =
            scan_induced_body(instructions, start + 2, step_idx, idx_reg, idx_comp)?;
        let mut dead = BTreeSet::new();
        dead.insert((idx_reg, idx_comp));
        if !temps_dead_after(instructions, start, endrep_idx + 1, &dead)
            || !addr_dead_after(instructions, endrep_idx + 1, addr_comp)
            || !self.is_proven_integer(instructions, start, idx_reg, idx_comp)
        {
            return None;
        }
        Some(InducedLoop {
            endrep_idx,
            idx_reg,
            idx_comp,
            addr_comp,
            mova_indices,
            step_idx,
        })
    }

    fn match_induced_step(
        &self,
        step_inst: &Instruction,
        p0: Param,
        p1: Param,
    ) -> Option<(Register, usize)> {
        if step_inst.opcode != opcode::ADD || step_inst.predicated {
            return None;
        }
        let step_params = step_inst.params();
        let [s_dst, sa, sb] = step_params.as_slice() else {
            return None;
        };
        if !is_plain_temp(*s_dst) {
            return None;
        }
        let [idx_comp] = s_dst.mask()[..] else {
            return None;
        };
        let idx_reg = s_dst.register;
        let is_idx = |p: Param| {
            p.register == idx_reg
                && p.swizzle()[idx_comp] == idx_comp
                && p.source_modifier() == 0
                && p.relative.is_none()
        };
        let is_one = |p: Param| {
            matches!(
                self.literal_word(p, idx_comp),
                Some((0x3f80_0000, 0) | (0xbf80_0000, 1))
            )
        };
        if !((is_idx(*sa) && is_one(*sb)) || (is_idx(*sb) && is_one(*sa))) {
            return None;
        }
        let is_brk = |p: Param| {
            p.register == idx_reg
                && p.swizzle()[0] == idx_comp
                && p.source_modifier() == 0
                && p.relative.is_none()
        };
        (is_brk(p0) ^ is_brk(p1)).then_some((idx_reg, idx_comp))
    }

    fn is_proven_integer(
        &self,
        instructions: &[Instruction],
        before: usize,
        reg: Register,
        comp: usize,
    ) -> bool {
        let mut cur_reg = reg;
        let mut cur_comp = comp;
        let mut idx = before;
        while idx > 0 {
            idx -= 1;
            let inst = &instructions[idx];
            if let Some(next) = skip_closed_block_back(instructions, idx, cur_reg, cur_comp) {
                idx = next;
                continue;
            }
            if is_integer_flow_barrier(inst.opcode) {
                return false;
            }
            if !inst_writes_slot(inst, cur_reg, cur_comp) {
                continue;
            }
            if inst.predicated {
                return false;
            }
            let params = inst.params();
            let Some(&dst) = params.first() else {
                return false;
            };
            if dst.result_modifier() != 0 || dst.shift() != 0 || dst.relative.is_some() {
                return false;
            }
            match inst.opcode {
                opcode::MOV => {
                    let Some(&src) = params.get(1) else {
                        return false;
                    };
                    if src.relative.is_some() {
                        return false;
                    }
                    let src_comp = src.swizzle()[cur_comp];
                    if let Some((bits, m)) = self.literal_word(src, cur_comp) {
                        let val = f32::from_bits(bits);
                        return matches!(m, 0 | 1 | 11 | 12)
                            && val.is_finite()
                            && val.fract() == 0.0;
                    }
                    if src.register.kind == kind::TEMP && src.source_modifier() == 0 {
                        cur_reg = src.register;
                        cur_comp = src_comp;
                        continue;
                    }
                    return false;
                }
                opcode::MAD => return is_trunc_mad(instructions, idx, cur_comp),
                opcode::ADD => return is_floor_add(instructions, idx, cur_comp),
                _ => return false,
            }
        }
        false
    }
}

fn scan_induced_body(
    instructions: &[Instruction],
    body_start: usize,
    step_idx: usize,
    idx_reg: Register,
    idx_comp: usize,
) -> Option<(usize, BTreeSet<usize>)> {
    let mut if_depth = 0usize;
    let mut mova_indices = BTreeSet::new();
    let mut addr_comp: Option<usize> = None;
    let mut non_induced_mova_mask = 0u8;
    for (offset, inst) in instructions[body_start..step_idx].iter().enumerate() {
        let cur_idx = body_start + offset;
        if inst.predicated {
            return None;
        }
        match inst.opcode {
            opcode::IF | opcode::IFC => if_depth += 1,
            opcode::ENDIF => if_depth = if_depth.checked_sub(1)?,
            opcode::ELSE if if_depth == 0 => return None,
            opcode::REP
            | opcode::ENDREP
            | opcode::LOOP
            | opcode::ENDLOOP
            | opcode::CALL
            | opcode::CALLNZ
            | opcode::RET
            | opcode::LABEL => return None,
            _ => {}
        }
        let params = inst.params();
        if inst.opcode == opcode::MOVA
            && let Some(c) = match_induced_mova(&params, idx_reg, idx_comp, if_depth)
        {
            if (non_induced_mova_mask & (1 << c)) != 0 {
                return None;
            }
            if let Some(prev_c) = addr_comp
                && prev_c != c
            {
                return None;
            }
            addr_comp = Some(c);
            mova_indices.insert(cur_idx);
            continue;
        }
        if inst.opcode == opcode::MOVA {
            let &dst = params.first()?;
            if dst.relative.is_some() {
                return None;
            }
            if dst.register.kind == kind::ADDR && dst.register.number == 0 {
                let write_mask = mask_bits(dst);
                if let Some(c) = addr_comp
                    && (write_mask & (1 << c)) != 0
                {
                    return None;
                }
                non_induced_mova_mask |= write_mask;
            }
        }
        if reads_unaliased_addr(&params, addr_comp, mova_indices.is_empty())
            || inst_touches_slot(inst, &params, idx_reg, idx_comp)
        {
            return None;
        }
    }
    if if_depth != 0 {
        return None;
    }
    let resolved_comp = addr_comp?;
    if (non_induced_mova_mask & (1 << resolved_comp)) != 0 {
        return None;
    }
    Some((resolved_comp, mova_indices))
}

fn mova_write_comp(params: &[Param]) -> Option<usize> {
    let [dst, ..] = params else {
        return None;
    };
    if dst.register.kind != kind::ADDR
        || dst.register.number != 0
        || dst.result_modifier() != 0
        || dst.shift() != 0
        || dst.relative.is_some()
    {
        return None;
    }
    let [c] = dst.mask()[..] else {
        return None;
    };
    Some(c)
}

fn match_induced_mova(
    params: &[Param],
    idx_reg: Register,
    idx_comp: usize,
    if_depth: usize,
) -> Option<usize> {
    let c = mova_write_comp(params)?;
    let src = params.get(1)?;
    (if_depth == 0
        && src.register == idx_reg
        && src.swizzle()[c] == idx_comp
        && src.source_modifier() == 0
        && src.relative.is_none())
    .then_some(c)
}

fn reads_unaliased_addr(params: &[Param], addr_comp: Option<usize>, no_mova_yet: bool) -> bool {
    params.iter().any(|param| {
        param.relative.is_some_and(|rel| {
            let rel_p = Param::read(rel, None);
            rel_p.register.kind == kind::ADDR
                && rel_p.register.number == 0
                && (addr_comp.is_none() || (addr_comp == Some(rel_p.swizzle()[0]) && no_mova_yet))
        })
    })
}

fn skip_closed_block_back(
    instructions: &[Instruction],
    idx: usize,
    reg: Register,
    comp: usize,
) -> Option<usize> {
    let open = match instructions[idx].opcode {
        opcode::ENDREP => matching_rep_before(instructions, idx)?,
        opcode::ENDIF => matching_if_before(instructions, idx)?,
        _ => return None,
    };
    let clean = instructions[open + 1..idx]
        .iter()
        .all(|inner| !inst_writes_slot(inner, reg, comp));
    clean.then_some(open)
}

const fn is_integer_flow_barrier(op: u16) -> bool {
    matches!(
        op,
        opcode::IF
            | opcode::IFC
            | opcode::ELSE
            | opcode::REP
            | opcode::ENDREP
            | opcode::ENDIF
            | opcode::LOOP
            | opcode::ENDLOOP
            | opcode::CALL
            | opcode::CALLNZ
            | opcode::LABEL
            | opcode::RET
    )
}

fn matching_endrep(instructions: &[Instruction], from: usize) -> Option<usize> {
    let mut nest = 0usize;
    for (offset, inst) in instructions[from..].iter().enumerate() {
        match inst.opcode {
            opcode::REP => nest += 1,
            opcode::ENDREP if nest == 0 => return Some(from + offset),
            opcode::ENDREP => nest -= 1,
            _ => {}
        }
    }
    None
}

fn matching_if_before(instructions: &[Instruction], before: usize) -> Option<usize> {
    let mut nest = 0usize;
    for idx in (0..before).rev() {
        match instructions[idx].opcode {
            opcode::ENDIF => nest += 1,
            opcode::IF | opcode::IFC if nest == 0 => return Some(idx),
            opcode::IF | opcode::IFC => nest -= 1,
            _ => {}
        }
    }
    None
}

fn has_dst(inst: &Instruction) -> bool {
    inst.tokens.first().is_some_and(|t| t & 0x8000_0000 != 0)
        && !matches!(
            inst.opcode,
            opcode::TEXKILL | opcode::IF | opcode::IFC | opcode::BREAKC | opcode::REP
        )
}

fn inst_writes_slot(inst: &Instruction, reg: Register, comp: usize) -> bool {
    has_dst(inst)
        && inst
            .params()
            .first()
            .is_some_and(|dst| dst.register == reg && dst.mask().contains(&comp))
}

fn inst_touches_slot(inst: &Instruction, params: &[Param], reg: Register, comp: usize) -> bool {
    let hd = has_dst(inst);
    if hd
        && let Some(dst) = params.first()
        && dst.register == reg
        && dst.mask().contains(&comp)
    {
        return true;
    }
    let dst_mask = if hd && let Some(dst) = params.first() {
        mask_bits(*dst)
    } else {
        0b1111
    };
    let srcs = if hd {
        params.get(1..).unwrap_or(&[])
    } else {
        params
    };
    srcs.iter().enumerate().any(|(slot, p)| {
        p.register == reg
            && p.relative.is_none()
            && (read_components_mask(inst, slot + usize::from(hd), *p, dst_mask) & (1 << comp)) != 0
    })
}

fn addr_dead_after(instructions: &[Instruction], from: usize, addr_comp: usize) -> bool {
    let mut scopes: Vec<(bool, bool)> = Vec::new();
    let mut idx = from;
    while idx < instructions.len() {
        let inst = &instructions[idx];
        if inst.predicated
            || matches!(
                inst.opcode,
                opcode::CALL | opcode::CALLNZ | opcode::LOOP | opcode::ENDLOOP
            )
        {
            return false;
        }
        if let Some(next) = step_addr_scope(instructions, idx, &mut scopes) {
            idx = next;
            continue;
        }
        if matches!(
            inst.opcode,
            opcode::IF | opcode::IFC | opcode::REP | opcode::ELSE | opcode::ENDIF | opcode::ENDREP
        ) {
            return false;
        }
        let params = inst.params();
        if !scopes.iter().any(|&(_, k)| k) && params_read_addr(&params, addr_comp) {
            return false;
        }
        if inst_writes_addr(&params, addr_comp) {
            let Some((_, killed)) = scopes.last_mut() else {
                return true;
            };
            *killed = true;
        }
        idx += 1;
    }
    true
}

fn step_addr_scope(
    instructions: &[Instruction],
    idx: usize,
    scopes: &mut Vec<(bool, bool)>,
) -> Option<usize> {
    match instructions[idx].opcode {
        opcode::IF | opcode::IFC => scopes.push((false, false)),
        opcode::REP => scopes.push((true, false)),
        opcode::ELSE => {
            if let Some((is_rep, killed)) = scopes.last_mut() {
                if *is_rep {
                    return None;
                }
                *killed = false;
            } else {
                return Some(matching_endif(instructions, idx + 1)? + 1);
            }
        }
        opcode::ENDIF => {
            if let Some((is_rep, _)) = scopes.last() {
                if *is_rep {
                    return None;
                }
                scopes.pop();
            }
        }
        opcode::ENDREP => {
            let (true, _) = scopes.pop()? else {
                return None;
            };
        }
        _ => return None,
    }
    Some(idx + 1)
}

fn params_read_addr(params: &[Param], addr_comp: usize) -> bool {
    params.iter().any(|p| {
        p.relative.is_some_and(|rel| {
            let addr = Param::read(rel, None);
            addr.register.kind == kind::ADDR
                && addr.register.number == 0
                && addr.swizzle()[0] == addr_comp
        })
    })
}

fn inst_writes_addr(params: &[Param], addr_comp: usize) -> bool {
    params.first().is_some_and(|dst| {
        dst.register.kind == kind::ADDR
            && dst.register.number == 0
            && dst.mask().contains(&addr_comp)
    })
}

fn find_producer_op(
    instructions: &[Instruction],
    before: usize,
    reg: Register,
    comp: usize,
) -> Option<(usize, u16)> {
    for idx in (0..before).rev() {
        let inst = &instructions[idx];
        if is_integer_flow_barrier(inst.opcode) {
            return None;
        }
        if inst_writes_slot(inst, reg, comp) {
            return (!inst.predicated).then_some((idx, inst.opcode));
        }
    }
    None
}

fn is_floor_add(instructions: &[Instruction], add_idx: usize, comp: usize) -> bool {
    let params = instructions[add_idx].params();
    let [_, a, b] = params.as_slice() else {
        return false;
    };
    let check = |frc_p: Param, x_p: Param| -> bool {
        if frc_p.source_modifier() != 1
            || x_p.source_modifier() != 0
            || frc_p.relative.is_some()
            || x_p.relative.is_some()
        {
            return false;
        }
        let f_comp = frc_p.swizzle()[comp];
        let Some((f_idx, opcode::FRC)) =
            find_producer_op(instructions, add_idx, frc_p.register, f_comp)
        else {
            return false;
        };
        let f_params = instructions[f_idx].params();
        let [Some(&f_dst), Some(&fx)] = [f_params.first(), f_params.get(1)] else {
            return false;
        };
        if f_dst.result_modifier() != 0
            || f_dst.shift() != 0
            || f_dst.relative.is_some()
            || fx.source_modifier() != 0
            || fx.relative.is_some()
        {
            return false;
        }
        let x_comp = x_p.swizzle()[comp];
        if fx.register != x_p.register || fx.swizzle()[f_comp] != x_comp {
            return false;
        }
        !instructions[f_idx + 1..add_idx].iter().any(|inst| {
            is_integer_flow_barrier(inst.opcode) || inst_writes_slot(inst, x_p.register, x_comp)
        })
    };
    check(*b, *a) || check(*a, *b)
}

fn is_trunc_mad(instructions: &[Instruction], mad_idx: usize, comp: usize) -> bool {
    let params = instructions[mad_idx].params();
    let [_, m0, m1, m2] = params.as_slice() else {
        return false;
    };
    if m0.source_modifier() != 0 || m1.source_modifier() != 0 || m2.source_modifier() != 0 {
        return false;
    }
    let Some((_, opcode::SLT)) =
        find_producer_op(instructions, mad_idx, m0.register, m0.swizzle()[comp])
    else {
        return false;
    };
    let Some((_, opcode::SLT)) =
        find_producer_op(instructions, mad_idx, m1.register, m1.swizzle()[comp])
    else {
        return false;
    };
    let int_comp = m2.swizzle()[comp];
    let Some((int_idx, opcode::ADD)) =
        find_producer_op(instructions, mad_idx, m2.register, int_comp)
    else {
        return false;
    };
    is_floor_add(instructions, int_idx, int_comp)
}

const fn is_plain_temp(param: Param) -> bool {
    param.register.kind == kind::TEMP
        && param.result_modifier() == 0
        && param.shift() == 0
        && param.relative.is_none()
}
