//! rkThinkData: think tables read and write back with the counts and sizes the writer
//! computes, a count past the end, a size that is not the count's and a trailing byte are
//! refused, the PS4 layout is refused by name, and another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::tbl2::types::{Array, F32, List};
use ddon_client::think_data::{ThinkData, ThinkRow, ThinkTable, ThinkTables};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn think_row(tbltype: u32) -> ThinkRow {
    ThinkRow {
        tbltype,
        flg: 0x8000_0000_0000_0001,
        userflg: 2,
        leng_a: F32(0.0),
        leng_b: F32(1500.5),
        angle_a: F32(-180.0),
        angle_b: F32(180.0),
        height_a: F32(-50.0),
        height_b: F32(50.0),
        action_no: -1,
        thintbl_list_idx: 3,
        functype: 1,
        funcno: 2,
        exevalue: 3,
        exectype: 4,
        execfuncno: 5,
        value: 6,
        functype2: 7,
        funcno2: 8,
        value2: 9,
        functype3: 10,
        funcno3: 11,
        value3: u32::MAX,
        bit_once: 1 << 40,
        bit: u64::MAX,
        freework: 0,
        fsys_param: Array([F32(1.0), F32(2.0), F32(3.0)]),
        fusr_param: Array([F32(0.5), F32(0.25), F32(0.0), F32(-1.0), F32(8.0)]),
    }
}

fn think(tables: Vec<Vec<ThinkRow>>) -> ThinkData {
    ThinkData::V20(ThinkTables {
        tables: List(tables.into_iter().map(ThinkTable).collect()),
    })
}

/// The offset of the table count, after the magic and the version.
const TABLE_COUNT: usize = 8;
/// The offset of the first table's row count.
const ROW_COUNT: usize = 12;
/// The offset of the first table's size.
const SIZE: usize = 16;
/// A row's width in the file.
const ROW: usize = 156;

#[rstest]
#[case::no_table(vec![], 12)]
#[case::a_table_of_no_row(vec![vec![]], 20)]
#[case::one_row(vec![vec![think_row(1)]], 20 + ROW)]
#[case::many_tables(
    vec![vec![think_row(1), think_row(2), think_row(3)], vec![], vec![think_row(9)]],
    12 + 3 * 8 + 4 * ROW
)]
fn think_tables_round_trip(#[case] tables: Vec<Vec<ThinkRow>>, #[case] length: usize) {
    let count = u32::try_from(tables.len()).expect("a count");
    let model = think(tables);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, TABLE_COUNT), count, "the table count");
    assert_eq!(bytes.len(), length);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::no_row(0, 0)]
#[case::one_row(1, 160)]
#[case::three_rows(3, 480)]
fn a_table_is_written_with_its_rows_size_in_memory(#[case] rows: u32, #[case] size: u32) {
    let bytes = round_trip(&think(vec![(0..rows).map(think_row).collect()]));
    assert_eq!(word(&bytes, ROW_COUNT), rows, "the row count");
    assert_eq!(word(&bytes, SIZE), size, "the size");
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rkThinkData", at: 0 })]
#[case::a_table_count_past_the_end(
    |b: Vec<u8>| set_word(b, TABLE_COUNT, 1000),
    Error::Truncated { what: "a list's count", at: TABLE_COUNT }
)]
#[case::a_row_count_past_the_end(
    |b: Vec<u8>| set_word(b, ROW_COUNT, 3),
    Error::Truncated { what: "nInfoNum", at: ROW_COUNT }
)]
#[case::a_size_that_is_not_the_counts(
    |b: Vec<u8>| set_word(b, SIZE, 336),
    Error::Unexpected { what: "nSizeBinary", at: SIZE, found: 336, expected: 320 }
)]
#[case::a_size_of_zero_with_rows(
    |b: Vec<u8>| set_word(b, SIZE, 0),
    Error::Unexpected { what: "nSizeBinary", at: SIZE, found: 0, expected: 320 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 20 + 2 * ROW, count: 1 }
)]
fn malformed_think_data_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = think(vec![vec![think_row(1), think_row(2)]])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(ThinkData::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn the_ps4_layout_is_refused_by_name() {
    let model = think(vec![vec![think_row(1)]]);
    let bytes = model.write(Layout::Pc).expect("writes");
    let refused = |result: Result<(), Error>| match result {
        Err(Error::Invalid { what, .. }) => Some(what),
        _ => None,
    };
    assert_eq!(
        refused(model.write(Layout::Ps4).map(drop)),
        Some("rkThinkData")
    );
    assert_eq!(
        refused(ThinkData::read(&bytes, Layout::Ps4).map(drop)),
        Some("rkThinkData")
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&think(vec![vec![think_row(1)]]), 21);
    let model = read.expect("reads");
    assert_eq!(
        model,
        ThinkData::Unknown {
            version: 21,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(21)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_table_count("rkThinkData", "mArrayListNum", Some(0x670))]
#[case::a_tables_row_count("rkThinkData table", "nInfoNum", Some(0x470))]
#[case::a_tables_size("rkThinkData table", "nSizeBinary", None)]
#[case::a_rows_first_member("kTHINKDATA", "tbltype", Some(0x8))]
#[case::a_rows_last_member("kTHINKDATA", "fusr_param", Some(0x94))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = ThinkData::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}

#[test]
fn a_row_is_156_bytes_in_the_file() {
    let rows = ThinkData::field_table(Layout::Pc);
    let last = row(&rows, "kTHINKDATA", "fusr_param");
    assert_eq!(last.offset.zip(last.width), Some((136, 20)));
}
