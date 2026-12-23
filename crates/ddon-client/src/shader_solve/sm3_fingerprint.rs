//! SM3 bytecode and `CTAB` fingerprinting for narrowing `encode_targets` and per-sampler
//! `texture_crc` candidate orders.

use crate::shader_package::program::{self, Stage};
use crate::shader_package::sm3::{self, Instruction, Param, opcode, register_type};
use crate::shader_package::{Package, Program};
use rustc_hash::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};

/// Prioritized `encode_targets` guesses when a pixel shader contains HDR/gamma encode tail ops.
const HDR_ENCODE_ORDER: [u32; 4] = [0x6, 0x5, 0x7, 0x0];
/// Prioritized `encode_targets` guesses when no HDR/gamma encode tail op is detected.
const RAW_ENCODE_ORDER: [u32; 4] = [0x0, 0x6, 0x5, 0x7];
/// Most common PC `texture_crc` values ordered before rarer decode modes.
const COMMON_TEX_CRCS: [u32; 2] = [0x00, 0x80];
/// Linear decode modes observed in `PC_DECODE_MODES` (excluding `0x80` sRGB bit).
const LINEAR_DECODE_CRCS: [u32; 12] = [
    0x00, 0x05, 0x01, 0x03, 0x08, 0x09, 0x0a, 0x0f, 0x14, 0x15, 0x16, 0x18,
];

bitflags::bitflags! {
    /// Structural predicates extracted from a compiled SM3 program.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub(super) struct ProgramFlags: u8 {
        const TEXKILL = 1 << 0;
        const VFACE = 1 << 1;
        const VPOS = 1 << 2;
        const HDR_ENCODE_HINT = 1 << 3;
        const VS_TEXLDL = 1 << 4;
    }
}

/// Structural predicates, `CTAB` names, and texture decode hints extracted from an SM3 program.
#[derive(Clone, Debug, Default)]
pub(super) struct ProgramFingerprint {
    pub(super) flags: ProgramFlags,
    pub(super) ctab_names: BTreeSet<String>,
    pub(super) tex_hints_by_name: BTreeMap<String, TexDecodeHint>,
}

/// Texture decode hint inferred from SM3 instructions consuming a `texld` destination register.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum TexDecodeHint {
    #[default]
    Unknown,
    SrgbSquare,
    Depth24,
    NormalUnpack,
}

/// Precomputed SM3 fingerprints for every vertex and pixel program in a [`Package`].
pub(super) struct PackageFingerprints {
    pub(super) vertex: Vec<ProgramFingerprint>,
    pub(super) pixel: Vec<ProgramFingerprint>,
}

pub(super) fn fingerprint_package(package: &Package) -> PackageFingerprints {
    let vertex = package
        .vertex
        .iter()
        .map(|p| fingerprint_program(p, Stage::Vertex))
        .collect();
    let pixel = package
        .pixel
        .iter()
        .map(|p| fingerprint_program(p, Stage::Pixel))
        .collect();
    PackageFingerprints { vertex, pixel }
}

/// Returns a prioritized order of the 16 PC 2.3 `encode_targets` values (`0..16`).
pub(super) fn encode_targets_order(ps_fp: Option<&ProgramFingerprint>, desc: u32) -> Vec<u32> {
    let mut out = Vec::with_capacity(16);
    let primary = if ps_fp.is_some_and(|fp| fp.flags.contains(ProgramFlags::HDR_ENCODE_HINT)) {
        HDR_ENCODE_ORDER
    } else if (desc >> 8) & 1 != 0 {
        [0x0, 0x5, 0x6, 0x7]
    } else {
        RAW_ENCODE_ORDER
    };
    out.extend_from_slice(&primary);
    for et in 0..16u32 {
        if !out.contains(&et) {
            out.push(et);
        }
    }
    out
}

/// Precomputed `texture_crc` candidate orders for every `(TexDecodeHint, tight_only)` pair.
pub(super) struct TexCrcOrders {
    srgb_tight: Vec<u32>,
    srgb_full: Vec<u32>,
    depth_tight: Vec<u32>,
    depth_full: Vec<u32>,
    normal_tight: Vec<u32>,
    normal_full: Vec<u32>,
    unknown_tight: Vec<u32>,
    unknown_full: Vec<u32>,
}

