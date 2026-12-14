//! Combined shader model 3 rounding forms: `frc` + `add` + `slt` + `slt` + `mad` as
//! `trunc`, and `frc` + `add` as `floor`.

use super::super::sm3::{Instruction, Param, Register, opcode};
use super::schedule::temps_dead_after;
use super::{HlslError, Program, kind};
use std::collections::BTreeSet;

impl Program<'_> {
    /// Collapses `(optional mul +) frc + add + slt + slt + mad` into `trunc(...)`.
    pub(super) fn try_trunc(
        &self,
        instructions: &[Instruction],
        start: usize,
        depth: usize,
    ) -> Result<Option<(usize, Vec<String>)>, HlslError> {
        if let Some(res) = self.match_trunc_window(instructions, start, true, depth)? {
            return Ok(Some(res));
        }
        self.match_trunc_window(instructions, start, false, depth)
    }

    /// Collapses `(optional mul +) frc + add` (`x - frac(x)`) into `floor(...)`.
    pub(super) fn try_floor(
        &self,
        instructions: &[Instruction],
        start: usize,
        depth: usize,
    ) -> Result<Option<(usize, Vec<String>)>, HlslError> {
        if let Some(res) = self.match_floor_window(instructions, start, true, depth)? {
            return Ok(Some(res));
        }
        self.match_floor_window(instructions, start, false, depth)
    }

    fn match_trunc_window(
        &self,
        instructions: &[Instruction],
        start: usize,
        with_mul: bool,
        depth: usize,
    ) -> Result<Option<(usize, Vec<String>)>, HlslError> {
        let offset = usize::from(with_mul);
        let Some(core) = instructions.get(start + offset..start + offset + 5) else {
            return Ok(None);
        };
        let Some((x_param, x_lanes, frc_mask, mut dead, dst)) = match_trunc_core(core) else {
            return Ok(None);
        };
        let Some(arg) = self.rounding_arg(
            instructions,
            start,
            with_mul,
            x_param,
            &x_lanes,
            &frc_mask,
            &mut dead,
        )?
        else {
            return Ok(None);
        };
        for slot in &slot_set(dst.register, &dst.mask()) {
            dead.remove(slot);
        }
        let end = start + offset + 5;
        if !dead.is_empty() && !temps_dead_after(instructions, start, end, &dead) {
            return Ok(None);
        }
        let line = self.assign(dst, format!("trunc({arg})"), depth, core[4].at)?;
        Ok(Some((offset + 5, vec![line])))
    }

    fn match_floor_window(
        &self,
        instructions: &[Instruction],
        start: usize,
        with_mul: bool,
        depth: usize,
    ) -> Result<Option<(usize, Vec<String>)>, HlslError> {
        let offset = usize::from(with_mul);
        let Some(core) = instructions.get(start + offset..start + offset + 2) else {
            return Ok(None);
        };
        let [f, a] = core else {
            return Ok(None);
        };
        if (f.opcode, a.opcode) != (opcode::FRC, opcode::ADD) || f.predicated || a.predicated {
            return Ok(None);
        }
        let (pf, pa) = (f.params(), a.params());
        let ([d_frc, x_param], [dst, a0, a1]) = (pf.as_slice(), pa.as_slice()) else {
            return Ok(None);
        };
        if !is_plain_temp(*d_frc)
            || dst.shift() != 0
            || dst.relative.is_some()
            || dst.result_modifier() & !1 != 0
            || x_param.source_modifier() != 0
            || x_param.relative.is_some()
        {
            return Ok(None);
        }
        let (frc_mask, dst_mask) = (d_frc.mask(), dst.mask());
        if frc_mask.is_empty() || frc_mask.len() != dst_mask.len() {
            return Ok(None);
        }
        let x_lanes: Vec<usize> = frc_mask.iter().map(|c| x_param.swizzle()[*c]).collect();
        let add_ok = (reads_lanes(*a0, x_param.register, &x_lanes, &dst_mask, 0)
            && reads_lanes(*a1, d_frc.register, &frc_mask, &dst_mask, 1))
            || (reads_lanes(*a1, x_param.register, &x_lanes, &dst_mask, 0)
                && reads_lanes(*a0, d_frc.register, &frc_mask, &dst_mask, 1));
        if !add_ok {
            return Ok(None);
        }
        let x_slots = slot_set(x_param.register, &x_lanes);
        let frc_slots = slot_set(d_frc.register, &frc_mask);
        if !frc_slots.is_disjoint(&x_slots) {
            return Ok(None);
        }
        let mut dead = BTreeSet::new();
        dead.extend(frc_slots);
        let Some(arg) = self.rounding_arg(
            instructions,
            start,
            with_mul,
            *x_param,
            &x_lanes,
            &frc_mask,
            &mut dead,
        )?
        else {
            return Ok(None);
        };
        for slot in &slot_set(dst.register, &dst_mask) {
            dead.remove(slot);
        }
        let end = start + offset + 2;
        if !dead.is_empty() && !temps_dead_after(instructions, start, end, &dead) {
            return Ok(None);
        }
        let line = self.assign(*dst, format!("floor({arg})"), depth, a.at)?;
        Ok(Some((offset + 2, vec![line])))
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "shared mul+frc operand extraction"
    )]
    fn rounding_arg(
        &self,
        instructions: &[Instruction],
        start: usize,
        with_mul: bool,
        x_param: Param,
        x_lanes: &[usize],
        frc_mask: &[usize],
        dead: &mut BTreeSet<(Register, usize)>,
    ) -> Result<Option<String>, HlslError> {
        if !with_mul {
            return Ok(Some(self.source(
                x_param,
                frc_mask,
                instructions[start].at,
            )?));
        }
        let mul = &instructions[start];
        if mul.opcode != opcode::MUL || mul.predicated {
            return Ok(None);
        }
        let pmul = mul.params();
        let [d_mul, p, q] = pmul.as_slice() else {
            return Ok(None);
        };
        let mul_mask = d_mul.mask();
        if !is_plain_temp(*d_mul) || d_mul.register != x_param.register || mul_mask != x_lanes {
            return Ok(None);
        }
        dead.extend(slot_set(d_mul.register, &mul_mask));
        Ok(Some(format!(
            "{} * {}",
            self.source(*p, &mul_mask, mul.at)?,
            self.source(*q, &mul_mask, mul.at)?
        )))
    }
}

