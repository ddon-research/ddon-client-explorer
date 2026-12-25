//! rLayout: every set-info class reads and writes back, the record count is the writer's, a
//! kind with no class and a value its write would not give back are refused, and another
//! version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::stage_layout::set_info::{
    Coord, Enemy, GeneralPoint, LinkParam, Npc, Om, OmBadStatus, OmBlock, OmBoard, OmBowlOfLife,
    OmBreakTarget, OmCtrl, OmDoor, OmElfSw, OmEx, OmFall, OmGather, OmHakuryuu, OmHeal, OmLadder,
    OmLever, OmNav, OmOldDoor, OmOneWay, OmRange, OmText, OmTreasureBox, OmWall, OmWarp,
};
use ddon_client::stage_layout::{
    Info, KINDS, NEED_NUMS, SetInfo, SetInfos, StageLayout, UNKNOWN_KIND,
};
use ddon_client::tbl2::types::{Array, Bool, F32, Words};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn vector(seed: i32) -> Array<F32, 3> {
    #[expect(clippy::cast_precision_loss, reason = "small test seeds")]
    Array([F32(1.0), F32(-0.0), F32(seed as f32 / 4.0)])
}

fn coord(seed: i32) -> Coord {
    Coord {
        name: Text::from(format!("om{seed}").as_str()),
        unit_id: seed,
        position: vector(seed),
        angle: vector(seed + 1),
        scale: vector(seed + 2),
        area_hit_no: -seed,
    }
}

fn om(seed: i32) -> Om {
    Om {
        disable_effect: Bool(true),
        init_mtn_no: 7,
        area_release_no: 0x1234,
        is_my_quest: Bool(true),
        quest_flag: 9,
        coord: coord(seed),
        ..Om::default()
    }
}

/// One record of each class, in kind order, each with values of its own.
fn every_kind() -> Vec<Info> {
    [units(), controls(), areas()].concat()
}

/// Kinds 0 to 9: the characters, the points and the first object kinds.
fn units() -> Vec<Info> {
    let link = LinkParam {
        kind: 1,
        group: 2,
        id: 3,
        transition: 4,
        state: 5,
        cam_ev_no: -6,
        fsm_cam: 1 << 40,
    };
    vec![
        Info::Om(om(0)),
        Info::Enemy(Enemy {
            group: 2,
            preset_kind: -1,
            return_point_2nd: Bool(true),
            coord: coord(1),
            ..Enemy::default()
        }),
        Info::Npc(Npc {
            npc_id: 3,
            file_path: Text::from("npc\\fsm"),
            def_npc_mot_no: -2,
            coord: coord(2),
            ..Npc::default()
        }),
        Info::GeneralPoint(GeneralPoint {
            coord: coord(3),
            radius: F32(2.5),
            object_id: 4,
            group: -5,
        }),
        Info::OmGather(OmGather {
            item_list_id: 11,
            is_gather_enemy: Bool(true),
            om: om(4),
            ..OmGather::default()
        }),
        Info::OmLadder(OmLadder {
            height: 5,
            om: om(5),
        }),
        Info::OmWarp(OmWarp {
            stage_no: Words(vec![1, 2]),
            spot_id: Words(vec![3]),
            text_no: 6,
            om: om(6),
            ..OmWarp::default()
        }),
        Info::OmTreasureBox(OmTreasureBox {
            gathering_type: 7,
            om: om(7),
            ..OmTreasureBox::default()
        }),
        Info::OmBoard(OmBoard {
            board_id: 8,
            om: om(8),
        }),
        Info::OmCtrl(OmCtrl {
            key_item_no: 9,
            is_quest: Bool(true),
            link_params: [link, LinkParam::default(), link, link],
            add_sub_group_no: -9,
            om: om(9),
            ..OmCtrl::default()
        }),
    ]
}

