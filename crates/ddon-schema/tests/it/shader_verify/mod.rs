//! Unit tests for SM3 verification layers: `sm3::compare`, `sm3::canonical` (L3), and
//! `sm3::eval` (L2 pure-Rust 2x2-quad differential evaluator).

mod ctab_align;

use ddon_schema::shader_package::sm3::canonical::{CanonicalVerdict, compare_canonical};
use ddon_schema::shader_package::sm3::eval::{SemanticResult, verify_equivalence};
use ddon_schema::shader_package::sm3::{Comparison, compare};
use rstest::rstest;

pub(super) fn encode_words(words: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(words.len() * 4);
    for w in words {
        out.extend_from_slice(&w.to_le_bytes());
    }
    out
}

pub(super) const fn inst(opcode: u16, len: u32, control: u32, predicated: bool) -> u32 {
    (opcode as u32)
        | ((control & 0xff) << 16)
        | ((len & 0xf) << 24)
        | if predicated { 0x1000_0000 } else { 0 }
}

pub(super) const fn reg_token(kind: u32, number: u32, swizzle_or_mask: u32, modifier: u32) -> u32 {
    0x8000_0000
        | (number & 0x7ff)
        | ((kind & 7) << 28)
        | ((kind & 0x18) << 8)
        | ((swizzle_or_mask & 0xff) << 16)
        | ((modifier & 0xf) << 24)
}

pub(super) const SWZ_XYZW: u32 = 0xe4;
pub(super) const SWZ_XXXX: u32 = 0x00;
const SWZ_YYYY: u32 = 0x55;
const SWZ_WWWW: u32 = 0xff;
pub(super) const MASK_XYZW: u32 = 0x0f;
const MASK_X: u32 = 0x01;
const MASK_XY: u32 = 0x03;
const MASK_XYZ: u32 = 0x07;

pub(super) fn dcl_ps_input(reg: u32, usage: u32, idx: u32) -> [u32; 3] {
    [
        inst(31, 2, 0, false),
        0x8000_0000 | (usage & 0x1f) | ((idx & 0xf) << 16),
        reg_token(1, reg, MASK_XYZW, 0),
    ]
}

pub(super) fn dcl_sampler_2d(reg: u32) -> [u32; 3] {
    [
        inst(31, 2, 0, false),
        0x8000_0000 | (2 << 27),
        reg_token(10, reg, MASK_XYZW, 0),
    ]
}

pub(super) fn def_c(reg: u32, vals: [f32; 4]) -> [u32; 6] {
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
