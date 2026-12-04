//! The map classes: rGUIMapSetting (with and without each floor's shape), rFieldMapData,
//! rMapSpotData and rMapSpotStageList read and write back with the counts the writer computes;
//! a shape of another class, a count past the end, a cut file and a trailing byte are refused;
//! and another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::layout_group::AreaHitShape;
use ddon_client::map::spot::{MapSpotData, MapSpotStageList, Spot, SpotStage, SpotStages, Spots};
use ddon_client::map::{
    FieldMapData, FieldMapPoint, FieldMapPoints, GuiMapSetting, MapData, MapSetting, SHAPE_CLASS,
};
use ddon_client::tbl2::types::{Array, Bool, F32, List};
use ddon_client::{Error, FieldRow, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// rGUIMapSetting's bytes from the magic to the floor count.
const GMP_HEAD: usize = 8 + 8 + 16 + 16 + 12 + 1;

fn shape() -> AreaHitShape {
    AreaHitShape {
        name: Text::from("floor 0"),
        check_angle: 0.0,
        check_range: 1.5,
        check_toward: -0.0,
        angle_flag: Bool(false),
        toward_flag: Bool(true),
        shape_type: 0,
        zone: None,
    }
}

/// A map setting with one floor per entry of `shapes`, each with a shape where it says so.
fn gmp(shapes: &[bool]) -> GuiMapSetting {
    GuiMapSetting::V6(MapSetting {
        center: Array([F32(1049.0), F32(1136.0)]),
        floor_base_id: -1,
        floor_base_size_id: 0,
        texture_num_x: 4,
        texture_num_y: 4,
        rect: [0, -10, i32::MAX, i32::MIN],
        foundation_scale: F32(25.0),
        offset_pos_x: F32(-0.0),
        offset_pos_y: F32(0.5),
        use_id_tex: Bool(true),
        data: List(
            shapes
                .iter()
                .zip(0..)
                .map(|(&has, floor_id)| MapData {
                    shape: has.then(shape),
                    floor_id,
                })
                .collect(),
        ),
    })
}

fn point(id: u32) -> FieldMapPoint {
    FieldMapPoint {
        kind: 3,
        mess_id: -1,
        id,
        stage_no: 200,
        point: Array([F32(0.25), F32(-512.0)]),
        world_pos: Array([F32(1.0), F32(2.0), F32(-3.0)]),
        disp_wide_map: Bool(id % 2 == 0),
        quest_id: u32::MAX,
    }
}

fn fmd(count: u32) -> FieldMapData {
    FieldMapData::V18(FieldMapPoints {
        data: List((0..count).map(point).collect()),
    })
}

fn msd(count: u32) -> MapSpotData {
    MapSpotData::V0(Spots {
        data: List(
            (0..count)
                .map(|mess_id| Spot {
                    pos: Array([F32(-1.0), F32(0.0), F32(1.0e6)]),
                    mess_id,
                    floor_no: -1,
                    group_no: 7,
                    floor_check: Bool(mess_id == 0),
                })
                .collect(),
        ),
    })
}

fn msl(stages: &[i32]) -> MapSpotStageList {
    MapSpotStageList::V0(SpotStages {
        data: List(
            stages
                .iter()
                .map(|&stage_no| SpotStage { stage_no })
                .collect(),
        ),
    })
}

#[rstest]
#[case::no_floor(&[], 0)]
#[case::a_floor_with_its_shape(&[true], 1)]
#[case::a_floor_with_no_shape(&[false], 1)]
#[case::many_floors(&[true, false, true], 3)]
fn a_map_setting_round_trips(#[case] shapes: &[bool], #[case] floors: u32) {
    let model = gmp(shapes);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, GMP_HEAD), floors);
    if let Some(&has) = shapes.first() {
        assert_eq!(word(&bytes, GMP_HEAD + 4), u32::from(has));
    }
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::no_point(0)]
#[case::one_point(1)]
#[case::many_points(4)]
fn a_field_map_round_trips(#[case] count: u32) {
    let model = fmd(count);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, 8), count);
    assert_eq!(bytes.len(), 12 + 41 * usize::try_from(count).expect("few"));
}

#[rstest]
#[case::no_spot(0)]
#[case::one_spot(1)]
#[case::many_spots(3)]
fn a_map_spot_file_round_trips(#[case] count: u32) {
    let bytes = round_trip(&msd(count));
    assert_eq!(word(&bytes, 8), count);
    assert_eq!(bytes.len(), 12 + 25 * usize::try_from(count).expect("few"));
}