/// Kinds 10 to 18.
fn controls() -> Vec<Info> {
    vec![
        Info::OmElfSw(OmElfSw {
            pl_count: 4,
            om: om(10),
        }),
        Info::OmFall(OmFall {
            fall_height: F32(-11.0),
            om: om(11),
        }),
        Info::OmLever(OmLever {
            req_lever: Bool(true),
            cam_ev_no: 12,
            fsm_cam_ev: 1 << 33,
            om: om(12),
        }),
        Info::OmRange(OmRange {
            range: F32(13.0),
            is_one_time: Bool(true),
            om: om(13),
            ..OmRange::default()
        }),
        Info::OmText(OmText {
            text_no: 14,
            text_type: 2,
            om: om(14),
            ..OmText::default()
        }),
        Info::OmWall(OmWall {
            wall_type: 15,
            nav_obb_coord: Array([
                Array([F32(1.0); 4]),
                Array([F32(0.5); 4]),
                Array::default(),
                Array([F32(-2.0); 4]),
            ]),
            nav_obb_extent: vector(15),
            om: om(15),
        }),
        Info::OmHakuryuu(OmHakuryuu {
            stone_level: 16,
            om: om(16),
        }),
        Info::OmDoor(OmDoor {
            prt: Bool(true),
            prt_pos: vector(17),
            quest_id: 17,
            quest_flag: 18,
            om: om(17),
            ..OmDoor::default()
        }),
        Info::OmBowlOfLife(OmBowlOfLife {
            full_bowl_of_life: Bool(true),
            quest_id: 18,
            id: 3,
            om: om(18),
            ..OmBowlOfLife::default()
        }),
    ]
}

/// Kinds 19 to 26.
fn areas() -> Vec<Info> {
    vec![
        Info::OmNav(OmNav {
            nav_obb_extent: vector(19),
            om: om(19),
        }),
        Info::OmHeal(OmHeal {
            heal_type: 20,
            om: om(20),
        }),
        Info::OmBadStatus(OmBadStatus {
            bad_radius: F32(21.0),
            bad_pos: vector(21),
            break_hit_num: 3,
            om: om(21),
            ..OmBadStatus::default()
        }),
        Info::OmBlock(OmBlock {
            quest_id: 22,
            om: om(22),
        }),
        Info::OmEx(OmEx {
            quest_id: 23,
            om: om(23),
        }),
        Info::OmOldDoor(OmOldDoor {
            is_quest: Bool(true),
            quest_id: 24,
            kind_0: 1,
            group_1: 5,
            id_2: 9,
            om: om(24),
            ..OmOldDoor::default()
        }),
        Info::OmOneWay(OmOneWay {
            warp_pos_0: vector(1),
            warp_pos_1: vector(2),
            warp_pos_2: vector(3),
            warp_pos_3: vector(4),
            quest_id: 25,
            om: om(25),
        }),
        Info::OmBreakTarget(OmBreakTarget {
            break_hit_num: 50,
            om: om(26),
        }),
    ]
}

fn layout(infos: Vec<Info>) -> StageLayout {
    let mut need_nums = [0; NEED_NUMS];
    need_nums[3] = u32::try_from(infos.len()).expect("few");
    StageLayout::V117(SetInfos {
        need_nums,
        records: infos
            .into_iter()
            .zip(0..)
            .map(|(info, id)| SetInfo { id, info })
            .collect(),
    })
}

fn one_om() -> StageLayout {
    layout(vec![Info::Om(om(0))])
}

