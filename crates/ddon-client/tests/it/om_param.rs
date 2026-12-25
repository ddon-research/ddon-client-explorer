//! rOmParam: a table reads and writes back with no, one and many records, a record is found
//! by its unit id, a `cResPath` splits into its class and its path's hash (0 naming none), a
//! malformed file is refused, and another version is kept as bytes.

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::dti::ResPathId;
use ddon_client::om_param::{FxSe, OmParam, OmParamTable, Table};
use ddon_client::tbl2::types::{Array, Bool, F32, List};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

const R_MODEL: u32 = 0x58a1_5856;

fn record(om_id: i32, model: ResPathId) -> OmParam {
    let vector = Array([F32(1.0), F32(-0.5), F32(0.0)]);
    OmParam {
        om_id,
        model,
        obj_collision: ResPathId(0),
        motion_list: ResPathId(0x7682_0d81_0000_0001),
        sound_motion_se: ResPathId(0),
        unit_dti_id: 0x1ed5_2eb1,
        use_component: 3,
        om_set_type: 1,
        effect_provider: ResPathId(0),
        sound_request: ResPathId(u64::MAX),
        req_se_flag: 0,
        fx_se_index: Array([FxSe { fx: -1, se: 2 }; 4]),
        swing_model: ResPathId(0),
        soft_body: ResPathId(0),
        rigid_body: ResPathId(0),
        br_rigid_body: ResPathId(0),
        br_model: ResPathId(0),
        br_soft_body: ResPathId(0),
        caught: ResPathId(0),
        zone: ResPathId(0),
        om_zone: ResPathId(0),
        joint_info: ResPathId(0),
        detail_behavior: 5,
        map_icon: 0,
        kill_length: F32(300.0),
        use_night_color: Bool(true),
        night_color: vector,
        rigid_time: F32(0.25),
        rigid_force: F32(1.0),
        rigid_ofs_y: F32(0.0),
        rigid_velocity: F32(2.0),
        rigid_world_ofs_y: F32(0.0),
        rigid_1_frame: F32(0.0),
        off_se_length: F32(-1.0),
        key_ofs: vector,
        nav: Bool(false),
        nav_obb_pos: vector,
        nav_obb_extent: vector,
        atk: Bool(true),
        shot_group: 0,
        wep_type: -1,
        throw_velocity: F32(0.0),
        throw_vector_y: F32(0.0),
        arc_tag_id: 7,
        target_jnt_no: -1,
        target_ofs: vector,
        colli_off_frame: 0,
        blink_type: 0,
        collision: Array([ResPathId(0), ResPathId(1), ResPathId(2), ResPathId(0)]),
        version: 56,
    }
}

fn table(records: Vec<OmParam>) -> OmParamTable {
    OmParamTable::V56(Table {
        records: List(records),
    })
}

