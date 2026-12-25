//! Synthetic round trips for the season 1 layouts of `rOmParam`, `rItemList`, `rLayout` and
//! `rLayoutGroupParamList`.
#![expect(
    clippy::expect_used,
    reason = "synthetic test builders assert valid round-trips through expect"
)]

use ddon_schema::core::{ReadContext, Resource, VersionStatus};
use ddon_schema::dti::ResPathId;
use ddon_schema::item_list::{
    ITEM_CATEGORY_EQUIP, ItemList, ItemParamV47, ItemSubRecordV47, ItemsV47,
};
use ddon_schema::layout_group::{
    GroupListV51, GroupParam, GroupParamV51, GroupPointV51, LayoutGroupParamList, NEED_ALLOC_V51,
};
use ddon_schema::om_param::{FxSe, OmParamTable, OmParamV54, TableV54};
use ddon_schema::stage_layout::set_info::{Coord, GeneralPoint};
use ddon_schema::stage_layout::{
    EnemyV82, InfoV82, NEED_NUMS, NpcV82, OmDoorV82, OmGatherV82, OmLadderV82, OmTreasureBoxV82,
    OmV82, SetInfoV82, SetInfosV82, StageLayout,
};
use ddon_schema::tbl2::season1::CWarpLocationS1;
use ddon_schema::tbl2::types::{Array, Bool, Bool32, F32, List};
use ddon_schema::{BuildNumber, ClientBuild, Platform, SEASON1, Text};
use rstest::rstest;

fn ctx(build: &str) -> ReadContext {
    ReadContext::new(ClientBuild {
        platform: Platform::Pc,
        number: Some(build.parse::<BuildNumber>().expect("eight digits")),
    })
}

fn round_trip<T: Resource + PartialEq + std::fmt::Debug>(model: &T) -> usize {
    let s1 = ctx("01010004");
    let bytes = model.write(s1).expect("writes s1");
    let read = T::read(&bytes, s1).expect("reads s1");
    assert_eq!(&read, model);
    assert_eq!(read.version_status(&s1), VersionStatus::Expected);
    assert_eq!(
        read.version_status(&ctx("02030004")),
        VersionStatus::OtherBuild(SEASON1)
    );
    assert_eq!(read.write(s1).expect("writes s1 again"), bytes);
    bytes.len()
}

fn sample_om_param_v54() -> OmParamV54 {
    OmParamV54 {
        om_id: 500_001,
        model: ResPathId(0x11),
        obj_collision: ResPathId(0x22),
        motion_list: ResPathId(0x33),
        sound_motion_se: ResPathId(0x44),
        unit_dti_id: 1,
        use_component: 2,
        om_set_type: 3,
        effect_provider: ResPathId(0x55),
        sound_request: ResPathId(0x66),
        req_se_flag: 4,
        fx_se_index: Array([FxSe { fx: -1, se: 7 }; 4]),
        swing_model: ResPathId(0x77),
        soft_body: ResPathId(0x88),
        rigid_body: ResPathId(0x99),
        br_rigid_body: ResPathId(0xaa),
        br_model: ResPathId(0xbb),
        br_soft_body: ResPathId(0xcc),
        caught: ResPathId(0xdd),
        zone: ResPathId(0xee),
        detail_behavior: 5,
        map_icon: 6,
        kill_length: F32(100.0),
        use_night_color: Bool(true),
        night_color: Array([F32(0.1), F32(0.2), F32(0.3)]),
        rigid_time: F32(1.0),
        rigid_force: F32(2.0),
        rigid_ofs_y: F32(3.0),
        rigid_velocity: F32(4.0),
        rigid_world_ofs_y: F32(5.0),
        rigid_1_frame: F32(6.0),
        off_se_length: F32(7.0),
        key_ofs: Array([F32(0.0), F32(1.0), F32(2.0)]),
        nav: Bool(false),
        nav_obb_pos: Array([F32(0.0), F32(0.0), F32(0.0)]),
        nav_obb_extent: Array([F32(1.0), F32(2.0), F32(3.0)]),
        atk: Bool(true),
        shot_group: 8,
        wep_type: 9,
        throw_velocity: F32(10.0),
        throw_vector_y: F32(11.0),
        arc_tag_id: 12,
        target_jnt_no: 13,
        target_ofs: Array([F32(1.0), F32(2.0), F32(3.0)]),
        colli_off_frame: 14,
        blink_type: 15,
        collision: Array([ResPathId(1), ResPathId(2), ResPathId(3), ResPathId(4)]),
        version: 54,
    }
}

