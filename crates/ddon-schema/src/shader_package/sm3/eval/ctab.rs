//! Constant-table (`CTAB`) and vertex-input (`dcl`) semantic alignment for SM3 evaluation.

use super::super::super::program::{Constant, RegisterSet, Stage, read_token_stream};
use super::super::{Instruction, opcode, register_of, register_type};
use super::{EvalError, QuadState, next_range};
use std::collections::{BTreeMap, BTreeSet};

/// How register bindings between original and compiled SM3 streams are matched during semantic
/// evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingMode {
    /// Compare outputs directly with identical register slots (`c#`, `i#`, `b#`, `s#`, `v#`).
    ExactRegister,
    /// Align `c#`, `i#`, `b#`, and `s#` slots by `(RegisterSet, name)` from `CTAB`, and align
    /// `vs_3_0` `v#` input slots by `dcl` `usage_token`.
    ByCtabName,
}

/// Matched and unmatched register slots for one `CTAB` register set.
#[derive(Debug, Default)]
struct RegisterRemap {
    matched: BTreeMap<u32, u32>,
    unmatched: BTreeSet<u32>,
}

impl RegisterRemap {
    fn record(&mut self, comp_const: &Constant, orig_const: Option<&Constant>) {
        for offset in 0..comp_const.count {
            let comp_reg = u32::from(comp_const.index) + u32::from(offset);
            if let Some(orig) = orig_const
                && offset < orig.count
            {
                let orig_reg = u32::from(orig.index) + u32::from(offset);
                self.matched.insert(comp_reg, orig_reg);
                self.unmatched.remove(&comp_reg);
            } else if !self.matched.contains_key(&comp_reg) {
                self.unmatched.insert(comp_reg);
            }
        }
    }

    fn apply_slice<T: Copy>(&self, src: &[T], dst: &mut [T], mut poison: impl FnMut(u32, T) -> T) {
        for (&comp_reg, &orig_reg) in &self.matched {
            if let (Ok(ci), Ok(oi)) = (usize::try_from(comp_reg), usize::try_from(orig_reg))
                && let (Some(slot), Some(&val)) = (dst.get_mut(ci), src.get(oi))
            {
                *slot = val;
            }
        }
        for &comp_reg in &self.unmatched {
            if let Ok(ci) = usize::try_from(comp_reg)
                && let (Some(slot), Some(&orig_val)) = (dst.get_mut(ci), src.get(ci))
            {
                *slot = poison(comp_reg, orig_val);
            }
        }
    }
}

/// Register remappings from a compiled stream's slots to an original stream's slots.
#[derive(Debug, Default)]
pub(super) struct BindingRemap {
    c: RegisterRemap,
    i: RegisterRemap,
    b: RegisterRemap,
    s: RegisterRemap,
    v: BTreeMap<u32, u32>,
    unmatched_comp_v: BTreeMap<u32, u32>,
}

impl BindingRemap {
    /// Builds compiled-to-original register remappings from both streams' `CTAB` tables and
    /// `vs_3_0` input `dcl` declarations.
    pub(super) fn build(
        original: &[u8],
        compiled: &[u8],
        orig_insts: &[Instruction],
        comp_insts: &[Instruction],
    ) -> Result<Self, EvalError> {
        let orig_stream = read_token_stream(original)?;
        let comp_stream = read_token_stream(compiled)?;
        let mut remap = Self::default();

        if let Some(comp_ctab) = &comp_stream.constants {
            remap.build_ctab(orig_stream.constants.as_ref(), comp_ctab);
        }
        if orig_stream.version.stage == Stage::Vertex && comp_stream.version.stage == Stage::Vertex
        {
            remap.build_vertex_inputs(orig_insts, comp_insts);
        }
        Ok(remap)
    }

    fn build_ctab(
        &mut self,
        orig_ctab: Option<&super::super::super::program::ConstantTable>,
        comp_ctab: &super::super::super::program::ConstantTable,
    ) {
        let mut orig_by_name: BTreeMap<(u8, &str), &Constant> = BTreeMap::new();
        if let Some(ctab) = orig_ctab {
            for constant in &ctab.constants {
                if let Some(key) = reg_set_key(constant.register_set) {
                    orig_by_name
                        .entry((key, constant.name.as_str()))
                        .or_insert(constant);
                }
            }
        }
        for comp_const in &comp_ctab.constants {
            let Some(key) = reg_set_key(comp_const.register_set) else {
                continue;
            };
            let orig_const = orig_by_name.get(&(key, comp_const.name.as_str())).copied();
            match comp_const.register_set {
                RegisterSet::Float4 => self.c.record(comp_const, orig_const),
                RegisterSet::Int4 => self.i.record(comp_const, orig_const),
                RegisterSet::Bool => self.b.record(comp_const, orig_const),
                RegisterSet::Sampler => self.s.record(comp_const, orig_const),
                RegisterSet::Other(_) => {}
            }
        }
    }

    fn build_vertex_inputs(&mut self, orig_insts: &[Instruction], comp_insts: &[Instruction]) {
        let orig_v_by_usage = collect_input_dcls(orig_insts);
        if orig_v_by_usage.is_empty() {
            return;
        }
        for inst in comp_insts {
            if inst.opcode == opcode::DCL && inst.tokens.len() >= 2 {
                let reg = register_of(inst.tokens[1]);
                if reg.kind == register_type::INPUT {
                    let usage_key = inst.tokens[0] & 0x000f_001f;
                    if let Some(&orig_reg) = orig_v_by_usage.get(&usage_key) {
                        self.v.insert(reg.number, orig_reg);
                    } else {
                        self.unmatched_comp_v.insert(reg.number, usage_key);
                    }
                }
            }
        }
    }

