//! SM3 instruction execution across a 2×2 pixel/vertex quad and deterministic analytic
//! texture sampling.

use super::super::{Instruction, Param, Register, name, opcode, register_of, register_type};
use super::{EvalError, QuadState};

/// Resolves relative register offset from `a0.x` or `aL`.
fn relative_offset(state: &QuadState, lane: usize, rel_token: Option<u32>) -> i32 {
    let Some(token) = rel_token else {
        return 0;
    };
    let reg = register_of(token);
    let swz = Param::read(token, None).swizzle()[0];
    match reg.kind {
        register_type::ADDR => state.a0[lane][swz],
        register_type::LOOP => state.a_l[lane].last().copied().unwrap_or(0),
        _ => 0,
    }
}

/// Reads all 4 swizzled f32 components of `param` for `lane` with source modifiers applied.
pub(super) fn read_f32(state: &QuadState, lane: usize, param: Param) -> [f32; 4] {
    let raw = read_raw_f32(state, lane, param);
    let swz = param.swizzle();
    let modifier = param.source_modifier();
    [0, 1, 2, 3].map(|slot| apply_f32_modifier(raw[swz[slot]], modifier))
}

/// Reads the scalar `w`-swizzled component of `param` for `lane`.
pub(super) fn read_scalar_f32(state: &QuadState, lane: usize, param: Param) -> f32 {
    let raw = read_raw_f32(state, lane, param);
    let swz = param.swizzle()[3];
    apply_f32_modifier(raw[swz], param.source_modifier())
}

fn read_raw_f32(state: &QuadState, lane: usize, param: Param) -> [f32; 4] {
    let offset = relative_offset(state, lane, param.relative);
    let idx = i64::from(param.register.number) + i64::from(offset);
    let Ok(u_idx) = usize::try_from(idx) else {
        return [0.0; 4];
    };
    match param.register.kind {
        register_type::TEMP => state
            .r
            .get(lane)
            .and_then(|b| b.get(u_idx))
            .copied()
            .unwrap_or([0.0; 4]),
        register_type::INPUT => state
            .v
            .get(lane)
            .and_then(|b| b.get(u_idx))
            .copied()
            .unwrap_or([0.0; 4]),
        register_type::CONST => {
            if param.relative.is_none() {
                state
                    .def_c
                    .get(&param.register.number)
                    .copied()
                    .or_else(|| state.c.get(u_idx).copied())
                    .unwrap_or([0.0; 4])
            } else if state.def_c.contains_key(&param.register.number) {
                u32::try_from(u_idx)
                    .ok()
                    .and_then(|key| state.def_c.get(&key))
                    .copied()
                    .unwrap_or([0.0; 4])
            } else {
                state.c.get(u_idx).copied().unwrap_or([0.0; 4])
            }
        }
        register_type::ADDR => {
            let a = state.a0[lane];
            #[expect(
                clippy::cast_precision_loss,
                reason = "SM3 address registers hold small integer indices"
            )]
            [a[0] as f32, a[1] as f32, a[2] as f32, a[3] as f32]
        }
        register_type::LOOP => {
            #[expect(
                clippy::cast_precision_loss,
                reason = "SM3 loop counter fits cleanly in f32"
            )]
            let v = state.a_l[lane].last().copied().unwrap_or(0) as f32;
            [v; 4]
        }
        register_type::MISCTYPE => match param.register.number {
            0 => state.v_pos[lane],
            1 => [state.v_face[lane]; 4],
            _ => [0.0; 4],
        },
        _ => [0.0; 4],
    }
}

fn apply_f32_modifier(val: f32, modifier: u32) -> f32 {
    match modifier {
        1 => -val,
        11 => val.abs(),
        12 => -val.abs(),
        // Legacy SM1 modifiers handled gracefully if encountered.
        2 => val - 0.5,
        3 => -(val - 0.5),
        4 => (val - 0.5) * 2.0,
        5 => -((val - 0.5) * 2.0),
        6 => val * 2.0,
        7 => -(val * 2.0),
        _ => val,
    }
}