fn sample_item_v47(sub_records: Vec<ItemSubRecordV47>) -> ItemParamV47 {
    ItemParamV47 {
        item_id: 42,
        name_id: 99,
        category2: 3,
        price: 150,
        sort_no: 7,
        field_18: Bool(true),
        field_19: Bool(false),
        field_1a: [1, 2, 3, 4],
        field_1e: 5,
        field_20: [6, 7],
        field_24: Array([8, 9, 10, 11]),
        field_34: Bool(true),
        field_38: 12,
        field_47: [13, 14, 15, 16],
        field_4c: 17,
        field_5a: Array([18, 19]),
        field_5e: Bool(false),
        field_5f: [20, 21, 22, 23],
        field_64: Array([24, 25, 26, 27, 28]),
        field_78: Array([1; 15]),
        field_96: 29,
        field_98: Array([2; 15]),
        bytes_after_u16_runs: [30, 31, 32, 33, 34],
        field_c0: Array([35, 36, 37, 38]),
        field_c8: Array([39, 40, 41, 42]),
        field_d8: Array([43, 44]),
        field_dc: Array([-1, -2, 0, 1, 2]),
        field_e6: [3; 24],
        field_fe: 45,
        field_104: List(sub_records),
    }
}

fn sample_coord(name: &str, unit_id: i32) -> Coord {
    Coord {
        name: Text::from(name),
        unit_id,
        position: Array([F32(1.0), F32(2.0), F32(3.0)]),
        angle: Array([F32(0.0), F32(0.5), F32(0.0)]),
        scale: Array([F32(1.0), F32(1.0), F32(1.0)]),
        area_hit_no: 4,
    }
}

fn sample_om_v82(name: &str, unit_id: i32) -> OmV82 {
    OmV82 {
        disable_effect: Bool(false),
        disable_only_effect: Bool(true),
        open_flag: Bool(false),
        enable_sync_light: Bool(true),
        enable_zone: Bool(true),
        init_mtn_no: 1,
        area_master_no: 2,
        warp_point_id: 3,
        key_no: 4,
        is_break_link: Bool(false),
        is_break_quest: Bool(true),
        break_kind: 5,
        break_group: 6,
        break_id: 7,
        quest_flag: 8,
        coord: sample_coord(name, unit_id),
    }
}

fn sample_layout_v82_records() -> Vec<SetInfoV82> {
    vec![
        SetInfoV82 {
            id: 0,
            info: InfoV82::Om(sample_om_v82("om", 10)),
        },
        SetInfoV82 {
            id: 1,
            info: InfoV82::Enemy(EnemyV82 {
                group: 1,
                preset_kind: 2,
                em_react_no: 3,
                sub_group_no: 4,
                coord: sample_coord("em", 11),
            }),
        },
        SetInfoV82 {
            id: 2,
            info: InfoV82::Npc(NpcV82 {
                npc_id: 100,
                file_path: Text::from("npc/n001"),
                is_communicate: Bool(true),
                cloth_type: 1,
                def_npc_mot_category: -1,
                def_npc_mot_no: 2,
                think_index: 3,
                job_lv: 4,
                lantern: 1,
                disable_scr_adj: Bool(false),
                disable_ledger_finger: Bool(true),
                is_force_list_talk: Bool(false),
                is_attand: Bool(true),
                disable_touch_action: Bool(false),
                disp_else_quest_talk: Bool(true),
                coord: sample_coord("npc", 12),
            }),
        },
        SetInfoV82 {
            id: 3,
            info: InfoV82::GeneralPoint(GeneralPoint {
                coord: sample_coord("pt", 13),
                radius: F32(5.0),
                object_id: 6,
                group: 7,
            }),
        },
        SetInfoV82 {
            id: 4,
            info: InfoV82::OmGather(OmGatherV82 {
                item_list_id: 20,
                gathering_type: 21,
                om: sample_om_v82("gather", 14),
            }),
        },
        SetInfoV82 {
            id: 5,
            info: InfoV82::OmLadder(OmLadderV82 {
                height: 30,
                om: sample_om_v82("ladder", 15),
            }),
        },
        SetInfoV82 {
            id: 6,
            info: InfoV82::OmTreasureBox(OmTreasureBoxV82 {
                item_list_id: 40,
                gathering_type: 41,
                om: sample_om_v82("box", 16),
            }),
        },
        SetInfoV82 {
            id: 7,
            info: InfoV82::OmDoor(OmDoorV82 {
                prt: Bool(true),
                prt_pos: Array([F32(1.0), F32(2.0), F32(3.0)]),
                prt_scale: F32(1.25),
                text_type: 50,
                text_quest_no: 51,
                text_no: 52,
                om: sample_om_v82("door", 17),
            }),
        },
    ]
}