#[rstest]
#[case::no_stage(&[])]
#[case::one_stage(&[200])]
#[case::many_stages(&[100, -1, i32::MAX])]
fn a_map_spot_stage_list_round_trips(#[case] stages: &[i32]) {
    let bytes = round_trip(&msl(stages));
    assert_eq!(bytes.len(), 12 + 4 * stages.len());
}

/// The shape's class name: the floor count and the presence word come before it.
const SHAPE_NAME: usize = GMP_HEAD + 8;

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rGUIMapSetting", at: 0 })]
#[case::a_floor_count_past_the_end(
    |b: Vec<u8>| set_word(b, GMP_HEAD, 1000),
    Error::Truncated { what: "a list's count", at: GMP_HEAD }
)]
#[case::a_shape_of_another_class(
    |mut b: Vec<u8>| { b[SHAPE_NAME] = b'X'; b },
    SHAPE_CLASS
)]
#[case::a_presence_word_of_2(
    |b: Vec<u8>| set_word(b, GMP_HEAD + 4, 2),
    Error::Unexpected { what: "a bool", at: GMP_HEAD + 4, found: 2, expected: 1 }
)]
#[case::a_cut_floor(
    |mut b: Vec<u8>| { b.truncate(b.len() - 1); b },
    Error::Truncated { what: "rGUIMapSetting", at: 0 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 112, count: 1 }
)]
fn a_malformed_map_setting_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = gmp(&[true]).write(Layout::Pc).expect("writes");
    assert_eq!(
        GuiMapSetting::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[rstest]
#[case::a_spot_count_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 1000),
    Error::Truncated { what: "a list's count", at: 8 }
)]
#[case::a_floor_check_of_2(
    |mut b: Vec<u8>| { b[12 + 24] = 2; b },
    Error::Unexpected { what: "a bool", at: 36, found: 2, expected: 1 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 37, count: 1 }
)]
fn a_malformed_map_spot_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = msd(1).write(Layout::Pc).expect("writes");
    assert_eq!(MapSpotData::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::map_setting(with_version(&gmp(&[true]), 5).0.map(|m| m.version_status(&ddon_client::Layout::Pc.into())), 5)]
#[case::field_map(with_version(&fmd(1), 17).0.map(|m| m.version_status(&ddon_client::Layout::Pc.into())), 17)]
#[case::map_spots(with_version(&msd(1), 1).0.map(|m| m.version_status(&ddon_client::Layout::Pc.into())), 1)]
#[case::spot_stages(with_version(&msl(&[1]), 2).0.map(|m| m.version_status(&ddon_client::Layout::Pc.into())), 2)]
fn another_version_is_unknown(#[case] status: Result<VersionStatus, Error>, #[case] version: u32) {
    assert_eq!(status, Ok(VersionStatus::Uncited(version)));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&fmd(2), 17);
    let model = read.expect("reads");
    assert_eq!(
        model,
        FieldMapData::Unknown {
            version: 17,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

fn gmp_rows() -> Vec<FieldRow> {
    GuiMapSetting::field_table(Layout::Pc)
}

fn fmd_rows() -> Vec<FieldRow> {
    FieldMapData::field_table(Layout::Pc)
}

fn msd_rows() -> Vec<FieldRow> {
    MapSpotData::field_table(Layout::Pc)
}

fn msl_rows() -> Vec<FieldRow> {
    MapSpotStageList::field_table(Layout::Pc)
}

#[rstest]
#[case::the_floors(gmp_rows, "rGUIMapSetting", "mArray", Some(0x70))]
#[case::a_floor(gmp_rows, "rGUIMapSetting::cData", "mFloorId", Some(0x14))]
#[case::a_shape(gmp_rows, "AreaHitShape", "mName", Some(0x8))]
#[case::a_point(fmd_rows, "rFieldMapData::Data", "mQuestId", Some(0x48))]
#[case::a_spot(msd_rows, "rMapSpotData::Data", "mFloorCheck", Some(0x2c))]
#[case::a_stage(msl_rows, "rMapSpotStageList::Data", "mStageNo", Some(0x8))]
fn the_field_table_names_each_member(
    #[case] rows: fn() -> Vec<FieldRow>,
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    assert_eq!(row(&rows(), record, name).member_offset, member_offset);
}