/// Reads an integer register `i#` (with swizzle and optional negate/abs).
pub(super) fn read_i32(state: &QuadState, lane: usize, param: Param) -> [i32; 4] {
    let raw = match param.register.kind {
        register_type::CONSTINT => state
            .def_i
            .get(&param.register.number)
            .copied()
            .or_else(|| {
                state
                    .i
                    .get(usize::try_from(param.register.number).unwrap_or(usize::MAX))
                    .copied()
            })
            .unwrap_or([0; 4]),
        register_type::LOOP => [state.a_l[lane].last().copied().unwrap_or(0); 4],
        _ => [0; 4],
    };
    let swz = param.swizzle();
    let modifier = param.source_modifier();
    [0, 1, 2, 3].map(|slot| {
        let v = raw[swz[slot]];
        match modifier {
            1 => v.wrapping_neg(),
            11 => v.wrapping_abs(),
            12 => v.wrapping_abs().wrapping_neg(),
            _ => v,
        }
    })
}

/// Reads a boolean constant `b#` or predicate `p0` component.
pub(super) fn read_bool(state: &QuadState, lane: usize, param: Param, slot: usize) -> bool {
    let raw = match param.register.kind {
        register_type::CONSTBOOL => state
            .def_b
            .get(&param.register.number)
            .copied()
            .or_else(|| {
                state
                    .b
                    .get(usize::try_from(param.register.number).unwrap_or(usize::MAX))
                    .copied()
            })
            .unwrap_or(false),
        register_type::PREDICATE => {
            let swz = param.swizzle();
            state.p0[lane][swz[slot]]
        }
        _ => false,
    };
    if param.source_modifier() == 13 {
        !raw
    } else {
        raw
    }
}

/// Evaluates an `ifc` / `breakc` / `setp` comparison code on two f32 values.
pub(super) fn eval_cmp(control: u32, left: f32, right: f32) -> bool {
    match control & 7 {
        1 => left > right,
        2 => (left - right).abs() == 0.0,
        3 => left >= right,
        4 => left < right,
        5 => (left - right).abs() != 0.0,
        6 => left <= right,
        _ => false,
    }
}

/// Executes one non-flow SM3 arithmetic, matrix, or texture instruction across active quad lanes.
pub(super) fn exec_instruction(
    state: &mut QuadState,
    inst: &Instruction,
    active: [bool; 4],
) -> Result<(), EvalError> {
    let params = inst.params();
    let dst = *params.first().ok_or(EvalError::Malformed {
        at: inst.at,
        why: "missing destination operand",
    })?;
    let (pred_param, src_offset) = if inst.predicated {
        (params.get(1).copied(), 2usize)
    } else {
        (None, 1usize)
    };
    let srcs = params.get(src_offset..).unwrap_or(&[]);

    if matches!(inst.opcode, opcode::DSX | opcode::DSY) {
        return exec_derivative(state, inst, dst, pred_param, srcs, active);
    }

    for (lane, &lane_active) in active.iter().enumerate() {
        if !lane_active {
            continue;
        }
        if inst.opcode == opcode::MOVA {
            let s0 = *srcs.first().ok_or_else(|| missing_src(inst.at))?;
            let val = read_f32(state, lane, s0);
            write_addr(state, lane, dst, pred_param, val);
            continue;
        }
        if inst.opcode == opcode::SETP {
            let s0 = *srcs.first().ok_or_else(|| missing_src(inst.at))?;
            let s1 = *srcs.get(1).ok_or_else(|| missing_src(inst.at))?;
            let a = read_f32(state, lane, s0);
            let b = read_f32(state, lane, s1);
            let pred = [0, 1, 2, 3].map(|c| eval_cmp(inst.control, a[c], b[c]));
            write_predicate(state, lane, dst, pred_param, pred);
            continue;
        }
        let val = eval_lane_op(state, lane, inst, srcs)?;
        write_f32(state, lane, dst, pred_param, val);
    }
    Ok(())
}

fn exec_derivative(
    state: &mut QuadState,
    inst: &Instruction,
    dst: Param,
    pred_param: Option<Param>,
    srcs: &[Param],
    active: [bool; 4],
) -> Result<(), EvalError> {
    let s0 = *srcs.first().ok_or_else(|| missing_src(inst.at))?;
    let vals = [0, 1, 2, 3].map(|lane| read_f32(state, lane, s0));
    let derivs = if inst.opcode == opcode::DSX {
        [
            sub4(vals[1], vals[0]),
            sub4(vals[1], vals[0]),
            sub4(vals[3], vals[2]),
            sub4(vals[3], vals[2]),
        ]
    } else {
        [
            sub4(vals[2], vals[0]),
            sub4(vals[3], vals[1]),
            sub4(vals[2], vals[0]),
            sub4(vals[3], vals[1]),
        ]
    };
    for (lane, &lane_active) in active.iter().enumerate() {
        if lane_active {
            write_f32(state, lane, dst, pred_param, derivs[lane]);
        }
    }
    Ok(())
}

