//! Tests for `BindingMode::ByCtabName` constant, sampler, bool, int, and input alignment.

use super::{
    MASK_XYZW, SWZ_XXXX, SWZ_XYZW, dcl_ps_input, dcl_sampler_2d, def_c, encode_words, inst,
    reg_token,
};
use ddon_schema::shader_package::sm3::eval::{
    BindingMode, SemanticResult, verify_equivalence_with_mode,
};
use rstest::rstest;

struct CtabSpec<'a> {
    name: &'a str,
    register_set: u16,
    index: u16,
    count: u16,
}

fn ctab_comment_words(version: u32, specs: &[CtabSpec<'_>]) -> Vec<u32> {
    let mut table = vec![0u8; 28 + specs.len() * 20];
    table[0..4].copy_from_slice(&28u32.to_le_bytes());
    table[8..12].copy_from_slice(&version.to_le_bytes());
    table[12..16].copy_from_slice(&u32::try_from(specs.len()).unwrap_or(u32::MAX).to_le_bytes());
    table[16..20].copy_from_slice(&28u32.to_le_bytes());

    let creator_off = u32::try_from(table.len()).unwrap_or(u32::MAX);
    table.extend_from_slice(b"mock\0");
    table[4..8].copy_from_slice(&creator_off.to_le_bytes());

    let target_off = u32::try_from(table.len()).unwrap_or(u32::MAX);
    table.extend_from_slice(b"ps_3_0\0");
    table[24..28].copy_from_slice(&target_off.to_le_bytes());

    for (idx, spec) in specs.iter().enumerate() {
        let info_off = 28 + idx * 20;
        let name_off = u32::try_from(table.len()).unwrap_or(u32::MAX);
        table.extend_from_slice(spec.name.as_bytes());
        table.push(0);
        while !table.len().is_multiple_of(4) {
            table.push(0);
        }
        let type_off = u32::try_from(table.len()).unwrap_or(u32::MAX);
        // D3DXSHADER_TYPEINFO: vector/float4 or sampler placeholder (12 bytes).
        table.extend_from_slice(&1u16.to_le_bytes());
        table.extend_from_slice(&3u16.to_le_bytes());
        table.extend_from_slice(&1u16.to_le_bytes());
        table.extend_from_slice(&4u16.to_le_bytes());
        table.extend_from_slice(&1u16.to_le_bytes());
        table.extend_from_slice(&0u16.to_le_bytes());

        table[info_off..info_off + 4].copy_from_slice(&name_off.to_le_bytes());
        table[info_off + 4..info_off + 6].copy_from_slice(&spec.register_set.to_le_bytes());
        table[info_off + 6..info_off + 8].copy_from_slice(&spec.index.to_le_bytes());
        table[info_off + 8..info_off + 10].copy_from_slice(&spec.count.to_le_bytes());
        table[info_off + 12..info_off + 16].copy_from_slice(&type_off.to_le_bytes());
    }
    while !table.len().is_multiple_of(4) {
        table.push(0);
    }

    let body_dwords = 1 + table.len() / 4;
    let mut words = Vec::with_capacity(1 + body_dwords);
    words.push(0xfffe | (u32::try_from(body_dwords).unwrap_or(0) << 16));
    words.push(u32::from_le_bytes(*b"CTAB"));
    for chunk in table.as_chunks::<4>().0 {
        words.push(u32::from_le_bytes(*chunk));
    }
    words
}

fn dcl_vs_input(reg: u32, usage: u32, idx: u32) -> [u32; 3] {
    [
        inst(31, 2, 0, false),
        0x8000_0000 | (usage & 0x1f) | ((idx & 0xf) << 16),
        reg_token(1, reg, MASK_XYZW, 0),
    ]
}

#[test]
fn eval_ctab_align_handles_swapped_float_constants_and_def_precedence() {
    let build_ps = |scale_reg: u32, bias_reg: u32, def_reg: u32| {
        let mut w = vec![0xffff_0300];
        w.extend_from_slice(&ctab_comment_words(
            0xffff_0300,
            &[
                CtabSpec {
                    name: "g_Scale",
                    register_set: 2,
                    index: u16::try_from(scale_reg).expect("u16"),
                    count: 1,
                },
                CtabSpec {
                    name: "g_Bias",
                    register_set: 2,
                    index: u16::try_from(bias_reg).expect("u16"),
                    count: 1,
                },
            ],
        ));
        w.extend_from_slice(&dcl_ps_input(0, 5, 0));
        w.extend_from_slice(&def_c(def_reg, [0.25, 0.25, 0.25, 0.25]));
        w.extend_from_slice(&[
            inst(4, 4, 0, false), // mad r0, v0, c[scale], c[bias]
            reg_token(0, 0, MASK_XYZW, 0),
            reg_token(1, 0, SWZ_XYZW, 0),
            reg_token(2, scale_reg, SWZ_XYZW, 0),
            reg_token(2, bias_reg, SWZ_XYZW, 0),
            inst(2, 3, 0, false), // add oC0, r0, c[def]
            reg_token(8, 0, MASK_XYZW, 0),
            reg_token(0, 0, SWZ_XYZW, 0),
            reg_token(2, def_reg, SWZ_XYZW, 0),
            0x0000_ffff,
        ]);
        encode_words(&w)
    };

    let orig = build_ps(0, 1, 2);
    let comp = build_ps(1, 0, 3);
    assert!(matches!(
        verify_equivalence_with_mode(&orig, &comp, BindingMode::ExactRegister).expect("exact"),
        SemanticResult::Diverged { .. }
    ));
    assert!(matches!(
        verify_equivalence_with_mode(&orig, &comp, BindingMode::ByCtabName).expect("ctab"),
        SemanticResult::Equivalent { cases_run: 16, .. }
    ));
}

#[test]
fn eval_ctab_align_handles_swapped_samplers_and_bools() {
    let build_ps = |samp_a: u32, samp_b: u32, bool_reg: u32| {
        let mut w = vec![0xffff_0300];
        w.extend_from_slice(&ctab_comment_words(
            0xffff_0300,
            &[
                CtabSpec {
                    name: "sDiffuse",
                    register_set: 3,
                    index: u16::try_from(samp_a).expect("u16"),
                    count: 1,
                },
                CtabSpec {
                    name: "sNormal",
                    register_set: 3,
                    index: u16::try_from(samp_b).expect("u16"),
                    count: 1,
                },
                CtabSpec {
                    name: "bUseNormal",
                    register_set: 0,
                    index: u16::try_from(bool_reg).expect("u16"),
                    count: 1,
                },
            ],
        ));
        w.extend_from_slice(&dcl_ps_input(0, 5, 0));
        w.extend_from_slice(&dcl_sampler_2d(samp_a));
        w.extend_from_slice(&dcl_sampler_2d(samp_b));
        w.extend_from_slice(&[
            inst(66, 3, 0, false), // texld r0, v0, s[samp_a]
            reg_token(0, 0, MASK_XYZW, 0),
            reg_token(1, 0, SWZ_XYZW, 0),
            reg_token(10, samp_a, SWZ_XYZW, 0),
            inst(40, 1, 0, false), // if b[bool_reg]
            reg_token(14, bool_reg, SWZ_XXXX, 0),
            inst(66, 3, 0, false), // texld r1, v0, s[samp_b]
            reg_token(0, 1, MASK_XYZW, 0),
            reg_token(1, 0, SWZ_XYZW, 0),
            reg_token(10, samp_b, SWZ_XYZW, 0),
            inst(2, 3, 0, false), // add r0, r0, r1
            reg_token(0, 0, MASK_XYZW, 0),
            reg_token(0, 0, SWZ_XYZW, 0),
            reg_token(0, 1, SWZ_XYZW, 0),
            inst(43, 0, 0, false), // endif
            inst(1, 2, 0, false),  // mov oC0, r0
            reg_token(8, 0, MASK_XYZW, 0),
            reg_token(0, 0, SWZ_XYZW, 0),
            0x0000_ffff,
        ]);
        encode_words(&w)
    };

    let orig = build_ps(0, 1, 0);
    let swapped = build_ps(1, 0, 2);
    assert!(matches!(
        verify_equivalence_with_mode(&orig, &swapped, BindingMode::ExactRegister).expect("exact"),
        SemanticResult::Diverged { .. }
    ));
    assert!(matches!(
        verify_equivalence_with_mode(&orig, &swapped, BindingMode::ByCtabName).expect("ctab"),
        SemanticResult::Equivalent { cases_run: 16, .. }
    ));
}

#[test]
fn eval_ctab_align_handles_swapped_vs_inputs_and_catches_mismatched_usage() {
    let build_vs = |pos_reg: u32, uv_reg: u32, uv_usage: u32, swap_math: bool| {
        let mut w = vec![0xfffe_0300];
        w.extend_from_slice(&dcl_vs_input(pos_reg, 0, 0));
        w.extend_from_slice(&dcl_vs_input(uv_reg, uv_usage, 0));
        let (first, second) = if swap_math {
            (uv_reg, pos_reg)
        } else {
            (pos_reg, uv_reg)
        };
        w.extend_from_slice(&[
            inst(2, 3, 0, false), // add o0, v[first], v[second]
            reg_token(6, 0, MASK_XYZW, 0),
            reg_token(1, first, SWZ_XYZW, 0),
            reg_token(1, second, SWZ_XYZW, 0),
            inst(1, 2, 0, false), // mov o1, v[uv_reg]
            reg_token(6, 1, MASK_XYZW, 0),
            reg_token(1, uv_reg, SWZ_XYZW, 0),
            0x0000_ffff,
        ]);
        encode_words(&w)
    };

    let orig = build_vs(0, 1, 5, false);
    let swapped_ok = build_vs(1, 0, 5, false);
    assert!(matches!(
        verify_equivalence_with_mode(&orig, &swapped_ok, BindingMode::ExactRegister)
            .expect("exact"),
        SemanticResult::Diverged { .. }
    ));
    assert!(matches!(
        verify_equivalence_with_mode(&orig, &swapped_ok, BindingMode::ByCtabName).expect("ctab"),
        SemanticResult::Equivalent { cases_run: 16, .. }
    ));

    // Wrong math on o1 (outputs position instead of texcoord): still diverges.
    let mut bad_math_words = vec![0xfffe_0300];
    bad_math_words.extend_from_slice(&dcl_vs_input(1, 0, 0));
    bad_math_words.extend_from_slice(&dcl_vs_input(0, 5, 0));
    bad_math_words.extend_from_slice(&[
        inst(2, 3, 0, false),
        reg_token(6, 0, MASK_XYZW, 0),
        reg_token(1, 1, SWZ_XYZW, 0),
        reg_token(1, 0, SWZ_XYZW, 0),
        inst(1, 2, 0, false), // o1 reads v1 (position) instead of v0 (texcoord)
        reg_token(6, 1, MASK_XYZW, 0),
        reg_token(1, 1, SWZ_XYZW, 0),
        0x0000_ffff,
    ]);
    assert!(matches!(
        verify_equivalence_with_mode(
            &orig,
            &encode_words(&bad_math_words),
            BindingMode::ByCtabName
        )
        .expect("bad math"),
        SemanticResult::Diverged { .. }
    ));

    // Mismatched usage_token (COLOR0 instead of TEXCOORD0): still diverges.
    let mismatched_usage = build_vs(0, 1, 10, false);
    assert!(matches!(
        verify_equivalence_with_mode(&orig, &mismatched_usage, BindingMode::ByCtabName)
            .expect("mismatched usage"),
        SemanticResult::Diverged { .. }
    ));
}

#[derive(Clone, Copy)]
enum CtabMismatch {
    ConstName,
    SamplerName,
    BoolName,
    IntName,
    TailCount,
}

#[rstest]
#[case::const_name(CtabMismatch::ConstName)]
#[case::sampler_name(CtabMismatch::SamplerName)]
#[case::bool_name(CtabMismatch::BoolName)]
#[case::int_name(CtabMismatch::IntName)]
#[case::tail_count(CtabMismatch::TailCount)]
fn eval_ctab_align_poisons_unmatched_ctab_slots_and_tail_elements(#[case] case: CtabMismatch) {
    let (c_name, s_name, b_name, i_name, c_count) = match case {
        CtabMismatch::ConstName => ("g_WrongColor", "sDiffuse", "bUseTint", "iLoop", 1),
        CtabMismatch::SamplerName => ("g_Color", "sWrongSampler", "bUseTint", "iLoop", 1),
        CtabMismatch::BoolName => ("g_Color", "sDiffuse", "bWrongBool", "iLoop", 1),
        CtabMismatch::IntName => ("g_Color", "sDiffuse", "bUseTint", "iWrongLoop", 1),
        CtabMismatch::TailCount => ("g_Color", "sDiffuse", "bUseTint", "iLoop", 2),
    };
    let spec = |name, register_set, count| CtabSpec {
        name,
        register_set,
        index: 0,
        count,
    };
    let add_r0_c = |reg| {
        [
            inst(2, 3, 0, false),
            reg_token(0, 0, MASK_XYZW, 0),
            reg_token(0, 0, SWZ_XYZW, 0),
            reg_token(2, reg, SWZ_XYZW, 0),
        ]
    };
    let build_ps = |cn, sn, bn, iname, cc| {
        let mut w = vec![0xffff_0300];
        w.extend_from_slice(&ctab_comment_words(
            0xffff_0300,
            &[
                spec(cn, 2, cc),
                spec(sn, 3, 1),
                spec(bn, 0, 1),
                spec(iname, 1, 1),
            ],
        ));
        w.extend_from_slice(&dcl_ps_input(0, 5, 0));
        w.extend_from_slice(&dcl_sampler_2d(0));
        w.extend_from_slice(&[
            inst(66, 3, 0, false),
            reg_token(0, 0, MASK_XYZW, 0),
            reg_token(1, 0, SWZ_XYZW, 0),
            reg_token(10, 0, SWZ_XYZW, 0),
            inst(40, 1, 0, false),
            reg_token(14, 0, SWZ_XXXX, 0),
        ]);
        w.extend_from_slice(&add_r0_c(0));
        w.push(inst(43, 0, 0, false));
        if matches!(case, CtabMismatch::TailCount) {
            w.extend_from_slice(&add_r0_c(1));
        }
        if matches!(case, CtabMismatch::IntName) {
            w.extend_from_slice(&[inst(38, 1, 0, false), reg_token(7, 0, SWZ_XYZW, 0)]);
            w.extend_from_slice(&add_r0_c(0));
            w.push(inst(39, 0, 0, false));
        }
        w.extend_from_slice(&[
            inst(1, 2, 0, false), // mov oC0, r0
            reg_token(8, 0, MASK_XYZW, 0),
            reg_token(0, 0, SWZ_XYZW, 0),
            0x0000_ffff,
        ]);
        encode_words(&w)
    };
    let orig = build_ps("g_Color", "sDiffuse", "bUseTint", "iLoop", 1);
    let comp = build_ps(c_name, s_name, b_name, i_name, c_count);
    assert!(matches!(
        verify_equivalence_with_mode(&orig, &comp, BindingMode::ExactRegister).expect("exact"),
        SemanticResult::Equivalent { .. }
    ));
    assert!(matches!(
        verify_equivalence_with_mode(&orig, &comp, BindingMode::ByCtabName).expect("ctab"),
        SemanticResult::Diverged { .. }
    ));
}
