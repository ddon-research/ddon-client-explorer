//! Liveness analysis across structured control flow and dependency-preserving statement
//! scheduling to match SM3 `def` constant allocation order.

use super::super::sm3::{Instruction, Register, opcode};
use super::dag::{mask_bits, read_components_mask};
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
                mask_bits(params[0])
            } else {
                0b1111
            };
            let srcs = if has_dst { &params[1..] } else { &params[..] };
            for (slot, param) in srcs.iter().enumerate() {
                if param.relative.is_some() {
                    barrier = true;
                }
                let comps =
                    read_components_mask(inst, slot + usize::from(has_dst), *param, dst_mask);
                record_read_components(
                    param.register,
                    comps,
                    literal_registers,
                    &mut def_key,
                    &mut reads,
                );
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

pub(super) fn has_destination(inst: &Instruction) -> bool {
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
    if watched.is_empty() {
        return true;
    }
    if watched.len() <= 128 {
        return temps_dead_after_bits(instructions, start, after_idx, watched);
    }
    temps_dead_after_set(instructions, start, after_idx, watched)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScopeKind {
    If,
    Rep,
}

#[derive(Clone, Copy)]
struct ScopeBits {
    kind: ScopeKind,
    killed: u128,
    escaped: u128,
}

struct ScopeSet {
    kind: ScopeKind,
    killed: BTreeSet<(Register, usize)>,
    escaped: BTreeSet<(Register, usize)>,
}

fn scope_kind(op: u16) -> ScopeKind {
    if op == opcode::REP {
        ScopeKind::Rep
    } else {
        ScopeKind::If
    }
}

pub(super) fn is_liveness_bail(inst: &Instruction) -> bool {
    inst.predicated
        || matches!(
            inst.opcode,
            opcode::CALL | opcode::CALLNZ | opcode::LOOP | opcode::ENDLOOP
        )
}

fn active_killed_set(scopes: &[ScopeSet]) -> Option<BTreeSet<(Register, usize)>> {
    (!scopes.is_empty()).then(|| {
        scopes
            .iter()
            .flat_map(|s| s.killed.iter().copied())
            .collect()
    })
}

enum FlowStep {
    Jump(usize),
    Fallthrough,
    Bail,
}

fn step_flow_bits(
    instructions: &[Instruction],
    start: usize,
    idx: usize,
    keys: &[(Register, usize)],
    remaining: &mut u128,
    outer_escaped: &mut u128,
    scopes: &mut Vec<ScopeBits>,
) -> FlowStep {
    let inst = &instructions[idx];
    match inst.opcode {
        opcode::IF | opcode::IFC | opcode::REP => {
            let active =
                (!scopes.is_empty()).then(|| scopes.iter().fold(0u128, |a, s| a | s.killed));
            if step_liveness_bits(inst, keys, remaining, active) == StepOutcome::Read {
                return FlowStep::Bail;
            }
            scopes.push(ScopeBits {
                kind: scope_kind(inst.opcode),
                killed: 0,
                escaped: 0,
            });
        }
        opcode::ELSE => {
            let Some(top) = scopes.last_mut() else {
                return matching_endif(instructions, idx + 1)
                    .map_or(FlowStep::Bail, |e| FlowStep::Jump(e + 1));
            };
            if top.kind != ScopeKind::If {
                return FlowStep::Bail;
            }
            top.killed = 0;
        }
        opcode::ENDIF => {
            if let Some(top) = scopes.last() {
                if top.kind != ScopeKind::If {
                    return FlowStep::Bail;
                }
                scopes.pop();
            }
        }
        opcode::ENDREP => {
            if let Some(top) = scopes.last() {
                if top.kind != ScopeKind::Rep {
                    return FlowStep::Bail;
                }
                if let Some(frame) = scopes.pop() {
                    *remaining |= frame.escaped;
                }
                return FlowStep::Jump(idx + 1);
            }
            let Some(rep_idx) = matching_rep_before(instructions, idx) else {
                return FlowStep::Bail;
            };
            if rep_idx >= start
                || (*remaining != 0
                    && !prefix_overwrites_all_bits(
                        &instructions[rep_idx + 1..start],
                        keys,
                        *remaining,
                    ))
            {
                return FlowStep::Bail;
            }
            *remaining |= *outer_escaped;
            *outer_escaped = 0;
        }
        opcode::BREAK | opcode::BREAKC | opcode::BREAKP => {
            let active =
                (!scopes.is_empty()).then(|| scopes.iter().fold(0u128, |a, s| a | s.killed));
            if step_liveness_bits(inst, keys, remaining, active) == StepOutcome::Read {
                return FlowStep::Bail;
            }
            let escaping = *remaining & !active.unwrap_or(0);
            if let Some(rep) = scopes.iter_mut().rev().find(|s| s.kind == ScopeKind::Rep) {
                rep.escaped |= escaping;
            } else {
                *outer_escaped |= escaping;
            }
        }
        _ => return FlowStep::Fallthrough,
    }
    FlowStep::Jump(idx + 1)
}

fn temps_dead_after_bits(
    instructions: &[Instruction],
    start: usize,
    after_idx: usize,
    watched: &BTreeSet<(Register, usize)>,
) -> bool {
    let mut keys = [(Register { kind: 0, number: 0 }, 0usize); 128];
    let mut n = 0usize;
    for &entry in watched {
        keys[n] = entry;
        n += 1;
    }
    let keys = &keys[..n];
    let mut remaining: u128 = if n == 128 {
        u128::MAX
    } else {
        (1u128 << n) - 1
    };
    let mut outer_escaped: u128 = 0;
    let mut scopes: Vec<ScopeBits> = Vec::new();
    let mut idx = after_idx;
    while idx < instructions.len() {
        if remaining == 0 && outer_escaped == 0 {
            return true;
        }
        let inst = &instructions[idx];
        if is_liveness_bail(inst) {
            return false;
        }
        match step_flow_bits(
            instructions,
            start,
            idx,
            keys,
            &mut remaining,
            &mut outer_escaped,
            &mut scopes,
        ) {
            FlowStep::Jump(next) => {
                idx = next;
                continue;
            }
            FlowStep::Bail => return false,
            FlowStep::Fallthrough => {}
        }
        let active_killed =
            (!scopes.is_empty()).then(|| scopes.iter().fold(0u128, |acc, s| acc | s.killed));
        if step_liveness_bits(inst, keys, &mut remaining, active_killed) == StepOutcome::Read {
            return false;
        }
        record_scope_kill_bits(inst, keys, scopes.last_mut().map(|s| &mut s.killed));
        idx += 1;
    }
    true
}

fn record_read_components(
    register: Register,
    comps: u8,
    literal_registers: &BTreeSet<Register>,
    def_key: &mut Option<(u32, usize)>,
    reads: &mut BTreeSet<(Register, usize)>,
) {
    if literal_registers.contains(&register) {
        for comp in 0..4usize {
            if (comps & (1 << comp)) != 0 {
                let key = (register.number, comp);
                *def_key = Some(def_key.map_or(key, |cur| cur.min(key)));
            }
        }
    } else if !is_readonly_register(register.kind) {
        for comp in 0..4usize {
            if (comps & (1 << comp)) != 0 {
                reads.insert((register, comp));
            }
        }
    }
}

fn record_scope_kill_bits(
    inst: &Instruction,
    keys: &[(Register, usize)],
    killed: Option<&mut u128>,
) {
    let Some(killed) = killed else {
        return;
    };
    let params = inst.params();
    if !params.is_empty() && has_destination(inst) && params[0].relative.is_none() {
        let dst = params[0].register;
        let mask = mask_bits(params[0]);
        for (bit, &(reg, comp)) in keys.iter().enumerate() {
            if reg == dst && comp < 4 && (mask & (1 << comp)) != 0 {
                *killed |= 1u128 << bit;
            }
        }
    }
}

fn step_liveness_bits(
    inst: &Instruction,
    keys: &[(Register, usize)],
    remaining: &mut u128,
    scope_killed: Option<u128>,
) -> StepOutcome {
    let params = inst.params();
    if params.is_empty() {
        return StepOutcome::Ok;
    }
    let has_dst = has_destination(inst);
    let srcs = if has_dst { &params[1..] } else { &params[..] };
    let dst_mask = if has_dst {
        mask_bits(params[0])
    } else {
        0b1111
    };
    let live_unmasked = *remaining & !scope_killed.unwrap_or(0);
    for (slot, param) in srcs.iter().enumerate() {
        let mut any_live = false;
        for (bit, &(reg, _)) in keys.iter().enumerate() {
            if (*remaining & (1u128 << bit)) != 0 && reg == param.register {
                any_live = true;
                break;
            }
        }
        if !any_live {
            continue;
        }
        let read_comps = read_components_mask(inst, slot + usize::from(has_dst), *param, dst_mask);
        for (bit, &(reg, comp)) in keys.iter().enumerate() {
            if (live_unmasked & (1u128 << bit)) != 0
                && reg == param.register
                && comp < 4
                && (read_comps & (1 << comp)) != 0
            {
                return StepOutcome::Read;
            }
        }
    }
    if scope_killed.is_none() && has_dst && params[0].relative.is_none() {
        let dst = params[0].register;
        for (bit, &(reg, comp)) in keys.iter().enumerate() {
            if reg == dst && comp < 4 && (dst_mask & (1 << comp)) != 0 {
                *remaining &= !(1u128 << bit);
            }
        }
    }
    StepOutcome::Ok
}

fn prefix_overwrites_all_bits(
    prefix: &[Instruction],
    keys: &[(Register, usize)],
    watched: u128,
) -> bool {
    let mut remaining = watched;
    let mut depth = 0usize;
    for inst in prefix {
        if remaining == 0 {
            return true;
        }
        if is_liveness_bail(inst) {
            return false;
        }
        match inst.opcode {
            opcode::IF | opcode::IFC | opcode::REP => {
                let scope = (depth > 0).then_some(0u128);
                if step_liveness_bits(inst, keys, &mut remaining, scope) == StepOutcome::Read {
                    return false;
                }
                depth += 1;
                continue;
            }
            opcode::ELSE => {
                if depth == 0 {
                    return false;
                }
                continue;
            }
            opcode::ENDIF | opcode::ENDREP => {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
                continue;
            }
            opcode::BREAK | opcode::BREAKC | opcode::BREAKP => {
                let scope = (depth > 0).then_some(0u128);
                if step_liveness_bits(inst, keys, &mut remaining, scope) == StepOutcome::Read {
                    return false;
                }
                continue;
            }
            _ => {}
        }
        let scope = if depth == 0 { None } else { Some(0u128) };
        if step_liveness_bits(inst, keys, &mut remaining, scope) == StepOutcome::Read {
            return false;
        }
    }
    remaining == 0
}

fn step_flow_set(
    instructions: &[Instruction],
    start: usize,
    idx: usize,
    remaining: &mut BTreeSet<(Register, usize)>,
    outer_escaped: &mut BTreeSet<(Register, usize)>,
    scopes: &mut Vec<ScopeSet>,
) -> FlowStep {
    let inst = &instructions[idx];
    match inst.opcode {
        opcode::IF | opcode::IFC | opcode::REP => {
            let active_killed = active_killed_set(scopes);
            if step_liveness(inst, remaining, active_killed.as_ref()) == StepOutcome::Read {
                return FlowStep::Bail;
            }
            scopes.push(ScopeSet {
                kind: scope_kind(inst.opcode),
                killed: BTreeSet::new(),
                escaped: BTreeSet::new(),
            });
        }
        opcode::ELSE => {
            let Some(top) = scopes.last_mut() else {
                return matching_endif(instructions, idx + 1)
                    .map_or(FlowStep::Bail, |e| FlowStep::Jump(e + 1));
            };
            if top.kind != ScopeKind::If {
                return FlowStep::Bail;
            }
            top.killed.clear();
        }
        opcode::ENDIF => {
            if let Some(top) = scopes.last() {
                if top.kind != ScopeKind::If {
                    return FlowStep::Bail;
                }
                scopes.pop();
            }
        }
        opcode::ENDREP => {
            if let Some(top) = scopes.last() {
                if top.kind != ScopeKind::Rep {
                    return FlowStep::Bail;
                }
                if let Some(frame) = scopes.pop() {
                    remaining.extend(frame.escaped);
                }
                return FlowStep::Jump(idx + 1);
            }
            let Some(rep_idx) = matching_rep_before(instructions, idx) else {
                return FlowStep::Bail;
            };
            if rep_idx >= start
                || (!remaining.is_empty()
                    && !prefix_overwrites_all(&instructions[rep_idx + 1..start], remaining))
            {
                return FlowStep::Bail;
            }
            remaining.extend(outer_escaped.iter().copied());
            outer_escaped.clear();
        }
        opcode::BREAK | opcode::BREAKC | opcode::BREAKP => {
            let active_killed = active_killed_set(scopes);
            if step_liveness(inst, remaining, active_killed.as_ref()) == StepOutcome::Read {
                return FlowStep::Bail;
            }
            let escaping: Vec<_> = remaining
                .iter()
                .copied()
                .filter(|key| !active_killed.as_ref().is_some_and(|k| k.contains(key)))
                .collect();
            if let Some(rep) = scopes.iter_mut().rev().find(|s| s.kind == ScopeKind::Rep) {
                rep.escaped.extend(escaping);
            } else {
                outer_escaped.extend(escaping);
            }
        }
        _ => return FlowStep::Fallthrough,
    }
    FlowStep::Jump(idx + 1)
}

fn temps_dead_after_set(
    instructions: &[Instruction],
    start: usize,
    after_idx: usize,
    watched: &BTreeSet<(Register, usize)>,
) -> bool {
    let mut remaining = watched.clone();
    let mut outer_escaped: BTreeSet<(Register, usize)> = BTreeSet::new();
    let mut scopes: Vec<ScopeSet> = Vec::new();
    let mut idx = after_idx;
    while idx < instructions.len() {
        if remaining.is_empty() && outer_escaped.is_empty() {
            return true;
        }
        let inst = &instructions[idx];
        if is_liveness_bail(inst) {
            return false;
        }
        match step_flow_set(
            instructions,
            start,
            idx,
            &mut remaining,
            &mut outer_escaped,
            &mut scopes,
        ) {
            FlowStep::Jump(next) => {
                idx = next;
                continue;
            }
            FlowStep::Bail => return false,
            FlowStep::Fallthrough => {}
        }
        let active_killed = active_killed_set(&scopes);
        if step_liveness(inst, &mut remaining, active_killed.as_ref()) == StepOutcome::Read {
            return false;
        }
        record_scope_kill(inst, scopes.last_mut().map(|s| &mut s.killed));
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
        mask_bits(params[0])
    } else {
        0b1111
    };
    for (slot, param) in srcs.iter().enumerate() {
        if !remaining.iter().any(|(reg, _)| *reg == param.register) {
            continue;
        }
        let read_comps = read_components_mask(inst, slot + usize::from(has_dst), *param, dst_mask);
        if (0..4usize).any(|comp| {
            (read_comps & (1 << comp)) != 0 && {
                let key = (param.register, comp);
                remaining.contains(&key)
                    && !scope_killed.is_some_and(|killed| killed.contains(&key))
            }
        }) {
            return StepOutcome::Read;
        }
    }
    if scope_killed.is_none() && has_dst && params[0].relative.is_none() {
        for comp in 0..4usize {
            if (dst_mask & (1 << comp)) != 0 {
                remaining.remove(&(params[0].register, comp));
            }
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

pub(super) fn matching_endif(instructions: &[Instruction], from: usize) -> Option<usize> {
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

pub(super) fn matching_rep_before(instructions: &[Instruction], before: usize) -> Option<usize> {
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
        if is_liveness_bail(inst) {
            return false;
        }
        match inst.opcode {
            opcode::IF | opcode::IFC | opcode::REP => {
                let empty = BTreeSet::new();
                let scope = (depth > 0).then_some(&empty);
                if step_liveness(inst, &mut remaining, scope) == StepOutcome::Read {
                    return false;
                }
                depth += 1;
                continue;
            }
            opcode::ELSE => {
                if depth == 0 {
                    return false;
                }
                continue;
            }
            opcode::ENDIF | opcode::ENDREP => {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
                continue;
            }
            opcode::BREAK | opcode::BREAKC | opcode::BREAKP => {
                let empty = BTreeSet::new();
                let scope = (depth > 0).then_some(&empty);
                if step_liveness(inst, &mut remaining, scope) == StepOutcome::Read {
                    return false;
                }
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
