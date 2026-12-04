//! The stage-custom classes: rStageCustom (with and without its parts file), rStageCustomParts
//! and rStageCustomPartsEx read and write back with the counts the writer computes, a count past
//! the end, a cut file and a trailing byte are refused, and another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::Text;
use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::dti::ResPathId;
use ddon_client::layout_group::AreaHitShape;
use ddon_client::stage_custom::{
    Area, AreaParam, ColorFog, Custom, Filter, FogParam, HemiSphLight, InfiLight, Info, InfoEx,
    Param, Parts, PartsEx, Pattern, Sbc, StageCustom, StageCustomParts, StageCustomPartsEx,
};
use ddon_client::tbl2::types::{Array, Bool, F32, List, ResPtr, ResourceRef};
use ddon_client::{Error, FieldRow, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn v3(x: f32) -> Array<F32, 3> {
    Array([F32(x), F32(-0.0), F32(x * 2.0)])
}

fn area(area_no: i8) -> Area {
    Area {
        area_no,
        filter_no: 255,
        group_no: -7,
    }
}

fn sca(parts: bool, areas: usize) -> StageCustom {
    let parts = parts.then(|| ResourceRef {
        class: Text::from("rStageCustomParts"),
        path: Text::from("scr\\st0200\\etc\\sc0201"),
    });
    StageCustom::V9(Custom {
        parts: ResPtr(parts),
        areas: List(vec![area(-1); areas]),
    })
}

fn info(area_no: u16) -> Info {
    Info {
        model: Text::from("scr\\lb\\lb000\\sdl\\lb000_m00"),
        sbc: Array([
            Sbc {
                scr: Text::from("lb000_00_h00"),
                eff: Text::from(""),
            },
            Sbc::default(),
            Sbc {
                scr: Text::from(""),
                eff: Text::from(&[0x83, 0x65][..]),
            },
        ]),
        light: Text::from("l"),
        navi_mesh: Text::from("n"),
        epv: Text::from(""),
        occluder: Text::from("o"),
        area_no,
        kind: 1,
        size: 3,
        offset_z: F32(-12.5),
        epv_index_always: 0,
        epv_index_day: 1,
        epv_index_night: -1,
        color: 0xff80_4020,
        efc_color_zone: ResPathId(1),
        efc_ctrl_zone: ResPathId(0),
        indoor_zone_scr: ResPathId(u64::MAX),
        indoor_zone_efc: ResPathId(2),
        light_and_fog_zone: ResPathId(3),
        sound_area_info: ResPathId(4),
        zone_unit_ctrl: Array([ResPathId(5), ResPathId(0), ResPathId(6)]),
        zone_status: ResPathId(7),
        comment: Text::from("a comment"),
    }
}

fn filter(name: &str) -> Filter {
    Filter {
        filter: Text::from(name),
    }
}

const PARAM: Param = Param {
    delta: F32(0.5),
    offset_y: F32(-100.0),
};

fn scp(infos: usize, filters: usize) -> StageCustomParts {
    StageCustomParts::V17(Parts {
        param: PARAM,
        infos: List(vec![info(1); infos]),
        filters: List(vec![filter("f_st0200"); filters]),
    })
}

fn hit() -> AreaHitShape {
    AreaHitShape {
        name: Text::from("Area"),
        check_angle: 45.0,
        check_range: 1.5,
        check_toward: -0.0,
        angle_flag: Bool(true),
        toward_flag: Bool(false),
        shape_type: 0,
        zone: None,
    }
}

fn area_param(shapes: usize) -> AreaParam {
    AreaParam {
        use_all_filter: Bool(shapes % 2 == 0),
        filter_no: 2,
        pattern_no: -1,
        area_hit_shapes: List(vec![hit(); shapes]),
    }
}

fn fog(x: f32) -> FogParam {
    FogParam {
        height_start: F32(100.0),
        height_end: F32(0.0),
        height_density: F32(1.0),
        height_color: v3(x),
        start: F32(1000.0),
        end: F32(30_000.0),
        density: F32(1.0),
        color: v3(x / 2.0),
        diffuse_blend_factor: F32(f32::MIN_POSITIVE),
    }
}

/// An rStageCustomPartsEx file with `n` of each list and `shapes` area hit shapes in each
/// area parameter.
fn scpx(n: usize, shapes: usize) -> StageCustomPartsEx {
    StageCustomPartsEx::V5(PartsEx {
        param: PARAM,
        infos: List(vec![
            InfoEx {
                info: info(2),
                area_params: List(vec![area_param(shapes); n]),
            };
            n
        ]),
        filters: List(vec![filter("f"); n]),
        color_fogs: List(vec![
            ColorFog {
                base: fog(0.25),
                night: fog(0.75),
            };
            n
        ]),
        hemi_sph_lights: List(vec![
            HemiSphLight {
                light_color: v3(1.0),
                rev_color: v3(2.0),
                night_color: v3(3.0),
                night_rev_color: v3(4.0),
            };
            n
        ]),
        infi_lights: List(vec![
            InfiLight {
                light_color: v3(5.0),
                night_color: v3(6.0),
            };
            n
        ]),
        patterns: List(vec![
            Pattern {
                color_fog_no: 0,
                hemi_sph_light_no: -1,
                infi_light_no: 1,
            };
            n
        ]),
    })
}

#[rstest]
#[case::no_parts_no_area(sca(false, 0), 9, 0)]
#[case::parts_and_one_area(sca(true, 1), 48, 1)]
#[case::no_parts_many_areas(sca(false, 3), 9, 3)]
fn a_stage_custom_file_round_trips(
    #[case] model: StageCustom,
    #[case] area_count_at: usize,
    #[case] areas: u32,
) {
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, area_count_at), areas);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::empty(scp(0, 0), 0)]
#[case::one_of_each(scp(1, 1), 1)]
#[case::many_areas(scp(3, 0), 3)]
#[case::many_filters(scp(0, 2), 0)]
fn a_parts_file_round_trips(#[case] model: StageCustomParts, #[case] infos: u32) {
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, 16), infos);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::empty(0, 0)]
#[case::one_of_each_with_no_shape(1, 0)]
#[case::one_of_each_with_a_shape(1, 1)]
#[case::many_of_each(3, 2)]
fn an_extended_parts_file_round_trips(#[case] n: usize, #[case] shapes: usize) {
    let model = scpx(n, shapes);
    let bytes = round_trip(&model);
    let pattern_count = bytes.len() - 4 - 12 * n;
    assert_eq!(word(&bytes, pattern_count), u32::try_from(n).expect("few"));
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rStageCustom", at: 0 })]
#[case::an_area_count_past_the_end(
    |b: Vec<u8>| set_word(b, 9, 1000),
    Error::Truncated { what: "a list's count", at: 9 }
)]
#[case::a_cut_area(
    |mut b: Vec<u8>| { b.truncate(b.len() - 1); b },
    Error::Truncated { what: "rStageCustom", at: 0 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 19, count: 1 }
)]
fn a_malformed_stage_custom_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = sca(false, 1).write(Layout::Pc).expect("writes");
    assert_eq!(StageCustom::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rStageCustomPartsEx", at: 0 })]
#[case::an_info_count_past_the_end(
    |b: Vec<u8>| set_word(b, 16, 1000),
    Error::Truncated { what: "a list's count", at: 16 }
)]
#[case::a_cut_pattern(
    |mut b: Vec<u8>| { b.truncate(b.len() - 1); b },
    Error::Truncated { what: "rStageCustomPartsEx", at: 0 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 442, count: 1 }
)]
fn a_malformed_extended_parts_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = scpx(1, 1).write(Layout::Pc).expect("writes");
    assert_eq!(
        StageCustomPartsEx::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[rstest]
#[case::stage_custom(with_version(&sca(true, 1), 8).0.map(|m| m.version_status(&ddon_client::Layout::Pc.into())), 8)]
#[case::parts(with_version(&scp(1, 1), 16).0.map(|m| m.version_status(&ddon_client::Layout::Pc.into())), 16)]
#[case::parts_ex(with_version(&scpx(1, 1), 4).0.map(|m| m.version_status(&ddon_client::Layout::Pc.into())), 4)]
fn another_version_is_unknown(#[case] status: Result<VersionStatus, Error>, #[case] version: u32) {
    assert_eq!(status, Ok(VersionStatus::Uncited(version)));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&scp(1, 1), 16);
    let model = read.expect("reads");
    assert_eq!(
        model,
        StageCustomParts::Unknown {
            version: 16,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

fn sca_rows() -> Vec<FieldRow> {
    StageCustom::field_table(Layout::Pc)
}

fn scp_rows() -> Vec<FieldRow> {
    StageCustomParts::field_table(Layout::Pc)
}

fn scpx_rows() -> Vec<FieldRow> {
    StageCustomPartsEx::field_table(Layout::Pc)
}

#[rstest]
#[case::the_parts_file(sca_rows, "rStageCustom", "mprParts", Some(0x70))]
#[case::an_area(sca_rows, "rStageCustom::Area", "mGroupNo", Some(0xc))]
#[case::the_param(scp_rows, "rStageCustomParts::Param", "mOffsetY", Some(0xc))]
#[case::a_zone(scp_rows, "rStageCustomParts::Info", "mZoneStatus", Some(0x338))]
#[case::a_filter(scp_rows, "rStageCustomParts::Filter", "mFilter", Some(0x8))]
#[case::the_area_params(
    scpx_rows,
    "rStageCustomPartsEx::InfoEx",
    "mAreaParamList",
    Some(0x348)
)]
#[case::a_pattern(scpx_rows, "rStageCustomPartsEx::Pattern", "mInfiLightNo", Some(0x10))]
fn the_field_table_names_each_member(
    #[case] rows: fn() -> Vec<FieldRow>,
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    assert_eq!(row(&rows(), record, name).member_offset, member_offset);
}