fn sample_group_param() -> GroupParam {
    GroupParam {
        data_common: 1,
        ids: List(vec![]),
        load_lot_flag: Bool32(false),
        data_lot_flag: 0,
        load_layout_flag: Bool32(false),
        quest_no: 0,
        layout_flag_no: 0,
        random_only: Bool32(false),
        stage: Bool32(true),
        load_stage_no: 100,
        area_hit: Bool32(false),
        area_hit_shapes: List(vec![]),
        simple_ev: Bool32(false),
        set_max: 4,
        delete_lot_flag: Bool32(false),
        delete_layout_flag: Bool32(false),
        life_areas: List(vec![]),
        kill_area_type: 0,
        kill_areas: List(vec![]),
    }
}

#[test]
fn om_param_v54_round_trips_at_335_byte_record_width() {
    let model = OmParamTable::V54(TableV54 {
        records: List(vec![sample_om_param_v54()]),
    });
    let written = round_trip(&model);
    assert_eq!(written, 4 + 2 + 2 + 4 + 335);
    let OmParamTable::V54(table) = &model else {
        return;
    };
    assert_eq!(table.by_om_id(500_001).map(|r| r.om_id), Some(500_001));
    assert_eq!(table.by_om_id(999), None);
}

#[rstest]
#[case::empty_sub_records(vec![], 0)]
#[case::with_sub_records(
    vec![ItemSubRecordV47 {
        field_04: 1,
        field_08: 2,
        text: Text::from("abc"),
    }],
    4 + 4 + 4,
)]
fn item_list_v47_round_trips(#[case] subs: Vec<ItemSubRecordV47>, #[case] subs_width: usize) {
    let model = ItemList::V47(ItemsV47 {
        items: List(vec![sample_item_v47(subs)]),
    });
    let written = round_trip(&model);
    assert_eq!(written, 4 + 4 + 4 + 217 + 4 + subs_width);
    assert_eq!(model.items(), None);
}

#[test]
fn stage_layout_v82_round_trips_differing_and_reused_kinds() {
    let model = StageLayout::V82(SetInfosV82 {
        format_version: 0x101,
        need_nums: [0; NEED_NUMS],
        records: sample_layout_v82_records(),
    });
    let _ = round_trip(&model);
}

#[rstest]
#[case::empty_groups(LayoutGroupParamList::V51(GroupListV51 {
    format_version: 0x101,
    group_list: List(vec![]),
    totals: None,
    groups: vec![],
}))]
#[case::group_without_extra_points(LayoutGroupParamList::V51(GroupListV51 {
    format_version: 0x101,
    group_list: List(vec![0x8000_0000]),
    totals: Some([0; NEED_ALLOC_V51]),
    groups: vec![GroupParamV51 {
        group: sample_group_param(),
        has_points: 0,
        points: None,
    }],
}))]
#[case::group_with_extra_points(LayoutGroupParamList::V51(GroupListV51 {
    format_version: 0x101,
    group_list: List(vec![0x8000_0000]),
    totals: Some([0; NEED_ALLOC_V51]),
    groups: vec![GroupParamV51 {
        group: sample_group_param(),
        has_points: 1,
        points: Some(List(vec![GroupPointV51 {
            position: Array([F32(1.0), F32(2.0), F32(3.0)]),
            value: F32(4.0),
        }])),
    }],
}))]
fn layout_group_v51_round_trips(#[case] model: LayoutGroupParamList) {
    let _ = round_trip(&model);
    assert_eq!(model.list(), None);
}

