//! Pure-Rust 2×2-quad Direct3D 9 shader model 3 virtual machine and differential semantic
//! equivalence oracle.

mod compare;
mod ctab;
mod ops;

pub use ctab::BindingMode;

use super::super::program::ProgramError;
use super::{Instruction, Param, instructions, opcode, register_of, register_type};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

const STEP_LIMIT: usize = 65_536;
const ABS_TOL: f32 = 1e-4;
const REL_TOL: f32 = 1e-4;

/// Why semantic evaluation could not complete.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum EvalError {
    /// Invalid SM3 token stream.
    #[error(transparent)]
    Stream(#[from] ProgramError),
    /// An opcode that the SM3 VM does not execute.
    #[error("unsupported SM3 opcode {opcode} at byte {at:#x}")]
    UnsupportedOpcode { at: usize, opcode: String },
    /// A malformed instruction or unmatched control-flow block.
    #[error("malformed SM3 instruction at byte {at:#x}: {why}")]
    Malformed { at: usize, why: &'static str },
    /// Execution exceeded the instruction step budget.
    #[error("SM3 evaluation exceeded {STEP_LIMIT} instruction steps")]
    StepLimitExceeded,
}

/// Result of differential semantic evaluation between an original and recompiled SM3 shader.
#[derive(Clone, Debug, PartialEq)]
pub enum SemanticResult {
    /// All evaluated quads matched on discard flags, written outputs, and numerical values.
    Equivalent {
        /// Number of 2×2 quads evaluated.
        cases_run: usize,
        /// Maximum absolute error across all finite output components.
        max_abs_err: f32,
        /// Maximum relative error across all finite output components.
        max_rel_err: f32,
        /// Maximum ULP difference across matching-sign finite outputs.
        max_ulp: u32,
    },
    /// At least one quad lane diverged in discard state, written output mask, or numerical value.
    Diverged {
        /// Zero-based test quad index.
        case_idx: usize,
        /// Quad lane index (`0..4`).
        lane: usize,
        /// Output register description (e.g. `o0`, `oC0`, `oDepth`, `discarded`).
        register: String,
        /// Component index (`0..4`).
        component: usize,
        /// Value computed by the original shader.
        original: f32,
        /// Value computed by the recompiled shader.
        compiled: f32,
        /// Absolute difference `|original - compiled|`.
        abs_err: f32,
        /// Approximate ULP distance.
        ulp: u32,
        /// Human-readable reason for the divergence.
        reason: String,
    },
}

/// Machine state for a 2×2 quad (4 lanes).
#[derive(Clone, Debug)]
struct QuadState {
    r: [[[f32; 4]; 32]; 4],
    v: [[[f32; 4]; 16]; 4],
    o: [[[f32; 4]; 12]; 4],
    o_c: [[[f32; 4]; 4]; 4],
    o_depth: [f32; 4],
    o_mask: [[u8; 12]; 4],
    o_c_mask: [[u8; 4]; 4],
    o_depth_written: [bool; 4],
    v_pos: [[f32; 4]; 4],
    v_face: [f32; 4],
    c: [[f32; 4]; 256],
    i: [[i32; 4]; 16],
    b: [bool; 16],
    def_c: BTreeMap<u32, [f32; 4]>,
    def_i: BTreeMap<u32, [i32; 4]>,
    def_b: BTreeMap<u32, bool>,
    a0: [[i32; 4]; 4],
    a_l: [Vec<i32>; 4],
    p0: [[bool; 4]; 4],
    discarded: [bool; 4],
    samplers: BTreeMap<u32, u32>,
    sampler_ids: BTreeMap<u32, u32>,
}

impl QuadState {
    fn new() -> Self {
        Self {
            r: [[[0.0; 4]; 32]; 4],
            v: [[[0.0; 4]; 16]; 4],
            o: [[[0.0; 4]; 12]; 4],
            o_c: [[[0.0; 4]; 4]; 4],
            o_depth: [0.0; 4],
            o_mask: [[0; 12]; 4],
            o_c_mask: [[0; 4]; 4],
            o_depth_written: [false; 4],
            v_pos: [[0.0; 4]; 4],
            v_face: [1.0; 4],
            c: [[0.0; 4]; 256],
            i: [[2, 0, 1, 0]; 16],
            b: [false; 16],
            def_c: BTreeMap::new(),
            def_i: BTreeMap::new(),
            def_b: BTreeMap::new(),
            a0: [[0; 4]; 4],
            a_l: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            p0: [[false; 4]; 4],
            discarded: [false; 4],
            samplers: BTreeMap::new(),
            sampler_ids: BTreeMap::new(),
        }
    }
}

/// Precomputed control-flow targets for an SM3 instruction slice.
struct ProgramMeta {
    else_of: Vec<Option<usize>>,
    end_of: Vec<Option<usize>>,
    labels: BTreeMap<u32, usize>,
}

impl ProgramMeta {
    fn build(insts: &[Instruction]) -> Result<Self, EvalError> {
        let len = insts.len();
        let mut else_of = vec![None; len];
        let mut end_of = vec![None; len];
        let mut labels = BTreeMap::new();
        let mut if_stack: Vec<(usize, Option<usize>)> = Vec::new();
        let mut loop_stack: Vec<usize> = Vec::new();

        for (idx, inst) in insts.iter().enumerate() {
            match inst.opcode {
                opcode::IF | opcode::IFC => if_stack.push((idx, None)),
                opcode::ELSE => {
                    let top = if_stack.last_mut().ok_or(EvalError::Malformed {
                        at: inst.at,
                        why: "else without matching if",
                    })?;
                    else_of[top.0] = Some(idx);
                    top.1 = Some(idx);
                }
                opcode::ENDIF => {
                    let (if_idx, else_idx) = if_stack.pop().ok_or(EvalError::Malformed {
                        at: inst.at,
                        why: "endif without matching if",
                    })?;
                    end_of[if_idx] = Some(idx);
                    if let Some(ei) = else_idx {
                        end_of[ei] = Some(idx);
                    }
                }
                opcode::REP | opcode::LOOP => loop_stack.push(idx),
                opcode::ENDREP | opcode::ENDLOOP => {
                    let start_idx = loop_stack.pop().ok_or(EvalError::Malformed {
                        at: inst.at,
                        why: "endrep/endloop without matching rep/loop",
                    })?;
                    end_of[start_idx] = Some(idx);
                }
                opcode::LABEL => {
                    if let Some(p) = inst.params().first() {
                        labels.insert(p.register.number, idx);
                    }
                }
                _ => {}
            }
        }
        if let Some((idx, _)) = if_stack.pop() {
            return Err(EvalError::Malformed {
                at: insts[idx].at,
                why: "unclosed if",
            });
        }
        if let Some(idx) = loop_stack.pop() {
            return Err(EvalError::Malformed {
                at: insts[idx].at,
                why: "unclosed rep/loop",
            });
        }
        Ok(Self {
            else_of,
            end_of,
            labels,
        })
    }
}

struct IfFrame {
    saved_active: [bool; 4],
    else_mask: [bool; 4],
}

struct LoopFrame {
    body_pc: usize,
    remaining: [i32; 4],
    is_loop: bool,
    step: [i32; 4],
    active_in_loop: [bool; 4],
    saved_active: [bool; 4],
    if_depth: usize,
}

/// Evaluates `original` and `compiled` SM3 streams over 16 diverse 2×2 quads using exact
/// register matching and checks output equivalence.
pub fn verify_equivalence(original: &[u8], compiled: &[u8]) -> Result<SemanticResult, EvalError> {
    verify_equivalence_with_mode(original, compiled, BindingMode::ExactRegister)
}

/// Evaluates `original` and `compiled` SM3 streams over 16 diverse 2×2 quads under `mode` and
/// checks output equivalence.
pub fn verify_equivalence_with_mode(
    original: &[u8],
    compiled: &[u8],
    mode: BindingMode,
) -> Result<SemanticResult, EvalError> {
    let orig_insts = instructions(original)?;
    let comp_insts = instructions(compiled)?;
    let orig_meta = ProgramMeta::build(&orig_insts)?;
    let comp_meta = ProgramMeta::build(&comp_insts)?;

    let mut active_bools = collect_active_bools(&orig_insts, &comp_insts);
    let remap = match mode {
        BindingMode::ExactRegister => None,
        BindingMode::ByCtabName => {
            let built = ctab::BindingRemap::build(original, compiled, &orig_insts, &comp_insts)?;
            built.extend_active_bools(&mut active_bools);
            Some(built)
        }
    };
    let mut max_abs = 0.0f32;
    let mut max_rel = 0.0f32;
    let mut max_ulp = 0u32;
    let cases = 16usize;

    for case_idx in 0..cases {
        let base_state = seed_quad_case(case_idx, &active_bools);
        let comp_state = match &remap {
            Some(r) => r.apply(&base_state, case_idx),
            None => base_state.clone(),
        };
        let orig_out = execute_stream(&orig_insts, &orig_meta, base_state)?;
        let comp_out = execute_stream(&comp_insts, &comp_meta, comp_state)?;
        if let Some(div) = compare::compare_quad_outputs(
            case_idx,
            &orig_out,
            &comp_out,
            &mut max_abs,
            &mut max_rel,
            &mut max_ulp,
        ) {
            return Ok(div);
        }
    }

    Ok(SemanticResult::Equivalent {
        cases_run: cases,
        max_abs_err: max_abs,
        max_rel_err: max_rel,
        max_ulp,
    })
}

fn collect_active_bools(a: &[Instruction], b: &[Instruction]) -> Vec<u32> {
    let mut set = BTreeSet::new();
    for inst in a.iter().chain(b.iter()) {
        if matches!(inst.opcode, opcode::IF | opcode::CALLNZ) {
            for p in inst.params() {
                if p.register.kind == register_type::CONSTBOOL {
                    set.insert(p.register.number);
                }
            }
        }
    }
    set.into_iter().collect()
}

fn seed_quad_case(case_idx: usize, active_bools: &[u32]) -> QuadState {
    let mut state = QuadState::new();
    let mut rng =
        0x9e37_79b9_7f4a_7c15_u64 ^ ((case_idx as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9));
    let mode = case_idx / 4; // 0: general, 1: positive-safe, 2: skinning/unit, 3: mixed+texkill

    for reg in &mut state.c {
        for slot in reg {
            *slot = match mode {
                1 => next_range(&mut rng, 0.15, 2.0),
                2 => next_range(&mut rng, 0.05, 1.8),
                _ => next_range(&mut rng, -1.5, 1.5),
            };
        }
    }
    for (idx, &b_reg) in active_bools.iter().enumerate() {
        if let Some(slot) = state
            .b
            .get_mut(usize::try_from(b_reg).unwrap_or(usize::MAX))
        {
            *slot = ((case_idx >> (idx % 4)) & 1) != 0;
        }
    }
    for slot in &mut state.i {
        let count = i32::try_from((next_u64(&mut rng) % 3) + 1).unwrap_or(2);
        *slot = [count, 0, 1, 0];
    }

    seed_quad_inputs(&mut state, &mut rng, case_idx, mode);
    state
}

fn seed_quad_inputs(state: &mut QuadState, rng: &mut u64, case_idx: usize, mode: usize) {
    let mut base_v = [[0.0f32; 4]; 16];
    for (v_idx, reg) in base_v.iter_mut().enumerate() {
        for slot in reg.iter_mut() {
            *slot = match mode {
                1 => next_range(rng, 0.15, 2.0),
                2 if v_idx % 2 == 1 => next_range(rng, 0.0, 3.0),
                2 => next_range(rng, -1.0, 1.0),
                3 if v_idx == 0 => next_range(rng, -0.5, 1.0),
                _ => next_range(rng, -2.0, 2.0),
            };
        }
        if mode == 2 && v_idx % 2 == 0 {
            let len = (reg[0] * reg[0] + reg[1] * reg[1] + reg[2] * reg[2])
                .sqrt()
                .max(1e-4);
            reg[0] /= len;
            reg[1] /= len;
            reg[2] /= len;
        }
    }
    let vx = next_range(rng, 0.5, 512.5);
    let vy = next_range(rng, 0.5, 512.5);
    let face = if case_idx.is_multiple_of(2) {
        1.0
    } else {
        -1.0
    };
    let offsets = [(0.0f32, 0.0f32), (0.013, 0.0), (0.0, 0.017), (0.013, 0.017)];
    for (lane, (dx, dy)) in offsets.iter().enumerate() {
        for v_idx in 0..16 {
            state.v[lane][v_idx] = [
                base_v[v_idx][0] + dx,
                base_v[v_idx][1] + dy,
                base_v[v_idx][2] + dx * 0.5,
                base_v[v_idx][3] + dy * 0.5,
            ];
        }
        state.v_pos[lane] = [vx + dx * 40.0, vy + dy * 40.0, 0.0, 1.0];
        state.v_face[lane] = face;
    }
}

const fn next_u64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn next_range(state: &mut u64, min: f32, max: f32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "24-bit mantissa normalized to [0, 1]"
    )]
    let unit = ((next_u64(state) >> 40) as f32) / 16_777_215.0;
    min + unit * (max - min)
}

