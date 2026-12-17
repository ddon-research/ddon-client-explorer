//! Unit tests for `sm3::replace`: `D3DXSHADER_*` CTAB flag mapping, compile target
//! extraction, and combined L1–L3 replacement verification.
#![expect(clippy::expect_used, reason = "test helpers and cases fail via expect")]

use ddon_schema::shader_package::program::Stage;
use ddon_schema::shader_package::sm3::canonical::CanonicalVerdict;
use ddon_schema::shader_package::sm3::eval::SemanticResult;
use ddon_schema::shader_package::sm3::replace::{
    compile_target_of, fxc_flags_from_ctab, verify_replacement,
};
use rstest::rstest;

fn encode_words(words: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(words.len() * 4);
    for w in words {
        out.extend_from_slice(&w.to_le_bytes());
    }
    out
}

const fn inst(opcode: u16, len: u32) -> u32 {
    (opcode as u32) | ((len & 0xf) << 24)
}

const fn reg_token(kind: u32, number: u32, swizzle_or_mask: u32) -> u32 {
    0x8000_0000
        | (number & 0x7ff)
        | ((kind & 7) << 28)
        | ((kind & 0x18) << 8)
        | ((swizzle_or_mask & 0xff) << 16)
}

fn dcl_ps_input(reg: u32, usage: u32, idx: u32) -> [u32; 3] {
    [
        inst(31, 2),
        0x8000_0000 | (usage & 0x1f) | ((idx & 0xf) << 16),
        reg_token(1, reg, 0x0f),
    ]
}

fn with_ctab_flags(flags: u32, body: &[u32]) -> Vec<u8> {
    let mut ctab = Vec::new();
    for word in [28u32, 35, 0xffff_0300, 0, 28, flags, 28] {
        ctab.extend(word.to_le_bytes());
    }
    ctab.extend_from_slice(b"ps_3_0\0fxc\0\0");
    let comment_words = u32::try_from(1 + ctab.len() / 4).expect("fits");
    let mut bytes = encode_words(&[0xffff_0300, 0x0000_fffe | (comment_words << 16)]);
    bytes.extend_from_slice(b"CTAB");
    bytes.extend(ctab);
    bytes.extend(encode_words(&body[1..]));
    bytes
}

#[rstest]
#[case::default_row_major(0, &["/Zpr"])]
#[case::explicit_row_major(0x8, &["/Zpr"])]
#[case::column_major(0x10, &["/Zpc"])]
#[case::both_matrix_bits_prefer_row_major(0x18, &["/Zpr"])]
#[case::no_preshader_and_row_major(0x108, &["/Zpr"])]
#[case::no_preshader_opt_skip_and_row_major(0x10c, &["/Zpr", "/Od"])]
#[case::skip_optimization(0x4, &["/Zpr", "/Od"])]
#[case::partial_precision(0x20, &["/Zpr", "/Gpp"])]
#[case::skip_validation(0x2, &["/Zpr", "/Vd"])]
#[case::avoid_flow_control(0x200, &["/Zpr", "/Gfa"])]
#[case::prefer_flow_control(0x400, &["/Zpr", "/Gfp"])]
#[case::opt_level0(0x4008, &["/Zpr", "/O0"])]
#[case::opt_level2(0xC008, &["/Zpr", "/O2"])]
#[case::opt_level3(0x8008, &["/Zpr", "/O3"])]
#[case::skip_opt_suppresses_opt_level(0x800C, &["/Zpr", "/Od"])]
#[case::combined_flags(0x222A, &["/Zpr", "/Vd", "/Gpp", "/Gfa", "/Gis"])]
fn ctab_flags_map_to_expected_fxc_switches(#[case] flags: u32, #[case] expected: &[&str]) {
    assert_eq!(fxc_flags_from_ctab(flags), expected);
}

