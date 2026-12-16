//! Combined shader model 3 instruction forms: statement emission, basic-block DAG lowering,
//! compound `rep`+`breakc` loop headers, and literal constant helpers.

use super::super::sm3::{Instruction, Param, Register, opcode};
use super::dag;
use super::induction::ActiveInducedLoop;
use super::schedule::{BlockItem, schedule_for_def};
use super::statement::{BlockState, indent, inverted_comparison, same_negated_pair};
use super::{HlslError, Program, kind};
use std::collections::BTreeSet;

/// `1 / (2 * pi)` as IEEE-754 `f32` bits (`0.159154937`).
pub(super) const INV_TWO_PI: u32 = 0x3e22_f983;
/// `0.5` as IEEE-754 `f32` bits.
pub(super) const HALF: u32 = 0x3f00_0000;
/// `2 * pi` as IEEE-754 `f32` bits (`6.28318548`).
pub(super) const TWO_PI: u32 = 0x40c9_0fdb;
/// `pi` as IEEE-754 `f32` bits (`3.14159274`).
pub(super) const PI: u32 = 0x4049_0fdb;
/// `-pi` as IEEE-754 `f32` bits (`-3.14159274`).
pub(super) const NEG_PI: u32 = 0xc049_0fdb;

impl Program<'_> {
    /// Emits all statements for `instructions`.
    pub(super) fn statements(
        &mut self,
        instructions: &[Instruction],
    ) -> Result<Vec<String>, HlslError> {
        let literal_registers: BTreeSet<Register> = self.literal_bits.keys().copied().collect();
        let mut items = Vec::new();
        let mut state = BlockState::new();
        let mut active_loops: Vec<ActiveInducedLoop> = Vec::new();
        let mut uses_a0 = false;
        let mut i = 0;

        while i < instructions.len() {
            if let Some(top) = active_loops.last() {
                if i == top.step_idx || top.mova_indices.contains(&i) {
                    i += 1;
                    continue;
                }
                if i == top.endrep_idx {
                    if let Some(loop_info) = active_loops.pop() {
                        self.addr_aliases[loop_info.addr_comp] = loop_info.prev_alias;
                    }
                    let lines = self.statement(&instructions[i], &mut state)?;
                    items.push(BlockItem::from_instructions(
                        &instructions[i..=i],
                        lines,
                        &literal_registers,
                    ));
                    i += 1;
                    continue;
                }
            }
            if instructions[i].opcode == opcode::REP
                && let Some((consumed, lines)) = self.try_rep_breakc(
                    instructions,
                    i,
                    &mut state,
                    &mut active_loops,
                    &mut uses_a0,
                )?
            {
                items.push(BlockItem::from_instructions(
                    &instructions[i..i + consumed],
                    lines,
                    &literal_registers,
                ));
                i += consumed;
                continue;
            }
            if dag::is_dag_barrier(&instructions[i]) {
                uses_a0 |= self.inst_uses_a0(&instructions[i]);
                let lines = self.statement(&instructions[i], &mut state)?;
                items.push(BlockItem::from_instructions(
                    &instructions[i..=i],
                    lines,
                    &literal_registers,
                ));
                i += 1;
                continue;
            }
            let mut bb_end = i + 1;
            while bb_end < instructions.len() && !dag::is_dag_barrier(&instructions[bb_end]) {
                if let Some(top) = active_loops.last()
                    && (bb_end == top.step_idx
                        || top.mova_indices.contains(&bb_end)
                        || bb_end == top.endrep_idx)
                {
                    break;
                }
                bb_end += 1;
            }
            for inst in &instructions[i..bb_end] {
                uses_a0 |= self.inst_uses_a0(inst);
            }
            let bb_items = dag::emit_basic_block(
                self,
                instructions,
                i,
                bb_end,
                state.depth,
                &literal_registers,
            )?;
            items.extend(bb_items);
            i = bb_end;
        }
        self.address = uses_a0;
        schedule_for_def(&mut items);
        Ok(items.into_iter().flat_map(|item| item.lines).collect())
    }

    fn inst_uses_a0(&self, inst: &Instruction) -> bool {
        if inst.opcode == opcode::MOVA {
            return true;
        }
        inst.params().into_iter().any(|param| {
            param.relative.is_some_and(|rel| {
                let addr = Param::read(rel, None);
                addr.register.kind == kind::ADDR
                    && (addr.register.number != 0
                        || self
                            .addr_aliases
                            .get(addr.swizzle()[0])
                            .and_then(Option::as_ref)
                            .is_none())
            })
        })
    }

    /// Combines `rep i#` + leading `breakc` into `[loop] for (int iN = ...; ...; iN++) {`.
    fn try_rep_breakc(
        &mut self,
        instructions: &[Instruction],
        start: usize,
        state: &mut BlockState,
        active_loops: &mut Vec<ActiveInducedLoop>,
        uses_a0: &mut bool,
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
        let counter = format!("i{}", state.loops);
        if let Some(induced) = self.analyze_induced_loop(instructions, start, count_param, p0, p1) {
            state.loops += 1;
            let c = u32::try_from(induced.idx_comp).unwrap_or(0);
            let swz = c | (c << 2) | (c << 4) | (c << 6);
            let idx_param = Param::read(
                0x8000_0000
                    | ((induced.idx_reg.kind & 7) << 28)
                    | ((induced.idx_reg.kind & 0x18) << 8)
                    | (swz << 16)
                    | induced.idx_reg.number,
                None,
            );
            let init_expr = self.source(idx_param, &[0], rep.at)?;
            let is_idx_param = |p: Param| {
                p.register == induced.idx_reg
                    && p.swizzle()[0] == induced.idx_comp
                    && p.source_modifier() == 0
                    && p.relative.is_none()
            };
            let left = if is_idx_param(p0) {
                counter.clone()
            } else {
                self.source(p0, &[0], brk.at)?
            };
            let right = if is_idx_param(p1) {
                counter.clone()
            } else {
                self.source(p1, &[0], brk.at)?
            };
            let line = format!(
                "{}[loop] for (int {counter} = (int){init_expr}; {left} {inv} {right}; {counter}++) {{",
                indent(state.depth)
            );
            state.depth += 1;
            let prev_alias = self.addr_aliases[induced.addr_comp].replace(counter);
            active_loops.push(ActiveInducedLoop {
                endrep_idx: induced.endrep_idx,
                addr_comp: induced.addr_comp,
                prev_alias,
                mova_indices: induced.mova_indices,
                step_idx: induced.step_idx,
            });
            return Ok(Some((2, vec![line])));
        }
        *uses_a0 |= self.inst_uses_a0(rep) || self.inst_uses_a0(brk);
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
        state.loops += 1;
        let line = format!(
            "{}[loop] for (int {counter} = 0; {counter} < {count} && ({guard}); {counter}++) {{",
            indent(state.depth)
        );
        state.depth += 1;
        Ok(Some((2, vec![line])))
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
}
