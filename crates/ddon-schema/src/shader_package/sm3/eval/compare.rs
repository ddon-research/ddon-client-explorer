//! Differential quad output comparison and tolerance checking for SM3 semantic evaluation.

use super::{ABS_TOL, QuadState, REL_TOL, SemanticResult};

struct RegOutput {
    orig_mask: u8,
    comp_mask: u8,
    orig_val: [f32; 4],
    comp_val: [f32; 4],
}

struct ErrorStats<'a> {
    abs: &'a mut f32,
    rel: &'a mut f32,
    ulp: &'a mut u32,
}

pub(super) fn compare_quad_outputs(
    case_idx: usize,
    orig: &QuadState,
    comp: &QuadState,
    max_abs: &mut f32,
    max_rel: &mut f32,
    max_ulp: &mut u32,
) -> Option<SemanticResult> {
    let mut stats = ErrorStats {
        abs: max_abs,
        rel: max_rel,
        ulp: max_ulp,
    };
    for lane in 0..4 {
        if orig.discarded[lane] != comp.discarded[lane] {
            return Some(SemanticResult::Diverged {
                case_idx,
                lane,
                register: "discarded".into(),
                component: 0,
                original: if orig.discarded[lane] { 1.0 } else { 0.0 },
                compiled: if comp.discarded[lane] { 1.0 } else { 0.0 },
                abs_err: 1.0,
                ulp: u32::MAX,
                reason: "texkill discard state differs".into(),
            });
        }
        if orig.discarded[lane] {
            continue;
        }
        for idx in 0..12 {
            let reg = RegOutput {
                orig_mask: orig.o_mask[lane][idx],
                comp_mask: comp.o_mask[lane][idx],
                orig_val: orig.o[lane][idx],
                comp_val: comp.o[lane][idx],
            };
            if let Some(div) = compare_reg_vec(case_idx, lane, format!("o{idx}"), &reg, &mut stats)
            {
                return Some(div);
            }
        }
        for idx in 0..4 {
            let reg = RegOutput {
                orig_mask: orig.o_c_mask[lane][idx],
                comp_mask: comp.o_c_mask[lane][idx],
                orig_val: orig.o_c[lane][idx],
                comp_val: comp.o_c[lane][idx],
            };
            if let Some(div) = compare_reg_vec(case_idx, lane, format!("oC{idx}"), &reg, &mut stats)
            {
                return Some(div);
            }
        }
        if orig.o_depth_written[lane] != comp.o_depth_written[lane] {
            return Some(SemanticResult::Diverged {
                case_idx,
                lane,
                register: "oDepth".into(),
                component: 0,
                original: 0.0,
                compiled: 0.0,
                abs_err: 1.0,
                ulp: u32::MAX,
                reason: "oDepth write presence differs".into(),
            });
        }
        if orig.o_depth_written[lane]
            && let Some(div) = compare_scalar(
                case_idx,
                lane,
                "oDepth".into(),
                0,
                (orig.o_depth[lane], comp.o_depth[lane]),
                &mut stats,
            )
        {
            return Some(div);
        }
    }
    None
}

fn compare_reg_vec(
    case_idx: usize,
    lane: usize,
    register: String,
    reg: &RegOutput,
    stats: &mut ErrorStats<'_>,
) -> Option<SemanticResult> {
    if reg.orig_mask != reg.comp_mask {
        return Some(SemanticResult::Diverged {
            case_idx,
            lane,
            register,
            component: 0,
            original: f32::from(reg.orig_mask),
            compiled: f32::from(reg.comp_mask),
            abs_err: f32::from(reg.orig_mask.abs_diff(reg.comp_mask)),
            ulp: u32::MAX,
            reason: format!(
                "written output mask differs: orig={:#x} comp={:#x}",
                reg.orig_mask, reg.comp_mask
            ),
        });
    }
    for c in 0..4 {
        if reg.orig_mask & (1 << c) == 0 {
            continue;
        }
        if let Some(div) = compare_scalar(
            case_idx,
            lane,
            register.clone(),
            c,
            (reg.orig_val[c], reg.comp_val[c]),
            stats,
        ) {
            return Some(div);
        }
    }
    None
}

fn compare_scalar(
    case_idx: usize,
    lane: usize,
    register: String,
    component: usize,
    (a, b): (f32, f32),
    stats: &mut ErrorStats<'_>,
) -> Option<SemanticResult> {
    if !a.is_finite() || !b.is_finite() {
        let same_nan = a.is_nan() && b.is_nan();
        let same_inf =
            a.is_infinite() && b.is_infinite() && a.is_sign_positive() == b.is_sign_positive();
        if same_nan || same_inf {
            return None;
        }
        return Some(SemanticResult::Diverged {
            case_idx,
            lane,
            register,
            component,
            original: a,
            compiled: b,
            abs_err: f32::INFINITY,
            ulp: u32::MAX,
            reason: "non-finite output mismatch".into(),
        });
    }
    let abs_err = (a - b).abs();
    let denom = a.abs().max(b.abs()).max(1e-12);
    let rel_err = abs_err / denom;
    let ulp = u32::try_from(ulp_distance(a, b)).unwrap_or(u32::MAX);
    *stats.abs = stats.abs.max(abs_err);
    *stats.rel = stats.rel.max(rel_err);
    *stats.ulp = (*stats.ulp).max(ulp);

    if abs_err > ABS_TOL && rel_err > REL_TOL {
        return Some(SemanticResult::Diverged {
            case_idx,
            lane,
            register,
            component,
            original: a,
            compiled: b,
            abs_err,
            ulp,
            reason: format!("value diverged (abs_err={abs_err:.6}, rel_err={rel_err:.6})"),
        });
    }
    None
}

fn ulp_distance(a: f32, b: f32) -> u64 {
    if a == 0.0 && b == 0.0 {
        return 0;
    }
    let ba = a.to_bits();
    let bb = b.to_bits();
    if (ba ^ bb) & 0x8000_0000 == 0 {
        u64::from(ba.abs_diff(bb))
    } else {
        u64::from(ba & 0x7fff_ffff) + u64::from(bb & 0x7fff_ffff)
    }
}