#[test]
fn item_list_v47_serializes_small_u8_arrays_as_integers_and_round_trips_json() {
    let model = ItemList::V47(ItemsV47 {
        items: List(vec![sample_item_v47(vec![ItemSubRecordV47 {
            field_04: 1,
            field_08: 2,
            text: Text::from("abc"),
        }])]),
    });
    let value = serde_json::to_value(&model).expect("serializes json");
    let item = &value["V47"]["items"][0];
    assert_eq!(
        item["bytes_after_u16_runs"],
        serde_json::json!([30, 31, 32, 33, 34])
    );
    assert_eq!(item["field_e6"], serde_json::json!(vec![3; 24]));
    let decoded: ItemList = serde_json::from_value(value).expect("deserializes json");
    assert_eq!(decoded, model);
}

#[rstest]
#[case::totals_present_without_groups(LayoutGroupParamList::V51(GroupListV51 {
    format_version: 0x101,
    group_list: List(vec![]),
    totals: Some([0; NEED_ALLOC_V51]),
    groups: vec![],
}))]
#[case::totals_absent_with_groups(LayoutGroupParamList::V51(GroupListV51 {
    format_version: 0x101,
    group_list: List(vec![0x8000_0000]),
    totals: None,
    groups: vec![GroupParamV51 {
        group: sample_group_param(),
        has_points: 0,
        points: None,
    }],
}))]
#[case::points_present_when_flag_zero(LayoutGroupParamList::V51(GroupListV51 {
    format_version: 0x101,
    group_list: List(vec![0x8000_0000]),
    totals: Some([0; NEED_ALLOC_V51]),
    groups: vec![GroupParamV51 {
        group: sample_group_param(),
        has_points: 0,
        points: Some(List(vec![])),
    }],
}))]
#[case::points_absent_when_flag_nonzero(LayoutGroupParamList::V51(GroupListV51 {
    format_version: 0x101,
    group_list: List(vec![0x8000_0000]),
    totals: Some([0; NEED_ALLOC_V51]),
    groups: vec![GroupParamV51 {
        group: sample_group_param(),
        has_points: 1,
        points: None,
    }],
}))]
fn layout_group_v51_refuses_mismatched_optional_blocks(#[case] model: LayoutGroupParamList) {
    assert!(model.write(ctx("01010004")).is_err());
}

#[test]
fn season1_om_and_layout_converters_preserve_core_fields() {
    use ddon_schema::dti::ResPathId as PathId;
    use ddon_schema::stage_layout::Info;

    let v56 = TableV54 {
        records: List(vec![sample_om_param_v54()]),
    }
    .to_v56();
    assert_eq!(v56.records.0.len(), 1);
    assert_eq!(v56.records.0[0].om_id, 500_001);
    assert_eq!(v56.records.0[0].om_zone, PathId(0));
    assert_eq!(v56.records.0[0].joint_info, PathId(0));

    let v117 = SetInfoV82 {
        id: 9,
        info: InfoV82::OmDoor(OmDoorV82 {
            prt: Bool(true),
            prt_pos: Array([F32(1.0), F32(2.0), F32(3.0)]),
            prt_scale: F32(4.0),
            text_type: 5,
            text_quest_no: 6,
            text_no: 7,
            om: sample_om_v82("door", 500_002),
        }),
    }
    .to_v117();
    assert_eq!(v117.id, 9);
    let door = match v117.info {
        Info::OmDoor(door) => Some(door),
        _ => None,
    }
    .expect("expected OmDoor");
    assert_eq!(door.quest_id, 0);
    assert_eq!(door.quest_flag, door.om.quest_flag);
    assert_eq!(door.om.area_release_no, 0);
    assert!(!door.om.is_no_sbc.0);
}

