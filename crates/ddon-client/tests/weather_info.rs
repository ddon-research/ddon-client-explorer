//! rWeatherInfoTbl: a weather table's records read and write back with their script commands,
//! each command behind the DTI id of its class; a count past the end, an id no class has and a
//! trailing byte are refused, and another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

#[expect(
    dead_code,
    reason = "with_version sets the word after a magic, and this class starts with its version"
)]
mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::dti::class_id;
use ddon_client::tbl2::types::{Array, F32, List, Words};
use ddon_client::tbl2::{
    CWSCEpv, CWSCSound, CWSCSoundRnd, CWSCSoundVolume, CWSCTimer, CWeatherInfo, CWeatherScriptCmd,
    CWeatherScriptCmdByDti, Tbl2Body, WeatherInfoTbl,
};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, word};

/// The members every command reads first (`cWeatherScriptCmd::load`).
fn base() -> CWeatherScriptCmd {
    CWeatherScriptCmd {
        begin_frame: F32(1.5),
        end_frame: F32(-1.0),
        enable_stage_no: Array([1, 2, 3, 4, 5, 6, 7, 8]),
        disable_stage_no: Array([0; 8]),
    }
}

/// One command of each class, in the order of their DTI ids' variants.
fn every_command() -> Vec<CWeatherScriptCmdByDti> {
    let CWeatherScriptCmd {
        begin_frame,
        end_frame,
        enable_stage_no,
        disable_stage_no,
    } = base();
    vec![
        CWeatherScriptCmdByDti::CWSCEpv(CWSCEpv {
            begin_frame,
            end_frame,
            enable_stage_no: enable_stage_no.clone(),
            disable_stage_no: disable_stage_no.clone(),
            resource: 0x1bcc_4966_8a64_f811,
            index_no: -1,
            element_no: 2,
        }),
        CWeatherScriptCmdByDti::CWSCSound(CWSCSound {
            begin_frame,
            end_frame,
            enable_stage_no: enable_stage_no.clone(),
            disable_stage_no: disable_stage_no.clone(),
            resource: 7,
            req_no: 100,
            req_type: 1,
        }),
        CWeatherScriptCmdByDti::CWSCSoundRnd(CWSCSoundRnd {
            begin_frame,
            end_frame,
            enable_stage_no: enable_stage_no.clone(),
            disable_stage_no: disable_stage_no.clone(),
            resource_id: 9,
            req_frame: F32(30.0),
            req_nos: Array([110, 111, 112, 113]),
        }),
        CWeatherScriptCmdByDti::CWSCSoundVolume(CWSCSoundVolume {
            begin_frame,
            end_frame,
            enable_stage_no: enable_stage_no.clone(),
            disable_stage_no: disable_stage_no.clone(),
            sound_volume: F32(0.25),
        }),
        CWeatherScriptCmdByDti::CWSCTimer(CWSCTimer {
            begin_frame,
            end_frame,
            enable_stage_no,
            disable_stage_no,
        }),
        CWeatherScriptCmdByDti::CWeatherScriptCmd(base()),
    ]
}

/// A weather record whose first effect list holds `commands`.
fn info(id: u16, commands: Vec<CWeatherScriptCmdByDti>) -> CWeatherInfo {
    CWeatherInfo {
        id,
        to_frame: F32(200.0),
        water_l_rate: F32(1.0),
        weather_attr_flag: Words(vec![0]),
        scripts_efc_scripts_elems_1: List(commands),
        scripts_efc_scripts_elems_2: List(vec![]),
        scripts_efc_scripts_elems_3: List(vec![]),
        scripts_sound_scripts_elems_1: List(vec![]),
        scripts_sound_scripts_elems_2: List(vec![]),
        scripts_sound_scripts_elems_3: List(vec![]),
    }
}

fn table(records: Vec<CWeatherInfo>) -> WeatherInfoTbl {
    WeatherInfoTbl::V16(Tbl2Body { head: (), records })
}

/// A record's width without its commands: `mID`, two floats, one flag word, six counts.
const RECORD: usize = 2 + 4 + 4 + 8 + 6 * 4;
/// The members `cWeatherScriptCmd::load` reads.
const BASE: usize = 4 + 4 + 8 * 4 + 8 * 4;
/// The offset of the first record's first command count, after the version, the count and the
/// record's members before its first list.
const FIRST_COMMAND: usize = 8 + 2 + 4 + 4 + 8;

