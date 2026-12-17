//! Unit tests for SM3 verification layers: `sm3::compare`, `sm3::canonical` (L3), and
//! `sm3::eval` (L2 pure-Rust 2x2-quad differential evaluator).

use ddon_schema::shader_package::sm3::canonical::{CanonicalVerdict, compare_canonical};
use ddon_schema::shader_package::sm3::eval::{
    BindingMode, SemanticResult, verify_equivalence, verify_equivalence_with_mode,
};
use ddon_schema::shader_package::sm3::{Comparison, compare};
use rstest::rstest;

fn encode_words(words: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(words.len() * 4);
    for w in words {
        out.extend_from_slice(&w.to_le_bytes());
    }
    out
}

const fn inst(opcode: u16, len: u32, control: u32, predicated: bool) -> u32 {
    (opcode as u32)
        | ((control & 0xff) << 16)
        | ((len & 0xf) << 24)
        | if predicated { 0x1000_0000 } else { 0 }
}

const fn reg_token(kind: u32, number: u32, swizzle_or_mask: u32, modifier: u32) -> u32 {
    0x8000_0000
        | (number & 0x7ff)
        | ((kind & 7) << 28)
        | ((kind & 0x18) << 8)
        | ((swizzle_or_mask & 0xff) << 16)
        | ((modifier & 0xf) << 24)
}

const SWZ_XYZW: u32 = 0xe4;
const SWZ_XXXX: u32 = 0x00;
const SWZ_YYYY: u32 = 0x55;
const SWZ_WWWW: u32 = 0xff;
const MASK_XYZW: u32 = 0x0f;
const MASK_X: u32 = 0x01;
const MASK_XY: u32 = 0x03;
const MASK_XYZ: u32 = 0x07;

fn dcl_ps_input(reg: u32, usage: u32, idx: u32) -> [u32; 3] {
    [
        inst(31, 2, 0, false),
        0x8000_0000 | (usage & 0x1f) | ((idx & 0xf) << 16),
        reg_token(1, reg, MASK_XYZW, 0),
    ]
}

fn dcl_sampler_2d(reg: u32) -> [u32; 3] {
    [
        inst(31, 2, 0, false),
        0x8000_0000 | (2 << 27),
        reg_token(10, reg, MASK_XYZW, 0),
    ]
}

fn def_c(reg: u32, vals: [f32; 4]) -> [u32; 6] {
    [
        inst(81, 5, 0, false),
        reg_token(2, reg, MASK_XYZW, 0),
        vals[0].to_bits(),
        vals[1].to_bits(),
        vals[2].to_bits(),
        vals[3].to_bits(),
    ]
}

#[test]
fn compare_detects_predicated_difference() {
    let base = encode_words(&[
        0xffff_0300,
        inst(1, 2, 0, false),
        reg_token(8, 0, MASK_XYZW, 0),
        reg_token(1, 0, SWZ_XYZW, 0),
        0x0000_ffff,
    ]);
    let pred = encode_words(&[
        0xffff_0300,
        inst(1, 3, 0, true),
        reg_token(8, 0, MASK_XYZW, 0),
        reg_token(19, 0, SWZ_XYZW, 0),
        reg_token(1, 0, SWZ_XYZW, 0),
        0x0000_ffff,
    ]);
    assert!(matches!(
        compare(&base, &pred).expect("compare"),
        Comparison::Differs { instruction: 0, .. }
    ));
}