const fn sub4(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]]
}

fn eval_lane_op(
    state: &QuadState,
    lane: usize,
    inst: &Instruction,
    srcs: &[Param],
) -> Result<[f32; 4], EvalError> {
    let at = inst.at;
    let src = |idx: usize| srcs.get(idx).copied().ok_or_else(|| missing_src(at));
    let vec_in =
        |idx: usize| -> Result<[f32; 4], EvalError> { Ok(read_f32(state, lane, src(idx)?)) };
    let scalar_in =
        |idx: usize| -> Result<f32, EvalError> { Ok(read_scalar_f32(state, lane, src(idx)?)) };

    match inst.opcode {
        opcode::MOV
        | opcode::ADD
        | opcode::SUB
        | opcode::MUL
        | opcode::MAD
        | opcode::MIN
        | opcode::MAX
        | opcode::SLT
        | opcode::SGE
        | opcode::LRP
        | opcode::FRC
        | opcode::ABS
        | opcode::SGN
        | opcode::CMP
        | opcode::CND => eval_alu_op(inst.opcode, &vec_in),
        opcode::RCP
        | opcode::RSQ
        | opcode::EXP
        | opcode::EXPP
        | opcode::LOG
        | opcode::LOGP
        | opcode::POW => eval_scalar_op(inst.opcode, &scalar_in),
        opcode::DP3
        | opcode::DP4
        | opcode::DP2ADD
        | opcode::LIT
        | opcode::DST
        | opcode::NRM
        | opcode::CRS
        | opcode::SINCOS => eval_vector_special_op(inst.opcode, &vec_in, &scalar_in),
        opcode::M4X4 | opcode::M4X3 | opcode::M3X4 | opcode::M3X3 | opcode::M3X2 => {
            Ok(eval_matrix(state, lane, inst.opcode, vec_in(0)?, src(1)?))
        }
        opcode::TEXLD | opcode::TEXLDL | opcode::TEXLDD => eval_texture(state, lane, inst, srcs),
        other => Err(EvalError::UnsupportedOpcode {
            at,
            opcode: name(other),
        }),
    }
}

fn eval_alu_op(
    op: u16,
    vec_in: &dyn Fn(usize) -> Result<[f32; 4], EvalError>,
) -> Result<[f32; 4], EvalError> {
    match op {
        opcode::MOV => vec_in(0),
        opcode::ADD => {
            let (lhs, rhs) = (vec_in(0)?, vec_in(1)?);
            Ok([
                lhs[0] + rhs[0],
                lhs[1] + rhs[1],
                lhs[2] + rhs[2],
                lhs[3] + rhs[3],
            ])
        }
        opcode::SUB => {
            let (lhs, rhs) = (vec_in(0)?, vec_in(1)?);
            Ok([
                lhs[0] - rhs[0],
                lhs[1] - rhs[1],
                lhs[2] - rhs[2],
                lhs[3] - rhs[3],
            ])
        }
        opcode::MUL => {
            let (lhs, rhs) = (vec_in(0)?, vec_in(1)?);
            Ok([
                lhs[0] * rhs[0],
                lhs[1] * rhs[1],
                lhs[2] * rhs[2],
                lhs[3] * rhs[3],
            ])
        }
        opcode::MAD => {
            let (lhs, rhs, addend) = (vec_in(0)?, vec_in(1)?, vec_in(2)?);
            Ok([0, 1, 2, 3].map(|ch| lhs[ch] * rhs[ch] + addend[ch]))
        }
        opcode::MIN => {
            let (lhs, rhs) = (vec_in(0)?, vec_in(1)?);
            Ok([0, 1, 2, 3].map(|ch| lhs[ch].min(rhs[ch])))
        }
        opcode::MAX => {
            let (lhs, rhs) = (vec_in(0)?, vec_in(1)?);
            Ok([0, 1, 2, 3].map(|ch| lhs[ch].max(rhs[ch])))
        }
        opcode::SLT => {
            let (lhs, rhs) = (vec_in(0)?, vec_in(1)?);
            Ok([0, 1, 2, 3].map(|ch| if lhs[ch] < rhs[ch] { 1.0 } else { 0.0 }))
        }
        opcode::SGE => {
            let (lhs, rhs) = (vec_in(0)?, vec_in(1)?);
            Ok([0, 1, 2, 3].map(|ch| if lhs[ch] >= rhs[ch] { 1.0 } else { 0.0 }))
        }
        opcode::LRP => {
            let (blend, lhs, rhs) = (vec_in(0)?, vec_in(1)?, vec_in(2)?);
            Ok([0, 1, 2, 3].map(|ch| blend[ch] * (lhs[ch] - rhs[ch]) + rhs[ch]))
        }
        opcode::FRC => {
            let arg = vec_in(0)?;
            Ok([0, 1, 2, 3].map(|ch| arg[ch] - arg[ch].floor()))
        }
        opcode::ABS => {
            let arg = vec_in(0)?;
            Ok([arg[0].abs(), arg[1].abs(), arg[2].abs(), arg[3].abs()])
        }
        opcode::SGN => {
            let arg = vec_in(0)?;
            Ok([0, 1, 2, 3].map(|ch| {
                if arg[ch] > 0.0 {
                    1.0
                } else if arg[ch] < 0.0 {
                    -1.0
                } else {
                    0.0
                }
            }))
        }
        opcode::CMP => {
            let (cond, pos, neg) = (vec_in(0)?, vec_in(1)?, vec_in(2)?);
            Ok([0, 1, 2, 3].map(|ch| if cond[ch] >= 0.0 { pos[ch] } else { neg[ch] }))
        }
        _ => {
            let (cond, hi, lo) = (vec_in(0)?, vec_in(1)?, vec_in(2)?);
            Ok([0, 1, 2, 3].map(|ch| if cond[ch] > 0.5 { hi[ch] } else { lo[ch] }))
        }
    }
}

