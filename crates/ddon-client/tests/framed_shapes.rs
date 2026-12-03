//! The framed classes of the other shapes: counted values (`readDataArray`) in a record, a
//! `u16` version, and a load that compares nothing, its every value kept. Each file with no
//! record, one or many reads and writes back; another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::framed::{
    AIPawnAutoMotionTbl, CAIPawnAutoMotionNode, JobTutorialQuestList, JobTutorialQuestListV1,
    RJobTutorialQuestListCQuestId, RWaypointCPoint, RWaypointCRoute, Waypoint, WaypointV2,
};
use ddon_client::tbl2::types::{Array, F32, List, Words};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, word};

fn route(n: i32) -> RWaypointCRoute {
    RWaypointCRoute {
        point_idx: List(vec![n, n + 1, -1, -1]),
        weight: List(vec![F32(1.0), F32(0.5), F32(0.0), F32(0.0)]),
    }
}

fn waypoints(routes: i32) -> Waypoint {
    Waypoint::V2(Box::new(WaypointV2 {
        point_list: List(vec![RWaypointCPoint {
            pos: Array([F32(10.0), F32(0.0), F32(-25.5)]),
            radius: F32(3.0),
        }]),
        route_list: List((0..routes).map(route).collect()),
    }))
}

fn quests(records: u32) -> JobTutorialQuestList {
    JobTutorialQuestList::V1(Box::new(JobTutorialQuestListV1 {
        job_tutorial_list: List(
            (0..records)
                .map(|n| RJobTutorialQuestListCQuestId {
                    quest_id: 60_000_000 + n,
                })
                .collect(),
        ),
    }))
}

fn motions(records: u32) -> AIPawnAutoMotionTbl {
    AIPawnAutoMotionTbl {
        unused: 0x004d_4150,
        unused_2: 3,
        array: List(
            (0..records)
                .map(|n| CAIPawnAutoMotionNode {
                    e_mot_action_no: n,
                    mot_type: 1,
                    group_no: 2,
                    group_select_type: 0,
                    begin_min_frame: F32(0.0),
                    begin_max_frame: F32(30.0),
                    enable_situation: Words(vec![0xffff_0000, 1]),
                    wait_move_type: 4,
                })
                .collect(),
        ),
    }
}

#[rstest]
#[case::no_route(0)]
#[case::one_route(1)]
#[case::many_routes(3)]
fn counted_values_round_trip_with_their_counts(#[case] routes: i32) {
    let bytes = round_trip(&waypoints(routes));
    assert_eq!(word(&bytes, 0), 0x0054_5057, "WPT\\0");
    assert_eq!(word(&bytes, 4), 2, "the version");
    // The point list (a count and one point of 16 bytes), then the route count.
    assert_eq!(word(&bytes, 28), u32::try_from(routes).expect("few"));
    if routes > 0 {
        assert_eq!(word(&bytes, 32), 4, "the first route's index count");
        assert_eq!(word(&bytes, 52), 4, "its weight count");
    }
    assert_eq!(bytes.len(), 32 + 40 * usize::try_from(routes).expect("few"));
}

#[rstest]
#[case::no_record(0)]
#[case::one_record(1)]
#[case::many_records(3)]
fn a_u16_version_round_trips(#[case] records: u32) {
    let model = quests(records);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, 0), 0x0051_544a, "JTQ\\0");
    assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 1, "the version");
    assert_eq!(bytes.len(), 10 + 4 * records as usize);
    assert_eq!(model.version_status(), VersionStatus::Season2);
}

#[test]
fn another_u16_version_is_kept_as_bytes() {
    let mut bytes = quests(1).write(Layout::Pc).expect("writes");
    bytes[4..6].copy_from_slice(&2_u16.to_le_bytes());
    let model = JobTutorialQuestList::read(&bytes, Layout::Pc).expect("reads");
    let kept = JobTutorialQuestList::Unknown {
        version: 2,
        bytes: Rest(bytes[6..].to_vec()),
    };
    assert_eq!(model, kept);
    assert_eq!(model.version_status(), VersionStatus::Unknown(2));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::no_record(0)]
#[case::one_record(1)]
#[case::many_records(3)]
fn a_load_that_compares_nothing_keeps_every_word(#[case] records: u32) {
    let model = motions(records);
    let bytes = round_trip(&model);
    assert_eq!((word(&bytes, 0), word(&bytes, 4)), (0x004d_4150, 3));
    assert_eq!(word(&bytes, 8), records, "the record count");
    assert_eq!(model.version_status(), VersionStatus::Season2);
}

#[test]
fn any_word_where_a_load_compares_nothing_reads() {
    let bytes = set_word(motions(1).write(Layout::Pc).expect("writes"), 4, 99);
    let model = AIPawnAutoMotionTbl::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(model.unused_2, 99);
}

#[rstest]
#[case::a_route_count_past_the_end(
    |b: Vec<u8>| set_word(b, 32, 1000),
    Error::Truncated { what: "a list's count", at: 32 }
)]
#[case::a_truncated_weight(
    |mut b: Vec<u8>| { b.truncate(b.len() - 1); b },
    Error::Truncated { what: "rWaypoint", at: 0 }
)]
fn a_malformed_waypoint_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = waypoints(1).write(Layout::Pc).expect("writes");
    assert_eq!(Waypoint::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::the_version("rJobTutorialQuestList", "version", "u16")]
#[case::counted_indices("rWaypoint::cRoute", "mPointIdx", "s32[]")]
#[case::counted_weights("rWaypoint::cRoute", "mWeight", "f32[]")]
fn the_field_table_gives_each_shape_its_kind(
    #[case] record: &str,
    #[case] name: &str,
    #[case] kind: &str,
) {
    let rows = match record {
        "rJobTutorialQuestList" => JobTutorialQuestList::field_table(Layout::Pc),
        _ => Waypoint::field_table(Layout::Pc),
    };
    assert_eq!(row(&rows, record, name).kind, kind);
}