#[test]
fn season1_stage_info_and_field_map_converters_preserve_core_fields() {
    use ddon_schema::map::{FieldMapPointV9, FieldMapPointsV9};
    use ddon_schema::stage_info::{InfoV74, Sbc};
    use ddon_schema::tbl2::types::{ResPtr, ResourceRef};

    let v81 = InfoV74 {
        stage_no: 202,
        model: ResPtr(Some(ResourceRef {
            class: Text::from("rModel"),
            path: Text::from("scr/st0202"),
        })),
        filter: ResPtr(None),
        sbc: Array([
            Sbc {
                scr: ResPtr(None),
                eff: ResPtr(None),
            },
            Sbc {
                scr: ResPtr(None),
                eff: ResPtr(None),
            },
            Sbc {
                scr: ResPtr(None),
                eff: ResPtr(None),
            },
        ]),
        navi_mesh: ResPtr(None),
        way_point: ResPtr(None),
        occ: ResPtr(None),
        start_pos: ResPtr(None),
        cmr_prm_lst_fld: ResPtr(None),
        cmr_prm_lst_evt: ResPtr(None),
        pos: Array([F32(0.0); 3]),
        ang: F32(0.0),
        sce_load_flag: 0,
        flag: 0,
        weather_stage_info: ResPtr(None),
        weather_param_info_tbl: ResPtr(None),
        weather_param_efc_info: ResPtr(None),
        wep: ResPtr(None),
        stage_light_schdl: ResPtr(None),
        epv: ResPtr(None),
        epv_index_always: 0,
        epv_index_day: 0,
        epv_index_night: 0,
        zone_list: Array([ResPtr(None), ResPtr(None), ResPtr(None), ResPtr(None)]),
        zone_indoor_scr: ResPtr(None),
        zone_indoor_efc: ResPtr(None),
        day_night_light_chg_frame: F32(0.0),
        day_night_fog_chg_frame: F32(0.0),
        sky_infinite_light_group_type: 0,
        zone_unit_ctrl: Array([ResPtr(None), ResPtr(None), ResPtr(None)]),
        zone_status: ResPtr(None),
        sound_zone: Array([ResPtr(None), ResPtr(None), ResPtr(None)]),
        eq_length: Array([F32(0.0); 4]),
        sound_info: ResPtr(None),
        effect_schdl: ResPtr(None),
        lantern_schdl: ResPtr(None),
        is_craft_stage: Bool(false),
        location: ResPtr(None),
        grass_visible_percent_mul_value: F32(0.0),
        grass_fade_begin_distance: F32(0.0),
        grass_fade_end_distance: F32(0.0),
        performance_flag: 0,
    }
    .to_v81();
    assert_eq!(v81.stage_no, 202);
    assert_eq!(v81.another_map_name, Text::from(""));

    let v18 = FieldMapPointsV9 {
        format_version: 1,
        data: List(vec![FieldMapPointV9 {
            kind: 2,
            mess_id: 10,
            id: 7,
            stage_no: 202,
            point: Array([F32(1.0), F32(2.0)]),
            world_pos: Array([F32(3.0), F32(4.0), F32(5.0)]),
            disp_wide_map: Bool(true),
        }]),
    }
    .to_v18();
    assert_eq!(v18.data.0.len(), 1);
    assert_eq!(v18.data.0[0].id, 7);
    assert_eq!(v18.data.0[0].quest_id, 0);
}

fn equip_item_v47(item_id: u32, category: u32, equip: u8, tag: u32, wep_cat: u32) -> ItemParamV47 {
    let mut item = sample_item_v47(Vec::new());
    item.item_id = item_id;
    item.category2 = category;
    item.field_38 = wep_cat;
    item.field_47[0] = equip;
    item.field_5f[0] = 3; // mColorNo
    item.field_5f[2] = 5; // mModelParts
    item.field_64.0[0] = tag;
    item.field_5a.0[0] = 12; // mIsUseLv
    item.field_1a = [99, 2, 1, 4]; // mStackMax, mRank, mGrade, mIconColNo
    item.field_1e = 777; // mIconNo
    item.sort_no = 1234; // mPrice
    item.field_24.0[0] = 56; // mSortNo
    item
}