#[rstest]
#[case::empty(vec![], 12)]
#[case::one(vec![record(502_612, ResPathId(0))], 12 + 351)]
#[case::many(
    vec![record(1, ResPathId(5)), record(2, ResPathId(0)), record(3, ResPathId(u64::MAX))],
    12 + 3 * 351
)]
fn a_table_round_trips_351_bytes_a_record(#[case] records: Vec<OmParam>, #[case] len: usize) {
    let count = records.len();
    let bytes = round_trip(&table(records));
    assert_eq!(bytes.len(), len);
    assert_eq!(word(&bytes, 8) as usize, count);
    assert_eq!(
        table(vec![]).version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::the_first(502_612, Some(10))]
#[case::the_first_of_two_sharing_an_id(7, Some(20))]
#[case::absent(9, None)]
fn a_record_is_found_by_its_unit_id(#[case] om_id: i32, #[case] model: Option<u64>) {
    let records = Table {
        records: List(vec![
            record(502_612, ResPathId(10)),
            record(7, ResPathId(20)),
            record(7, ResPathId(30)),
        ]),
    };
    assert_eq!(records.by_om_id(om_id).map(|record| record.model.0), model);
}

#[rstest]
#[case::none(ResPathId(0), 0, 0, true)]
#[case::a_model(ResPathId(0x58a1_5856_0102_0304), R_MODEL, 0x0102_0304, false)]
#[case::every_bit(ResPathId(u64::MAX), u32::MAX, u32::MAX, false)]
fn a_res_path_splits_into_its_class_and_its_hash(
    #[case] id: ResPathId,
    #[case] type_id: u32,
    #[case] path_crc: u32,
    #[case] is_none: bool,
) {
    assert_eq!(
        (id.type_id(), id.path_crc(), id.is_none()),
        (type_id, path_crc, is_none)
    );
}

#[rstest]
#[case::the_empty_path(b"", 0xffff_ffff)]
#[case::a_path(b"123456789", 0x340b_c6d9)]
fn a_res_path_hashes_its_path_with_jamcrc(#[case] path: &[u8], #[case] crc: u32) {
    let id = ResPathId::of(R_MODEL, path);
    assert_eq!((id.type_id(), id.path_crc()), (R_MODEL, crc));
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rOmParam", at: 0 })]
#[case::a_count_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 1000),
    Error::Truncated { what: "a list's count", at: 8 }
)]
#[case::a_dmy_word(
    |mut b: Vec<u8>| { b[6] = 1; b },
    Error::NonZero { what: "padding", at: 6 }
)]
#[case::a_trailing_byte(|mut b: Vec<u8>| { b.push(0); b }, Error::Trailing { at: 363, count: 1 })]
fn a_malformed_table_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = table(vec![record(1, ResPathId(0))])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(OmParamTable::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&table(vec![]), 55);
    let model = read.expect("reads");
    assert_eq!(
        model,
        OmParamTable::Unknown {
            version: 55,
            bytes: Rest(bytes[6..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(55)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_model("mrModel", Some(0xe0))]
#[case::the_version("mVersion", Some(0x58))]
fn the_field_table_names_each_member(#[case] name: &str, #[case] member_offset: Option<usize>) {
    let rows = OmParamTable::field_table(Layout::Pc);
    assert_eq!(row(&rows, "cOmParam", name).member_offset, member_offset);
}

#[test]
fn object_table_widens_om_param_v54() {
    use ddon_client::dti::ResPathId;
    use ddon_client::index::{SourceName, object_table};
    use ddon_client::om_param::{FxSe, OmParamV54, TableV54};
    use ddon_client::resolve::Resolver;
    use ddon_client::source::MemorySource;
    use ddon_client::tbl2::types::{Array, Bool, F32, List};
    use ddon_client::{BuildNumber, ClientBuild, Platform};

    let bytes = OmParamTable::V54(TableV54 {
        records: List(vec![OmParamV54 {
            om_id: 500_007,
            model: ResPathId(0x11),
            obj_collision: ResPathId(0),
            motion_list: ResPathId(0),
            sound_motion_se: ResPathId(0),
            unit_dti_id: 1,
            use_component: 0,
            om_set_type: 0,
            effect_provider: ResPathId(0),
            sound_request: ResPathId(0),
            req_se_flag: 0,
            fx_se_index: Array([FxSe::default(); 4]),
            swing_model: ResPathId(0),
            soft_body: ResPathId(0),
            rigid_body: ResPathId(0),
            br_rigid_body: ResPathId(0),
            br_model: ResPathId(0),
            br_soft_body: ResPathId(0),
            caught: ResPathId(0),
            zone: ResPathId(0),
            detail_behavior: 0,
            map_icon: 0,
            kill_length: F32(0.0),
            use_night_color: Bool(false),
            night_color: Array([F32(0.0); 3]),
            rigid_time: F32(0.0),
            rigid_force: F32(0.0),
            rigid_ofs_y: F32(0.0),
            rigid_velocity: F32(0.0),
            rigid_world_ofs_y: F32(0.0),
            rigid_1_frame: F32(0.0),
            off_se_length: F32(0.0),
            key_ofs: Array([F32(0.0); 3]),
            nav: Bool(false),
            nav_obb_pos: Array([F32(0.0); 3]),
            nav_obb_extent: Array([F32(0.0); 3]),
            atk: Bool(false),
            shot_group: 0,
            wep_type: 0,
            throw_velocity: F32(0.0),
            throw_vector_y: F32(0.0),
            arc_tag_id: 0,
            target_jnt_no: 0,
            target_ofs: Array([F32(0.0); 3]),
            colli_off_frame: 0,
            blink_type: 0,
            collision: Array([ResPathId(0); 4]),
            version: 54,
        }]),
    })
    .write(Layout::Pc)
    .expect("writes om param v54");
    let build = ClientBuild {
        platform: Platform::Pc,
        number: BuildNumber::new(1_010_004),
    };
    let native = MemorySource::new(
        build,
        [(
            SourceName::Loose(format!("{}.omp", ddon_client::deps::OM_PARAM)),
            bytes,
        )],
    );
    let resolver = Resolver {
        native: Some(&native),
        ..Resolver::default()
    };
    let table = object_table(&resolver).expect("object_table widens v54");
    let record = table.by_om_id(500_007).expect("om_id preserved");
    assert_eq!(record.model, ResPathId(0x11));
    assert_eq!(record.om_zone, ResPathId(0));
    assert_eq!(record.joint_info, ResPathId(0));
}