#[rstest]
#[case::empty(layout(vec![]))]
#[case::one_object(one_om())]
#[case::every_kind(layout(every_kind()))]
#[case::many_of_one(layout(vec![Info::OmLadder(OmLadder::default()); 3]))]
fn a_layout_round_trips(#[case] model: StageLayout) {
    let bytes = round_trip(&model);
    let StageLayout::V117(infos) = &model else {
        return;
    };
    assert_eq!(
        usize::try_from(word(&bytes, 0x60)),
        Ok(infos.records.len()),
        "the record count"
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn each_class_is_written_at_its_kind() {
    let kinds: Vec<_> = every_kind()
        .into_iter()
        .map(|info| {
            let bytes = layout(vec![info]).write(Layout::Pc).expect("writes");
            word(&bytes, 0x68)
        })
        .collect();
    let expected: Vec<_> = (0..KINDS).map(i32::cast_unsigned).collect();
    assert_eq!(kinds, expected);
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rLayout", at: 0 })]
#[case::a_kind_past_the_table(|b: Vec<u8>| set_word(b, 0x68, 27), UNKNOWN_KIND)]
#[case::a_negative_kind(|b: Vec<u8>| set_word(b, 0x68, u32::MAX), UNKNOWN_KIND)]
#[case::a_bool_of_two(
    |mut b: Vec<u8>| { b[0x6c] = 2; b },
    Error::Unexpected { what: "a bool", at: 0x6c, found: 2, expected: 1 }
)]
#[case::a_record_count_past_the_end(
    |b: Vec<u8>| set_word(b, 0x60, 2),
    Error::Truncated { what: "rLayout", at: 0 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 0xc3, count: 1 }
)]
fn a_malformed_layout_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = one_om().write(Layout::Pc).expect("writes");
    assert_eq!(StageLayout::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&one_om(), 0x74);
    let model = read.expect("reads");
    assert_eq!(
        model,
        StageLayout::Unknown {
            version: 0x74,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(0x74)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_header("rLayout", "mSetInfoNeedNums", Some(8))]
#[case::the_record_count("rLayout", "count", Some(0x60))]
#[case::a_base_member("cSetInfoCoord", "mUnitID", None)]
#[case::an_own_member("cSetInfoOmGather", "mItemListID", Some(4))]
#[case::a_link("cSetInfoOmCtrl::cLinkParam", "mrFSMCam", Some(18))]
fn the_field_table_lists_each_class(
    #[case] record: &str,
    #[case] name: &str,
    #[case] offset: Option<usize>,
) {
    let rows = StageLayout::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).offset, offset);
    let kinds = rows
        .iter()
        .filter(|row| (row.record, row.name) == ("rLayout::SetInfo", "kind"))
        .count();
    assert_eq!(i32::try_from(kinds), Ok(KINDS));
}

#[test]
fn v82_layout_extracts_units_npc_enemy_and_quest_flag_edges() {
    use ddon_client::deps::{Edge, Named, Reading, references};
    use ddon_client::dti::type_id_of_class;
    use ddon_client::stage_layout::{EnemyV82, InfoV82, NpcV82, OmV82, SetInfoV82, SetInfosV82};

    let mut om = OmV82 {
        quest_flag: 9,
        coord: coord(1),
        ..Default::default()
    };
    om.coord.unit_id = 500_007;
    let bytes = StageLayout::V82(SetInfosV82 {
        format_version: 0x101,
        need_nums: [0; NEED_NUMS],
        records: vec![
            SetInfoV82 {
                id: 1,
                info: InfoV82::Om(om),
            },
            SetInfoV82 {
                id: 2,
                info: InfoV82::Npc(NpcV82 {
                    coord: coord(2),
                    ..Default::default()
                }),
            },
            SetInfoV82 {
                id: 3,
                info: InfoV82::Enemy(EnemyV82 {
                    coord: coord(3),
                    ..Default::default()
                }),
            },
            SetInfoV82 {
                id: 4,
                info: InfoV82::GeneralPoint(GeneralPoint {
                    coord: coord(4),
                    radius: F32(1.0),
                    object_id: 0,
                    group: 0,
                }),
            },
        ],
    })
    .write(Layout::Pc)
    .expect("writes v82");
    let refs = references(
        &Named {
            type_id: type_id_of_class(StageLayout::CLASS).expect("rLayout id"),
            path: "scr/test.lot",
            bytes: &bytes,
        },
        &Reading {
            layout: Layout::Pc,
            effect: None,
            objects: None,
        },
    )
    .expect("extracts v82 references");
    let edges: Vec<_> = refs.iter().map(|r| &r.edge).collect();
    assert!(edges.contains(&&Edge::Npc { id: 2 }));
    assert!(edges.contains(&&Edge::Enemy { id: 3 }));
    assert!(edges.contains(&&Edge::Condition { id: 1 }));
    assert!(edges.contains(&&Edge::LayoutUnit { id: 500_007 }));
}
