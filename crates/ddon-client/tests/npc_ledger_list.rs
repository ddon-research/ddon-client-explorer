//! rNpcLedgerList: an NPC ledger reads and writes back with the three lengths the writer
//! computes, a length past the end and a trailing byte are refused, and another version is
//! kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::npc_ledger_list::{Institution, InstitutionOpenData, Item, Ledger, NpcLedgerList};
use ddon_client::tbl2::types::List;
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn institution(opens: u32) -> Institution {
    Institution {
        institution_id: 18,
        institution_param: 141,
        open_list: List(
            (0..opens)
                .map(|flag_no| InstitutionOpenData { kind: 1, flag_no })
                .collect(),
        ),
    }
}

fn item(npc_id: u32, institutions: Vec<Institution>) -> Item {
    Item {
        npc_id,
        sex: 1,
        name_id: 3,
        class_name_id: 256,
        job_id: 0,
        finger: 0,
        voice_type: 7,
        unit_type: 4,
        unit_type_param: 768,
        institutions: List(institutions),
    }
}

fn ledger(items: Vec<Item>) -> NpcLedgerList {
    NpcLedgerList::V6(Ledger { items: List(items) })
}

/// The offset of the NPC count, after the magic and the version.
const ITEM_COUNT: usize = 8;
/// An NPC's width before its institutions' count.
const ITEM: usize = 21;
/// The offset of the first NPC's institution count.
const INSTITUTION_COUNT: usize = 12 + ITEM;
/// The offset of the first institution's open count.
const OPEN_COUNT: usize = INSTITUTION_COUNT + 4 + 8;

#[rstest]
#[case::no_npc(vec![], 0, 12)]
#[case::an_npc_of_no_institution(vec![item(1, vec![])], 1, 12 + ITEM + 4)]
#[case::one_institution_that_nothing_opens(
    vec![item(1, vec![institution(0)])],
    1,
    12 + ITEM + 4 + 12
)]
#[case::many(
    vec![item(1, vec![institution(2), institution(1)]), item(2, vec![]), item(3, vec![])],
    3,
    12 + 3 * (ITEM + 4) + 2 * 12 + 3 * 8
)]
fn a_ledger_round_trips(#[case] items: Vec<Item>, #[case] count: u32, #[case] length: usize) {
    let model = ledger(items);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, ITEM_COUNT), count, "the NPC count");
    assert_eq!(bytes.len(), length);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn the_writer_counts_the_institutions_and_what_opens_them() {
    let bytes = round_trip(&ledger(vec![item(1, vec![institution(2), institution(0)])]));
    assert_eq!(word(&bytes, INSTITUTION_COUNT), 2);
    assert_eq!(word(&bytes, OPEN_COUNT), 2);
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rNpcLedgerList", at: 0 })]
#[case::an_npc_count_past_the_end(
    |b: Vec<u8>| set_word(b, ITEM_COUNT, 1000),
    Error::Truncated { what: "a list's count", at: ITEM_COUNT }
)]
#[case::an_institution_count_past_the_end(
    |b: Vec<u8>| set_word(b, INSTITUTION_COUNT, 1000),
    Error::Truncated { what: "a list's count", at: INSTITUTION_COUNT }
)]
#[case::an_open_count_past_the_end(
    |b: Vec<u8>| set_word(b, OPEN_COUNT, 1000),
    Error::Truncated { what: "a list's count", at: OPEN_COUNT }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: OPEN_COUNT + 4 + 8, count: 1 }
)]
fn a_malformed_ledger_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = ledger(vec![item(1, vec![institution(1)])])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(
        NpcLedgerList::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&ledger(vec![item(1, vec![])]), 7);
    let model = read.expect("reads");
    assert_eq!(
        model,
        NpcLedgerList::Unknown {
            version: 7,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(7)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_npcs("rNpcLedgerList", "mArray", Some(0x70), Some(8))]
#[case::an_npcs_id("rNpcLedgerList::cItem", "mNpcId", Some(0x28), Some(0))]
#[case::an_npcs_unit_type_param("rNpcLedgerList::cItem", "mUnitTypeParam", Some(0x34), Some(17))]
#[case::an_npcs_institutions("rNpcLedgerList::cItem", "mInstitutionList", Some(0x8), Some(21))]
#[case::an_institution(
    "rNpcLedgerList::cItem::cInstitution",
    "mInstitutionOpenList",
    Some(0x8),
    Some(8)
)]
#[case::an_open_flag(
    "rNpcLedgerList::cItem::cInstitutionOpenData",
    "mFlagNo",
    Some(0xc),
    Some(4)
)]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
    #[case] offset: Option<usize>,
) {
    let rows = NpcLedgerList::field_table(Layout::Pc);
    let found = row(&rows, record, name);
    assert_eq!((found.member_offset, found.offset), (member_offset, offset));
}