#[test]
fn canonical_distinguishes_abi_def_only_canonical_and_unmasked_body_diffs() {
    let mut orig = vec![0xffff_0300];
    orig.extend_from_slice(&dcl_ps_input(0, 5, 0));
    orig.extend_from_slice(&def_c(0, [1.0, 2.0, 0.0, 0.0]));
    orig.extend_from_slice(&[
        inst(2, 3, 0, false), // add r3, v0, c0.x
        reg_token(0, 3, MASK_XYZW, 0),
        reg_token(1, 0, SWZ_XYZW, 0),
        reg_token(2, 0, SWZ_XXXX, 0),
        inst(5, 3, 0, false), // mul oC0, r3, c0.y
        reg_token(8, 0, MASK_XYZW, 0),
        reg_token(0, 3, SWZ_XYZW, 0),
        reg_token(2, 0, SWZ_YYYY, 0),
        0x0000_ffff,
    ]);
    let orig_bytes = encode_words(&orig);

    // Same program with swapped def lanes and renumbered def register -> DefLayoutOnly
    let mut def_swapped = vec![0xffff_0300];
    def_swapped.extend_from_slice(&dcl_ps_input(0, 5, 0));
    def_swapped.extend_from_slice(&def_c(5, [2.0, 1.0, -0.0, 0.0]));
    def_swapped.extend_from_slice(&[
        inst(2, 3, 0, false),
        reg_token(0, 3, MASK_XYZW, 0),
        reg_token(1, 0, SWZ_XYZW, 0),
        reg_token(2, 5, SWZ_YYYY, 0),
        inst(5, 3, 0, false),
        reg_token(8, 0, MASK_XYZW, 0),
        reg_token(0, 3, MASK_XYZW, 0) & !0xff_0000 | (SWZ_XYZW << 16),
        reg_token(2, 5, SWZ_XXXX, 0),
        0x0000_ffff,
    ]);
    let def_swapped_bytes = encode_words(&def_swapped);
    let rep_def = compare_canonical(&orig_bytes, &def_swapped_bytes).expect("canonical");
    assert_eq!(rep_def.verdict, CanonicalVerdict::DefLayoutOnly);
    assert!(rep_def.def_diff);
    assert_eq!(rep_def.body_diff_count, 0);

    // Also alpha-renamed r3 -> r0 and commutative operands swapped -> CanonicalEquivalent
    let mut canon_eq = vec![0xffff_0300];
    canon_eq.extend_from_slice(&dcl_ps_input(0, 5, 0));
    canon_eq.extend_from_slice(&def_c(5, [2.0, 1.0, 0.0, 0.0]));
    canon_eq.extend_from_slice(&[
        inst(2, 3, 0, false),
        reg_token(0, 0, MASK_XYZW, 0),
        reg_token(2, 5, SWZ_YYYY, 0),
        reg_token(1, 0, SWZ_XYZW, 0),
        inst(5, 3, 0, false),
        reg_token(8, 0, MASK_XYZW, 0),
        reg_token(2, 5, SWZ_XXXX, 0),
        reg_token(0, 0, SWZ_XYZW, 0),
        0x0000_ffff,
    ]);
    let rep_canon = compare_canonical(&orig_bytes, &encode_words(&canon_eq)).expect("canonical");
    assert_eq!(rep_canon.verdict, CanonicalVerdict::CanonicalEquivalent);
    assert_eq!(rep_canon.body_diff_count, 0);

    // Extra body diff behind a def diff is NOT masked
    let mut body_diff = vec![0xffff_0300];
    body_diff.extend_from_slice(&dcl_ps_input(0, 5, 0));
    body_diff.extend_from_slice(&def_c(5, [2.0, 1.0, 0.0, 0.0]));
    body_diff.extend_from_slice(&[
        inst(3, 3, 0, false), // sub instead of add
        reg_token(0, 0, MASK_XYZW, 0),
        reg_token(1, 0, SWZ_XYZW, 0),
        reg_token(2, 5, SWZ_YYYY, 0),
        inst(5, 3, 0, false),
        reg_token(8, 0, MASK_XYZW, 0),
        reg_token(0, 0, MASK_XYZW, 0),
        reg_token(2, 5, SWZ_XXXX, 0),
        0x0000_ffff,
    ]);
    let rep_body = compare_canonical(&orig_bytes, &encode_words(&body_diff)).expect("canonical");
    assert_eq!(rep_body.verdict, CanonicalVerdict::BodyDiffers);
    assert_eq!(
        rep_body.body_buckets.get("sub where the original has add"),
        Some(&1)
    );

    // Missing dcl -> AbiDiff
    let mut abi_diff = vec![0xffff_0300];
    abi_diff.extend_from_slice(&def_c(0, [1.0, 2.0, 0.0, 0.0]));
    abi_diff.extend_from_slice(&[
        inst(1, 2, 0, false),
        reg_token(8, 0, MASK_XYZW, 0),
        reg_token(1, 0, SWZ_XYZW, 0),
        0x0000_ffff,
    ]);
    let rep_abi = compare_canonical(&orig_bytes, &encode_words(&abi_diff)).expect("canonical");
    assert_eq!(rep_abi.verdict, CanonicalVerdict::AbiDiff);
    assert_ne!(rep_abi.abi_diffs, Vec::<String>::new());
}