impl TexCrcOrders {
    /// Builds all eight prioritized `texture_crc` slices once from `all_tex_values`.
    pub(super) fn build(all_tex_values: &[u32]) -> Self {
        Self {
            srgb_tight: build_tex_crc_order(TexDecodeHint::SrgbSquare, all_tex_values, true),
            srgb_full: build_tex_crc_order(TexDecodeHint::SrgbSquare, all_tex_values, false),
            depth_tight: build_tex_crc_order(TexDecodeHint::Depth24, all_tex_values, true),
            depth_full: build_tex_crc_order(TexDecodeHint::Depth24, all_tex_values, false),
            normal_tight: build_tex_crc_order(TexDecodeHint::NormalUnpack, all_tex_values, true),
            normal_full: build_tex_crc_order(TexDecodeHint::NormalUnpack, all_tex_values, false),
            unknown_tight: build_tex_crc_order(TexDecodeHint::Unknown, all_tex_values, true),
            unknown_full: build_tex_crc_order(TexDecodeHint::Unknown, all_tex_values, false),
        }
    }

    /// Returns the precomputed `texture_crc` slice for `(hint, tight_only)` without allocating.
    #[inline]
    pub(super) fn get(&self, hint: TexDecodeHint, tight_only: bool) -> &[u32] {
        match (hint, tight_only) {
            (TexDecodeHint::SrgbSquare, true) => &self.srgb_tight,
            (TexDecodeHint::SrgbSquare, false) => &self.srgb_full,
            (TexDecodeHint::Depth24, true) => &self.depth_tight,
            (TexDecodeHint::Depth24, false) => &self.depth_full,
            (TexDecodeHint::NormalUnpack, true) => &self.normal_tight,
            (TexDecodeHint::NormalUnpack, false) => &self.normal_full,
            (TexDecodeHint::Unknown, true) => &self.unknown_tight,
            (TexDecodeHint::Unknown, false) => &self.unknown_full,
        }
    }
}

fn build_tex_crc_order(hint: TexDecodeHint, all_tex_values: &[u32], tight_only: bool) -> Vec<u32> {
    let available: std::collections::BTreeSet<u32> = all_tex_values.iter().copied().collect();
    let mut seen: std::collections::BTreeSet<u32> = std::collections::BTreeSet::new();
    let mut out = Vec::with_capacity(all_tex_values.len());
    let mut push_if = |val: u32| {
        if available.contains(&val) && seen.insert(val) {
            out.push(val);
        }
    };
    match hint {
        TexDecodeHint::SrgbSquare => {
            push_if(0x80);
            push_if(0x00);
        }
        TexDecodeHint::Depth24 => {
            push_if(0x0a);
            push_if(0x00);
        }
        TexDecodeHint::NormalUnpack => {
            for v in LINEAR_DECODE_CRCS {
                push_if(v);
            }
        }
        TexDecodeHint::Unknown => {
            for v in COMMON_TEX_CRCS {
                push_if(v);
            }
        }
    }
    if tight_only {
        out.truncate(match hint {
            TexDecodeHint::SrgbSquare | TexDecodeHint::Depth24 | TexDecodeHint::Unknown => 2,
            TexDecodeHint::NormalUnpack => 4,
        });
        return out;
    }
    for &v in all_tex_values {
        push_if(v);
    }
    out
}

fn fingerprint_program(program: &Program, stage: Stage) -> ProgramFingerprint {
    let mut fp = ProgramFingerprint::default();
    let Ok(stream) = program::read_token_stream(&program.code) else {
        return fp;
    };
    if let Some(ctab) = &stream.constants {
        for c in &ctab.constants {
            let trimmed = c.name.split('+').next().unwrap_or(&c.name);
            fp.ctab_names.insert(trimmed.to_owned());
            if let Some((_, tex_name)) = trimmed.split_once("__") {
                fp.ctab_names.insert(tex_name.to_owned());
            }
        }
    }
    let sampler_to_tex = extract_sampler_tex_names(&stream);
    let Ok(insts) = sm3::instructions(&program.code) else {
        return fp;
    };

    let mut temp_to_sampler: FxHashMap<u32, u32> = FxHashMap::default();
    let mut rsq_or_rcp_near_end = false;
    let total = insts.len();
    for (idx, inst) in insts.iter().enumerate() {
        scan_instruction_flags(inst, stage, &mut fp);
        if stage == Stage::Pixel
            && idx + 16 >= total
            && matches!(inst.opcode, opcode::RSQ | opcode::RCP)
        {
            rsq_or_rcp_near_end = true;
        }
        if inst.opcode == opcode::TEXLD {
            record_texld_temp(inst, &mut temp_to_sampler);
        } else {
            inspect_tex_consumer(inst, &temp_to_sampler, &sampler_to_tex, &mut fp);
        }
    }
    fp.flags
        .set(ProgramFlags::HDR_ENCODE_HINT, rsq_or_rcp_near_end);
    fp
}

