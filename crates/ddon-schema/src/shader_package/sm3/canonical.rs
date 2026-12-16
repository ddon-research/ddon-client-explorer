//! Section-split canonical comparison of two Direct3D 9 shader model 3 token streams.
//!
//! Separates version and `dcl` ABI declarations from `def` constant pools and body instructions,
//! normalizes `def` constant reads, commutative operand order, and temporary register numbering,
//! and reports multi-instruction diffs without stopping at the first mismatch.

use super::super::program::ProgramError;
use super::{Instruction, Param, Register, instructions, name, opcode, register_of, register_type};
use std::collections::{BTreeMap, HashMap};

/// How two shader model 3 programs compare after ABI, `def`, and canonical body normalization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanonicalVerdict {
    /// Identical raw bytes.
    ByteIdentical,
    /// Identical raw instructions with differing constant table comments.
    InstructionIdentical,
    /// Version tokens or `dcl` interface declarations differ.
    AbiDiff,
    /// Matching ABI; body instructions match identically once `def` values are inlined.
    DefLayoutOnly,
    /// Matching ABI; body instructions match after `def` inlining, commutative sort, and `r#`
    /// alpha-renaming.
    CanonicalEquivalent,
    /// Body instructions still differ after canonicalization.
    BodyDiffers,
}

/// Detailed section-split comparison of an original and recompiled SM3 stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanonicalReport {
    /// High-level canonical verdict.
    pub verdict: CanonicalVerdict,
    /// Non-`dcl`/non-`def`/non-`nop` instruction count in the original stream.
    pub original_body_len: usize,
    /// Non-`dcl`/non-`def`/non-`nop` instruction count in the compiled stream.
    pub compiled_body_len: usize,
    /// `compiled_body_len - original_body_len`.
    pub instr_delta: isize,
    /// Version or `dcl` mismatches.
    pub abi_diffs: Vec<String>,
    /// Whether the `def`/`defi`/`defb` constant definitions differ before inlining.
    pub def_diff: bool,
    /// Number of differing body instructions across the aligned LCS diff.
    pub body_diff_count: usize,
    /// Per-class counts of all differing body instructions.
    pub body_buckets: BTreeMap<String, usize>,
    /// Up to five human-readable summaries of the earliest body diffs.
    pub first_body_diffs: Vec<String>,
}

/// Canonicalized `dcl` entry for ABI comparison.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CanonDcl {
    kind: u32,
    number: u32,
    usage_token: u32,
    dest_token: u32,
}

/// Canonicalized operand: either a parameter token (with optional relative token) or an inlined
/// 4-lane constant literal `[u32; 4]` (from `def`/`defi`/`defb` with source modifiers applied).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum CanonOperand {
    Reg {
        token: u32,
        relative: Option<u32>,
    },
    InlineConst {
        kind: u32,
        lanes: [u32; 4],
        relative: Option<u32>,
    },
}

/// Canonicalized body instruction used for equivalence and LCS diffing.
#[derive(Clone, Debug, PartialEq, Eq)]
struct CanonInst {
    opcode: u16,
    control: u32,
    predicated: bool,
    operands: Vec<CanonOperand>,
}

/// Compares `original` and `compiled` SM3 bytecode across ABI, `def` pool, and body sections.
pub fn compare_canonical(
    original: &[u8],
    compiled: &[u8],
) -> Result<CanonicalReport, ProgramError> {
    let byte_identical = original == compiled;
    let orig_insts = instructions(original)?;
    let comp_insts = instructions(compiled)?;
    let exact_inst = orig_insts.len() == comp_insts.len()
        && original.first_chunk::<4>() == compiled.first_chunk::<4>()
        && orig_insts.iter().zip(&comp_insts).all(|(a, b)| {
            (a.opcode, a.control, a.predicated, &a.tokens)
                == (b.opcode, b.control, b.predicated, &b.tokens)
        });

    let abi_diffs = compare_abi(original, compiled, &orig_insts, &comp_insts);
    let (orig_defs, orig_body_raw) = split_defs_and_body(&orig_insts);
    let (comp_defs, comp_body_raw) = split_defs_and_body(&comp_insts);
    let def_diff = orig_defs != comp_defs;

    let orig_a: Vec<CanonInst> = orig_body_raw
        .iter()
        .map(|i| inline_inst(i, &orig_defs))
        .collect();
    let comp_a: Vec<CanonInst> = comp_body_raw
        .iter()
        .map(|i| inline_inst(i, &comp_defs))
        .collect();
    let level_a_eq = orig_a == comp_a;

    let orig_b = normalize_body(&orig_a);
    let comp_b = normalize_body(&comp_a);
    let (body_diff_count, body_buckets, first_body_diffs) = diff_bodies(&orig_b, &comp_b);

    let verdict = if byte_identical {
        CanonicalVerdict::ByteIdentical
    } else if exact_inst {
        CanonicalVerdict::InstructionIdentical
    } else if !abi_diffs.is_empty() {
        CanonicalVerdict::AbiDiff
    } else if level_a_eq {
        CanonicalVerdict::DefLayoutOnly
    } else if body_diff_count == 0 {
        CanonicalVerdict::CanonicalEquivalent
    } else {
        CanonicalVerdict::BodyDiffers
    };

    let original_body_len = orig_b.len();
    let compiled_body_len = comp_b.len();
    let instr_delta = isize::try_from(compiled_body_len)
        .unwrap_or(isize::MAX)
        .saturating_sub(isize::try_from(original_body_len).unwrap_or(isize::MAX));

    Ok(CanonicalReport {
        verdict,
        original_body_len,
        compiled_body_len,
        instr_delta,
        abi_diffs,
        def_diff,
        body_diff_count,
        body_buckets,
        first_body_diffs,
    })
}

