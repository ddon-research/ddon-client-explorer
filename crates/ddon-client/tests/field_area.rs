//! The field area classes: rFieldAreaAdjoinList and rFieldAreaList read and write back with
//! the counts the writer computes, a count past the end, a cut file and a trailing byte are
//! refused, and another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::field_area::{
    AdjoinInfo, AdjoinList, FieldAreaAdjoinList, FieldAreaInfo, FieldAreaList, FieldAreas, Position,
};
use ddon_client::tbl2::types::{Array, F32, List};
use ddon_client::{Error, FieldRow, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn position(quest_id: u32) -> Position {
    Position {
        pos: Array([F32(-2.5), F32(-0.0), F32(7.0e3)]),
        quest_id,
        flag_id: quest_id ^ 1,
    }
}

/// An adjoin list with one adjoin per entry of `positions`, each with that many positions.
fn faa(positions: &[u32]) -> FieldAreaAdjoinList {
    FieldAreaAdjoinList::V2(AdjoinList {
        field_area_id: -3,
        adjoins: List(
            positions
                .iter()
                .map(|&count| AdjoinInfo {
                    destination_stage_no: 200,
                    next_stage_no: -1,
                    positions: List((0..count).map(position).collect()),
                    priority: 255,
                })
                .collect(),
        ),
    })
}

fn area(stages: &[i32], belong: &[i32]) -> FieldAreaInfo {
    FieldAreaInfo {
        field_area_id: 1,
        gmd_idx: u32::MAX,
        land_id: 2,
        area_id: u16::MAX,
        stage_no_list: List(stages.to_vec()),
        belong_stage_no_list: List(belong.to_vec()),
    }
}

fn fal(areas: Vec<FieldAreaInfo>) -> FieldAreaList {
    FieldAreaList::V2(FieldAreas { areas: List(areas) })
}

#[rstest]
#[case::no_adjoin(&[], 0)]
#[case::an_adjoin_with_no_position(&[0], 1)]
#[case::an_adjoin_with_one_position(&[1], 1)]
#[case::many_adjoins(&[2, 0, 3], 3)]
fn an_adjoin_list_round_trips(#[case] positions: &[u32], #[case] adjoins: u32) {
    let model = faa(positions);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, 10), adjoins);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::no_area(vec![])]
#[case::an_area_with_no_stage(vec![area(&[], &[])])]
#[case::an_area_with_stages(vec![area(&[200], &[201, 202])])]
#[case::many_areas(vec![area(&[1], &[]), area(&[], &[2]), area(&[3, 4], &[5])])]
fn a_field_area_list_round_trips(#[case] areas: Vec<FieldAreaInfo>) {
    let count = u32::try_from(areas.len()).expect("few");
    let bytes = round_trip(&fal(areas));
    assert_eq!(word(&bytes, 8), count);
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rFieldAreaAdjoinList", at: 0 })]
#[case::an_adjoin_count_past_the_end(
    |b: Vec<u8>| set_word(b, 10, 1000),
    Error::Truncated { what: "a list's count", at: 10 }
)]
#[case::a_position_count_past_the_end(
    |b: Vec<u8>| set_word(b, 18, 1000),
    Error::Truncated { what: "a list's count", at: 18 }
)]
#[case::a_cut_priority(
    |mut b: Vec<u8>| { b.truncate(b.len() - 1); b },
    Error::Truncated { what: "rFieldAreaAdjoinList", at: 0 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 43, count: 1 }
)]
fn a_malformed_adjoin_list_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = faa(&[1]).write(Layout::Pc).expect("writes");
    assert_eq!(
        FieldAreaAdjoinList::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[rstest]
#[case::adjoin_list(with_version(&faa(&[1]), 1).0.map(|m| m.version_status(&ddon_client::Layout::Pc.into())), 1)]
#[case::area_list(with_version(&fal(vec![area(&[1], &[2])]), 3).0.map(|m| m.version_status(&ddon_client::Layout::Pc.into())), 3)]
fn another_version_is_unknown(#[case] status: Result<VersionStatus, Error>, #[case] version: u32) {
    assert_eq!(status, Ok(VersionStatus::Uncited(version)));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&fal(vec![area(&[1], &[2])]), 3);
    let model = read.expect("reads");
    assert_eq!(
        model,
        FieldAreaList::Unknown {
            version: 3,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

fn faa_rows() -> Vec<FieldRow> {
    FieldAreaAdjoinList::field_table(Layout::Pc)
}

fn fal_rows() -> Vec<FieldRow> {
    FieldAreaList::field_table(Layout::Pc)
}

#[rstest]
#[case::the_area(faa_rows, "rFieldAreaAdjoinList", "mFieldAreaId", Some(0x7c))]
#[case::an_adjoin(faa_rows, "rFieldAreaAdjoinList::cAdjoinInfo", "mPriority", Some(0x2c))]
#[case::a_position(
    faa_rows,
    "rFieldAreaAdjoinList::cAdjoinInfo::cVector3",
    "mFlagId",
    Some(0x24)
)]
#[case::an_area(fal_rows, "rFieldAreaList::cFieldAreaInfo", "mAreaId", Some(0x56))]
fn the_field_table_names_each_member(
    #[case] rows: fn() -> Vec<FieldRow>,
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    assert_eq!(row(&rows(), record, name).member_offset, member_offset);
}
