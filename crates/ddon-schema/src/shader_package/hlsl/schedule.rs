//! Liveness analysis across structured control flow and dependency-preserving statement
//! scheduling to match SM3 `def` constant allocation order.

use super::super::sm3::{Instruction, Param, Register, opcode};
use super::kind;
use std::collections::BTreeSet;

/// One emitted HLSL statement or folded idiom group with its register hazards and earliest
/// `def` constant reference.
pub(super) struct BlockItem {
    pub(super) lines: Vec<String>,
    pub(super) reads: BTreeSet<(Register, usize)>,
    pub(super) writes: BTreeSet<(Register, usize)>,
    pub(super) def_key: Option<(u32, usize)>,
    pub(super) barrier: bool,
}

impl BlockItem {
    /// Builds a `BlockItem` from a sequence of original instructions and their emitted HLSL.
    pub(super) fn from_instructions(
        instructions: &[Instruction],
        lines: Vec<String>,
        literal_registers: &BTreeSet<Register>,
    ) -> Self {
        let mut reads = BTreeSet::new();
        let mut writes = BTreeSet::new();
        let mut def_key: Option<(u32, usize)> = None;
        let mut barrier = false;

        for inst in instructions {
            if is_barrier_instruction(inst) {
                barrier = true;
                continue;
            }
            let params = inst.params();
            if params.is_empty() {
                continue;
            }
            let has_dst = has_destination(inst);
            if has_dst {
                if params[0].relative.is_some() || params[0].register.kind == kind::ADDR {
                    barrier = true;
                }
                for comp in params[0].mask() {
                    writes.insert((params[0].register, comp));
                }
            }
            let dst_mask = if has_dst {
                params[0].mask()
            } else {
                vec![0, 1, 2, 3]
            };
            let srcs = if has_dst { &params[1..] } else { &params[..] };
            for (slot, param) in srcs.iter().enumerate() {
                if param.relative.is_some() {
                    barrier = true;
                }
                let comps = read_components(inst, slot + usize::from(has_dst), *param, &dst_mask);
                if literal_registers.contains(&param.register) {
                    for comp in &comps {
                        let key = (param.register.number, *comp);
                        def_key = Some(def_key.map_or(key, |cur| cur.min(key)));
                    }
                } else if !is_readonly_register(param.register.kind) {
                    for comp in comps {
                        reads.insert((param.register, comp));
                    }
                }
            }
        }

        Self {
            lines,
            reads,
            writes,
            def_key,
            barrier,
        }
    }

    fn conflicts_with(&self, other: &Self) -> bool {
        !self.reads.is_disjoint(&other.writes)
            || !self.writes.is_disjoint(&other.reads)
            || !self.writes.is_disjoint(&other.writes)
    }
}

/// Reorders independent items within each straight-line basic block so earlier `(c#, lane)`
/// `def` constant references appear before later ones without violating any register dependency.
pub(super) fn schedule_for_def(items: &mut [BlockItem]) {
    let mut start = 0;
    while start < items.len() {
        if items[start].barrier {
            start += 1;
            continue;
        }
        let mut end = start + 1;
        while end < items.len() && !items[end].barrier {
            end += 1;
        }
        schedule_block(&mut items[start..end]);
        start = end;
    }
}

fn schedule_block(block: &mut [BlockItem]) {
    for idx in 1..block.len() {
        let Some(key) = block[idx].def_key else {
            continue;
        };
        let mut best = idx;
        let mut pos = idx;
        while pos > 0 {
            if block[idx].conflicts_with(&block[pos - 1]) {
                break;
            }
            if let Some(prev_key) = block[pos - 1].def_key
                && prev_key > key
            {
                best = pos - 1;
            }
            pos -= 1;
        }
        if best < idx {
            block[best..=idx].rotate_right(1);
        }
    }
}

fn is_barrier_instruction(inst: &Instruction) -> bool {
    inst.predicated
        || matches!(
            inst.opcode,
            opcode::DCL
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
                | opcode::SINCOS
        )
}

const fn is_readonly_register(reg_kind: u32) -> bool {
    matches!(
        reg_kind,
        kind::CONST | kind::CONSTINT | kind::CONSTBOOL | kind::SAMPLER
    )
}

fn has_destination(inst: &Instruction) -> bool {
    inst.tokens.first().is_some_and(|t| t & 0x8000_0000 != 0)
        && !matches!(
            inst.opcode,
            opcode::TEXKILL | opcode::IF | opcode::IFC | opcode::BREAKC | opcode::REP
        )
}