fn eval_scalar_op(
    op: u16,
    scalar_in: &dyn Fn(usize) -> Result<f32, EvalError>,
) -> Result<[f32; 4], EvalError> {
    match op {
        opcode::RCP => {
            let val = scalar_in(0)?;
            let out = if val.abs() < 1e-30 {
                f32::MAX.copysign(val)
            } else {
                val.recip()
            };
            Ok([out; 4])
        }
        opcode::RSQ => {
            let val = scalar_in(0)?.abs();
            let out = if val < 1e-30 {
                f32::MAX
            } else {
                val.sqrt().recip()
            };
            Ok([out; 4])
        }
        opcode::EXP | opcode::EXPP => Ok([scalar_in(0)?.exp2(); 4]),
        opcode::LOG | opcode::LOGP => {
            let val = scalar_in(0)?.abs();
            let out = if val < 1e-30 { -f32::MAX } else { val.log2() };
            Ok([out; 4])
        }
        _ => {
            let base = scalar_in(0)?.abs();
            let exp = scalar_in(1)?;
            Ok([if base == 0.0 && exp <= 0.0 {
                0.0
            } else {
                base.powf(exp)
            }; 4])
        }
    }
}

fn eval_vector_special_op(
    op: u16,
    vec_in: &dyn Fn(usize) -> Result<[f32; 4], EvalError>,
    scalar_in: &dyn Fn(usize) -> Result<f32, EvalError>,
) -> Result<[f32; 4], EvalError> {
    match op {
        opcode::DP3 => {
            let (lhs, rhs) = (vec_in(0)?, vec_in(1)?);
            Ok([lhs[0] * rhs[0] + lhs[1] * rhs[1] + lhs[2] * rhs[2]; 4])
        }
        opcode::DP4 => {
            let (lhs, rhs) = (vec_in(0)?, vec_in(1)?);
            Ok([lhs[0] * rhs[0] + lhs[1] * rhs[1] + lhs[2] * rhs[2] + lhs[3] * rhs[3]; 4])
        }
        opcode::DP2ADD => {
            let (lhs, rhs, addend) = (vec_in(0)?, vec_in(1)?, scalar_in(2)?);
            Ok([lhs[0] * rhs[0] + lhs[1] * rhs[1] + addend; 4])
        }
        opcode::LIT => {
            let arg = vec_in(0)?;
            let diffuse = arg[0].max(0.0);
            let spec = if arg[0] > 0.0 && arg[1] > 0.0 {
                arg[1].powf(arg[3].clamp(-128.0, 128.0))
            } else {
                0.0
            };
            Ok([1.0, diffuse, spec, 1.0])
        }
        opcode::DST => {
            let (lhs, rhs) = (vec_in(0)?, vec_in(1)?);
            Ok([1.0, lhs[1] * rhs[1], lhs[2], rhs[3]])
        }
        opcode::NRM => {
            let arg = vec_in(0)?;
            let len_sq = arg[0] * arg[0] + arg[1] * arg[1] + arg[2] * arg[2];
            let scale = if len_sq < 1e-30 {
                0.0
            } else {
                len_sq.sqrt().recip()
            };
            Ok([
                arg[0] * scale,
                arg[1] * scale,
                arg[2] * scale,
                arg[3] * scale,
            ])
        }
        opcode::CRS => {
            let (lhs, rhs) = (vec_in(0)?, vec_in(1)?);
            Ok([
                lhs[1] * rhs[2] - lhs[2] * rhs[1],
                lhs[2] * rhs[0] - lhs[0] * rhs[2],
                lhs[0] * rhs[1] - lhs[1] * rhs[0],
                0.0,
            ])
        }
        _ => {
            let angle = scalar_in(0)?;
            Ok([angle.cos(), angle.sin(), 0.0, 0.0])
        }
    }
}

