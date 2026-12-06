//! The framed classes: a file with no record array, and one whose array is empty, holds one
//! record or many, reads and writes back with the count the writer computes; another version is
//! kept as bytes; a wrong magic and a truncated record are refused by name.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::framed::{
    QuestMarkerInfo, QuestMarkerInfoV1, RQuestMarkerInfoCInfo, WeatherStageInfo, WeatherStageInfoV7,
};
use ddon_client::tbl2::types::{Array, F32, List, ResPtr, ResourceRef};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn info(unique_id: u32) -> RQuestMarkerInfoCInfo {
    RQuestMarkerInfoCInfo {
        pos: Array([F32(-1_250.5), F32(0.0), F32(3_600.25)]),
        group_no: 2,
        unique_id,
    }
}

fn markers(records: usize) -> QuestMarkerInfo {
    QuestMarkerInfo::V1(Box::new(QuestMarkerInfoV1 {
        stage_no: 960,
        info_list: List(
            (0..records)
                .map(|n| info(u32::try_from(n).expect("few")))
                .collect(),
        ),
    }))
}

fn resource(class: &[u8], path: &[u8]) -> ResPtr {
    ResPtr(Some(ResourceRef {
        class: Text::from(class),
        path: Text::from(path),
    }))
}

fn sky() -> WeatherStageInfo {
    WeatherStageInfo::V7(Box::new(WeatherStageInfoV7 {
        mp_sky_res: resource(b"rSky", br"scr\sky\sky_def"),
        mp_ref_sky_res: ResPtr(None),
        mp_model_scheduler: resource(b"rScheduler", br"scr\sky\sky_def_sdl"),
        mp_star_model: ResPtr(None),
        mp_star_tex: ResPtr(None),
        mp_star_catalog: ResPtr(None),
        star_size: F32(1.0),
        starry_sky_intensity: F32(0.5),
        star_twinkle_amplitude: F32(-0.0),
        env_map_base_color: Array([Array([F32(0.25); 3]), Array([F32(1.0); 3])]),
        env_map_blend_color_scale: Array([F32(2.0), F32(0.0)]),
    }))
}

#[rstest]
#[case::an_empty_array(0)]
#[case::one_record(1)]
#[case::many_records(3)]
fn a_record_array_round_trips_with_its_count(#[case] records: usize) {
    let model = markers(records);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, 0), 0x0049_4d51, "the magic");
    assert_eq!(word(&bytes, 4), 1, "the version");
    assert_eq!(word(&bytes, 12) as usize, records, "the record count");
    assert_eq!(bytes.len(), 16 + 20 * records);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn a_class_with_no_array_round_trips() {
    let bytes = round_trip(&sky());
    assert_eq!(word(&bytes, 0), 0x5f49_5357, "the magic");
    assert_eq!(word(&bytes, 4), 7, "the version");
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&markers(1), 2);
    let model = read.expect("reads");
    assert_eq!(
        model,
        QuestMarkerInfo::Unknown {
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
#[case::a_wrong_magic(
    |b: Vec<u8>| set_word(b, 0, 0x0049_4d52),
    Error::Binary { at: Some(0), why: "the magic is 4803922".to_owned() }
)]
#[case::a_truncated_record(
    |mut b: Vec<u8>| { b.truncate(b.len() - 1); b },
    Error::Truncated { what: "rQuestMarkerInfo", at: 0 }
)]
#[case::a_count_past_the_end(
    |b: Vec<u8>| set_word(b, 12, 1000),
    Error::Truncated { what: "a list's count", at: 12 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 56, count: 1 }
)]
fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = markers(2).write(Layout::Pc).expect("writes");
    assert_eq!(
        QuestMarkerInfo::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[rstest]
#[case::the_magic("rQuestMarkerInfo", "magic", None)]
#[case::the_stage("rQuestMarkerInfo", "mStageNo", Some(0x70))]
#[case::a_record("rQuestMarkerInfo::cInfo", "mUniqueId", Some(0xc))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = QuestMarkerInfo::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}
