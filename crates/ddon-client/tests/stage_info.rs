//! rStageInfo: a stage info reads and writes back with each reference null or set, its
//! references name their member, class and DTI id, a malformed file is refused, and another
//! version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::dti::ResourcePath;
use ddon_client::stage_info::{Info, Sbc, StageInfo};
use ddon_client::tbl2::types::{Array, Bool, F32, ResPtr, ResourceRef};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, with_version, word};

fn set(class: &str, path: &str) -> ResPtr {
    ResPtr(Some(ResourceRef {
        class: Text::from(class),
        path: Text::from(path),
    }))
}

fn none_set() -> Info {
    let sbc = || Sbc {
        scr: ResPtr(None),
        eff: ResPtr(None),
    };
    Info {
        stage_no: 200,
        model: ResPtr(None),
        filter: ResPtr(None),
        sbc: Array([sbc(), sbc(), sbc()]),
        navi_mesh: ResPtr(None),
        way_point: ResPtr(None),
        occ: ResPtr(None),
        start_pos: ResPtr(None),
        cmr_prm_lst_fld: ResPtr(None),
        cmr_prm_lst_evt: ResPtr(None),
        pos: Array([F32(0.0), F32(-261.49), F32(1370.1284)]),
        ang: F32(-std::f32::consts::PI),
        sce_load_flag: 7,
        flag: 0x408,
        weather_stage_info: ResPtr(None),
        weather_param_info_tbl: ResPtr(None),
        weather_param_efc_info: ResPtr(None),
        wep: ResPtr(None),
        stage_light_schdl: ResPtr(None),
        epv: ResPtr(None),
        epv_index_always: 0,
        epv_index_day: 1,
        epv_index_night: -1,
        zone_list: Array([ResPtr(None), ResPtr(None), ResPtr(None), ResPtr(None)]),
        zone_indoor_scr: ResPtr(None),
        zone_indoor_efc: ResPtr(None),
        day_night_light_chg_frame: F32(20.0),
        day_night_fog_chg_frame: F32(60.0),
        sky_infinite_light_group_type: 2,
        zone_unit_ctrl: Array([ResPtr(None), ResPtr(None), ResPtr(None)]),
        zone_status: ResPtr(None),
        sound_zone: Array([ResPtr(None), ResPtr(None), ResPtr(None)]),
        eq_length: Array([F32(1200.0), F32(2000.0), F32(2800.0), F32(4000.0)]),
        sound_info: ResPtr(None),
        effect_schdl: ResPtr(None),
        lantern_schdl: ResPtr(None),
        is_craft_stage: Bool(true),
        location: ResPtr(None),
        grass_visible_percent_mul_value: F32(0.3),
        grass_fade_begin_distance: F32(3000.0),
        grass_fade_end_distance: F32(5000.0),
        performance_flag: 65519,
        another_map_name: Text::from("rm012_m00"),
    }
}

fn with(change: fn(&mut Info)) -> Info {
    let mut info = none_set();
    change(&mut info);
    info
}

fn every_one_set(info: &mut Info) {
    let pointers: Vec<&mut ResPtr> = [
        &mut info.model,
        &mut info.filter,
        &mut info.navi_mesh,
        &mut info.way_point,
        &mut info.occ,
        &mut info.start_pos,
        &mut info.cmr_prm_lst_fld,
        &mut info.cmr_prm_lst_evt,
        &mut info.weather_stage_info,
        &mut info.weather_param_info_tbl,
        &mut info.weather_param_efc_info,
        &mut info.wep,
        &mut info.stage_light_schdl,
        &mut info.epv,
        &mut info.zone_indoor_scr,
        &mut info.zone_indoor_efc,
        &mut info.zone_status,
        &mut info.sound_info,
        &mut info.effect_schdl,
        &mut info.lantern_schdl,
        &mut info.location,
    ]
    .into_iter()
    .chain(
        info.sbc
            .0
            .iter_mut()
            .flat_map(|sbc| [&mut sbc.scr, &mut sbc.eff]),
    )
    .chain(&mut info.zone_list.0)
    .chain(&mut info.zone_unit_ctrl.0)
    .chain(&mut info.sound_zone.0)
    .collect();
    for pointer in pointers {
        *pointer = set("rZone", r"scr\st0200\etc\x");
    }
}

#[rstest]
#[case::none_set(with(|_| {}), &[])]
#[case::the_model(
    with(|info| info.model = set("rScheduler", r"scr\lb\lb000\sdl\lb000_m00")),
    &["mprModel"]
)]
#[case::a_second_collision(
    with(|info| info.sbc.0[1].eff = set("rCollision", "e01")),
    &["mprEffSbc[1]"]
)]
#[case::the_last_zone_and_the_location(
    with(|info| {
        info.zone_list.0[3] = set("rZone", "z");
        info.location = set("rLocationData", "l");
    }),
    &["mpZoneList[3]", "mprLocation"]
)]
#[case::an_empty_path(with(|info| info.sound_info = set("rSoundAreaInfo", "")), &["mprSoundInfo"])]
fn a_stage_info_round_trips_and_names_its_references(#[case] info: Info, #[case] members: &[&str]) {
    let found: Vec<&str> = info.references().iter().map(|r| r.member).collect();
    assert_eq!(found, members);
    let model = StageInfo::V81(Box::new(info));
    round_trip(&model);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn every_reference_set_is_named_once_in_the_load_s_order() {
    let info = with(every_one_set);
    let members: Vec<&str> = info.references().iter().map(|r| r.member).collect();
    assert_eq!(members.len(), 37);
    assert_eq!(
        (members[2], members[3], members[36]),
        ("mprScrSbc[0]", "mprEffSbc[0]", "mprLocation")
    );
    round_trip(&StageInfo::V81(Box::new(info)));
}

#[rstest]
#[case::a_known_class("rScheduler", Some(0x4c0d_b839))]
#[case::a_class_the_table_does_not_name("rNoSuchClass", None)]
fn a_reference_s_class_gives_its_dti_id(#[case] class: &str, #[case] type_id: Option<u32>) {
    let info = with(|info| info.model = set("rScheduler", "m"));
    let info = Info {
        model: set(class, "m"),
        ..info
    };
    let references = info.references();
    assert_eq!(
        references[0].resource_path(),
        type_id.map(|type_id| ResourcePath {
            type_id,
            path: Text::from("m")
        })
    );
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rStageInfo", at: 0 })]
#[case::a_bool_of_two(
    |mut b: Vec<u8>| { b[112] = 2; b },
    Error::Unexpected { what: "a bool", at: 112, found: 2, expected: 1 }
)]
#[case::a_trailing_byte(|mut b: Vec<u8>| { b.push(0); b }, Error::Trailing { at: 138, count: 1 })]
fn a_malformed_stage_info_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = StageInfo::V81(Box::new(none_set()))
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(StageInfo::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&StageInfo::V81(Box::new(none_set())), 80);
    let model = read.expect("reads");
    assert_eq!(
        model,
        StageInfo::Unknown {
            version: 80,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        (
            word(&bytes, 4),
            model.version_status(&ddon_client::Layout::Pc.into())
        ),
        (80, VersionStatus::Uncited(80))
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_model("mprModel", Some(0x78))]
#[case::the_map_name("mAnotherMapName", Some(0x151))]
fn the_field_table_names_each_member(#[case] name: &str, #[case] member_offset: Option<usize>) {
    let rows = StageInfo::field_table(Layout::Pc);
    assert_eq!(row(&rows, "rStageInfo", name).member_offset, member_offset);
}
