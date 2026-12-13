//! Combined shader model 3 instruction forms: `rsq` with `rcp` as `sqrt`, and range-reduced
//! `sincos` as `sin` or `cos`.

use super::super::sm3::{Instruction, Param, Register, opcode};
use super::statement::{BlockState, LETTERS, indent, letters, saturated};
use super::{HlslError, Program, kind};
use std::collections::{BTreeMap, BTreeSet};

/// `1 / (2 * pi)` as IEEE-754 `f32` bits (`0.159154937`).
const INV_TWO_PI: u32 = 0x3e22_f983;
/// `0.5` as IEEE-754 `f32` bits.
const HALF: u32 = 0x3f00_0000;
/// `2 * pi` as IEEE-754 `f32` bits (`6.28318548`).
const TWO_PI: u32 = 0x40c9_0fdb;
/// `pi` as IEEE-754 `f32` bits (`3.14159274`).
const PI: u32 = 0x4049_0fdb;
/// `-pi` as IEEE-754 `f32` bits (`-3.14159274`).
const NEG_PI: u32 = 0xc049_0fdb;

/// One folded `sqrt` assignment: `dst_reg.dst_comp = sqrt(src)` (with optional saturate).
struct SqrtStep {
    dst: Param,
    dst_comp: usize,
    src: Param,
    saturate: bool,
}

/// Result of collecting a contiguous `rsq` + `rcp` prefix.
struct SqrtRun {
    safe_end: usize,
    steps: Vec<SqrtStep>,
    live_temps: BTreeSet<(Register, usize)>,
}

