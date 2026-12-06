//! rStageAdjoinList: versions 4 and 3 read and write back with the counts the writer computes,
//! a count past the end and a trailing byte are refused, and another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::stage_adjoin::{
    AdjoinInfo, AdjoinInfoV3, AdjoinList, AdjoinListV3, JumpPosition, StageAdjoinList,
};
use ddon_client::tbl2::types::{Array, F32, List};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn position(quest_id: u32) -> JumpPosition {
    JumpPosition {
        pos: Array([F32(1.5), F32(-0.0), F32(-280_083.0)]),
        quest_id,
        flag_id: quest_id / 2,
    }
}

fn adjoin(indices: &[u16]) -> AdjoinInfo {
    AdjoinInfo {
        indices: List(indices.to_vec()),
        destination_stage_no: 201,
        next_stage_no: 100,
        priority: 3,
    }
}

fn v4(adjoins: Vec<AdjoinInfo>, positions: usize) -> StageAdjoinList {
    StageAdjoinList::V4(AdjoinList {
        stage_no: 100,
        adjoins: List(adjoins),
        jump_positions: List(
            (0..positions)
                .map(|n| position(u32::try_from(n).expect("few")))
                .collect(),
        ),
    })
}

fn v3(positions: usize, words: u32) -> StageAdjoinList {
    StageAdjoinList::V3(AdjoinListV3 {
        stage_no: -1,
        adjoins: List(vec![AdjoinInfoV3 {
            destination_stage_no: 952,
            next_stage_no: 905,
            jump_positions: List(vec![position(70_020_001); positions]),
            quest_id: words,
            flag_id: words + 1,
            priority: 1,
        }]),
    })
}

#[rstest]
#[case::empty(v4(vec![], 0), VersionStatus::Expected, 0)]
#[case::one(v4(vec![adjoin(&[0])], 1), VersionStatus::Expected, 1)]
#[case::many(v4(vec![adjoin(&[0, 1]), adjoin(&[]), adjoin(&[2])], 3), VersionStatus::Expected, 3)]
#[case::version_3(v3(0, 0), VersionStatus::Expected, 1)]
#[case::version_3_with_words(v3(2, 7), VersionStatus::Expected, 1)]
fn an_adjoin_list_round_trips(
    #[case] model: StageAdjoinList,
    #[case] status: VersionStatus,
    #[case] adjoins: u32,
) {
    let bytes = round_trip(&model);
    let at = if matches!(model, StageAdjoinList::V4(_)) {
        10
    } else {
        12
    };
    assert_eq!(word(&bytes, at), adjoins, "the adjoin count");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        status
    );
}

#[test]
fn version_4_counts_its_positions() {
    let bytes = v4(vec![adjoin(&[1, 0])], 2)
        .write(Layout::Pc)
        .expect("writes");
    let index_count = word(&bytes, 14);
    let position_count = word(&bytes, 14 + 4 + 4 + 5);
    assert_eq!((index_count, position_count), (2, 2));
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rStageAdjoinList", at: 0 })]
#[case::an_adjoin_count_past_the_end(
    |b: Vec<u8>| set_word(b, 10, 1000),
    Error::Truncated { what: "a list's count", at: 10 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 49, count: 1 }
)]
fn a_malformed_adjoin_list_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = v4(vec![adjoin(&[0])], 1).write(Layout::Pc).expect("writes");
    assert_eq!(
        StageAdjoinList::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&v4(vec![], 0), 2);
    let model = read.expect("reads");
    assert_eq!(
        model,
        StageAdjoinList::Unknown {
            version: 2,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(2)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_stage("rStageAdjoinList", "mStageNo", Some(0xb0))]
#[case::an_adjoin("rStageAdjoinList::cAdjoinInfo", "mPriority", Some(0x2c))]
#[case::a_position("rStageAdjoinList::cJumpPosition", "mFlagId", Some(0x24))]
#[case::version_3("rStageAdjoinList::cAdjoinInfo version 3", "mPriority", None)]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = StageAdjoinList::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}