fn execute_stream(
    insts: &[Instruction],
    meta: &ProgramMeta,
    mut state: QuadState,
) -> Result<QuadState, EvalError> {
    let mut pc = 0usize;
    let mut steps = 0usize;
    let mut active = [true; 4];
    let mut if_stack: Vec<IfFrame> = Vec::new();
    let mut loop_stack: Vec<LoopFrame> = Vec::new();
    let mut call_stack: Vec<usize> = Vec::new();

    while pc < insts.len() {
        steps += 1;
        if steps > STEP_LIMIT {
            return Err(EvalError::StepLimitExceeded);
        }
        let inst = &insts[pc];
        match inst.opcode {
            opcode::NOP | opcode::LABEL => pc += 1,
            opcode::DCL => {
                apply_dcl(&mut state, inst);
                pc += 1;
            }
            opcode::DEF | opcode::DEFI | opcode::DEFB => {
                apply_def(&mut state, inst);
                pc += 1;
            }
            opcode::IF | opcode::IFC => {
                pc = step_if(&state, inst, meta, pc, &mut active, &mut if_stack)?;
            }
            opcode::ELSE => {
                pc = step_else(inst, meta, pc, &mut active, &mut if_stack)?;
            }
            opcode::ENDIF => {
                let frame = if_stack.pop().ok_or(EvalError::Malformed {
                    at: inst.at,
                    why: "endif without if",
                })?;
                active = frame.saved_active;
                pc += 1;
            }
            opcode::REP | opcode::LOOP => {
                pc = step_loop_start(
                    &mut state,
                    inst,
                    meta,
                    pc,
                    &mut active,
                    &mut loop_stack,
                    if_stack.len(),
                )?;
            }
            opcode::ENDREP | opcode::ENDLOOP => {
                pc = step_loop_end(&mut state, inst, pc, &mut active, &mut loop_stack)?;
            }
            opcode::BREAK | opcode::BREAKC | opcode::BREAKP => {
                step_break(&state, inst, &mut active, &mut if_stack, &mut loop_stack)?;
                pc += 1;
            }
            opcode::CALL | opcode::CALLNZ => {
                pc = step_call(&state, inst, meta, pc, active, &mut call_stack)?;
            }
            opcode::RET => {
                if let Some(ret_pc) = call_stack.pop() {
                    pc = ret_pc;
                } else {
                    break;
                }
            }
            opcode::TEXKILL => {
                step_texkill(&mut state, inst, active)?;
                pc += 1;
            }
            _ => {
                if active.iter().any(|&a| a) {
                    ops::exec_instruction(&mut state, inst, active)?;
                }
                pc += 1;
            }
        }
    }
    Ok(state)
}