fn eval_matrix(state: &QuadState, lane: usize, op: u16, vec: [f32; 4], mat: Param) -> [f32; 4] {
    let (width, rows) = match op {
        opcode::M4X4 => (4usize, 4u32),
        opcode::M4X3 => (4, 3),
        opcode::M3X4 => (3, 4),
        opcode::M3X3 => (3, 3),
        _ => (3, 2),
    };
    let mut out = [0.0f32; 4];
    for row in 0..rows {
        let reg = Register {
            number: mat.register.number.saturating_add(row),
            ..mat.register
        };
        let row_val = read_f32(
            state,
            lane,
            Param {
                register: reg,
                ..mat
            },
        );
        let mut dot = 0.0f32;
        for ch in 0..width {
            dot += vec[ch] * row_val[ch];
        }
        out[usize::try_from(row).unwrap_or(0)] = dot;
    }
    out
}

fn eval_texture(
    state: &QuadState,
    lane: usize,
    inst: &Instruction,
    srcs: &[Param],
) -> Result<[f32; 4], EvalError> {
    let coord_param = *srcs.first().ok_or_else(|| missing_src(inst.at))?;
    let samp_param = *srcs.get(1).ok_or_else(|| missing_src(inst.at))?;
    let coord = read_f32(state, lane, coord_param);
    let samp_reg = samp_param.register.number;
    let dim = state.samplers.get(&samp_reg).copied().unwrap_or(2);
    let samp_id = state
        .sampler_ids
        .get(&samp_reg)
        .copied()
        .unwrap_or(samp_reg);
    let (eff_coord, lod) = match (inst.opcode, inst.control) {
        (opcode::TEXLD, 1) => {
            let w = if coord[3].abs() < 1e-30 {
                1.0
            } else {
                coord[3]
            };
            ([coord[0] / w, coord[1] / w, coord[2] / w, 1.0], 0.0)
        }
        (opcode::TEXLD, 2) | (opcode::TEXLDL, _) => (coord, coord[3]),
        (opcode::TEXLDD, _) => {
            let dx = read_f32(
                state,
                lane,
                *srcs.get(2).ok_or_else(|| missing_src(inst.at))?,
            );
            let dy = read_f32(
                state,
                lane,
                *srcs.get(3).ok_or_else(|| missing_src(inst.at))?,
            );
            let grad = (dx[0] * dx[0] + dx[1] * dx[1] + dy[0] * dy[0] + dy[1] * dy[1]).sqrt();
            (coord, grad)
        }
        _ => (coord, 0.0),
    };
    let sampled = mock_sample(samp_id, dim, eff_coord, lod);
    let swz = samp_param.swizzle();
    let modifier = samp_param.source_modifier();
    Ok([0, 1, 2, 3].map(|slot| apply_f32_modifier(sampled[swz[slot]], modifier)))
}

