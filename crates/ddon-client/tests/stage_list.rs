//! rStageList: a list reads and writes back with no, one and many stages, a stage is found by
//! its number with its message and type, a malformed file is refused, and another version is
//! kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::stage_list::{Info, StageList, Stages};
use ddon_client::tbl2::types::List;
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn stage(stage_no: u32, message_id: u32) -> Info {
    Info {
        stage_no,
        stage_type: 1,
        recommend_level: 20,
        message_id,
        version: 8224,
    }
}

fn list(stages: Vec<Info>) -> StageList {
    StageList::V34(Stages {
        stages: List(stages),
    })
}

#[rstest]
#[case::empty(vec![], 12)]
#[case::one(vec![stage(200, 1)], 12 + 17)]
#[case::many(vec![stage(100, 0), stage(200, 1), stage(u32::MAX, u32::MAX)], 12 + 3 * 17)]
fn a_list_round_trips_17_bytes_a_stage(#[case] stages: Vec<Info>, #[case] len: usize) {
    let model = list(stages);
    assert_eq!(round_trip(&model).len(), len);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::present(200, Some((1, 1)))]
#[case::the_first_of_two(100, Some((0, 1)))]
#[case::absent(201, None)]
fn a_stage_is_found_by_its_number(#[case] stage_no: u32, #[case] found: Option<(u32, u32)>) {
    let stages = Stages {
        stages: List(vec![stage(100, 0), stage(200, 1), stage(100, 9)]),
    };
    assert_eq!(
        stages
            .by_stage_no(stage_no)
            .map(|info| (info.message_id, info.stage_type)),
        found
    );
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rStageList", at: 0 })]
#[case::a_count_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 1000),
    Error::Truncated { what: "a list's count", at: 8 }
)]
#[case::a_trailing_byte(|mut b: Vec<u8>| { b.push(0); b }, Error::Trailing { at: 29, count: 1 })]
fn a_malformed_list_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = list(vec![stage(200, 1)]).write(Layout::Pc).expect("writes");
    assert_eq!(StageList::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&list(vec![stage(200, 1)]), 33);
    let model = read.expect("reads");
    assert_eq!(
        model,
        StageList::Unknown {
            version: 33,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        (
            word(&bytes, 4),
            model.version_status(&ddon_client::Layout::Pc.into())
        ),
        (33, VersionStatus::Uncited(33))
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_message("mMessageId", Some(0x14))]
#[case::the_level("mRecommendLevel", Some(0x10))]
fn the_field_table_names_each_member(#[case] name: &str, #[case] member_offset: Option<usize>) {
    let rows = StageList::field_table(Layout::Pc);
    assert_eq!(
        row(&rows, "rStageList::Info", name).member_offset,
        member_offset
    );
}