impl Program<'_> {
    /// Emits all statements for `instructions`.
    pub(super) fn statements(
        &self,
        instructions: &[Instruction],
    ) -> Result<Vec<String>, HlslError> {
        let mut body = Vec::new();
        let mut state = BlockState::new();
        let mut i = 0;
        while i < instructions.len() {
            if let Some((consumed, lines)) = self.try_sqrt(instructions, i, state.depth)? {
                body.extend(lines);
                i += consumed;
                continue;
            }
            if let Some((consumed, lines)) = self.try_sincos(instructions, i, state.depth)? {
                body.extend(lines);
                i += consumed;
                continue;
            }
            body.extend(self.statement(&instructions[i], &mut state)?);
            i += 1;
        }
        Ok(body)
    }

    /// Literal `u32` word of a single-component read if `param` names a `def` register with
    /// no relative addressing, `None` otherwise.
    pub(super) fn literal_word(&self, param: Param, comp: usize) -> Option<(u32, u32)> {
        if param.relative.is_some() || param.register.kind != kind::CONST {
            return None;
        }
        let words = self.literal_bits.get(&param.register)?;
        let lane = param.swizzle().get(comp).copied().unwrap_or(0);
        let word = words.get(lane).copied()?;
        Some((word, param.source_modifier()))
    }

    /// Whether `param` is a non-negative `def` float literal negated by source modifier `1`.
    pub(super) fn is_negated_positive_literal(&self, param: Param, k: &[usize]) -> bool {
        if param.relative.is_some()
            || param.source_modifier() != 1
            || param.register.kind != kind::CONST
        {
            return false;
        }
        let Some(words) = self.literal_bits.get(&param.register) else {
            return false;
        };
        let swizzle = param.swizzle();
        k.iter().all(|component| {
            let lane = swizzle.get(*component).copied().unwrap_or(0);
            words.get(lane).is_some_and(|word| word & 0x8000_0000 == 0)
        })
    }

    /// Tries to fold a contiguous run of `rsq` + `rcp` pairs starting at `start` into `sqrt`.
    fn try_sqrt(
        &self,
        instructions: &[Instruction],
        start: usize,
        depth: usize,
    ) -> Result<Option<(usize, Vec<String>)>, HlslError> {
        let Some(run) = self.collect_sqrt_run(instructions, start) else {
            return Ok(None);
        };
        if !run.live_temps.is_empty()
            && !temps_dead_after(&instructions[run.safe_end..], &run.live_temps)
        {
            return Ok(None);
        }
        let lines = self.emit_sqrt_groups(&run.steps, depth)?;
        Ok(Some((run.safe_end - start, lines)))
    }

    /// Scans a contiguous prefix of `rsq` and `rcp` instructions starting at `start`.
    fn collect_sqrt_run(&self, instructions: &[Instruction], start: usize) -> Option<SqrtRun> {
        let mut active: BTreeMap<(Register, usize), Param> = BTreeMap::new();
        let mut written_dsts: BTreeSet<(Register, usize)> = BTreeSet::new();
        let mut matched: Vec<SqrtStep> = Vec::new();
        let mut safe_end = start;
        let mut safe_matches = 0;
        let mut rsq_written: BTreeMap<(Register, usize), usize> = BTreeMap::new();

        for (offset, inst) in instructions[start..].iter().enumerate() {
            if inst.predicated {
                break;
            }
            let params = inst.params();
            match inst.opcode {
                opcode::RSQ => {
                    let (tmp, src) = valid_rsq(&params, &written_dsts, &active)?;
                    active.insert(tmp, src);
                    rsq_written.insert(tmp, start + offset);
                }
                opcode::RCP => {
                    let Some((step, tmp)) =
                        self.valid_rcp(&params, inst.at, &mut active, &written_dsts)
                    else {
                        break;
                    };
                    let dst_slot = (step.dst.register, step.dst_comp);
                    written_dsts.insert(dst_slot);
                    rsq_written.remove(&dst_slot);
                    matched.push(step);
                    if active.is_empty() {
                        safe_end = start + offset + 1;
                        safe_matches = matched.len();
                    }
                    let _ = tmp;
                }
                _ => break,
            }
        }

        if safe_matches == 0 {
            return None;
        }
        matched.truncate(safe_matches);
        let live_temps = rsq_written
            .into_iter()
            .filter_map(|(tmp, at_idx)| (at_idx < safe_end).then_some(tmp))
            .collect();
        Some(SqrtRun {
            safe_end,
            steps: matched,
            live_temps,
        })
    }

    /// Validates an `rcp` instruction paired against `active`.
    fn valid_rcp(
        &self,
        params: &[Param],
        at: usize,
        active: &mut BTreeMap<(Register, usize), Param>,
        written_dsts: &BTreeSet<(Register, usize)>,
    ) -> Option<(SqrtStep, (Register, usize))> {
        let [dst, src, ..] = params else {
            return None;
        };
        if dst.shift() != 0
            || dst.relative.is_some()
            || dst.result_modifier() & !1 != 0
            || src.source_modifier() != 0
            || src.relative.is_some()
        {
            return None;
        }
        let target = self.target(*dst, at).ok()?;
        let [dst_comp] = target.mask.as_slice() else {
            return None;
        };
        let dst_slot = (dst.register, *dst_comp);
        if written_dsts.contains(&dst_slot) {
            return None;
        }
        let tmp = (src.register, src.swizzle()[3]);
        let rsq_src = active.remove(&tmp)?;
        Some((
            SqrtStep {
                dst: *dst,
                dst_comp: *dst_comp,
                src: rsq_src,
                saturate: dst.result_modifier() & 1 != 0,
            },
            tmp,
        ))
    }

    /// Groups matched `sqrt` steps sharing `(dst.register, saturate)` into vector `sqrt` lines.
    fn emit_sqrt_groups(&self, steps: &[SqrtStep], depth: usize) -> Result<Vec<String>, HlslError> {
        let mut lines = Vec::new();
        let mut idx = 0;
        while idx < steps.len() {
            let group_reg = steps[idx].dst.register;
            let group_sat = steps[idx].saturate;
            let mut end = idx + 1;
            while end < steps.len()
                && steps[end].dst.register == group_reg
                && steps[end].saturate == group_sat
            {
                end += 1;
            }
            let mut group: Vec<&SqrtStep> = steps[idx..end].iter().collect();
            group.sort_by_key(|step| step.dst_comp);
            let target = self.target(group[0].dst, 0)?;
            let dst_mask: Vec<usize> = group.iter().map(|step| step.dst_comp).collect();
            let mut dst_text = target.name;
            if !(dst_mask.len() == target.width && dst_mask.iter().copied().eq(0..dst_mask.len())) {
                dst_text.push('.');
                dst_text.push_str(&letters(&dst_mask));
            }
            let src_arg = self.sqrt_source_arg(&group)?;
            let expr = if group_sat {
                format!("saturate(sqrt({src_arg}))")
            } else {
                format!("sqrt({src_arg})")
            };
            lines.push(format!("{}{dst_text} = {expr};", indent(depth)));
            idx = end;
        }
        Ok(lines)
    }

    /// Formats the combined source argument for a grouped `sqrt(...)` call.
    fn sqrt_source_arg(&self, group: &[&SqrtStep]) -> Result<String, HlslError> {
        let first = group[0].src;
        let same_reg_and_mod = group.iter().all(|step| {
            step.src.register == first.register
                && step.src.source_modifier() == first.source_modifier()
                && step.src.relative.is_none()
        });
        if same_reg_and_mod {
            let comps: Vec<usize> = group.iter().map(|step| step.src.swizzle()[3]).collect();
            let mut swizzle = 0u32;
            for (slot, comp) in comps.iter().enumerate() {
                swizzle |= u32::try_from(*comp).unwrap_or(0) << (slot * 2);
            }
            let synth = Param::read((first.token & !(0xff << 16)) | (swizzle << 16), None);
            let k: Vec<usize> = (0..comps.len()).collect();
            return self.source(synth, &k, 0);
        }
        let mut parts = Vec::with_capacity(group.len());
        for step in group {
            parts.push(self.source(step.src, &[3], 0)?);
        }
        Ok(if parts.len() == 1 {
            parts[0].clone()
        } else {
            format!("{}({})", super::vector(parts.len()), parts.join(", "))
        })
    }

    /// Collapses the 3-instruction `[-pi, pi]` range reduction (`mad`, `frc`, `mad`) before
    /// `sincos` when the constants match `1/(2*pi)`, `0.5`, `2*pi`, `-pi` and the temporary
    /// scalar is dead afterwards.
    fn try_sincos(
        &self,
        instructions: &[Instruction],
        start: usize,
        depth: usize,
    ) -> Result<Option<(usize, Vec<String>)>, HlslError> {
        let Some((dst, angle, comp, tmp)) = self.match_sincos_reduction(instructions, start) else {
            return Ok(None);
        };
        let mut dead = BTreeSet::new();
        dead.insert(tmp);
        if !temps_dead_after(&instructions[start + 4..], &dead) {
            return Ok(None);
        }

        let sc = &instructions[start + 3];
        let m1 = &instructions[start];
        let target = self.target(dst, sc.at)?;
        let value = self.source(angle, &[comp], m1.at)?;
        let mut lines = Vec::new();
        for (component, function) in [(0, "cos"), (1, "sin")] {
            if target.mask.contains(&component) {
                lines.push(format!(
                    "{}{}.{} = {};",
                    indent(depth),
                    target.name,
                    LETTERS[component],
                    saturated(dst, format!("{function}({value})"), sc.at)?
                ));
            }
        }
        Ok(Some((4, lines)))
    }

    /// Validates the 4-instruction `mad` + `frc` + `mad` + `sincos` range-reduction sequence,
    /// returning `(sincos_dst, raw_angle, scalar_comp, scratch_slot)`.
    fn match_sincos_reduction(
        &self,
        instructions: &[Instruction],
        start: usize,
    ) -> Option<(Param, Param, usize, (Register, usize))> {
        let [m1, f1, m2, sc] = instructions.get(start..start + 4)? else {
            return None;
        };
        if (m1.opcode, f1.opcode, m2.opcode, sc.opcode)
            != (opcode::MAD, opcode::FRC, opcode::MAD, opcode::SINCOS)
            || m1.predicated
            || f1.predicated
            || m2.predicated
            || sc.predicated
        {
            return None;
        }
        let (p_m1, p_f1, p_m2, p_sc) = (m1.params(), f1.params(), m2.params(), sc.params());
        let ([d0, a0, b0, c0], [d1, s1], [d2, a2, b2, c2], [d3, s3, ..]) = (
            p_m1.as_slice(),
            p_f1.as_slice(),
            p_m2.as_slice(),
            p_sc.as_slice(),
        ) else {
            return None;
        };
        if d0.register.kind != kind::TEMP
            || d0.result_modifier() != 0
            || d0.shift() != 0
            || d0.relative.is_some()
        {
            return None;
        }
        let [comp] = d0.mask()[..] else {
            return None;
        };
        let tmp = (d0.register, comp);
        let same_tmp_dst =
            |d: Param| d.register == tmp.0 && d.mask() == [comp] && d.result_modifier() == 0;
        let same_tmp_src = |s: Param, slot_comp: usize| {
            s.register == tmp.0
                && s.swizzle().get(slot_comp).copied() == Some(comp)
                && s.source_modifier() == 0
                && s.relative.is_none()
        };
        if !same_tmp_dst(*d1) || !same_tmp_dst(*d2) || !same_tmp_src(*s1, comp) {
            return None;
        }
        if s3.register != tmp.0
            || s3.swizzle()[3] != comp
            || s3.source_modifier() != 0
            || s3.relative.is_some()
        {
            return None;
        }
        let angle = self.match_inv_two_pi(*a0, *b0, *c0, comp)?;
        let valid_two_pi = |p: Param| matches!(self.literal_word(p, comp), Some((w, 0)) if w.abs_diff(TWO_PI) <= 1);
        let uses_tmp_scale = (same_tmp_src(*a2, comp) && valid_two_pi(*b2))
            || (same_tmp_src(*b2, comp) && valid_two_pi(*a2));
        let valid_neg_pi = matches!(
            self.literal_word(*c2, comp),
            Some((w, 0)) if w.abs_diff(NEG_PI) <= 1
        ) || matches!(
            self.literal_word(*c2, comp),
            Some((w, 1)) if w.abs_diff(PI) <= 1
        );
        (uses_tmp_scale && valid_neg_pi).then_some((*d3, angle, comp, tmp))
    }

    /// Matches `angle * (1/(2*pi)) + 0.5`, returning `angle`.
    fn match_inv_two_pi(&self, a0: Param, b0: Param, c0: Param, comp: usize) -> Option<Param> {
        if !matches!(self.literal_word(c0, comp), Some((HALF, 0))) {
            return None;
        }
        let is_inv = |p: Param| matches!(self.literal_word(p, comp), Some((w, 0)) if w.abs_diff(INV_TWO_PI) <= 1);
        if is_inv(b0) {
            Some(a0)
        } else if is_inv(a0) {
            Some(b0)
        } else {
            None
        }
    }
}