fn apply_dcl(state: &mut QuadState, inst: &Instruction) {
    if inst.tokens.len() >= 2 {
        let reg = register_of(inst.tokens[1]);
        if reg.kind == register_type::SAMPLER {
            let dim = (inst.tokens[0] >> 27) & 0xf;
            state.samplers.insert(reg.number, dim);
        }
    }
}

fn apply_def(state: &mut QuadState, inst: &Instruction) {
    if inst.tokens.len() < 5 {
        return;
    }
    let reg = register_of(inst.tokens[0]);
    match inst.opcode {
        opcode::DEF => {
            state.def_c.insert(
                reg.number,
                [
                    f32::from_bits(inst.tokens[1]),
                    f32::from_bits(inst.tokens[2]),
                    f32::from_bits(inst.tokens[3]),
                    f32::from_bits(inst.tokens[4]),
                ],
            );
        }
        opcode::DEFI => {
            state.def_i.insert(
                reg.number,
                [
                    i32::from_le_bytes(inst.tokens[1].to_le_bytes()),
                    i32::from_le_bytes(inst.tokens[2].to_le_bytes()),
                    i32::from_le_bytes(inst.tokens[3].to_le_bytes()),
                    i32::from_le_bytes(inst.tokens[4].to_le_bytes()),
                ],
            );
        }
        opcode::DEFB => {
            state.def_b.insert(reg.number, inst.tokens[1] != 0);
        }
        _ => {}
    }
}

