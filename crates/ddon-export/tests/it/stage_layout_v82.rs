//! Synthetic `StageLayout::V82` move-layout round-trip tests.
#![expect(
    clippy::expect_used,
    reason = "synthetic test builders assert valid round-trips through expect"
)]

use ddon_client::core::Resource;
use ddon_client::stage_layout::set_info::Coord;
use ddon_client::stage_layout::{InfoV82, NEED_NUMS, OmV82, SetInfoV82, SetInfosV82, StageLayout};
use ddon_client::tbl2::types::{Array, Bool, F32};
use ddon_client::{Layout, Text};
use ddon_export::stage::import::apply_layout_moves;
use glam::{Mat4, Vec3};
use std::collections::BTreeMap;

fn sample_om_v82(name: &str, unit_id: i32, pos: [f32; 3]) -> OmV82 {
    OmV82 {
        disable_effect: Bool(false),
        disable_only_effect: Bool(false),
        open_flag: Bool(false),
        enable_sync_light: Bool(false),
        enable_zone: Bool(false),
        init_mtn_no: 0,
        area_master_no: 0,
        warp_point_id: 0,
        key_no: 0,
        is_break_link: Bool(false),
        is_break_quest: Bool(false),
        break_kind: 0,
        break_group: 0,
        break_id: 0,
        quest_flag: 0,
        coord: Coord {
            name: Text::from(name),
            unit_id,
            position: Array(pos.map(F32)),
            angle: Array([F32(0.0); 3]),
            scale: Array([F32(1.0); 3]),
            area_hit_no: -1,
        },
    }
}

fn sample_v82_bytes() -> Vec<u8> {
    StageLayout::V82(SetInfosV82 {
        format_version: 0x101,
        need_nums: [0; NEED_NUMS],
        records: vec![SetInfoV82 {
            id: 7,
            info: InfoV82::Om(sample_om_v82("om", 500_001, [1.0, 2.0, 3.0])),
        }],
    })
    .write(Layout::Pc)
    .expect("writes v82")
}

#[test]
fn apply_layout_moves_preserves_v82_version_and_updates_position() {
    let base = sample_v82_bytes();
    let unchanged = apply_layout_moves(&base, Layout::Pc, "a.lot", &BTreeMap::new(), &[])
        .expect("unchanged v82 round-trips");
    assert_eq!(unchanged.bytes, base);
    assert_eq!(unchanged.moved, Vec::<String>::new());

    let mut moves = BTreeMap::new();
    moves.insert(
        ("a.lot".to_owned(), 7),
        Mat4::from_translation(Vec3::new(10.0, 20.0, 30.0)),
    );
    let moved =
        apply_layout_moves(&base, Layout::Pc, "a.lot", &moves, &[]).expect("moved v82 writes back");
    assert_eq!(moved.moved.len(), 1);
    let parsed = StageLayout::read(&moved.bytes, Layout::Pc).expect("re-reads v82");
    let infos = match parsed {
        StageLayout::V82(infos) => Some(infos),
        _ => None,
    }
    .expect("expected StageLayout::V82");
    assert_eq!(infos.format_version, 0x101);
    let om = infos.records[0].info.om().expect("om record");
    assert_eq!(om.coord.position.0, [F32(10.0), F32(20.0), F32(30.0)]);

    let refused = apply_layout_moves(&base, Layout::Pc, "a.lot", &moves, &["a.lot".to_owned()]);
    assert!(matches!(
        refused,
        Err(ddon_export::stage::import::StageImportError::PartsLayoutMoved(_))
    ));
}

#[test]
fn apply_layout_moves_handles_wrapped_om_and_skips_non_om_in_v82() {
    use ddon_client::stage_layout::OmDoorV82;
    use ddon_client::stage_layout::set_info::GeneralPoint;

    let base = StageLayout::V82(SetInfosV82 {
        format_version: 0x101,
        need_nums: [0; NEED_NUMS],
        records: vec![
            SetInfoV82 {
                id: 1,
                info: InfoV82::OmDoor(OmDoorV82 {
                    prt: Bool(false),
                    prt_pos: Array([F32(0.0); 3]),
                    prt_scale: F32(1.0),
                    text_type: 0,
                    text_quest_no: 0,
                    text_no: 0,
                    om: sample_om_v82("door", 500_002, [0.0, 0.0, 0.0]),
                }),
            },
            SetInfoV82 {
                id: 2,
                info: InfoV82::GeneralPoint(GeneralPoint {
                    coord: Coord {
                        name: Text::from("pt"),
                        unit_id: 0,
                        position: Array([F32(0.0); 3]),
                        angle: Array([F32(0.0); 3]),
                        scale: Array([F32(1.0); 3]),
                        area_hit_no: -1,
                    },
                    radius: F32(2.0),
                    object_id: 0,
                    group: 0,
                }),
            },
        ],
    })
    .write(Layout::Pc)
    .expect("writes v82");
    let mut moves = BTreeMap::new();
    moves.insert(
        ("b.lot".to_owned(), 1),
        Mat4::from_translation(Vec3::new(5.0, 6.0, 7.0)),
    );
    moves.insert(
        ("b.lot".to_owned(), 2),
        Mat4::from_translation(Vec3::new(9.0, 9.0, 9.0)),
    );
    let moved =
        apply_layout_moves(&base, Layout::Pc, "b.lot", &moves, &[]).expect("moves wrapped om");
    assert_eq!(moved.moved.len(), 1);
    let infos = match StageLayout::read(&moved.bytes, Layout::Pc).expect("re-reads v82") {
        StageLayout::V82(infos) => Some(infos),
        _ => None,
    }
    .expect("expected StageLayout::V82");
    assert_eq!(
        infos.records[0]
            .info
            .om()
            .expect("door om")
            .coord
            .position
            .0,
        [F32(5.0), F32(6.0), F32(7.0)]
    );
    assert!(infos.records[1].info.om().is_none());
}

#[test]
fn stage_records_widens_v82_to_v117() {
    let base = sample_v82_bytes();
    let records = ddon_export::stage::records(&base).expect("v82 records widen cleanly");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].id, 7);
    let om = records[0].info.om().expect("om record");
    assert_eq!(om.coord.unit_id, 500_001);
    assert_eq!(om.coord.position.0, [F32(1.0), F32(2.0), F32(3.0)]);
    assert_eq!(om.area_release_no, 0);
    assert!(!om.is_no_sbc.0);
}