/// Deterministic, smooth, per-sampler/per-channel analytic sampler.
fn mock_sample(sampler: u32, dim: u32, coord: [f32; 4], lod: f32) -> [f32; 4] {
    #[expect(clippy::cast_precision_loss, reason = "small sampler index")]
    let samp_phase = (sampler as f32) * 0.73 + 0.31;
    let cu = coord[0];
    let cv = if dim >= 2 { coord[1] } else { 0.0 };
    let cw = if dim >= 3 { coord[2] } else { 0.0 };
    let lod_term = lod * 0.25;
    [
        0.5 + 0.45 * (cu * 2.1 + cv * 1.3 + cw * 0.7 + samp_phase + lod_term).sin(),
        0.5 + 0.45 * (cu * 1.7 - cv * 2.3 + cw * 1.1 + samp_phase * 1.3 - lod_term).cos(),
        0.5 + 0.45 * (cu * 0.9 + cv * 1.9 - cw * 2.5 + samp_phase * 1.7 + lod_term * 0.5).sin(),
        0.6 + 0.35 * (cu * 1.4 + cv * 0.8 + cw * 1.6 + samp_phase * 2.1 - lod_term * 0.7).cos(),
    ]
}

fn write_f32(
    state: &mut QuadState,
    lane: usize,
    dst: Param,
    pred_param: Option<Param>,
    val: [f32; 4],
) {
    let sat = dst.result_modifier() & 1 != 0;
    let shifted = apply_shift(val, dst.shift());
    let final_val = if sat {
        [
            shifted[0].clamp(0.0, 1.0),
            shifted[1].clamp(0.0, 1.0),
            shifted[2].clamp(0.0, 1.0),
            shifted[3].clamp(0.0, 1.0),
        ]
    } else {
        shifted
    };
    let mask_bits = u8::try_from((dst.token >> 16) & 0xf).unwrap_or(0xf);
    let idx = usize::try_from(dst.register.number).unwrap_or(usize::MAX);
    for c in 0..4 {
        if mask_bits & (1 << c) == 0 {
            continue;
        }
        if let Some(p) = pred_param
            && !read_bool(state, lane, p, c)
        {
            continue;
        }
        match dst.register.kind {
            register_type::TEMP if idx < state.r[lane].len() => {
                state.r[lane][idx][c] = final_val[c];
            }
            register_type::OUTPUT if idx < state.o[lane].len() => {
                state.o[lane][idx][c] = final_val[c];
                state.o_mask[lane][idx] |= 1 << c;
            }
            register_type::COLOROUT if idx < state.o_c[lane].len() => {
                state.o_c[lane][idx][c] = final_val[c];
                state.o_c_mask[lane][idx] |= 1 << c;
            }
            register_type::DEPTHOUT if c == 0 => {
                state.o_depth[lane] = final_val[0];
                state.o_depth_written[lane] = true;
            }
            _ => {}
        }
    }
}

fn apply_shift(val: [f32; 4], shift: u32) -> [f32; 4] {
    let scale = match shift {
        1 => 2.0,
        2 => 4.0,
        3 => 8.0,
        15 => 0.5,
        14 => 0.25,
        13 => 0.125,
        _ => return val,
    };
    [
        val[0] * scale,
        val[1] * scale,
        val[2] * scale,
        val[3] * scale,
    ]
}

fn write_addr(
    state: &mut QuadState,
    lane: usize,
    dst: Param,
    pred_param: Option<Param>,
    val: [f32; 4],
) {
    let mask_bits = (dst.token >> 16) & 0xf;
    for c in 0..4 {
        if mask_bits & (1 << c) == 0 {
            continue;
        }
        if let Some(p) = pred_param
            && !read_bool(state, lane, p, c)
        {
            continue;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "SM3 mova rounds f32 to nearest integer index"
        )]
        let rounded = val[c].round_ties_even().clamp(-32768.0, 32767.0) as i32;
        state.a0[lane][c] = rounded;
    }
}

fn write_predicate(
    state: &mut QuadState,
    lane: usize,
    dst: Param,
    pred_param: Option<Param>,
    pred: [bool; 4],
) {
    let mask_bits = (dst.token >> 16) & 0xf;
    for c in 0..4 {
        if mask_bits & (1 << c) == 0 {
            continue;
        }
        if let Some(p) = pred_param
            && !read_bool(state, lane, p, c)
        {
            continue;
        }
        state.p0[lane][c] = pred[c];
    }
}

const fn missing_src(at: usize) -> EvalError {
    EvalError::Malformed {
        at,
        why: "missing source operand",
    }
}