fn eval_branch_cond(state: &QuadState, inst: &Instruction) -> Result<[bool; 4], EvalError> {
    let params = inst.params();
    if matches!(inst.opcode, opcode::IF | opcode::BREAKP) {
        let p0 = *params.first().ok_or(EvalError::Malformed {
            at: inst.at,
            why: "missing condition operand",
        })?;
        Ok([0, 1, 2, 3].map(|l| ops::read_bool(state, l, p0, 0)))
    } else {
        let p0 = *params.first().ok_or(EvalError::Malformed {
            at: inst.at,
            why: "missing left comparison operand",
        })?;
        let p1 = *params.get(1).ok_or(EvalError::Malformed {
            at: inst.at,
            why: "missing right comparison operand",
        })?;
        Ok([0, 1, 2, 3].map(|l| {
            let a = ops::read_f32(state, l, p0)[0];
            let b = ops::read_f32(state, l, p1)[0];
            ops::eval_cmp(inst.control, a, b)
        }))
    }
}

fn step_if(
    state: &QuadState,
    inst: &Instruction,
    meta: &ProgramMeta,
    pc: usize,
    active: &mut [bool; 4],
    if_stack: &mut Vec<IfFrame>,
) -> Result<usize, EvalError> {
    let endif_pc = meta.end_of[pc].ok_or(EvalError::Malformed {
        at: inst.at,
        why: "missing endif",
    })?;
    let else_pc = meta.else_of[pc];
    let cond = eval_branch_cond(state, inst)?;
    let saved_active = *active;
    let then_mask = [0, 1, 2, 3].map(|l| saved_active[l] && cond[l]);
    let else_mask = [0, 1, 2, 3].map(|l| saved_active[l] && !cond[l]);

    if then_mask.iter().any(|&a| a) {
        *active = then_mask;
        if_stack.push(IfFrame {
            saved_active,
            else_mask,
        });
        Ok(pc + 1)
    } else if let Some(ep) = else_pc
        && else_mask.iter().any(|&a| a)
    {
        *active = else_mask;
        if_stack.push(IfFrame {
            saved_active,
            else_mask: [false; 4],
        });
        Ok(ep + 1)
    } else {
        Ok(endif_pc + 1)
    }
}