fn scan_instruction_flags(inst: &Instruction, stage: Stage, fp: &mut ProgramFingerprint) {
    match inst.opcode {
        opcode::TEXKILL => fp.flags.insert(ProgramFlags::TEXKILL),
        opcode::TEXLDL if stage == Stage::Vertex => fp.flags.insert(ProgramFlags::VS_TEXLDL),
        _ => {}
    }
    if stage != Stage::Pixel {
        return;
    }
    for &tok in &inst.tokens {
        let reg = Param::read(tok, None).register;
        if reg.kind == register_type::MISCTYPE {
            if reg.number == 0 {
                fp.flags.insert(ProgramFlags::VPOS);
            } else if reg.number == 1 {
                fp.flags.insert(ProgramFlags::VFACE);
            }
        }
    }
}

fn extract_sampler_tex_names(stream: &program::TokenStream) -> FxHashMap<u32, String> {
    let mut map = FxHashMap::default();
    let Some(ctab) = &stream.constants else {
        return map;
    };
    for c in &ctab.constants {
        if c.register_set != program::RegisterSet::Sampler {
            continue;
        }
        let trimmed = c.name.split('+').next().unwrap_or(&c.name);
        if let Some((_, tex_name)) = trimmed.split_once("__") {
            map.insert(u32::from(c.index), tex_name.to_owned());
        }
    }
    map
}

fn record_texld_temp(inst: &Instruction, temp_to_sampler: &mut FxHashMap<u32, u32>) {
    let (Some(&dst_tok), Some(&samp_tok)) = (inst.tokens.first(), inst.tokens.get(2)) else {
        return;
    };
    let dst = Param::read(dst_tok, None).register;
    let samp = Param::read(samp_tok, None).register;
    if dst.kind == register_type::TEMP && samp.kind == register_type::SAMPLER {
        temp_to_sampler.insert(dst.number, samp.number);
    }
}

fn inspect_tex_consumer(
    inst: &Instruction,
    temp_to_sampler: &FxHashMap<u32, u32>,
    sampler_to_tex: &FxHashMap<u32, String>,
    fp: &mut ProgramFingerprint,
) {
    if inst.tokens.len() < 3 {
        return;
    }
    let s0 = Param::read(inst.tokens[1], None).register;
    let s1 = Param::read(inst.tokens[2], None).register;
    if inst.opcode == opcode::MUL
        && s0.kind == register_type::TEMP
        && s1 == s0
        && let Some(&samp) = temp_to_sampler.get(&s0.number)
        && let Some(tex) = sampler_to_tex.get(&samp)
    {
        fp.tex_hints_by_name
            .entry(tex.clone())
            .or_insert(TexDecodeHint::SrgbSquare);
        return;
    }
    if inst.opcode == opcode::DP3
        && s0.kind == register_type::TEMP
        && let Some(&samp) = temp_to_sampler.get(&s0.number)
        && let Some(tex) = sampler_to_tex.get(&samp)
    {
        fp.tex_hints_by_name
            .entry(tex.clone())
            .or_insert(TexDecodeHint::Depth24);
        return;
    }
    if inst.opcode == opcode::MAD
        && s0.kind == register_type::TEMP
        && let Some(&samp) = temp_to_sampler.get(&s0.number)
        && let Some(tex) = sampler_to_tex.get(&samp)
    {
        fp.tex_hints_by_name
            .entry(tex.clone())
            .or_insert(TexDecodeHint::NormalUnpack);
    }
}
