//! rPlPartsInfo and rEquipPartsInfo: their lists round-trip in both layouts with every start
//! derived, a file laid out otherwise is refused, and a list the format cannot hold is refused.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource};
use ddon_client::parts_info::{EquipPartsInfo, PartList, PartsTable, PlPartsInfo};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// A table of `lists`, each ended by -1.
fn table(lists: &[&[i16]]) -> PartsTable {
    PartsTable {
        lists: lists
            .iter()
            .map(|parts| PartList {
                parts: parts.to_vec(),
                end: -1,
            })
            .collect(),
    }
}

#[rstest]
#[case::no_list(table(&[]))]
#[case::one_empty_list(table(&[&[]]))]
#[case::many_lists(table(&[&[65, 66], &[1], &[], &[140, 141, 142]]))]
#[case::another_end(PartsTable { lists: vec![PartList { parts: vec![7], end: -2 }] })]
fn a_table_round_trips_in_both_layouts(#[case] lists: PartsTable) {
    let pl = round_trip(&PlPartsInfo::V1(lists.clone()));
    let equip = round_trip(&EquipPartsInfo::V1(lists.clone()));
    assert_eq!(&pl[..4], b"PSI\0");
    assert_eq!(&equip[..4], b"EPI\0");
    assert_eq!(pl[4..], equip[4..]);
    let halves: usize = lists.lists.iter().map(|list| 2 + list.parts.len()).sum();
    assert_eq!(pl.len(), 0x10 + 2 * halves);
    let ps4 = PlPartsInfo::V1(lists).write(Layout::Ps4).expect("writes");
    assert_eq!(ps4.len(), 0x18 + 2 * halves);
}

#[test]
fn the_starts_count_halves_from_the_table() {
    let bytes = PlPartsInfo::V1(table(&[&[65, 66], &[1]]))
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!([8, 0xc].map(|at| word(&bytes, at)), [2, 0x10]);
    let halves: Vec<i16> = bytes[0x10..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|half| i16::from_le_bytes(*half))
        .collect();
    assert_eq!(halves, [2, 5, 65, 66, -1, 1, -1]);
}

#[rstest]
#[case::the_offset_elsewhere(
    |b: Vec<u8>| set_word(b, 0xc, 0x14),
    Error::Unexpected { what: "parts", at: 0xc, found: 0x14, expected: 0x10 }
)]
#[case::a_list_elsewhere(
    |b: Vec<u8>| { let mut b = b; b[0x12] = 6; b },
    Error::Invalid { what: "parts", why: "a list does not start where the one before it ends" }
)]
#[case::a_byte_after_the_lists(
    |mut b: Vec<u8>| { b.extend([0, 0]); b },
    Error::Trailing { at: 0x1e, count: 2 }
)]
fn a_file_laid_out_otherwise_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = PlPartsInfo::V1(table(&[&[65, 66], &[1]]))
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(PlPartsInfo::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::a_negative_part(PartList { parts: vec![3, -4], end: -1 }, "parts")]
#[case::an_end_of_zero(PartList { parts: vec![3], end: 0 }, "end")]
fn a_list_the_format_cannot_hold_is_refused(#[case] list: PartList, #[case] field: &str) {
    let written = PlPartsInfo::V1(PartsTable { lists: vec![list] }).write(Layout::Pc);
    let refused = match written {
        Err(Error::Field { field, .. }) => Some(field),
        _ => None,
    };
    assert_eq!(refused, Some(field));
}

#[test]
fn a_list_reads_by_its_index() {
    let lists = table(&[&[65], &[1, 2]]);
    assert_eq!(lists.list(1), Some(&[1, 2][..]));
    assert_eq!(lists.list(2), None);
    assert_eq!(
        PlPartsInfo::V1(lists.clone()).table(),
        Some(&lists),
        "the version 1 table"
    );
}

#[test]
fn another_version_reads_and_writes_back_as_bytes() {
    let (read, bytes) = with_version(&EquipPartsInfo::V1(table(&[&[1]])), 2);
    let read = read.expect("reads");
    assert!(matches!(read, EquipPartsInfo::Unknown { version: 2, .. }));
    assert_eq!(read.table(), None);
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::pc(Layout::Pc, 0xc)]
#[case::ps4(Layout::Ps4, 0x10)]
fn the_field_table_places_parts_by_the_layout(#[case] layout: Layout, #[case] at: usize) {
    let rows = PlPartsInfo::field_table(layout);
    let parts = row(&rows, "HEADER", "parts");
    assert_eq!((parts.offset, parts.member_offset), (Some(at), Some(0x10)));
}
