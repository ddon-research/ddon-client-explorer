//! The stage connection classes: rStageConnect and rStageJoint read and write back with the
//! counts the writer computes; a grid of another size, a count past the end, a cut file and a
//! trailing byte are refused; and another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::dti::ResPathId;
use ddon_client::stage_connect::{
    Connection, Connections, Connector, GRID, Joint, JointInfo, JointParam, StageConnect,
    StageJoint,
};
use ddon_client::stage_custom::Sbc;
use ddon_client::tbl2::types::{Array, F32, List};
use ddon_client::{Error, FieldRow, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn connector(parts_no: u32) -> Connector {
    Connector {
        kind: 1,
        pos: Array([F32(0.5), F32(-0.0), F32(-9.0e3)]),
        parts_no,
        map_group: u32::MAX,
    }
}

fn connection(index: &[i16]) -> Connection {
    Connection {
        index_num: u32::try_from(index.len()).expect("few"),
        index: List(index.to_vec()),
    }
}

fn scc(connectors: u32, connections: Vec<Connection>) -> StageConnect {
    StageConnect::V1(Connections {
        connectors: List((0..connectors).map(connector).collect()),
        connections: List(connections),
    })
}

fn info(model: &str) -> JointInfo {
    JointInfo {
        model: Text::from(model),
        sbc: Array([
            Sbc {
                scr: Text::from("h00"),
                eff: Text::from("e00"),
            },
            Sbc::default(),
            Sbc::default(),
        ]),
        light: Text::from("l"),
        navi_mesh: Text::from(""),
        plant_tree: Text::from("p"),
        snd_info: Text::from(&[0x83, 0x65][..]),
        joint: [
            0,
            1,
            -1,
            -1,
            -1,
            -1,
            -1,
            -1,
            -1,
            -1,
            -1,
            -1,
            -1,
            -1,
            -1,
            i8::MIN,
        ],
        color: 0x80ff_ffff,
        epv: Text::from("epv"),
        epv_index_always: 0,
        epv_index_day: 1,
        epv_index_night: 2,
        efc_color_zone: ResPathId(1),
        efc_ctrl_zone: ResPathId(0),
        indoor_zone_scr: ResPathId(u64::MAX),
        indoor_zone_efc: ResPathId(2),
        light_and_fog_zone: ResPathId(3),
        zone_unit_ctrl: Array([ResPathId(4), ResPathId(0), ResPathId(5)]),
        zone_status: ResPathId(6),
        comment: Text::from(""),
    }
}

fn param(x: u32, z: u32, area: Vec<i8>) -> JointParam {
    JointParam {
        start_x: F32(-1000.0),
        start_z: F32(250.5),
        delta_x: F32(100.0),
        delta_z: F32(100.0),
        area_num_x: x,
        area_num_z: z,
        area,
    }
}

fn sja(x: u32, z: u32, infos: usize) -> StageJoint {
    let cells = usize::try_from(x * z).expect("few");
    StageJoint::V19(Box::new(Joint {
        param: param(
            x,
            z,
            (0..cells)
                .map(|n| i8::try_from(n % 3).expect("small") - 1)
                .collect(),
        ),
        infos: List(vec![info("m"); infos]),
        persistent_info: info("persistent"),
    }))
}

#[rstest]
#[case::nothing(scc(0, vec![]), 0)]
#[case::one_of_each(scc(1, vec![connection(&[0, 1])]), 1)]
#[case::a_connection_with_no_index(scc(2, vec![connection(&[])]), 2)]
#[case::many(scc(3, vec![connection(&[0]), connection(&[1, 2, -1]), connection(&[])]), 3)]
fn a_stage_connection_file_round_trips(#[case] model: StageConnect, #[case] connectors: u32) {
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, 8), connectors);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::no_grid_no_area(0, 0, 0)]
#[case::an_empty_row(0, 2, 0)]
#[case::one_cell_one_area(1, 1, 1)]
#[case::a_wide_grid_many_areas(3, 2, 3)]
fn a_joint_file_round_trips(#[case] x: u32, #[case] z: u32, #[case] infos: usize) {
    let model = sja(x, z, infos);
    let bytes = round_trip(&model);
    let cells = usize::try_from(x * z).expect("few");
    assert_eq!((word(&bytes, 24), word(&bytes, 28)), (x, z));
    assert_eq!(word(&bytes, 32 + cells), u32::try_from(infos).expect("few"));
}

#[test]
fn a_grid_of_another_size_is_not_written() {
    let model = StageJoint::V19(Box::new(Joint {
        param: param(2, 2, vec![0; 3]),
        infos: List(vec![]),
        persistent_info: info("p"),
    }));
    assert_eq!(model.write(Layout::Pc), Err(GRID));
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rStageJoint", at: 0 })]
#[case::a_grid_past_the_end(|b: Vec<u8>| set_word(b, 28, 1000), GRID)]
#[case::an_info_count_past_the_end(
    |b: Vec<u8>| set_word(b, 38, 1000),
    Error::Truncated { what: "a list's count", at: 38 }
)]
#[case::a_cut_comment(
    |mut b: Vec<u8>| { b.truncate(b.len() - 1); b },
    Error::Truncated { what: "rStageJoint", at: 0 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 182, count: 1 }
)]
fn a_malformed_joint_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = sja(3, 2, 0).write(Layout::Pc).expect("writes");
    assert_eq!(StageJoint::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::a_connector_count_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 1000),
    Error::Truncated { what: "a list's count", at: 8 }
)]
#[case::an_index_count_past_the_end(
    |b: Vec<u8>| set_word(b, 44, 1000),
    Error::Truncated { what: "a list's count", at: 44 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 52, count: 1 }
)]
fn a_malformed_stage_connection_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = scc(1, vec![connection(&[1, 2])])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(StageConnect::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::connection(with_version(&scc(1, vec![]), 2).0.map(|m| m.version_status(&ddon_client::Layout::Pc.into())), 2)]
#[case::joint(with_version(&sja(1, 1, 1), 18).0.map(|m| m.version_status(&ddon_client::Layout::Pc.into())), 18)]
fn another_version_is_unknown(#[case] status: Result<VersionStatus, Error>, #[case] version: u32) {
    assert_eq!(status, Ok(VersionStatus::Uncited(version)));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&sja(1, 1, 1), 18);
    let model = read.expect("reads");
    assert_eq!(
        model,
        StageJoint::Unknown {
            version: 18,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

fn scc_rows() -> Vec<FieldRow> {
    StageConnect::field_table(Layout::Pc)
}

fn sja_rows() -> Vec<FieldRow> {
    StageJoint::field_table(Layout::Pc)
}

#[rstest]
#[case::a_connector(scc_rows, "rStageConnect::Data", "mMapGroup", Some(0x24))]
#[case::a_connection(scc_rows, "rStageConnect::Connect", "mIndexNum", Some(0x18))]
#[case::the_grid(sja_rows, "rStageJoint::Param", "mpArea", Some(0x20))]
#[case::an_area(sja_rows, "rStageJoint::Info", "mZoneStatus", Some(0x368))]
#[case::a_collision_pair(sja_rows, "mScrSbc, mEffSbc", "mEffSbc", None)]
fn the_field_table_names_each_member(
    #[case] rows: fn() -> Vec<FieldRow>,
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    assert_eq!(row(&rows(), record, name).member_offset, member_offset);
}
