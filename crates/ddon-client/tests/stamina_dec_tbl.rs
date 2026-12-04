//! rStaminaDecTbl: a stamina table reads and writes back with the lengths the writer
//! computes, a length past the end and a trailing byte are refused, and another version is
//! kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::stamina_dec_tbl::{
    StaminaDecList, StaminaDecLists, StaminaDecParam, StaminaDecTbl,
};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn list(amounts: &[f32]) -> StaminaDecList {
    StaminaDecList {
        stamina_type: 2,
        value_type: 1,
        c_type: 0,
        execute_type: -1,
        params: amounts
            .iter()
            .map(|&amount| StaminaDecParam {
                stamina: F32(amount),
            })
            .collect(),
    }
}

fn table(lists: Vec<StaminaDecList>) -> StaminaDecTbl {
    StaminaDecTbl::V5(StaminaDecLists { lists: List(lists) })
}

/// The offset of the list count, after the magic and the version.
const LIST_COUNT: usize = 8;
/// The offset of the first list's length.
const LENGTH: usize = 12;
/// A list's width before its amounts.
const LIST: usize = 20;

#[rstest]
#[case::no_list(vec![], 0, 12)]
#[case::a_list_of_no_amount(vec![list(&[])], 1, 12 + LIST)]
#[case::one_amount(vec![list(&[100.0])], 1, 12 + LIST + 4)]
#[case::many_lists(
    vec![list(&[100.0, 0.5, -3.0]), list(&[]), list(&[1.0])],
    3,
    12 + 3 * LIST + 4 * 4
)]
fn a_stamina_table_round_trips(
    #[case] lists: Vec<StaminaDecList>,
    #[case] count: u32,
    #[case] length: usize,
) {
    let model = table(lists);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, LIST_COUNT), count, "the list count");
    assert_eq!(bytes.len(), length);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn the_writer_counts_a_lists_amounts() {
    let bytes = round_trip(&table(vec![list(&[1.0, 2.0])]));
    assert_eq!(word(&bytes, LENGTH), 2);
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rStaminaDecTbl", at: 0 })]
#[case::a_list_count_past_the_end(
    |b: Vec<u8>| set_word(b, LIST_COUNT, 1000),
    Error::Truncated { what: "a list's count", at: LIST_COUNT }
)]
#[case::a_length_past_the_end(
    |b: Vec<u8>| set_word(b, LENGTH, 3),
    Error::Truncated { what: "mStaminaDecList's length", at: LENGTH }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 12 + LIST + 8, count: 1 }
)]
fn a_malformed_stamina_table_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = table(vec![list(&[1.0, 2.0])])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(
        StaminaDecTbl::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&table(vec![list(&[1.0])]), 6);
    let model = read.expect("reads");
    assert_eq!(
        model,
        StaminaDecTbl::Unknown {
            version: 6,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(6)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_lists("rStaminaDecTbl", "mDecTbl", Some(0x70), Some(8))]
#[case::a_lists_length("cStaminaDecList", "mStaminaDecList.mLength", Some(0x8), Some(0))]
#[case::a_lists_last_type("cStaminaDecList", "mExecuteType", Some(0x34), Some(16))]
#[case::an_amount("cStaminaDecParam", "mStamina", Some(0x8), Some(0))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
    #[case] offset: Option<usize>,
) {
    let rows = StaminaDecTbl::field_table(Layout::Pc);
    let found = row(&rows, record, name);
    assert_eq!((found.member_offset, found.offset), (member_offset, offset));
}