#[test]
fn eval_verifies_algebraic_and_texkill_reordering_equivalences() {
    // Original: texld + mad + texkill + mul
    let mut orig = vec![0xffff_0300];
    orig.extend_from_slice(&dcl_ps_input(0, 5, 0));
    orig.extend_from_slice(&dcl_sampler_2d(0));
    orig.extend_from_slice(&def_c(0, [0.5, 2.0, -0.25, 1.0]));
    orig.extend_from_slice(&[
        inst(66, 3, 0, false), // texld r0, v0, s0
        reg_token(0, 0, MASK_XYZW, 0),
        reg_token(1, 0, SWZ_XYZW, 0),
        reg_token(10, 0, SWZ_XYZW, 0),
        inst(2, 3, 0, false), // add r1, r0, c0.z
        reg_token(0, 1, MASK_XYZW, 0),
        reg_token(0, 0, SWZ_XYZW, 0),
        reg_token(2, 0, 0xaa, 0), // .zzzz
        inst(65, 1, 0, false),    // texkill r1.xyz
        reg_token(0, 1, MASK_XYZ, 0),
        inst(4, 4, 0, false), // mad oC0, r0, c0.y, c0.x
        reg_token(8, 0, MASK_XYZW, 0),
        reg_token(0, 0, SWZ_XYZW, 0),
        reg_token(2, 0, SWZ_YYYY, 0),
        reg_token(2, 0, SWZ_XXXX, 0),
        0x0000_ffff,
    ]);

    // Equivalent recompiled: hoisted texkill before mad, split mad into mul + add, remapped def/temps
    let mut comp = vec![0xffff_0300];
    comp.extend_from_slice(&dcl_ps_input(0, 5, 0));
    comp.extend_from_slice(&dcl_sampler_2d(0));
    comp.extend_from_slice(&def_c(4, [2.0, -0.25, 0.5, 1.0]));
    comp.extend_from_slice(&[
        inst(66, 3, 0, false),
        reg_token(0, 2, MASK_XYZW, 0),
        reg_token(1, 0, SWZ_XYZW, 0),
        reg_token(10, 0, SWZ_XYZW, 0),
        inst(2, 3, 0, false),
        reg_token(0, 3, MASK_XYZW, 0),
        reg_token(0, 2, SWZ_XYZW, 0),
        reg_token(2, 4, SWZ_YYYY, 0),
        inst(5, 3, 0, false), // mul r4, r2, c4.x (BEFORE texkill!)
        reg_token(0, 4, MASK_XYZW, 0),
        reg_token(0, 2, SWZ_XYZW, 0),
        reg_token(2, 4, SWZ_XXXX, 0),
        inst(65, 1, 0, false),
        reg_token(0, 3, MASK_XYZ, 0),
        inst(2, 3, 0, false), // add oC0, r4, c4.z
        reg_token(8, 0, MASK_XYZW, 0),
        reg_token(0, 4, SWZ_XYZW, 0),
        reg_token(2, 4, 0xaa, 0),
        0x0000_ffff,
    ]);

    let res = verify_equivalence(&encode_words(&orig), &encode_words(&comp)).expect("eval");
    assert!(
        matches!(res, SemanticResult::Equivalent { cases_run: 16, .. }),
        "expected Equivalent, got {res:?}"
    );
}