#[test]
fn item_list_v47_equipment_and_canonical_projections() {
    let eq = u32::from(ITEM_CATEGORY_EQUIP);
    let mut wep_item = equip_item_v47(10, eq, 1, 200, 7); // weapon (bow)
    wep_item.field_18 = Bool(true); // FLAG_TYPE_SELL (bit 0)
    wep_item.field_19 = Bool(false); // FLAG_TYPE_BAZAAR (bit 1)
    wep_item.field_34 = Bool(true); // FLAG_TYPE_UNUSE_LOBBY (bit 2)
    wep_item.field_5e = Bool(true); // FLAG_TYPE_USE_NPC (bit 3)
    wep_item.field_78.0 = [0; 15];
    wep_item.field_78.0[0] = 15; // mVsEm00 -> kind_type 1
    wep_item.field_78.0[14] = 25; // mVsEm0e -> kind_type 15
    wep_item.field_104 = List(vec![ItemSubRecordV47 {
        field_04: 7,
        field_08: 123,
        text: Text::from("info"),
    }]);

    let list = ItemList::V47(ItemsV47 {
        items: List(vec![
            equip_item_v47(10, eq, 1, 100, 7), // overridden by duplicate id=10
            wep_item,
            equip_item_v47(20, eq, 4, 300, 0),  // protector
            equip_item_v47(21, eq, 12, 301, 0), // remapped protector 12 -> 4
            equip_item_v47(30, 1, 1, 400, 0),   // non-equipment category
            equip_item_v47(31, eq, 0, 401, 0),  // mEquip == 0 (not equip in v47)
            equip_item_v47(32, eq, 13, 402, 0), // mEquip == 13 (not equip)
        ]),
    });

    let wep = list.equipment(10).expect("weapon equipment");
    assert_eq!(wep.category, 1);
    assert_eq!(wep.model_tag, 200);
    assert_eq!(wep.model_parts, 5);
    assert_eq!(wep.color_no, 3);
    assert_eq!(wep.weapon_category, Some(7));

    let arm = list.equipment(20).expect("protector equipment");
    assert_eq!(arm.category, 4);
    assert_eq!(arm.model_tag, 300);
    assert_eq!(arm.weapon_category, None);

    let remapped = list.equipment(21).expect("remapped protector");
    assert_eq!(remapped.category, 4);
    assert_eq!(remapped.model_tag, 301);

    assert_eq!(list.equipment(30), None);
    assert_eq!(list.equipment(31), None);
    assert_eq!(list.equipment(32), None);

    let all = list.to_items().expect("canonical items");
    assert_eq!(all.len(), 7);
    let projected_wep = list.to_item(10).expect("projected weapon");
    assert_eq!(projected_wep.price, 1234);
    assert_eq!(projected_wep.sort_no, 56);
    assert_eq!(projected_wep.icon_no, 777);
    assert_eq!(projected_wep.is_use_lv, 12);
    assert_eq!(projected_wep.stack_max, 99);
    assert_eq!(projected_wep.flag, 0b1101);
    assert_eq!(
        projected_wep
            .vs_enemy
            .0
            .iter()
            .map(|v| (v.kind_type, v.param))
            .collect::<Vec<_>>(),
        vec![(1, 15), (15, 25)]
    );
    assert_eq!(projected_wep.params.0.len(), 1);
    assert_eq!(projected_wep.params.0[0].kind_type, 7);
    assert_eq!(projected_wep.params.0[0].param1, 123);
    assert_eq!(
        projected_wep.weapon.as_ref().map(|w| w.model_tag_id),
        Some(200)
    );

    let projected_remapped = list.to_item(21).expect("projected remapped protector");
    assert_eq!(projected_remapped.category2, 4);
    assert!(projected_remapped.weapon.is_none());
    assert!(projected_remapped.protector.is_some());

    let projected_zero = list.to_item(31).expect("projected mEquip==0");
    assert_eq!(projected_zero.category2, 13);
    assert!(projected_zero.weapon.is_none());
    assert!(projected_zero.protector.is_none());

    let unknown = ItemList::Unknown {
        version: 999,
        bytes: ddon_schema::core::Rest(Vec::new()),
    };
    assert!(unknown.to_items().is_none());
    assert!(unknown.to_item(10).is_none());
    assert!(unknown.equipment(10).is_none());
}

#[test]
fn warp_location_s1_key_accessors_and_serde_aliases() {
    let row = CWarpLocationS1 {
        field_04: 17,
        field_08: 405,
        stage_no: 202,
        pos_no: 3,
        map_pos_x: 100,
        map_pos_y: 200,
    };
    assert_eq!(row.id(), 17);
    assert_eq!(row.spot_id(), 405);

    let json = serde_json::to_value(&row).expect("serializes");
    assert_eq!(json["id"], 17);
    assert_eq!(json["spot_id"], 405);
    assert!(json.get("field_04").is_none());
    assert!(json.get("field_08").is_none());

    let from_new: CWarpLocationS1 = serde_json::from_value(json).expect("deserializes new keys");
    assert_eq!(from_new, row);

    let old_json = serde_json::json!({
        "field_04": 17,
        "field_08": 405,
        "stage_no": 202,
        "pos_no": 3,
        "map_pos_x": 100,
        "map_pos_y": 200
    });
    let from_old: CWarpLocationS1 = serde_json::from_value(old_json).expect("deserializes aliases");
    assert_eq!(from_old, row);
}