    /// Ensures any original `b#` slot targeted by a compiled `b#` remap is toggled across quad
    /// cases.
    pub(super) fn extend_active_bools(&self, active_bools: &mut Vec<u32>) {
        if self.b.matched.is_empty() {
            return;
        }
        let mut set: BTreeSet<u32> = active_bools.iter().copied().collect();
        set.extend(self.b.matched.values().copied());
        *active_bools = set.into_iter().collect();
    }

    /// Builds the compiled stream's initial [`QuadState`] from `base`, remapping matched slots
    /// and poisoning unmatched compiled `CTAB` / `v#` slots so mismatched names never silently
    /// inherit `base` values at the same register index.
    pub(super) fn apply(&self, base: &QuadState, case_idx: usize) -> QuadState {
        let mut comp = base.clone();
        self.c.apply_slice(&base.c, &mut comp.c, |reg, orig| {
            unmatched_const_vec(case_idx, reg, orig)
        });
        self.i
            .apply_slice(&base.i, &mut comp.i, |_, orig| poison_int4(orig));
        self.b.apply_slice(&base.b, &mut comp.b, |_, orig| !orig);
        self.apply_samplers(base, &mut comp);
        self.apply_vertex_inputs(base, &mut comp, case_idx);
        comp
    }

    fn apply_samplers(&self, base: &QuadState, comp: &mut QuadState) {
        for (&comp_reg, &orig_reg) in &self.s.matched {
            comp.sampler_ids.insert(comp_reg, orig_reg);
        }
        for &comp_reg in &self.s.unmatched {
            let base_id = base.sampler_ids.get(&comp_reg).copied().unwrap_or(comp_reg);
            let shifted = 256_u32.saturating_add(comp_reg);
            let poison_id = if base_id == shifted {
                512_u32.saturating_add(comp_reg)
            } else {
                shifted
            };
            comp.sampler_ids.insert(comp_reg, poison_id);
        }
    }

    fn apply_vertex_inputs(&self, base: &QuadState, comp: &mut QuadState, case_idx: usize) {
        for (lane, comp_lane) in comp.v.iter_mut().enumerate() {
            for (&comp_reg, &orig_reg) in &self.v {
                if let (Ok(ci), Ok(oi)) = (usize::try_from(comp_reg), usize::try_from(orig_reg))
                    && let (Some(dst), Some(src)) = (comp_lane.get_mut(ci), base.v[lane].get(oi))
                {
                    *dst = *src;
                }
            }
            for (&comp_reg, &usage_key) in &self.unmatched_comp_v {
                if let Ok(ci) = usize::try_from(comp_reg)
                    && let Some(dst) = comp_lane.get_mut(ci)
                {
                    *dst = unmatched_input_vec(case_idx, lane, usage_key);
                }
            }
        }
    }
}

const fn poison_int4(orig: [i32; 4]) -> [i32; 4] {
    let count = match orig[0] {
        1 => 2,
        2 => 3,
        _ => 1,
    };
    let step = if orig[2] == 1 { 2 } else { 1 };
    [
        count,
        orig[1].wrapping_add(1),
        step,
        orig[3].wrapping_add(1),
    ]
}

const fn reg_set_key(set: RegisterSet) -> Option<u8> {
    match set {
        RegisterSet::Bool => Some(0),
        RegisterSet::Int4 => Some(1),
        RegisterSet::Float4 => Some(2),
        RegisterSet::Sampler => Some(3),
        RegisterSet::Other(_) => None,
    }
}

fn collect_input_dcls(insts: &[Instruction]) -> BTreeMap<u32, u32> {
    let mut by_usage = BTreeMap::new();
    for inst in insts {
        if inst.opcode == opcode::DCL && inst.tokens.len() >= 2 {
            let reg = register_of(inst.tokens[1]);
            if reg.kind == register_type::INPUT {
                let usage_key = inst.tokens[0] & 0x000f_001f;
                by_usage.entry(usage_key).or_insert(reg.number);
            }
        }
    }
    by_usage
}

fn unmatched_const_vec(case_idx: usize, reg: u32, orig_val: [f32; 4]) -> [f32; 4] {
    let mut rng = 0x6a09_e667_f3bc_c909_u64
        ^ (u64::from(reg) << 16)
        ^ ((case_idx as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let mut out = [0.0f32; 4];
    for (slot, &base_lane) in orig_val.iter().enumerate() {
        let candidate = next_range(&mut rng, -1.5, 1.5);
        out[slot] = if (candidate - base_lane).abs() < 0.25 {
            if base_lane > 0.0 {
                base_lane - 0.5
            } else {
                base_lane + 0.5
            }
        } else {
            candidate
        };
    }
    out
}

fn unmatched_input_vec(case_idx: usize, lane: usize, usage_key: u32) -> [f32; 4] {
    let mut rng = 0x517c_c1b7_2722_0a95_u64
        ^ (u64::from(usage_key) << 16)
        ^ ((case_idx as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
        ^ (lane as u64);
    [
        next_range(&mut rng, -2.0, 2.0),
        next_range(&mut rng, -2.0, 2.0),
        next_range(&mut rng, -2.0, 2.0),
        next_range(&mut rng, -2.0, 2.0),
    ]
}
