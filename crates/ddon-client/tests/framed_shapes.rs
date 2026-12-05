//! The framed classes of the other shapes: counted values (`readDataArray`) in a record, a
//! `u16` version, and a load that compares nothing, its every value kept. Each file with no
//! record, one or many reads and writes back; another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::catalog::{self, Kind};
use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::framed::{
    AIPawnAutoMotionTbl, CAIPawnAutoMotionNode, CPoint, JobTutorialQuestList,
    JobTutorialQuestListV1, RJobTutorialQuestListCQuestId, RTutorialQuestGroupCGroup,
    RTutorialQuestGroupCGroupCQuestId, RWaypoint2CRoute2, RWaypointCPoint, RWaypointCRoute,
    TutorialQuestGroup, TutorialQuestGroupV1, Waypoint, Waypoint2, Waypoint2V1, WaypointV2,
};
use ddon_client::tbl2::types::{Array, F32, List, Words};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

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
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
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
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(2)
    );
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
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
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

fn route2(n: i32) -> RWaypoint2CRoute2 {
    RWaypoint2CRoute2 {
        point_idx: List((0..n).collect()),
        weight: List((0..n).map(|_| F32(0.25)).collect()),
    }
}

fn waypoints2(routes: i32) -> Waypoint2 {
    Waypoint2::V1(Box::new(Waypoint2V1 {
        point_list: List(vec![CPoint {
            pos: Array([F32(1.0), F32(2.0), F32(3.0)]),
            radius: F32(4.0),
        }]),
        route_list2: List((0..routes).map(route2).collect()),
    }))
}

fn groups(records: u32) -> TutorialQuestGroup {
    TutorialQuestGroup::V1(Box::new(TutorialQuestGroupV1 {
        groups: List(
            (0..records)
                .map(|n| RTutorialQuestGroupCGroup {
                    group_id: n,
                    quest_ids: List(
                        (0..n)
                            .map(|id| RTutorialQuestGroupCGroupCQuestId { id })
                            .collect(),
                    ),
                })
                .collect(),
        ),
    }))
}

#[rstest]
#[case::no_route(0, 32)]
#[case::one_route_of_no_point(1, 40)]
#[case::many_routes_of_many_points(3, 80)]
fn a_waypoint2_file_round_trips_with_its_counts(#[case] routes: i32, #[case] size: usize) {
    let bytes = round_trip(&waypoints2(routes));
    assert_eq!(word(&bytes, 0), 0x0032_5057, "WP2\\0");
    assert_eq!(word(&bytes, 4), 1, "the version");
    assert_eq!(word(&bytes, 28), u32::try_from(routes).expect("few"));
    assert_eq!(bytes.len(), size);
}

#[rstest]
#[case::no_group(0, 10)]
#[case::one_group_of_no_quest(1, 18)]
#[case::many_groups_of_many_quests(3, 46)]
fn a_tutorial_quest_group_file_round_trips_with_its_counts(
    #[case] records: u32,
    #[case] size: usize,
) {
    let model = groups(records);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, 0), 0x0047_5154, "TQG\\0");
    assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 1, "the version");
    assert_eq!(word(&bytes, 6), records, "the group count");
    assert_eq!(bytes.len(), size);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn another_u32_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&waypoints2(1), 2);
    let model = read.expect("reads");
    let kept = Waypoint2::Unknown {
        version: 2,
        bytes: Rest(bytes[8..].to_vec()),
    };
    assert_eq!(model, kept);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(2)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

/// A class's file of two records, as its extension's reader takes it.
fn file_of(extension: &str) -> Vec<u8> {
    let written = match extension {
        "wpt" => waypoints(2).write(Layout::Pc),
        "wp2" => waypoints2(2).write(Layout::Pc),
        "jtq" => quests(2).write(Layout::Pc),
        "tqg" => groups(2).write(Layout::Pc),
        _ => motions(2).write(Layout::Pc),
    };
    written.expect("writes")
}

fn truncated(mut bytes: Vec<u8>) -> Vec<u8> {
    bytes.truncate(bytes.len() - 1);
    bytes
}

fn magic(why: &str) -> Error {
    Error::Binary {
        at: Some(0),
        why: why.to_owned(),
    }
}

#[rstest]
#[case::a_waypoint_of_a_wrong_magic("wpt", |b| set_word(b, 0, 0x0054_5058), magic("the magic is 5525592"))]
#[case::a_waypoint_truncated("wpt", truncated, Error::Truncated { what: "rWaypoint", at: 0 })]
#[case::a_waypoint2_of_a_wrong_magic("wp2", |b| set_word(b, 0, 0x0032_5058), magic("the magic is 3297368"))]
#[case::a_waypoint2_truncated("wp2", truncated, Error::Truncated { what: "rWaypoint2", at: 0 })]
#[case::a_job_tutorial_list_of_a_wrong_magic("jtq", |b| set_word(b, 0, 0x0051_544b), magic("the magic is 5329995"))]
#[case::a_job_tutorial_list_truncated("jtq", truncated, Error::Truncated { what: "rJobTutorialQuestList", at: 0 })]
#[case::a_quest_group_of_a_wrong_magic("tqg", |b| set_word(b, 0, 0x0047_5155), magic("the magic is 4673877"))]
#[case::a_quest_group_truncated("tqg", truncated, Error::Truncated { what: "rTutorialQuestGroup", at: 0 })]
#[case::a_motion_table_truncated("pam", truncated, Error::Truncated { what: "rAIPawnAutoMotionTbl", at: 0 })]
fn a_malformed_file_of_each_class_is_refused(
    #[case] extension: &str,
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let class = catalog::by_extension(extension).expect("a class the crate reads");
    let Kind::Resource(id) = class.kind;
    let read = id.read(&spoil(file_of(extension)), Layout::Pc);
    assert_eq!(read.err(), Some(expected));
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