type TruncCore = (
    Param,
    Vec<usize>,
    Vec<usize>,
    BTreeSet<(Register, usize)>,
    Param,
);

fn match_trunc_core(core: &[Instruction]) -> Option<TruncCore> {
    let [f, a, s1, s2, m] = core else {
        return None;
    };
    let opcodes = (f.opcode, a.opcode, s1.opcode, s2.opcode, m.opcode);
    if opcodes
        != (
            opcode::FRC,
            opcode::ADD,
            opcode::SLT,
            opcode::SLT,
            opcode::MAD,
        )
        || core.iter().any(|inst| inst.predicated)
    {
        return None;
    }
    let (pf, pa, ps1, ps2, pm) = (f.params(), a.params(), s1.params(), s2.params(), m.params());
    let (
        [d_frc, x_param],
        [d_int, a0, a1],
        [d_s1, s1_0, s1_1],
        [d_s2, s2_0, s2_1],
        [dst, m0, m1, m2],
    ) = (
        pf.as_slice(),
        pa.as_slice(),
        ps1.as_slice(),
        ps2.as_slice(),
        pm.as_slice(),
    )
    else {
        return None;
    };
    let masks = trunc_masks(d_frc, d_int, d_s1, d_s2, dst, x_param)?;
    let x_lanes: Vec<usize> = masks.frc.iter().map(|c| x_param.swizzle()[*c]).collect();
    if !trunc_operands_ok(
        *x_param,
        &x_lanes,
        (d_frc.register, &masks.frc),
        &TruncStage {
            reg: d_int.register,
            mask: &masks.int,
            lhs: *a0,
            rhs: *a1,
        },
        &TruncStage {
            reg: d_s1.register,
            mask: &masks.s1,
            lhs: *s1_0,
            rhs: *s1_1,
        },
        &TruncStage {
            reg: d_s2.register,
            mask: &masks.s2,
            lhs: *s2_0,
            rhs: *s2_1,
        },
        &MadStage {
            mask: &masks.dst,
            m0: *m0,
            m1: *m1,
            m2: *m2,
        },
    ) {
        return None;
    }
    let mut dead = BTreeSet::new();
    dead.extend(slot_set(d_frc.register, &masks.frc));
    dead.extend(slot_set(d_int.register, &masks.int));
    dead.extend(slot_set(d_s1.register, &masks.s1));
    dead.extend(slot_set(d_s2.register, &masks.s2));
    Some((*x_param, x_lanes, masks.frc, dead, *dst))
}

struct TruncMasks {
    frc: Vec<usize>,
    int: Vec<usize>,
    s1: Vec<usize>,
    s2: Vec<usize>,
    dst: Vec<usize>,
}

