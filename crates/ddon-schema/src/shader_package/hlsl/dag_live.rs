//! Single-pass `[u8; 32]` register-channel liveness scan for SM3 temp registers `r0..r31`.

use super::super::sm3::{Instruction, opcode};
use super::dag::{mask_bits, read_components_mask};
use super::kind;
use super::schedule::{has_destination, is_liveness_bail, matching_endif};

pub(super) struct LiveAfter {
    pub(super) live: [u8; 32],
    pub(super) fallback: [u8; 32],
    pub(super) unmatched_endrep: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MaskScopeKind {
    If,
    Rep,
}

#[derive(Clone, Copy)]
struct MaskScope {
    kind: MaskScopeKind,
    killed: [u8; 32],
    escaped: [u8; 32],
}

impl MaskScope {
    const fn new(kind: MaskScopeKind) -> Self {
        Self {
            kind,
            killed: [0; 32],
            escaped: [0; 32],
        }
    }
}

fn mask_any(m: &[u8; 32]) -> bool {
    m.iter().any(|&b| b != 0)
}

fn mask_or_assign(dst: &mut [u8; 32], src: &[u8; 32]) {
    for (d, &s) in dst.iter_mut().zip(src) {
        *d |= s;
    }
}

fn active_killed_mask(scopes: &[MaskScope]) -> [u8; 32] {
    let mut acc = [0u8; 32];
    for scope in scopes {
        mask_or_assign(&mut acc, &scope.killed);
    }
    acc
}

fn mark_temp_reads(
    inst: &Instruction,
    remaining: &mut [u8; 32],
    killed: &[u8; 32],
    live: &mut [u8; 32],
) {
    let params = inst.params();
    if params.is_empty() {
        return;
    }
    let has_dst = has_destination(inst);
    let srcs = if has_dst { &params[1..] } else { &params[..] };
    let dst_mask = if has_dst {
        mask_bits(params[0])
    } else {
        0b1111
    };
    for (slot, param) in srcs.iter().enumerate() {
        if param.register.kind != kind::TEMP {
            continue;
        }
        let Ok(reg_idx) = usize::try_from(param.register.number) else {
            continue;
        };
        if reg_idx >= 32 {
            continue;
        }
        let unmasked = remaining[reg_idx] & !killed[reg_idx];
        if unmasked == 0 {
            continue;
        }
        let read_comps = read_components_mask(inst, slot + usize::from(has_dst), *param, dst_mask);
        let hit = unmasked & read_comps;
        if hit != 0 {
            live[reg_idx] |= hit;
            remaining[reg_idx] &= !hit;
        }
    }
}

fn bail_live(mut live: [u8; 32], remaining: &[u8; 32], outer_escaped: &[u8; 32]) -> LiveAfter {
    mask_or_assign(&mut live, remaining);
    mask_or_assign(&mut live, outer_escaped);
    LiveAfter {
        live,
        fallback: [0; 32],
        unmatched_endrep: false,
    }
}

fn step_non_flow(
    inst: &Instruction,
    scopes: &mut [MaskScope],
    remaining: &mut [u8; 32],
    live: &mut [u8; 32],
) {
    let killed = active_killed_mask(scopes);
    mark_temp_reads(inst, remaining, &killed, live);
    if let Some(&dst) = inst.params().first()
        && has_destination(inst)
        && dst.relative.is_none()
        && dst.register.kind == kind::TEMP
        && let Ok(reg_idx) = usize::try_from(dst.register.number)
        && reg_idx < 32
    {
        let dst_mask = mask_bits(dst);
        if let Some(top) = scopes.last_mut() {
            top.killed[reg_idx] |= dst_mask;
        } else {
            remaining[reg_idx] &= !dst_mask;
        }
    }
}

pub(super) fn live_temp_masks_after(
    instructions: &[Instruction],
    after_idx: usize,
    watched: [u8; 32],
) -> LiveAfter {
    let mut remaining = watched;
    let mut outer_escaped = [0u8; 32];
    let mut live = [0u8; 32];
    let mut scopes: Vec<MaskScope> = Vec::new();
    let mut idx = after_idx;
    while idx < instructions.len() {
        if !mask_any(&remaining) && !mask_any(&outer_escaped) {
            break;
        }
        let inst = &instructions[idx];
        if is_liveness_bail(inst) {
            return bail_live(live, &remaining, &outer_escaped);
        }
        match inst.opcode {
            opcode::IF | opcode::IFC | opcode::REP => {
                let killed = active_killed_mask(&scopes);
                mark_temp_reads(inst, &mut remaining, &killed, &mut live);
                scopes.push(MaskScope::new(if inst.opcode == opcode::REP {
                    MaskScopeKind::Rep
                } else {
                    MaskScopeKind::If
                }));
            }
            opcode::ELSE => match scopes.last_mut() {
                Some(top) if top.kind == MaskScopeKind::If => top.killed = [0; 32],
                Some(_) => return bail_live(live, &remaining, &outer_escaped),
                None => match matching_endif(instructions, idx + 1) {
                    Some(endif) => {
                        idx = endif + 1;
                        continue;
                    }
                    None => return bail_live(live, &remaining, &outer_escaped),
                },
            },
            opcode::ENDIF => {
                if let Some(top) = scopes.last() {
                    if top.kind != MaskScopeKind::If {
                        return bail_live(live, &remaining, &outer_escaped);
                    }
                    scopes.pop();
                }
            }
            opcode::ENDREP => {
                if let Some(top) = scopes.last() {
                    if top.kind != MaskScopeKind::Rep {
                        return bail_live(live, &remaining, &outer_escaped);
                    }
                    if let Some(frame) = scopes.pop() {
                        mask_or_assign(&mut remaining, &frame.escaped);
                    }
                } else {
                    let mut fallback = [0u8; 32];
                    for i in 0..32 {
                        fallback[i] = (remaining[i] | outer_escaped[i]) & !live[i];
                    }
                    return LiveAfter {
                        live,
                        fallback,
                        unmatched_endrep: true,
                    };
                }
            }
            opcode::BREAK | opcode::BREAKC | opcode::BREAKP => {
                let killed = active_killed_mask(&scopes);
                mark_temp_reads(inst, &mut remaining, &killed, &mut live);
                let target = scopes
                    .iter_mut()
                    .rev()
                    .find(|s| s.kind == MaskScopeKind::Rep)
                    .map_or(&mut outer_escaped, |rep| &mut rep.escaped);
                for (i, slot) in target.iter_mut().enumerate() {
                    *slot |= remaining[i] & !killed[i];
                }
            }
            _ => step_non_flow(inst, &mut scopes, &mut remaining, &mut live),
        }
        idx += 1;
    }
    LiveAfter {
        live,
        fallback: [0; 32],
        unmatched_endrep: false,
    }
}