#[test]
fn eval_verifies_dsx_dsy_and_mova_relative_c_indexing() {
    // Vertex-like test using mova + c[a0.x + 1] and dsx/dsy in ps_3_0
    let mut ps = vec![0xffff_0300];
    ps.extend_from_slice(&dcl_ps_input(0, 5, 0));
    ps.extend_from_slice(&def_c(0, [2.0, 0.5, 1.0, 0.0]));
    ps.extend_from_slice(&[
        inst(91, 2, 0, false), // dsx r0.xy, v0
        reg_token(0, 0, MASK_XY, 0),
        reg_token(1, 0, SWZ_XYZW, 0),
        inst(92, 2, 0, false), // dsy r0.zw, v0
        reg_token(0, 0, 0x0c, 0),
        reg_token(1, 0, SWZ_XYZW, 0),
        inst(37, 2, 0, false), // sincos r1.xy, v0.w
        reg_token(0, 1, MASK_XY, 0),
        reg_token(1, 0, SWZ_WWWW, 0),
        inst(2, 3, 0, false), // add oC0, r0, r1
        reg_token(8, 0, MASK_XYZW, 0),
        reg_token(0, 0, SWZ_XYZW, 0),
        reg_token(0, 1, 0x44, 0), // xyxy
        0x0000_ffff,
    ]);
    let ps_bytes = encode_words(&ps);
    let res = verify_equivalence(&ps_bytes, &ps_bytes).expect("eval");
    assert!(matches!(res, SemanticResult::Equivalent { .. }));

    // Mova + relative addressing c[a0.x + 1]
    let vs = encode_words(&[
        0xfffe_0300,
        inst(46, 2, 0, false), // mova a0.x, v0.x
        reg_token(3, 0, MASK_X, 0),
        reg_token(1, 0, SWZ_XXXX, 0),
        inst(1, 3, 0, false), // mov o0, c1[a0.x]
        reg_token(6, 0, MASK_XYZW, 0),
        reg_token(2, 1, SWZ_XYZW, 0) | 0x2000,
        reg_token(3, 0, SWZ_XXXX, 0),
        0x0000_ffff,
    ]);
    assert!(matches!(
        verify_equivalence(&vs, &vs).expect("vs eval"),
        SemanticResult::Equivalent { .. }
    ));
}

#[test]
fn eval_verifies_breakc_vs_ifc_break_inside_rep() {
    let mut rep_breakc = vec![0xffff_0300];
    rep_breakc.extend_from_slice(&dcl_ps_input(0, 5, 0));
    rep_breakc.extend_from_slice(&[
        inst(48, 5, 0, false),
        reg_token(7, 0, MASK_XYZW, 0),
        4,
        0,
        0,
        0,
    ]); // defi i0, 4
    rep_breakc.extend_from_slice(&def_c(0, [0.5, 0.25, 0.0, 0.0]));
    rep_breakc.extend_from_slice(&[
        inst(1, 2, 0, false), // mov r0, v0
        reg_token(0, 0, MASK_XYZW, 0),
        reg_token(1, 0, SWZ_XYZW, 0),
        inst(38, 1, 0, false), // rep i0
        reg_token(7, 0, SWZ_XYZW, 0),
        inst(45, 2, 3, false), // break_ge r0.x, c0.x
        reg_token(0, 0, SWZ_XXXX, 0),
        reg_token(2, 0, SWZ_XXXX, 0),
        inst(2, 3, 0, false), // add r0, r0, c0.y
        reg_token(0, 0, MASK_XYZW, 0),
        reg_token(0, 0, SWZ_XYZW, 0),
        reg_token(2, 0, SWZ_YYYY, 0),
        inst(39, 0, 0, false), // endrep
        inst(1, 2, 0, false),  // mov oC0, r0
        reg_token(8, 0, MASK_XYZW, 0),
        reg_token(0, 0, SWZ_XYZW, 0),
        0x0000_ffff,
    ]);

    let mut rep_ifc = vec![0xffff_0300];
    rep_ifc.extend_from_slice(&dcl_ps_input(0, 5, 0));
    rep_ifc.extend_from_slice(&[
        inst(48, 5, 0, false),
        reg_token(7, 0, MASK_XYZW, 0),
        4,
        0,
        0,
        0,
    ]);
    rep_ifc.extend_from_slice(&def_c(0, [0.5, 0.25, 0.0, 0.0]));
    rep_ifc.extend_from_slice(&[
        inst(1, 2, 0, false),
        reg_token(0, 0, MASK_XYZW, 0),
        reg_token(1, 0, SWZ_XYZW, 0),
        inst(38, 1, 0, false),
        reg_token(7, 0, SWZ_XYZW, 0),
        inst(41, 2, 3, false), // if_ge r0.x, c0.x
        reg_token(0, 0, SWZ_XXXX, 0),
        reg_token(2, 0, SWZ_XXXX, 0),
        inst(44, 0, 0, false), // break
        inst(43, 0, 0, false), // endif
        inst(2, 3, 0, false),
        reg_token(0, 0, MASK_XYZW, 0),
        reg_token(0, 0, SWZ_XYZW, 0),
        reg_token(2, 0, SWZ_YYYY, 0),
        inst(39, 0, 0, false),
        inst(1, 2, 0, false),
        reg_token(8, 0, MASK_XYZW, 0),
        reg_token(0, 0, SWZ_XYZW, 0),
        0x0000_ffff,
    ]);
    let rep_res =
        verify_equivalence(&encode_words(&rep_breakc), &encode_words(&rep_ifc)).expect("eval");
    assert!(
        matches!(rep_res, SemanticResult::Equivalent { .. }),
        "{rep_res:?}"
    );
}

