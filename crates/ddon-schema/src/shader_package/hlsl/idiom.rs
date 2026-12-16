//! Combined shader model 3 instruction forms: `rsq` with `rcp` as `sqrt`, range-reduced
//! `sincos` as `sin` or `cos`, `dp3` + `rsq` + `mul` output normalization as `normalize`,
//! `frc` + `add` + `slt` + `slt` + `mad` as `trunc`, and `rcp` + `mul` as division.

use super::super::sm3::{Instruction, Param, Register, opcode};
use super::schedule::{BlockItem, schedule_for_def, temps_dead_after};
use super::statement::{
    BlockState, LETTERS, indent, inverted_comparison, letters, same_negated_pair, saturated,
};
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
        let literal_registers: BTreeSet<Register> = self.literal_bits.keys().copied().collect();
        let mut items = Vec::new();
        let mut state = BlockState::new();
        let mut i = 0;
        while i < instructions.len() {
            if let Some((consumed, lines)) = self.try_rep_breakc(instructions, i, &mut state)? {
                items.push(BlockItem::from_instructions(
                    &instructions[i..i + consumed],
                    lines,
                    &literal_registers,
                ));
                i += consumed;
                continue;
            }
            if let Some((consumed, lines)) = self.match_idiom(instructions, i, state.depth)? {
                items.push(BlockItem::from_instructions(
                    &instructions[i..i + consumed],
                    lines,
                    &literal_registers,
                ));
                i += consumed;
                continue;
            }
            let lines = self.statement(&instructions[i], &mut state)?;
            items.push(BlockItem::from_instructions(
                &instructions[i..=i],
                lines,
                &literal_registers,
            ));
            i += 1;
        }
        schedule_for_def(&mut items);
        Ok(items.into_iter().flat_map(|item| item.lines).collect())
    }

    /// Combines `rep i#` + leading `breakc` into `[loop] for (int iN = 0; iN < count && cond; iN++) {`.
    fn try_rep_breakc(
        &self,
        instructions: &[Instruction],
        start: usize,
        state: &mut BlockState,
    ) -> Result<Option<(usize, Vec<String>)>, HlslError> {
        let [rep, brk] = instructions.get(start..start + 2).unwrap_or_default() else {
            return Ok(None);
        };
        if rep.opcode != opcode::REP
            || rep.predicated
            || brk.opcode != opcode::BREAKC
            || brk.predicated
        {
            return Ok(None);
        }
        let rep_params = rep.params();
        let brk_params = brk.params();
        let (Some(&count_param), [Some(&p0), Some(&p1)]) =
            (rep_params.first(), [brk_params.first(), brk_params.get(1)])
        else {
            return Ok(None);
        };
        let inv = inverted_comparison(brk)?;
        let count = self.source(count_param, &[0], rep.at)?;
        let guard = if matches!(brk.control & 7, 2 | 5)
            && let Some(unneg) = same_negated_pair(p0, p1)
        {
            format!("{} {inv} 0.0", self.source(unneg, &[0], brk.at)?)
        } else {
            format!(
                "{} {inv} {}",
                self.source(p0, &[0], brk.at)?,
                self.source(p1, &[0], brk.at)?
            )
        };
        let counter = format!("i{}", state.loops);
        state.loops += 1;
        let line = format!(
            "{}[loop] for (int {counter} = 0; {counter} < {count} && ({guard}); {counter}++) {{",
            indent(state.depth)
        );
        state.depth += 1;
        Ok(Some((2, vec![line])))
    }

    fn match_idiom(
        &self,
        instructions: &[Instruction],
        start: usize,
        depth: usize,
    ) -> Result<Option<(usize, Vec<String>)>, HlslError> {
        if let Some(res) = self.try_sqrt(instructions, start, depth)? {
            return Ok(Some(res));
        }
        if let Some(res) = self.try_sincos(instructions, start, depth)? {
            return Ok(Some(res));
        }
        if let Some(res) = self.try_normalize(instructions, start, depth)? {
            return Ok(Some(res));
        }
        if let Some(res) = self.try_trunc(instructions, start, depth)? {
            return Ok(Some(res));
        }
        if let Some(res) = self.try_floor(instructions, start, depth)? {
            return Ok(Some(res));
        }
        self.try_div(instructions, start, depth)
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
            && !temps_dead_after(instructions, start, run.safe_end, &run.live_temps)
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
        if !temps_dead_after(instructions, start, start + 4, &dead) {
            return Ok(None);
        }

        let sc = &instructions[start + 3];
        let m1 = &instructions[start];
        let target = self.target(dst, sc.at)?;
        let value = self.source(angle, &[comp], m1.at)?;
        if target.mask.contains(&0) && target.mask.contains(&1) && dst.result_modifier() == 0 {
            return Ok(Some((
                4,
                vec![format!(
                    "{}sincos({value}, {}.y, {}.x);",
                    indent(depth),
                    target.name,
                    target.name
                )],
            )));
        }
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

    /// Collapses `dp3` + `rsq` + `mul` writing an output `.xyz` into `normalize(...)`.
    fn try_normalize(
        &self,
        instructions: &[Instruction],
        start: usize,
        depth: usize,
    ) -> Result<Option<(usize, Vec<String>)>, HlslError> {
        let [dp, rsq, mul] = instructions.get(start..start + 3).unwrap_or_default() else {
            return Ok(None);
        };
        if (dp.opcode, rsq.opcode, mul.opcode) != (opcode::DP3, opcode::RSQ, opcode::MUL)
            || dp.predicated
            || rsq.predicated
            || mul.predicated
        {
            return Ok(None);
        }
        let (p_dp, p_rsq, p_mul) = (dp.params(), rsq.params(), mul.params());
        let ([d0, s1, s2], [d1, rsq_s], [dst, a, b]) =
            (p_dp.as_slice(), p_rsq.as_slice(), p_mul.as_slice())
        else {
            return Ok(None);
        };
        let [c0] = d0.mask()[..] else {
            return Ok(None);
        };
        let [c1] = d1.mask()[..] else {
            return Ok(None);
        };
        if !is_plain_temp(*d0)
            || !is_plain_temp(*d1)
            || !matches!(
                dst.register.kind,
                kind::TEMP | kind::OUTPUT | kind::COLOROUT
            )
            || dst.mask() != [0, 1, 2]
            || dst.shift() != 0
            || dst.relative.is_some()
            || dst.result_modifier() & !1 != 0
        {
            return Ok(None);
        }
        if !same_vec3(*s1, *s2)
            || rsq_s.register != d0.register
            || rsq_s.swizzle()[3] != c0
            || rsq_s.source_modifier() != 0
            || rsq_s.relative.is_some()
        {
            return Ok(None);
        }
        let is_scale = |p: Param| {
            p.register == d1.register
                && p.source_modifier() == 0
                && p.relative.is_none()
                && p.swizzle()[0..3] == [c1, c1, c1]
        };
        let matches_vec = |p: Param| same_vec3(p, *s1);
        let vec_src = if is_scale(*a) && matches_vec(*b) {
            *b
        } else if is_scale(*b) && matches_vec(*a) {
            *a
        } else {
            return Ok(None);
        };
        if (s1.register == d0.register && s1.swizzle()[0..3].contains(&c0))
            || (s1.register == d1.register && s1.swizzle()[0..3].contains(&c1))
        {
            return Ok(None);
        }
        let mut dead = BTreeSet::new();
        dead.insert((d0.register, c0));
        dead.insert((d1.register, c1));
        if !temps_dead_after(instructions, start, start + 3, &dead) {
            return Ok(None);
        }
        let expr = format!("normalize({})", self.source(vec_src, &[0, 1, 2], dp.at)?);
        let line = self.assign(*dst, expr, depth, mul.at)?;
        Ok(Some((3, vec![line])))
    }

    /// Collapses `rcp t.c, denom` + `mul dst, t.ccc, num` into `dst = num / denom`.
    fn try_div(
        &self,
        instructions: &[Instruction],
        start: usize,
        depth: usize,
    ) -> Result<Option<(usize, Vec<String>)>, HlslError> {
        let [rcp, mul] = instructions.get(start..start + 2).unwrap_or_default() else {
            return Ok(None);
        };
        if (rcp.opcode, mul.opcode) != (opcode::RCP, opcode::MUL)
            || rcp.predicated
            || mul.predicated
        {
            return Ok(None);
        }
        let (pr, pm) = (rcp.params(), mul.params());
        let ([t_dst, denom], [dst, s1, s2]) = (pr.as_slice(), pm.as_slice()) else {
            return Ok(None);
        };
        let [c] = t_dst.mask()[..] else {
            return Ok(None);
        };
        let dst_mask = dst.mask();
        if !is_plain_temp(*t_dst)
            || dst_mask.is_empty()
            || dst.shift() != 0
            || dst.relative.is_some()
            || dst.result_modifier() & !1 != 0
            || denom.relative.is_some()
        {
            return Ok(None);
        }
        let is_rcp_src = |p: Param| {
            p.register == t_dst.register
                && p.source_modifier() == 0
                && p.relative.is_none()
                && dst_mask.iter().all(|lane| p.swizzle()[*lane] == c)
        };
        let num_param = if is_rcp_src(*s1) {
            *s2
        } else if is_rcp_src(*s2) {
            *s1
        } else {
            return Ok(None);
        };
        if num_param.register == t_dst.register
            && dst_mask.iter().any(|lane| num_param.swizzle()[*lane] == c)
        {
            return Ok(None);
        }
        let mut dead = BTreeSet::new();
        if !(dst.register == t_dst.register && dst_mask.contains(&c)) {
            dead.insert((t_dst.register, c));
        }
        if !dead.is_empty() && !temps_dead_after(instructions, start, start + 2, &dead) {
            return Ok(None);
        }
        let num = self.source(num_param, &dst_mask, mul.at)?;
        let den = self.source(*denom, &[3], rcp.at)?;
        let line = self.assign(*dst, format!("{num} / {den}"), depth, mul.at)?;
        Ok(Some((2, vec![line])))
    }
}

const fn is_plain_temp(param: Param) -> bool {
    param.register.kind == kind::TEMP
        && param.result_modifier() == 0
        && param.shift() == 0
        && param.relative.is_none()
}

fn same_vec3(a: Param, b: Param) -> bool {
    a.register == b.register
        && a.source_modifier() == 0
        && b.source_modifier() == 0
        && a.relative.is_none()
        && b.relative.is_none()
        && a.swizzle()[0..3] == b.swizzle()[0..3]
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