fn trunc_masks(
    d_frc: &Param,
    d_int: &Param,
    d_s1: &Param,
    d_s2: &Param,
    dst: &Param,
    x_param: &Param,
) -> Option<TruncMasks> {
    if !is_plain_temp(*d_frc)
        || !is_plain_temp(*d_int)
        || !is_plain_temp(*d_s1)
        || !is_plain_temp(*d_s2)
        || dst.shift() != 0
        || dst.relative.is_some()
        || dst.result_modifier() & !1 != 0
        || x_param.source_modifier() != 0
        || x_param.relative.is_some()
    {
        return None;
    }
    let (frc, int, s1, s2, dst) = (
        d_frc.mask(),
        d_int.mask(),
        d_s1.mask(),
        d_s2.mask(),
        dst.mask(),
    );
    let width = frc.len();
    (width > 0
        && int.len() == width
        && s1.len() == width
        && s2.len() == width
        && dst.len() == width)
        .then_some(TruncMasks {
            frc,
            int,
            s1,
            s2,
            dst,
        })
}

struct TruncStage<'a> {
    reg: Register,
    mask: &'a [usize],
    lhs: Param,
    rhs: Param,
}

struct MadStage<'a> {
    mask: &'a [usize],
    m0: Param,
    m1: Param,
    m2: Param,
}

fn trunc_operands_ok(
    x_param: Param,
    x_lanes: &[usize],
    frc: (Register, &[usize]),
    int: &TruncStage<'_>,
    s1: &TruncStage<'_>,
    s2: &TruncStage<'_>,
    mad: &MadStage<'_>,
) -> bool {
    let add_ok = (reads_lanes(int.lhs, x_param.register, x_lanes, int.mask, 0)
        && reads_lanes(int.rhs, frc.0, frc.1, int.mask, 1))
        || (reads_lanes(int.rhs, x_param.register, x_lanes, int.mask, 0)
            && reads_lanes(int.lhs, frc.0, frc.1, int.mask, 1));
    let slt1_ok = reads_lanes(s1.lhs, x_param.register, x_lanes, s1.mask, 0)
        && reads_lanes(s1.rhs, x_param.register, x_lanes, s1.mask, 1);
    let slt2_ok = reads_lanes(s2.lhs, frc.0, frc.1, s2.mask, 1)
        && reads_lanes(s2.rhs, frc.0, frc.1, s2.mask, 0);
    let mad_ok = ((reads_lanes(mad.m0, s1.reg, s1.mask, mad.mask, 0)
        && reads_lanes(mad.m1, s2.reg, s2.mask, mad.mask, 0))
        || (reads_lanes(mad.m1, s1.reg, s1.mask, mad.mask, 0)
            && reads_lanes(mad.m0, s2.reg, s2.mask, mad.mask, 0)))
        && reads_lanes(mad.m2, int.reg, int.mask, mad.mask, 0);
    if !(add_ok && slt1_ok && slt2_ok && mad_ok) {
        return false;
    }
    let x_slots = slot_set(x_param.register, x_lanes);
    let frc_slots = slot_set(frc.0, frc.1);
    let int_slots = slot_set(int.reg, int.mask);
    let s1_slots = slot_set(s1.reg, s1.mask);
    let s2_slots = slot_set(s2.reg, s2.mask);
    frc_slots.is_disjoint(&x_slots)
        && int_slots.is_disjoint(&x_slots)
        && int_slots.is_disjoint(&frc_slots)
        && s1_slots.is_disjoint(&frc_slots)
        && s1_slots.is_disjoint(&int_slots)
        && s2_slots.is_disjoint(&int_slots)
        && s2_slots.is_disjoint(&s1_slots)
}

const fn is_plain_temp(param: Param) -> bool {
    param.register.kind == kind::TEMP
        && param.result_modifier() == 0
        && param.shift() == 0
        && param.relative.is_none()
}

fn reads_lanes(
    param: Param,
    reg: Register,
    expected_lanes: &[usize],
    dst_mask: &[usize],
    expected_mod: u32,
) -> bool {
    param.register == reg
        && param.source_modifier() == expected_mod
        && param.relative.is_none()
        && dst_mask
            .iter()
            .zip(expected_lanes)
            .all(|(dst_c, lane)| param.swizzle()[*dst_c] == *lane)
}

fn slot_set(reg: Register, mask: &[usize]) -> BTreeSet<(Register, usize)> {
    mask.iter().map(|c| (reg, *c)).collect()
}