#[rstest]
#[case::swizzle_swap(0x00e4, 0x00b1, 0, false)]
#[case::sign_flip(0x00e4, 0x00e4, 1, false)]
#[case::output_mask_mismatch(0x00e4, 0x00e4, 0, true)]
fn eval_catches_planted_semantic_bugs(
    #[case] orig_swz: u32,
    #[case] bug_swz: u32,
    #[case] bug_mod: u32,
    #[case] drop_w_mask: bool,
) {
    let orig = encode_words(&[
        0xffff_0300,
        inst(1, 2, 0, false),
        reg_token(8, 0, MASK_XYZW, 0),
        reg_token(1, 0, orig_swz, 0),
        0x0000_ffff,
    ]);
    let dst_mask = if drop_w_mask { MASK_XYZ } else { MASK_XYZW };
    let bug = encode_words(&[
        0xffff_0300,
        inst(1, 2, 0, false),
        reg_token(8, 0, dst_mask, 0),
        reg_token(1, 0, bug_swz, bug_mod),
        0x0000_ffff,
    ]);
    let res = verify_equivalence(&orig, &bug).expect("eval");
    assert!(
        matches!(res, SemanticResult::Diverged { .. }),
        "expected Diverged, got {res:?}"
    );
}

#[test]
fn eval_catches_texkill_and_sampler_bugs() {
    let make_tex = |coord_swz: u32, kill_mask: u32| {
        let mut w = vec![0xffff_0300];
        w.extend_from_slice(&dcl_ps_input(0, 5, 0));
        w.extend_from_slice(&dcl_sampler_2d(0));
        w.extend_from_slice(&[
            inst(66, 3, 0, false),
            reg_token(0, 0, MASK_XYZW, 0),
            reg_token(1, 0, coord_swz, 0),
            reg_token(10, 0, SWZ_XYZW, 0),
            inst(65, 1, 0, false),
            reg_token(1, 0, kill_mask, 0),
            inst(1, 2, 0, false),
            reg_token(8, 0, MASK_XYZW, 0),
            reg_token(0, 0, SWZ_XYZW, 0),
            0x0000_ffff,
        ]);
        encode_words(&w)
    };

    let base = make_tex(SWZ_XYZW, MASK_XYZ);
    let wrong_uv = make_tex(SWZ_YYYY, MASK_XYZ);
    assert!(matches!(
        verify_equivalence(&base, &wrong_uv).expect("eval"),
        SemanticResult::Diverged { .. }
    ));

    let wrong_kill = make_tex(SWZ_XYZW, MASK_X);
    assert!(matches!(
        verify_equivalence(&base, &wrong_kill).expect("eval"),
        SemanticResult::Diverged { .. }
    ));
}

#[test]
fn eval_isolates_def_pool_from_negative_relative_c_indexing() {
    // Original packs def c0 = [1,2,3,4], recompiled packs def c0 = [9,8,7,6].
    // Negative relative index c1[a0.x] with a0.x = -1 must read external c0 identically.
    let make_vs = |def0: [f32; 4]| {
        let mut w = vec![0xfffe_0300];
        w.extend_from_slice(&def_c(0, def0));
        w.extend_from_slice(&def_c(5, [-1.0, 0.0, 0.0, 0.0]));
        w.extend_from_slice(&[
            inst(46, 2, 0, false), // mova a0.x, c5.x (-1)
            reg_token(3, 0, MASK_X, 0),
            reg_token(2, 5, SWZ_XXXX, 0),
            inst(1, 3, 0, false), // mov o0, c1[a0.x] -> external c0
            reg_token(6, 0, MASK_XYZW, 0),
            reg_token(2, 1, SWZ_XYZW, 0) | 0x2000,
            reg_token(3, 0, SWZ_XXXX, 0),
            0x0000_ffff,
        ]);
        encode_words(&w)
    };

    let orig = make_vs([1.0, 2.0, 3.0, 4.0]);
    let comp = make_vs([9.0, 8.0, 7.0, 6.0]);
    assert!(matches!(
        verify_equivalence(&orig, &comp).expect("eval"),
        SemanticResult::Equivalent { .. }
    ));
}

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
