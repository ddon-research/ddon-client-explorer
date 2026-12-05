//! rEditStageParam: version 12 reads and writes back with the counts the writer computes, a
//! count past the end, a cut file and a trailing byte are refused, and another version is kept
//! as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::Text;
use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::dti::ResPathId;
use ddon_client::edit_stage::{EditStageParam, Info, Params, StageList, WeatherData};
use ddon_client::tbl2::types::{Array, F32, List};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn weather(weather_id: u32, hour: u32) -> WeatherData {
    WeatherData {
        weather_id,
        hour,
        minite: 30,
    }
}

fn info(model_sdl: &str) -> Info {
    Info {
        model_sdl: Text::from(model_sdl),
        filter_sdl: Text::from(""),
        light_sdl: Text::from("scr\\lb\\lb000\\sdl\\lb000_l00"),
        om_list_sdl: Text::from(&[0x83, 0x65][..]),
        reverb: 4,
        pl_pos: Array([F32(1.0), F32(-0.0), F32(2.5)]),
        pl_rot_y: F32(-3.25),
        weather_stage_info: Text::from("WeatherStageInfo"),
        weather_param_info: Text::from("WeatherParamInfo"),
        weather_data: Array([weather(1, 6), weather(2, 18)]),
        sky_wep: ResPathId(0x1234_5678_9abc_def0),
        room_wep: ResPathId(0),
        epv: ResPathId(u64::MAX),
        epv_index_always: 0,
        epv_index_day: 1,
        epv_index_night: -1,
        flag: 0x8000_0001,
    }
}

fn list(first: i8) -> StageList {
    StageList {
        list_tbl: [first, 1, 2, -1, -1, -1, -1, i8::MIN],
    }
}

fn v12(infos: usize, lists: usize) -> EditStageParam {
    EditStageParam::V12(Params {
        infos: List(vec![info("scr\\lb\\lb000\\sdl\\lb000_m00"); infos]),
        lists: List(
            (0..lists)
                .map(|n| list(i8::try_from(n).expect("few")))
                .collect(),
        ),
    })
}

#[rstest]
#[case::empty(0, 0)]
#[case::one_of_each(1, 1)]
#[case::many_stages_no_list(3, 0)]
#[case::no_stage_many_lists(0, 4)]
#[case::many_of_each(2, 3)]
fn an_edit_stage_file_round_trips(#[case] infos: usize, #[case] lists: usize) {
    let model = v12(infos, lists);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, 8), u32::try_from(infos).expect("few"));
    let list_count = bytes.len() - 4 - 8 * lists;
    assert_eq!(word(&bytes, list_count), u32::try_from(lists).expect("few"));
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rEditStageParam", at: 0 })]
#[case::an_info_count_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 1000),
    Error::Truncated { what: "a list's count", at: 8 }
)]
#[case::a_cut_list(
    |mut b: Vec<u8>| { b.truncate(b.len() - 1); b },
    Error::Truncated { what: "rEditStageParam", at: 0 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 24, count: 1 }
)]
fn a_malformed_edit_stage_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = v12(0, 1).write(Layout::Pc).expect("writes");
    assert_eq!(
        EditStageParam::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&v12(1, 1), 11);
    let model = read.expect("reads");
    assert_eq!(
        model,
        EditStageParam::Unknown {
            version: 11,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(11)
    );
    assert_eq!(model.params(), None);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_stages("rEditStageParam", "mpArrayInfo", Some(0x70))]
#[case::a_resource("rEditStageParam::Info", "mpEpv", Some(0x1e8))]
#[case::a_weather("rEditStageParam::Info::WeatherData", "mMinite", Some(0x10))]
#[case::a_list("rEditStageParam::List", "mListTbl", Some(0x8))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = EditStageParam::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}