/// Returns `true` if every `(Register, usize)` in `watched` is never read before being
/// unconditionally overwritten (or reaching the end of the function) starting at `after_idx`.
pub(super) fn temps_dead_after(
    instructions: &[Instruction],
    start: usize,
    after_idx: usize,
    watched: &BTreeSet<(Register, usize)>,
) -> bool {
    let mut remaining = watched.clone();
    let mut killed_in_scope: Vec<BTreeSet<(Register, usize)>> = Vec::new();
    let mut idx = after_idx;
    while idx < instructions.len() {
        if remaining.is_empty() {
            return true;
        }
        let inst = &instructions[idx];
        if inst.predicated
            || matches!(
                inst.opcode,
                opcode::CALL | opcode::CALLNZ | opcode::LOOP | opcode::ENDLOOP
            )
        {
            return false;
        }
        match inst.opcode {
            opcode::IF | opcode::IFC | opcode::REP => {
                killed_in_scope.push(BTreeSet::new());
                idx += 1;
                continue;
            }
            opcode::ELSE => {
                if let Some(top) = killed_in_scope.last_mut() {
                    top.clear();
                    idx += 1;
                } else {
                    let Some(endif_idx) = matching_endif(instructions, idx + 1) else {
                        return false;
                    };
                    idx = endif_idx + 1;
                }
                continue;
            }
            opcode::ENDIF => {
                killed_in_scope.pop();
                idx += 1;
                continue;
            }
            opcode::ENDREP => {
                if killed_in_scope.pop().is_some() {
                    idx += 1;
                    continue;
                }
                let Some(rep_idx) = matching_rep_before(instructions, start) else {
                    return false;
                };
                if !prefix_overwrites_all(&instructions[rep_idx + 1..start], &remaining) {
                    return false;
                }
                idx += 1;
                continue;
            }
            _ => {}
        }
        let active_killed = killed_in_scope.last();
        if step_liveness(inst, &mut remaining, active_killed) == StepOutcome::Read {
            return false;
        }
        record_scope_kill(inst, killed_in_scope.last_mut());
        idx += 1;
    }
    true
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StepOutcome {
    Ok,
    Read,
}

fn step_liveness(
    inst: &Instruction,
    remaining: &mut BTreeSet<(Register, usize)>,
    scope_killed: Option<&BTreeSet<(Register, usize)>>,
) -> StepOutcome {
    let params = inst.params();
    if params.is_empty() {
        return StepOutcome::Ok;
    }
    let has_dst = has_destination(inst);
    let srcs = if has_dst { &params[1..] } else { &params[..] };
    let dst_mask = if has_dst {
        params[0].mask()
    } else {
        vec![0, 1, 2, 3]
    };
    for (slot, param) in srcs.iter().enumerate() {
        if !remaining.iter().any(|(reg, _)| *reg == param.register) {
            continue;
        }
        let read_comps = read_components(inst, slot + usize::from(has_dst), *param, &dst_mask);
        if read_comps.into_iter().any(|comp| {
            let key = (param.register, comp);
            remaining.contains(&key) && !scope_killed.is_some_and(|killed| killed.contains(&key))
        }) {
            return StepOutcome::Read;
        }
    }
    if scope_killed.is_none() && has_dst && params[0].relative.is_none() {
        for comp in dst_mask {
            remaining.remove(&(params[0].register, comp));
        }
    }
    StepOutcome::Ok
}

fn record_scope_kill(inst: &Instruction, scope_killed: Option<&mut BTreeSet<(Register, usize)>>) {
    let Some(killed) = scope_killed else {
        return;
    };
    let params = inst.params();
    if !params.is_empty() && has_destination(inst) && params[0].relative.is_none() {
        for comp in params[0].mask() {
            killed.insert((params[0].register, comp));
        }
    }
}

fn matching_endif(instructions: &[Instruction], from: usize) -> Option<usize> {
    let mut nest = 0usize;
    for (offset, inst) in instructions[from..].iter().enumerate() {
        match inst.opcode {
            opcode::IF | opcode::IFC => nest += 1,
            opcode::ENDIF => {
                if nest == 0 {
                    return Some(from + offset);
                }
                nest -= 1;
            }
            _ => {}
        }
    }
    None
}

fn matching_rep_before(instructions: &[Instruction], before: usize) -> Option<usize> {
    let mut nest = 0usize;
    for idx in (0..before).rev() {
        match instructions[idx].opcode {
            opcode::ENDREP => nest += 1,
            opcode::REP => {
                if nest == 0 {
                    return Some(idx);
                }
                nest -= 1;
            }
            _ => {}
        }
    }
    None
}

fn prefix_overwrites_all(prefix: &[Instruction], watched: &BTreeSet<(Register, usize)>) -> bool {
    let mut remaining = watched.clone();
    let mut depth = 0usize;
    for inst in prefix {
        if remaining.is_empty() {
            return true;
        }
        if inst.predicated
            || matches!(
                inst.opcode,
                opcode::CALL | opcode::CALLNZ | opcode::LOOP | opcode::ENDLOOP
            )
        {
            return false;
        }
        match inst.opcode {
            opcode::IF | opcode::IFC | opcode::REP => {
                depth += 1;
                continue;
            }
            opcode::ELSE => continue,
            opcode::ENDIF | opcode::ENDREP => {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
                continue;
            }
            _ => {}
        }
        let empty = BTreeSet::new();
        let scope = if depth == 0 { None } else { Some(&empty) };
        if step_liveness(inst, &mut remaining, scope) == StepOutcome::Read {
            return false;
        }
    }
    remaining.is_empty()
}

/// Which components of source `param` at operand `slot` `inst` reads.
pub(super) fn read_components(
    inst: &Instruction,
    slot: usize,
    param: Param,
    dst_mask: &[usize],
) -> Vec<usize> {
    let swizzle = param.swizzle();
    match inst.opcode {
        opcode::IF | opcode::REP | opcode::IFC | opcode::BREAKC => vec![swizzle[0]],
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
        opcode::TEXLD | opcode::TEXLDL | opcode::TEXLDD | opcode::TEXKILL => {
            vec![swizzle[0], swizzle[1], swizzle[2], swizzle[3]]
        }
        _ => dst_mask.iter().map(|c| swizzle[*c]).collect(),
    }
}