fn compare_abi(
    original: &[u8],
    compiled: &[u8],
    orig_insts: &[Instruction],
    comp_insts: &[Instruction],
) -> Vec<String> {
    let mut diffs = Vec::new();
    let v_orig = original.first_chunk::<4>().copied().map(u32::from_le_bytes);
    let v_comp = compiled.first_chunk::<4>().copied().map(u32::from_le_bytes);
    if v_orig != v_comp {
        diffs.push(format!(
            "version mismatch: compiled {:#010x} vs original {:#010x}",
            v_comp.unwrap_or(0),
            v_orig.unwrap_or(0)
        ));
    }
    let orig_dcls = collect_dcls(orig_insts);
    let comp_dcls = collect_dcls(comp_insts);
    for d in &orig_dcls {
        if !comp_dcls.contains(d) {
            diffs.push(format!(
                "missing dcl kind={} reg={} usage={:#010x}",
                d.kind, d.number, d.usage_token
            ));
        }
    }
    for d in &comp_dcls {
        if !orig_dcls.contains(d) {
            diffs.push(format!(
                "extra dcl kind={} reg={} usage={:#010x}",
                d.kind, d.number, d.usage_token
            ));
        }
    }
    diffs
}

fn collect_dcls(insts: &[Instruction]) -> Vec<CanonDcl> {
    let mut out: Vec<CanonDcl> = insts
        .iter()
        .filter(|i| i.opcode == opcode::DCL && i.tokens.len() >= 2)
        .map(|i| {
            let reg = register_of(i.tokens[1]);
            CanonDcl {
                kind: reg.kind,
                number: reg.number,
                usage_token: i.tokens[0],
                dest_token: i.tokens[1],
            }
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

fn split_defs_and_body(insts: &[Instruction]) -> (BTreeMap<Register, [u32; 4]>, Vec<&Instruction>) {
    let mut defs = BTreeMap::new();
    let mut body = Vec::new();
    for inst in insts {
        match inst.opcode {
            opcode::NOP | opcode::DCL => {}
            opcode::DEF | opcode::DEFI | opcode::DEFB => {
                if inst.tokens.len() >= 5 {
                    let reg = register_of(inst.tokens[0]);
                    let mut vals = [
                        inst.tokens[1],
                        inst.tokens[2],
                        inst.tokens[3],
                        inst.tokens[4],
                    ];
                    if inst.opcode == opcode::DEF {
                        for v in &mut vals {
                            *v = canon_f32_bits(*v);
                        }
                    }
                    defs.insert(reg, vals);
                }
            }
            _ => body.push(inst),
        }
    }
    (defs, body)
}

const fn canon_f32_bits(bits: u32) -> u32 {
    if bits == 0x8000_0000 { 0 } else { bits }
}

fn inline_inst(inst: &Instruction, defs: &BTreeMap<Register, [u32; 4]>) -> CanonInst {
    let has_dst = has_destination(inst.opcode);
    let params = inst.params();
    let mut operands = Vec::with_capacity(params.len());
    for (idx, param) in params.iter().enumerate() {
        let is_dst = has_dst && idx == 0;
        let can_inline = !is_dst
            && param.relative.is_none()
            && matches!(
                param.register.kind,
                register_type::CONST | register_type::CONSTINT | register_type::CONSTBOOL
            );
        if can_inline && let Some(vals) = defs.get(&param.register) {
            operands.push(inline_const_param(*param, *vals));
        } else {
            operands.push(CanonOperand::Reg {
                token: param.token,
                relative: param.relative,
            });
        }
    }
    CanonInst {
        opcode: inst.opcode,
        control: inst.control,
        predicated: inst.predicated,
        operands,
    }
}

fn inline_const_param(param: Param, vals: [u32; 4]) -> CanonOperand {
    let swz = param.swizzle();
    let modifier = param.source_modifier();
    let lanes = [0, 1, 2, 3].map(|slot| {
        let raw = vals[swz[slot]];
        match param.register.kind {
            register_type::CONST => apply_f32_mod(raw, modifier),
            register_type::CONSTINT => apply_i32_mod(raw, modifier),
            register_type::CONSTBOOL if modifier == 13 => u32::from(raw == 0),
            _ => raw,
        }
    });
    CanonOperand::InlineConst {
        kind: param.register.kind,
        lanes,
        relative: None,
    }
}

fn apply_f32_mod(bits: u32, modifier: u32) -> u32 {
    let v = f32::from_bits(bits);
    let modified = match modifier {
        1 => -v,
        11 => v.abs(),
        12 => -v.abs(),
        _ => v,
    };
    canon_f32_bits(modified.to_bits())
}

fn apply_i32_mod(bits: u32, modifier: u32) -> u32 {
    let v = i32::from_le_bytes(bits.to_le_bytes());
    let modified = match modifier {
        1 => v.wrapping_neg(),
        11 => v.wrapping_abs(),
        12 => v.wrapping_abs().wrapping_neg(),
        _ => v,
    };
    u32::from_le_bytes(modified.to_le_bytes())
}

/// Normalizes commutative operands and alpha-renames `TEMP` registers (`r#`) in first-write order.
fn normalize_body(body: &[CanonInst]) -> Vec<CanonInst> {
    let mut temp_map: HashMap<u32, u32> = HashMap::new();
    let mut next_temp: u32 = 0;
    body.iter()
        .map(|inst| {
            let mut out = inst.clone();
            let has_dst = has_destination(out.opcode);
            for (idx, op) in out.operands.iter_mut().enumerate() {
                if let CanonOperand::Reg { token, relative } = op {
                    let is_dst = has_dst && idx == 0;
                    *token = rename_temp_token(*token, is_dst, &mut temp_map, &mut next_temp);
                    if let Some(rel) = relative {
                        *rel = rename_temp_token(*rel, false, &mut temp_map, &mut next_temp);
                    }
                }
            }
            canonicalize_commutative(&mut out);
            out
        })
        .collect()
}

fn rename_temp_token(token: u32, is_dst: bool, map: &mut HashMap<u32, u32>, next: &mut u32) -> u32 {
    let reg = register_of(token);
    if reg.kind != register_type::TEMP {
        return token;
    }
    let mapped = if let Some(&id) = map.get(&reg.number) {
        id
    } else if is_dst {
        let id = *next;
        *next += 1;
        map.insert(reg.number, id);
        id
    } else {
        reg.number
    };
    (token & !0x7ff) | (mapped & 0x7ff)
}

fn canonicalize_commutative(inst: &mut CanonInst) {
    match inst.opcode {
        opcode::ADD
        | opcode::MUL
        | opcode::MIN
        | opcode::MAX
        | opcode::DP3
        | opcode::DP4
        | opcode::MAD
        | opcode::DP2ADD
            if inst.operands.len() >= 3 && inst.operands[1] > inst.operands[2] =>
        {
            inst.operands.swap(1, 2);
        }
        opcode::IFC | opcode::BREAKC
            if inst.operands.len() >= 2 && inst.operands[0] > inst.operands[1] =>
        {
            inst.operands.swap(0, 1);
            inst.control = flip_comparison(inst.control);
        }
        opcode::SETP if inst.operands.len() >= 3 && inst.operands[1] > inst.operands[2] => {
            inst.operands.swap(1, 2);
            inst.control = flip_comparison(inst.control);
        }
        _ => {}
    }
}

const fn flip_comparison(control: u32) -> u32 {
    let flipped = match control & 7 {
        1 => 4, // >  <-> <
        4 => 1,
        3 => 6, // >= <-> <=
        6 => 3,
        other => other,
    };
    (control & !7) | flipped
}

const fn has_destination(op: u16) -> bool {
    !matches!(
        op,
        opcode::NOP
            | opcode::DCL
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
    )
}

#[derive(Clone, Copy)]
enum DiffStep {
    Match,
    Replace(usize, usize),
    Delete(usize),
    Insert(usize),
}

fn diff_bodies(
    orig: &[CanonInst],
    comp: &[CanonInst],
) -> (usize, BTreeMap<String, usize>, Vec<String>) {
    let cols = comp.len() + 1;
    let dp = compute_dp_table(orig, comp, cols);
    let steps = backtrack_diff(orig, comp, &dp, cols);
    summarize_diff_steps(orig, comp, &steps)
}

fn compute_dp_table(orig: &[CanonInst], comp: &[CanonInst], cols: usize) -> Vec<usize> {
    let orig_len = orig.len();
    let comp_len = comp.len();
    let mut dp = vec![0usize; (orig_len + 1) * cols];
    for row in 1..=orig_len {
        dp[row * cols] = row;
    }
    for (col, cell) in dp.iter_mut().enumerate().take(comp_len + 1).skip(1) {
        *cell = col;
    }
    for row in 1..=orig_len {
        for col in 1..=comp_len {
            dp[row * cols + col] = if orig[row - 1] == comp[col - 1] {
                dp[(row - 1) * cols + (col - 1)]
            } else {
                let del = dp[(row - 1) * cols + col] + 1;
                let ins = dp[row * cols + (col - 1)] + 1;
                let sub = dp[(row - 1) * cols + (col - 1)] + 1;
                del.min(ins).min(sub)
            };
        }
    }
    dp
}

fn backtrack_diff(
    orig: &[CanonInst],
    comp: &[CanonInst],
    dp: &[usize],
    cols: usize,
) -> Vec<DiffStep> {
    let mut steps = Vec::new();
    let (mut row, mut col) = (orig.len(), comp.len());
    while row > 0 || col > 0 {
        if row > 0 && col > 0 && orig[row - 1] == comp[col - 1] {
            steps.push(DiffStep::Match);
            row -= 1;
            col -= 1;
        } else if row > 0
            && col > 0
            && dp[row * cols + col] == dp[(row - 1) * cols + (col - 1)] + 1
            && (orig[row - 1].opcode == comp[col - 1].opcode
                || (dp[(row - 1) * cols + col] >= dp[(row - 1) * cols + (col - 1)]
                    && dp[row * cols + (col - 1)] >= dp[(row - 1) * cols + (col - 1)]))
        {
            steps.push(DiffStep::Replace(row - 1, col - 1));
            row -= 1;
            col -= 1;
        } else if row > 0 && dp[row * cols + col] == dp[(row - 1) * cols + col] + 1 {
            steps.push(DiffStep::Delete(row - 1));
            row -= 1;
        } else {
            steps.push(DiffStep::Insert(col - 1));
            col -= 1;
        }
    }
    steps.reverse();
    steps
}

fn summarize_diff_steps(
    orig: &[CanonInst],
    comp: &[CanonInst],
    steps: &[DiffStep],
) -> (usize, BTreeMap<String, usize>, Vec<String>) {
    let mut count = 0usize;
    let mut buckets: BTreeMap<String, usize> = BTreeMap::new();
    let mut samples = Vec::new();
    for &step in steps {
        let (class, detail) = match step {
            DiffStep::Match => continue,
            DiffStep::Replace(oi, ci) => {
                let left = &orig[oi];
                let right = &comp[ci];
                let cls = if left.opcode != right.opcode {
                    format!(
                        "{} where the original has {}",
                        name(right.opcode),
                        name(left.opcode)
                    )
                } else if left.control != right.control {
                    format!("the control of {}", name(left.opcode))
                } else if left.predicated != right.predicated {
                    format!("the predicate of {}", name(left.opcode))
                } else {
                    format!("the operands of {}", name(left.opcode))
                };
                (cls.clone(), format!("orig[{oi}] vs comp[{ci}]: {cls}"))
            }
            DiffStep::Delete(oi) => {
                let cls = format!("missing {}", name(orig[oi].opcode));
                (cls.clone(), format!("orig[{oi}]: {cls}"))
            }
            DiffStep::Insert(ci) => {
                let cls = format!("extra {}", name(comp[ci].opcode));
                (cls.clone(), format!("comp[{ci}]: {cls}"))
            }
        };
        count += 1;
        *buckets.entry(class).or_default() += 1;
        if samples.len() < 5 {
            samples.push(detail);
        }
    }
    (count, buckets, samples)
}