fn step_else(
    inst: &Instruction,
    meta: &ProgramMeta,
    pc: usize,
    active: &mut [bool; 4],
    if_stack: &mut Vec<IfFrame>,
) -> Result<usize, EvalError> {
    let endif_pc = meta.end_of[pc].ok_or(EvalError::Malformed {
        at: inst.at,
        why: "missing endif for else",
    })?;
    let frame = if_stack.last_mut().ok_or(EvalError::Malformed {
        at: inst.at,
        why: "else without if frame",
    })?;
    if frame.else_mask.iter().any(|&a| a) {
        *active = frame.else_mask;
        frame.else_mask = [false; 4];
        Ok(pc + 1)
    } else {
        let saved = frame.saved_active;
        if_stack.pop();
        *active = saved;
        Ok(endif_pc + 1)
    }
}

fn step_loop_start(
    state: &mut QuadState,
    inst: &Instruction,
    meta: &ProgramMeta,
    pc: usize,
    active: &mut [bool; 4],
    loop_stack: &mut Vec<LoopFrame>,
    if_depth: usize,
) -> Result<usize, EvalError> {
    let end_pc = meta.end_of[pc].ok_or(EvalError::Malformed {
        at: inst.at,
        why: "missing endrep/endloop",
    })?;
    let params = inst.params();
    let is_loop = inst.opcode == opcode::LOOP;
    let count_param = if is_loop {
        params.get(1)
    } else {
        params.first()
    }
    .copied()
    .ok_or(EvalError::Malformed {
        at: inst.at,
        why: "missing loop count operand",
    })?;
    let iv = [0, 1, 2, 3].map(|l| ops::read_i32(state, l, count_param));
    let remaining = [0, 1, 2, 3].map(|l| iv[l][0].clamp(0, 1024));
    let active_in_loop = [0, 1, 2, 3].map(|l| active[l] && remaining[l] > 0);
    if !active_in_loop.iter().any(|&a| a) {
        return Ok(end_pc + 1);
    }
    if is_loop {
        for (lane, vals) in iv.iter().enumerate() {
            state.a_l[lane].push(vals[1]);
        }
    }
    let step = [0, 1, 2, 3].map(|l| iv[l][2]);
    let saved_active = *active;
    *active = active_in_loop;
    loop_stack.push(LoopFrame {
        body_pc: pc + 1,
        remaining,
        is_loop,
        step,
        active_in_loop,
        saved_active,
        if_depth,
    });
    Ok(pc + 1)
}