/// Validates an `rsq` instruction for `collect_sqrt_run`, returning its scratch slot and source.
fn valid_rsq(
    params: &[Param],
    written_dsts: &BTreeSet<(Register, usize)>,
    active: &BTreeMap<(Register, usize), Param>,
) -> Option<((Register, usize), Param)> {
    let [dst, src, ..] = params else {
        return None;
    };
    let mask = dst.mask();
    if dst.register.kind != kind::TEMP
        || mask.len() != 1
        || dst.shift() != 0
        || dst.relative.is_some()
        || dst.result_modifier() != 0
        || src.relative.is_some()
    {
        return None;
    }
    let src_slot = (src.register, src.swizzle()[3]);
    if written_dsts.contains(&src_slot) {
        return None;
    }
    let tmp = (dst.register, mask[0]);
    if active.contains_key(&tmp) {
        return None;
    }
    Some((tmp, *src))
}

/// Returns `true` if every `(Register, usize)` in `watched` is never read before being
/// unconditionally overwritten (or reaching the end of the function) in `rest`.
fn temps_dead_after(rest: &[Instruction], watched: &BTreeSet<(Register, usize)>) -> bool {
    let mut remaining = watched.clone();
    for inst in rest {
        if remaining.is_empty() {
            return true;
        }
        if matches!(
            inst.opcode,
            opcode::IF
                | opcode::IFC
                | opcode::ELSE
                | opcode::ENDIF
                | opcode::REP
                | opcode::ENDREP
                | opcode::BREAK
                | opcode::BREAKC
                | opcode::CALL
                | opcode::CALLNZ
                | opcode::LOOP
                | opcode::ENDLOOP
        ) || inst.predicated
        {
            return false;
        }
        let params = inst.params();
        if params.is_empty() {
            continue;
        }
        let has_dst = inst.tokens.first().is_some_and(|t| t & 0x8000_0000 != 0)
            && inst.opcode != opcode::TEXKILL;
        let srcs = if has_dst { &params[1..] } else { &params[..] };
        let dst_mask = if has_dst {
            params[0].mask()
        } else {
            Vec::new()
        };
        for (slot, param) in srcs.iter().enumerate() {
            if !remaining.iter().any(|(reg, _)| *reg == param.register) {
                continue;
            }
            let read_comps = read_components(inst, slot + usize::from(has_dst), *param, &dst_mask);
            if read_comps
                .into_iter()
                .any(|comp| remaining.contains(&(param.register, comp)))
            {
                return false;
            }
        }
        if has_dst && params[0].relative.is_none() {
            for comp in dst_mask {
                remaining.remove(&(params[0].register, comp));
            }
        }
    }
    true
}

/// Which components of source `param` at operand `slot` `inst` reads.
fn read_components(
    inst: &Instruction,
    slot: usize,
    param: Param,
    dst_mask: &[usize],
) -> Vec<usize> {
    let swizzle = param.swizzle();
    match inst.opcode {
        opcode::RCP | opcode::RSQ | opcode::EXP | opcode::LOG | opcode::SINCOS | opcode::POW => {
            vec![swizzle[3]]
        }
        opcode::DP3 | opcode::CRS | opcode::NRM => vec![swizzle[0], swizzle[1], swizzle[2]],
        opcode::DP4 => vec![swizzle[0], swizzle[1], swizzle[2], swizzle[3]],
        opcode::DP2ADD => {
            if slot == 3 {
                vec![swizzle[3]]
            } else {
                vec![swizzle[0], swizzle[1]]
            }
        }
        opcode::TEXLD | opcode::TEXLDL | opcode::TEXLDD => {
            vec![swizzle[0], swizzle[1], swizzle[2], swizzle[3]]
        }
        _ => dst_mask.iter().map(|c| swizzle[*c]).collect(),
    }
}