#[rstest]
#[case::no_record(vec![], 8)]
#[case::a_record_without_commands(vec![info(0, vec![])], 8 + RECORD)]
#[case::one_command(
    vec![info(1, every_command().split_off(5))],
    8 + RECORD + 4 + BASE
)]
#[case::many(
    vec![info(0, vec![]), info(1, every_command()), info(2, vec![])],
    8 + 3 * RECORD + 6 * (4 + BASE) + 16 + 16 + 28 + 4
)]
fn a_weather_table_round_trips(#[case] records: Vec<CWeatherInfo>, #[case] len: usize) {
    let count = records.len();
    let model = table(records);
    let bytes = round_trip(&model);
    assert_eq!(bytes.len(), len);
    assert_eq!(
        (word(&bytes, 0), word(&bytes, 4)),
        (16, u32::try_from(count).expect("small"))
    );
    assert_eq!(model.version_status(), VersionStatus::Season2);
}

#[rstest]
#[case::epv(0, "cWSCEpv", 0x5f5c_eeaa)]
#[case::sound(1, "cWSCSound", 0x4767_3c9a)]
#[case::sound_rnd(2, "cWSCSoundRnd", 0x0e38_a9d3)]
#[case::sound_volume(3, "cWSCSoundVolume", 0x04fc_5d16)]
#[case::timer(4, "cWSCTimer", 0x5539_2104)]
#[case::the_base_class(5, "cWeatherScriptCmd", 0x70e0_d598)]
fn a_command_is_its_class_s_dti_id_then_its_reads(
    #[case] index: usize,
    #[case] class: &str,
    #[case] id: u32,
) {
    let command = every_command().swap_remove(index);
    let bytes = table(vec![info(0, vec![command])])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(word(&bytes, FIRST_COMMAND), 1, "the command count");
    assert_eq!(word(&bytes, FIRST_COMMAND + 4), id);
    assert_eq!(class_id(class), id);
    assert_eq!(
        word(&bytes, FIRST_COMMAND + 8),
        F32(1.5).0.to_bits(),
        "mBeginFrame"
    );
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rWeatherInfoTbl", at: 0 })]
#[case::a_record_count_past_the_end(
    |b: Vec<u8>| set_word(b, 4, 1000),
    Error::Truncated { what: "rWeatherInfoTbl", at: 0 }
)]
#[case::a_command_count_past_the_end(
    |b: Vec<u8>| set_word(b, FIRST_COMMAND, 1000),
    Error::Truncated { what: "a list's count", at: FIRST_COMMAND }
)]
#[case::an_id_no_class_has(
    |b: Vec<u8>| set_word(b, FIRST_COMMAND + 4, 0x1234_5678),
    Error::Binary { at: Some(FIRST_COMMAND + 4), why: String::new() }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 8 + RECORD + 4 + BASE, count: 1 }
)]
fn a_malformed_weather_table_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = table(vec![info(0, every_command().split_off(5))])
        .write(Layout::Pc)
        .expect("writes");
    // A refused id names each class it is not; the place is what the row checks.
    let read = WeatherInfoTbl::read(&spoil(bytes), Layout::Pc).map_err(|error| match error {
        Error::Binary { at, .. } => Error::Binary {
            at,
            why: String::new(),
        },
        other => other,
    });
    assert_eq!(read, Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let bytes = set_word(
        table(vec![info(0, vec![])])
            .write(Layout::Pc)
            .expect("writes"),
        0,
        15,
    );
    let model = WeatherInfoTbl::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(
        model,
        WeatherInfoTbl::Unknown {
            version: 15,
            bytes: Rest(bytes[4..].to_vec())
        }
    );
    assert_eq!(model.version_status(), VersionStatus::Unknown(15));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_record_s_id("cWeatherInfo", "mID", Some(0x8))]
#[case::the_first_effect_list("cWeatherInfo", "mScriptsEfc.mScripts.elems[1]", None)]
#[case::a_command_s_begin("cWeatherScriptCmd", "mBeginFrame", Some(0x8))]
#[case::a_sound_s_request("cWSCSound", "mReqNo", Some(0x58))]
#[case::a_random_sound_s_resource("cWSCSoundRnd", "mResource.mId", Some(0x50))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = WeatherInfoTbl::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}