fn step_loop_end(
    state: &mut QuadState,
    inst: &Instruction,
    pc: usize,
    active: &mut [bool; 4],
    loop_stack: &mut Vec<LoopFrame>,
) -> Result<usize, EvalError> {
    let frame = loop_stack.last_mut().ok_or(EvalError::Malformed {
        at: inst.at,
        why: "endrep/endloop without loop frame",
    })?;
    for lane in 0..4 {
        if frame.active_in_loop[lane] {
            frame.remaining[lane] -= 1;
            if frame.remaining[lane] <= 0 {
                frame.active_in_loop[lane] = false;
            } else if frame.is_loop
                && let Some(al) = state.a_l[lane].last_mut()
            {
                *al = al.wrapping_add(frame.step[lane]);
            }
        }
    }
    if frame.active_in_loop.iter().any(|&a| a) {
        *active = frame.active_in_loop;
        Ok(frame.body_pc)
    } else {
        let finished = loop_stack.pop();
        if let Some(f) = finished {
            if f.is_loop {
                for stack in &mut state.a_l {
                    stack.pop();
                }
            }
            *active = f.saved_active;
        }
        Ok(pc + 1)
    }
}

fn step_break(
    state: &QuadState,
    inst: &Instruction,
    active: &mut [bool; 4],
    if_stack: &mut [IfFrame],
    loop_stack: &mut [LoopFrame],
) -> Result<(), EvalError> {
    let loop_frame = loop_stack.last_mut().ok_or(EvalError::Malformed {
        at: inst.at,
        why: "break outside loop",
    })?;
    let broke = if inst.opcode == opcode::BREAK {
        *active
    } else {
        let cond = eval_branch_cond(state, inst)?;
        [0, 1, 2, 3].map(|l| active[l] && cond[l])
    };
    for (lane, &did_break) in broke.iter().enumerate() {
        if did_break {
            active[lane] = false;
            loop_frame.active_in_loop[lane] = false;
            for frame in if_stack.iter_mut().skip(loop_frame.if_depth) {
                frame.else_mask[lane] = false;
                frame.saved_active[lane] = false;
            }
        }
    }
    Ok(())
}

fn step_call(
    state: &QuadState,
    inst: &Instruction,
    meta: &ProgramMeta,
    pc: usize,
    active: [bool; 4],
    call_stack: &mut Vec<usize>,
) -> Result<usize, EvalError> {
    let params = inst.params();
    let label = params.first().copied().ok_or(EvalError::Malformed {
        at: inst.at,
        why: "missing call label",
    })?;
    let do_call = if inst.opcode == opcode::CALL {
        active.iter().any(|&a| a)
    } else {
        let cond = params.get(1).copied().ok_or(EvalError::Malformed {
            at: inst.at,
            why: "missing callnz condition",
        })?;
        (0..4).any(|l| active[l] && ops::read_bool(state, l, cond, 0))
    };
    if !do_call {
        return Ok(pc + 1);
    }
    let target = *meta
        .labels
        .get(&label.register.number)
        .ok_or(EvalError::Malformed {
            at: inst.at,
            why: "call target label not found",
        })?;
    call_stack.push(pc + 1);
    Ok(target + 1)
}

fn step_texkill(
    state: &mut QuadState,
    inst: &Instruction,
    active: [bool; 4],
) -> Result<(), EvalError> {
    let params = inst.params();
    let p0 = *params.first().ok_or(EvalError::Malformed {
        at: inst.at,
        why: "missing texkill register",
    })?;
    let mask = p0.mask();
    for (lane, &lane_active) in active.iter().enumerate() {
        if !lane_active {
            continue;
        }
        let val = ops::read_f32(
            state,
            lane,
            Param {
                token: (p0.token & !0x00ff_0000) | 0x00e4_0000,
                ..p0
            },
        );
        if mask.iter().any(|&c| val[c] < 0.0) {
            state.discarded[lane] = true;
        }
    }
    Ok(())
}