#[test]
fn compile_target_of_extracts_target_and_ctab_flags() {
    let body = [
        0xffff_0300,
        inst(1, 2),
        reg_token(8, 0, 0x0f),
        reg_token(2, 0, 0xe4),
        0x0000_ffff,
    ];
    let no_ctab = encode_words(&body);
    let target_plain = compile_target_of(&no_ctab).expect("valid stream");
    assert_eq!(target_plain.target, "ps_3_0");
    assert_eq!(target_plain.stage, Stage::Pixel);
    assert_eq!(target_plain.ctab_flags, None);
    assert_eq!(target_plain.fxc_flags, vec!["/Zpr"]);

    let with_flags = with_ctab_flags(0x0110, &body);
    let target_col = compile_target_of(&with_flags).expect("valid stream");
    assert_eq!(target_col.target, "ps_3_0");
    assert_eq!(target_col.ctab_flags, Some(0x0110));
    assert_eq!(target_col.fxc_flags, vec!["/Zpc"]);

    assert!(compile_target_of(&[1, 2, 3]).is_err());
}

#[test]
fn verify_replacement_reports_match_abi_diff_stage_mismatch_and_body_divergence() {
    let mut orig_words = vec![0xffff_0300];
    orig_words.extend_from_slice(&dcl_ps_input(0, 5, 0));
    orig_words.extend_from_slice(&[
        inst(2, 3), // add oC0, v0, c0
        reg_token(8, 0, 0x0f),
        reg_token(1, 0, 0xe4),
        reg_token(2, 0, 0xe4),
        0x0000_ffff,
    ]);
    let orig = encode_words(&orig_words);

    // Commutative operand swap + CTAB comment -> Instruction/CanonicalEquivalent, L1 pass, L2 Equivalent.
    let mut equiv_words = vec![0xffff_0300];
    equiv_words.extend_from_slice(&dcl_ps_input(0, 5, 0));
    equiv_words.extend_from_slice(&[
        inst(2, 3), // add oC0, c0, v0
        reg_token(8, 0, 0x0f),
        reg_token(2, 0, 0xe4),
        reg_token(1, 0, 0xe4),
        0x0000_ffff,
    ]);
    let equiv = with_ctab_flags(0x108, &equiv_words);
    let rep_ok = verify_replacement(&orig, &equiv).expect("verify");
    assert!(rep_ok.l1_passed());
    assert!(rep_ok.stage_match);
    assert_eq!(rep_ok.abi_diffs, Vec::<String>::new());
    assert!(matches!(rep_ok.semantic, SemanticResult::Equivalent { .. }));
    assert_eq!(
        rep_ok.canonical.verdict,
        CanonicalVerdict::CanonicalEquivalent
    );
    assert_eq!(rep_ok.canonical.instr_delta, 0);

    // Missing dcl -> L1 fails with abi_diffs.
    let no_dcl = encode_words(&[
        0xffff_0300,
        inst(2, 3),
        reg_token(8, 0, 0x0f),
        reg_token(1, 0, 0xe4),
        reg_token(2, 0, 0xe4),
        0x0000_ffff,
    ]);
    let rep_abi = verify_replacement(&orig, &no_dcl).expect("verify");
    assert!(!rep_abi.l1_passed());
    assert!(rep_abi.stage_match);
    assert_ne!(rep_abi.abi_diffs, Vec::<String>::new());
    assert_eq!(rep_abi.canonical.verdict, CanonicalVerdict::AbiDiff);

    // Wrong stage -> stage_match false, l1_passed false.
    let wrong_stage = encode_words(&[
        0xfffe_0300,
        inst(1, 2),
        reg_token(6, 0, 0x0f),
        reg_token(2, 0, 0xe4),
        0x0000_ffff,
    ]);
    let rep_stage = verify_replacement(&orig, &wrong_stage).expect("verify");
    assert!(!rep_stage.stage_match);
    assert!(!rep_stage.l1_passed());

    // Diverged body (sub instead of add) -> L1 passes, L2 diverges, L3 BodyDiffers.
    let mut div_words = vec![0xffff_0300];
    div_words.extend_from_slice(&dcl_ps_input(0, 5, 0));
    div_words.extend_from_slice(&[
        inst(3, 3), // sub oC0, v0, c0
        reg_token(8, 0, 0x0f),
        reg_token(1, 0, 0xe4),
        reg_token(2, 0, 0xe4),
        0x0000_ffff,
    ]);
    let rep_div = verify_replacement(&orig, &encode_words(&div_words)).expect("verify");
    assert!(rep_div.l1_passed());
    assert!(matches!(rep_div.semantic, SemanticResult::Diverged { .. }));
    assert_eq!(rep_div.canonical.verdict, CanonicalVerdict::BodyDiffers);
}
