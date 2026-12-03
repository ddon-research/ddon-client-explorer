//! A montage's part selection: the montage `applyParts` picks, the bits `applyCoreParts`
//! writes, and the hide word `getHideInfo` gives.

mod montage_builder;

use ddon_client::Error;
use ddon_client::montage::parts::{Part, PartBits, hide_mask};
use montage_builder::{Parts, kind, montage};
use rstest::rstest;
use std::collections::BTreeMap;

const A: [u8; 32] = [1; 32];
const B: [u8; 32] = [2; 32];

#[rstest]
#[case::no_montage(&[], &[], 0, None)]
#[case::its_own(&[A, B], &[Some(0), Some(1)], 1, Some(B))]
#[case::wrapped_by_montage_max(&[A, B], &[Some(0), Some(1)], 3, Some(B))]
#[case::a_fallback_to_the_first(&[A, B], &[Some(1), None], 1, Some(B))]
#[case::both_null(&[A], &[None, None], 1, None)]
#[case::no_montage_max(&[A], &[], 0, None)]
fn the_montage_is_picked_through_mindex(
    #[case] kinds: &[[u8; 32]],
    #[case] mindex: &[Option<usize>],
    #[case] model_parts: u32,
    #[case] expected: Option<[u8; 32]>,
) {
    let montage = montage(0, &[], kinds, mindex, &[]);
    assert_eq!(montage.montage(model_parts).copied(), expected);
}

#[rstest]
#[case::no_montage(&[(5, 1, 1)], &[], &[])]
#[case::its_group_bit_set(&[(5, 1, 0b01)], &[kind(&[])], &[(5, true)])]
#[case::its_group_bit_clear(&[(5, 1, 0b10)], &[kind(&[])], &[(5, false)])]
#[case::a_255_kind(&[(5, 1, 0xffff_ffff)], &[kind(&[(1, 255)])], &[(5, false)])]
#[case::a_group_bit_past_31(&[(5, 1, 0b10)], &[kind(&[(1, 33)])], &[(5, true)])]
#[case::type_0_left_alone(&[(5, 0, 0)], &[kind(&[])], &[])]
#[case::hidden_stays_hidden(
    &[(5, 1, 1), (5, 2, 1), (6, 2, 1)],
    &[kind(&[(1, 255)])],
    &[(5, false), (6, true)]
)]
#[case::drawn_then_written_again(&[(5, 2, 1), (5, 1, 0)], &[kind(&[])], &[(5, false)])]
fn the_parts_take_their_kind_byte(
    #[case] parts: Parts<'_>,
    #[case] kinds: &[[u8; 32]],
    #[case] expected: &[(u16, bool)],
) {
    let mindex: Vec<_> = (0..kinds.len()).map(Some).collect();
    let montage = montage(0, parts, kinds, &mindex, &[]);
    let expected = PartBits(expected.iter().copied().collect::<BTreeMap<_, _>>());
    assert_eq!(montage.visible(0), Ok(expected));
}

#[test]
fn the_parts_read_in_file_order() {
    let montage = montage(0, &[(130, 1, 2), (7, 0, 1)], &[], &[], &[]);
    let part = |no, part_type, group| Part {
        no,
        part_type,
        group,
        flg: 0,
    };
    assert_eq!(montage.parts(), Ok(vec![part(130, 1, 2), part(7, 0, 1)]));
}

#[rstest]
#[case::a_type_past_the_kind_bytes(
    |_: &mut ddon_client::montage::Montage| {},
    Error::Invalid { what: "PARTS", why: "a type of 32 or more, past the kind bytes" }
)]
#[case::a_table_past_the_data(
    |m: &mut ddon_client::montage::Montage| m.parts_num = 1000,
    Error::Truncated { what: "PARTS", at: 0 }
)]
fn a_part_table_past_the_data_is_refused(
    #[case] spoil: fn(&mut ddon_client::montage::Montage),
    #[case] expected: Error,
) {
    let mut montage = montage(0, &[(5, 40, 1)], &[kind(&[])], &[Some(0)], &[]);
    spoil(&mut montage);
    assert_eq!(montage.visible(0), Err(expected));
}

#[rstest]
#[case::type_0(0, 0xff)]
#[case::type_1(1, 0x3340)]
#[case::type_2(2, 0xf_8000)]
#[case::type_3(3, 0x4600)]
#[case::type_4(4, 0x8340)]
#[case::type_5(5, 0x3_8000)]
#[case::type_6(6, 0x1880)]
#[case::type_7(7, 0x3_877f)]
#[case::type_8(8, 0)]
#[case::type_9(9, 0x3_877f)]
#[case::an_unknown_type(10, 0)]
fn the_hide_word_keeps_the_model_type_s_bits(#[case] model_type: u32, #[case] mask: u32) {
    assert_eq!(hide_mask(model_type), mask);
    let montage = montage(
        model_type,
        &[],
        &[A, B],
        &[Some(0), Some(1)],
        &[0, 0xffff_ffff],
    );
    assert_eq!(montage.hide(1), Some(mask));
}

#[rstest]
#[case::its_own_entry(0, Some(0x100))]
#[case::a_null_mindex_entry(1, Some(0x40))]
#[case::past_montage_num(2, Some(0x200))]
#[case::past_the_table(3, None)]
#[case::far_past_the_table(u32::MAX, None)]
fn the_hide_word_is_read_by_the_raw_index(#[case] model_parts: u32, #[case] expected: Option<u32>) {
    let mindex = [Some(0), None, Some(0)];
    let montage = montage(1, &[], &[A], &mindex, &[0x100, 0x40, 0x200]);
    assert_eq!(montage.hide(model_parts), expected);
}
