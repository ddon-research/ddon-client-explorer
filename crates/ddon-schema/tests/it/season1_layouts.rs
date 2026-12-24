//! Synthetic round-trip, build-status, and field-table tests for season 1 resource layouts.
#![expect(
    clippy::expect_used,
    reason = "synthetic test builders assert valid round-trips through expect"
)]

use ddon_schema::core::{FieldTable, ReadContext, Resource, VersionStatus};
use ddon_schema::framed::SoundAreaInfo;
use ddon_schema::framed::season1::{SoundAreaAttributeS1, SoundAreaInfoV11};
use ddon_schema::tbl2::season1::{
    CAIPawnAutoWordNodeS1, CAIPawnEmNodeS1, CAIPawnOrderParamS1, CAreaMasterSpotDataS1,
    CAttackParamS1, CChildRegionStatusParamListS1, CChildRegionStatusParamS1, CDmJobAdjParamS1,
    CDmLvPawnAdjParamS1, CEventParamS1, CJumpParamTblS1, CKeyCustomParamS1, COcdPriorityParamS1,
    CParentRegionStatusParamS1, CRegionBreakInfoS1, CWarpLocationS1, EventParamHeadS1,
};
use ddon_schema::tbl2::types::{Array, Bool, Bool32, F32, List, ResPtr, Tbl2Body, Words};
use ddon_schema::tbl2::{
    AIPawnAutoWordTbl, AIPawnEmParam, AIPawnEmParamHead, AIPawnOrder, AreaMasterSpotData,
    AttackParam, CEventParamCOmList, ChildRegionStatusParam, ChildRegionStatusParamList,
    DmJobAdjParam, DmLvPawnAdjParam, EventParam, JumpParamTbl, KeyCustomParam, OcdPriorityParam,
    ParentRegionStatusParam, RegionBreakInfo, WarpLocation,
};
use ddon_schema::{BuildNumber, ClientBuild, Layout, Platform, SEASON1, Text};
use std::collections::BTreeSet;

fn ctx(build: &str) -> ReadContext {
    ReadContext::new(ClientBuild {
        platform: Platform::Pc,
        number: Some(build.parse::<BuildNumber>().expect("eight digits")),
    })
}

fn s1() -> ReadContext {
    ctx("01010004")
}

fn s2() -> ReadContext {
    ctx("02030004")
}

fn assert_s1_rt<T: Resource + PartialEq + std::fmt::Debug>(model: &T) {
    let bytes = model.write(s1()).expect("writes s1");
    let read = T::read(&bytes, s1()).expect("reads s1");
    assert_eq!(&read, model);
    assert_eq!(read.version_status(&s1()), VersionStatus::Expected);
    assert_eq!(
        read.version_status(&s2()),
        VersionStatus::OtherBuild(SEASON1)
    );
    assert_eq!(read.write(s1()), Ok(bytes));
}

fn assert_unique_rows<T: FieldTable>(name: &str) {
    let rows = T::field_table(Layout::Pc);
    let mut seen = BTreeSet::new();
    let mut dupes = Vec::new();
    for r in &rows {
        if !seen.insert((r.record, r.name)) {
            dupes.push((r.record, r.name));
        }
    }
    assert!(
        dupes.is_empty(),
        "{name} has duplicate field rows: {dupes:?}"
    );
}

#[test]
fn tbl2_s1_pawn_and_common_variants_round_trip() {
    assert_s1_rt(&AIPawnAutoWordTbl::V3(Tbl2Body {
        head: (),
        records: vec![CAIPawnAutoWordNodeS1 {
            auto_word_situation_id: 1,
            auto_common_situation_id: 2,
            link_auto_motion_type: 3,
            personality_msg_nos: Array([1, 2, 3, 4, 5, 6, 7, 8, 9]),
        }],
    }));
    assert_s1_rt(&AIPawnEmParam::V12(Tbl2Body {
        head: AIPawnEmParamHead {
            distance: F32(10.0),
            range_size: F32(5.0),
            root_point: 1,
        },
        records: vec![CAIPawnEmNodeS1 {
            em_status_no: 1,
            weak_attr_flag: Words(vec![1]),
            disable_attr_flag: Words(vec![]),
            target_pos_flag: Words(vec![2]),
            active_core_region_no: -1,
            add_prio: 3,
            ai_pawn_em_param_flag: Words(vec![]),
            flg_default_attr: Bool(true),
            attack_no_interval: Bool(false),
        }],
    }));
    assert_s1_rt(&AIPawnOrder::V13(Tbl2Body {
        head: (),
        records: vec![CAIPawnOrderParamS1 {
            id: 1,
            order_type: 2,
            order_group: 3,
            order_category: 4,
            enable_frame: F32(30.0),
            order_attr_flag: 5,
            order_sp_id: 6,
            order_attr_act_id: 7,
            order_attr_act_group: Words(vec![8]),
        }],
    }));
    assert_s1_rt(&AreaMasterSpotData::V6(Tbl2Body {
        head: (),
        records: vec![CAreaMasterSpotDataS1 {
            spot_id: 1,
            category_no: 2,
            message_id: 3,
            stage_no_map: 100,
            pos_x: F32(1.0),
            pos_y: F32(2.0),
            pos_z: F32(3.0),
            image_id: 4,
            recommend_level: 10,
            key_type: 1,
            pos_hide: Bool(false),
        }],
    }));
}

#[test]
fn tbl2_s1_damage_and_event_round_trip() {
    assert_s1_rt(&DmJobAdjParam::V7(Tbl2Body {
        head: (),
        records: vec![CDmJobAdjParamS1 {
            job_type: 1,
            action_rate_adj: F32(1.0),
            damage_adj: F32(1.0),
            stamina_damage_adj: F32(1.0),
            enchant_damage_adj: F32(1.0),
            ability_blow_adj: F32(1.0),
            human_em_ocd_adj: F32(1.0),
            tired_damage_adj: F32(1.0),
            chance_damage_adj: F32(1.0),
            at_dm_rate_max_phys: F32(1.0),
            at_dm_rate_max_magic: F32(1.0),
            heal_base_magic_adj_add: F32(0.0),
            heal_base_magic_adj_multi: F32(1.0),
            heal_wep_magic_adj_add: F32(0.0),
            heal_wep_magic_adj_multi: F32(1.0),
        }],
    }));
    assert_s1_rt(&DmLvPawnAdjParam::V1(Tbl2Body {
        head: (),
        records: vec![CDmLvPawnAdjParamS1 {
            key_lv: 10,
            lv_adj_rate_base: F32(1.5),
        }],
    }));
    assert_s1_rt(&EventParam::V9(Tbl2Body {
        head: EventParamHeadS1 {
            format_version: 0x101,
        },
        records: vec![CEventParamS1 {
            type_: 1,
            stage: 100,
            ev_no: 2,
            flag: 3,
            fname: Text::from("ev01"),
            quest_id: 99,
            light_ctrl: 0,
            start_fade_type: 1,
            end_fade_type: 2,
            om_list: List(vec![CEventParamCOmList {
                om_id: 1,
                ctrl_type: 2,
                lot_type: 3,
                group_no: -1,
                set_id: 4,
            }]),
        }],
    }));
}

#[test]
fn tbl2_s1_misc_variants_round_trip() {
    assert_s1_rt(&JumpParamTbl::V1(Tbl2Body {
        head: (),
        records: vec![CJumpParamTblS1 {
            speed_y: F32(1.0),
            speed_z: F32(2.0),
            gravity: F32(9.8),
            damping_z: F32(0.5),
            add_move_speed_xz: F32(0.25),
        }],
    }));
    assert_s1_rt(&KeyCustomParam::V11(Tbl2Body {
        head: (),
        records: vec![CKeyCustomParamS1 {
            field_04: 1,
            field_05: Array([Bool(true); 7]),
            field_0c: Array([1, 2, 3]),
        }],
    }));
    assert_s1_rt(&OcdPriorityParam::V18(Tbl2Body {
        head: (),
        records: vec![COcdPriorityParamS1 {
            ocd_uid: 1,
            is_multi_apply: Bool(false),
            is_multi_num_limit: Bool(true),
            multi_apply_num: 2,
            ocd_class: 3,
            ocd_lank: 4,
            is_annihilate_good_ocd: Array([Bool(false); 25]),
            is_annihilate_bad_ocd: Array([Bool(true); 25]),
            is_annihilate_enchant_ocd: Array([Bool(false); 5]),
            is_annihilate_human_ocd: Array([Bool(true); 8]),
        }],
    }));
    assert_s1_rt(&WarpLocation::V304(Tbl2Body {
        head: (),
        records: vec![CWarpLocationS1 {
            field_04: 1,
            field_08: 2,
            stage_no: 100,
            pos_no: 3,
            map_pos_x: 10,
            map_pos_y: 20,
        }],
    }));
}

#[test]
fn tbl2_s1_region_attack_and_sound_area_round_trip() {
    let break_v1 = RegionBreakInfo::V1(Tbl2Body {
        head: (),
        records: vec![CRegionBreakInfoS1 {
            lock_on_joint_id: 5,
        }],
    });
    assert_s1_rt(&break_v1);
    let child_v50 = ChildRegionStatusParam::V50(Tbl2Body {
        head: (),
        records: vec![CChildRegionStatusParamS1 {
            no: 1,
            parent_no: Array([2, 3]),
            attack_tolerance: Array([F32(1.0); 4]),
            magic_tolerance_1_7: Array([F32(1.0); 6]),
            shrink_adj: F32(1.0),
            blow_adj: F32(1.0),
            down_adj: F32(1.0),
            ocd_adj: F32(1.0),
            shake_adj_phys: Array([F32(1.0); 4]),
            shake_adj_magic: Array([F32(1.0); 7]),
            shake_adj_shake: F32(1.0),
            hit_stop_adj: F32(1.0),
            hit_slow_adj: F32(1.0),
            hit_stop_defence_attr: 0,
            surface: 1,
            is_climb_bonus: Bool(false),
            is_down_weak_region: Bool(true),
            core_point_type: 0,
            core_point_id: -1,
            core_joint_no: 0,
            core_joint_offset: Array([F32(0.0); 3]),
            core_epv_index: -1,
            core_epv_element_no: -1,
            attack_reaction_type: Array([0; 4]),
            is_element_weak_region_1_7: Array([Bool(false); 6]),
        }],
    });
    assert_s1_rt(&child_v50);
    assert_s1_rt(&ChildRegionStatusParamList::V50(Tbl2Body {
        head: (),
        records: vec![CChildRegionStatusParamListS1 {
            mp_child_region: child_v50,
            status_no: 1,
            status_type: -2,
            status_prio: 3,
            flag: Bool(true),
        }],
    }));
}

#[test]
fn tbl2_s1_parent_attack_and_sound_area_round_trip() {
    let break_v1 = RegionBreakInfo::V1(Tbl2Body {
        head: (),
        records: vec![CRegionBreakInfoS1 {
            lock_on_joint_id: 5,
        }],
    });
    assert_s1_rt(&ParentRegionStatusParam::V50(Tbl2Body {
        head: (),
        records: vec![CParentRegionStatusParamS1 {
            no: 1,
            hp_for_edit: Array([100; 5]),
            sh_p_max: F32(1.0),
            sh_p_speed: F32(1.0),
            sh_p_reset_timer_max: F32(1.0),
            bl_p_max: F32(1.0),
            bl_p_speed: F32(1.0),
            bl_reset_timer_max: F32(1.0),
            down_p_max: F32(1.0),
            down_p_speed: F32(1.0),
            down_p_reset_timer_max: F32(1.0),
            shake_p_max: F32(1.0),
            shake_p_speed: F32(1.0),
            shake_reset_timer_max: F32(1.0),
            is_damage_to_main: Bool(true),
            break_reaction_no: 4,
            mp_break_info: break_v1,
        }],
    }));
    assert_s1_rt(&AttackParam::V105(Tbl2Body {
        head: (),
        records: vec![sample_attack_s1()],
    }));
    assert_s1_rt(&SoundAreaInfo::V11(Box::new(SoundAreaInfoV11 {
        stage_no: 100,
        area_no: 1,
        is_amb: Bool(false),
        bgm_no: 2,
        day_bgm_no: 3,
        night_bgm_no: 4,
        is_cycle: Bool(true),
        cycle_bgm_no: 5,
        btl_bgm_no: 6,
        btl_bgm_outro_no: 7,
        eq_length: Array([F32(0.0); 4]),
        mp_snd_zone_res: Array(core::array::from_fn(|_| ResPtr::default())),
        attributes: Array(core::array::from_fn(|_| SoundAreaAttributeS1 {
            is_attribute: Bool(false),
            stq_res: ResPtr::default(),
        })),
        mp_ambient_res: ResPtr::default(),
        mp_bgm_stq_res: ResPtr::default(),
        mp_cycle_bgm_stq_res: ResPtr::default(),
        mp_btl_bgm_stq_res: ResPtr::default(),
    })));
}

fn sample_attack_s1() -> CAttackParamS1 {
    CAttackParamS1 {
        field_004: 1,
        field_008: Array([F32(1.0); 2]),
        field_010: 2,
        field_014: F32(3.0),
        field_018: Bool(true),
        field_01c: Array([F32(4.0); 2]),
        field_024: 5,
        field_028: Array([F32(0.0); 3]),
        field_034: 6,
        field_038: Array([F32(0.0); 2]),
        field_040: 7,
        field_044: Array([F32(0.0); 4]),
        field_054: 8,
        field_058: Array([F32(0.0); 9]),
        field_07c: Array([0; 3]),
        field_088: Array([F32(0.0); 4]),
        field_098: Array([1, 2]),
        field_09c: 9,
        field_0a0: Array([F32(0.0); 2]),
        field_0a8: 10,
        field_0ac: F32(1.0),
        field_0b0: Array([0; 2]),
        field_0b8: Array([F32(0.0); 4]),
        field_0c8: 11,
        field_0cc: Array([F32(0.0); 4]),
        field_0dc: 12,
        field_0e0: Array([F32(0.0); 4]),
        field_0f0: 13,
        field_0f4: Array([F32(0.0); 24]),
        field_154: Array([0; 4]),
        field_164: Array([F32(0.0); 2]),
        field_16c: 14,
        field_170: Bool(false),
        field_174: Array([F32(0.0); 2]),
        field_17c: 15,
        field_180: Array([3, 4]),
        field_184: Array([0; 6]),
        field_19c: 1,
        field_1a0: 16,
        field_1a4: Array([F32(0.0); 2]),
        field_1ac: 17,
        field_1b0: 2,
        field_1b4: F32(5.0),
    }
}

#[test]
fn stage_list_location_and_map_s1_round_trip() {
    use ddon_schema::location::{LocationData, Locations, LocationsV5};
    use ddon_schema::map::{
        FieldMapData, FieldMapPointV9, FieldMapPointsV9, GuiMapSetting, MapSettingV4,
    };
    use ddon_schema::stage_list::{InfoV26, StageList, StagesV26};

    assert_s1_rt(&StageList::V26(StagesV26 {
        format_version: 0x101,
        stages: List(vec![InfoV26 {
            stage_no: 100,
            stage_type: 1,
            recommend_level: 5,
            message_id: 42,
        }]),
    }));
    let loc = LocationData::V5(LocationsV5 {
        format_version: 0x101,
        locations: Locations { data: List(vec![]) },
    });
    assert!(loc.locations().is_some());
    assert_s1_rt(&loc);
    assert_s1_rt(&GuiMapSetting::V4(MapSettingV4 {
        center: Array([F32(0.0); 2]),
        floor_base_id: 1,
        floor_base_size_id: 2,
        texture_num_x: 3,
        texture_num_y: 4,
        rect: [0, 0, 10, 10],
        data: List(vec![]),
    }));
    assert_s1_rt(&FieldMapData::V9(FieldMapPointsV9 {
        format_version: 0x101,
        data: List(vec![FieldMapPointV9 {
            kind: 1,
            mess_id: 2,
            id: 3,
            stage_no: 100,
            point: Array([F32(1.0), F32(2.0)]),
            world_pos: Array([F32(3.0), F32(4.0), F32(5.0)]),
            disp_wide_map: Bool(true),
        }]),
    }));
}

#[test]
fn stage_info_v74_adjoin_and_custom_round_trip() {
    use ddon_schema::stage_adjoin::{AdjoinInfoV2, AdjoinListV2, StageAdjoinList};
    use ddon_schema::stage_custom::{AreaV7, CustomV7, StageCustom};
    use ddon_schema::stage_info::{InfoV74, StageInfo};

    assert_s1_rt(&StageInfo::V74(Box::new(InfoV74 {
        stage_no: 100,
        model: ResPtr::default(),
        filter: ResPtr::default(),
        sbc: Array(core::array::from_fn(|_| {
            ddon_schema::stage_info::Sbc::default()
        })),
        navi_mesh: ResPtr::default(),
        way_point: ResPtr::default(),
        occ: ResPtr::default(),
        start_pos: ResPtr::default(),
        cmr_prm_lst_fld: ResPtr::default(),
        cmr_prm_lst_evt: ResPtr::default(),
        pos: Array([F32(0.0); 3]),
        ang: F32(0.0),
        sce_load_flag: 0,
        flag: 0,
        weather_stage_info: ResPtr::default(),
        weather_param_info_tbl: ResPtr::default(),
        weather_param_efc_info: ResPtr::default(),
        wep: ResPtr::default(),
        stage_light_schdl: ResPtr::default(),
        epv: ResPtr::default(),
        epv_index_always: 0,
        epv_index_day: 0,
        epv_index_night: 0,
        zone_list: Array(core::array::from_fn(|_| ResPtr::default())),
        zone_indoor_scr: ResPtr::default(),
        zone_indoor_efc: ResPtr::default(),
        day_night_light_chg_frame: F32(0.0),
        day_night_fog_chg_frame: F32(0.0),
        sky_infinite_light_group_type: 0,
        zone_unit_ctrl: Array(core::array::from_fn(|_| ResPtr::default())),
        zone_status: ResPtr::default(),
        sound_zone: Array(core::array::from_fn(|_| ResPtr::default())),
        eq_length: Array([F32(0.0); 4]),
        sound_info: ResPtr::default(),
        effect_schdl: ResPtr::default(),
        lantern_schdl: ResPtr::default(),
        is_craft_stage: Bool(false),
        location: ResPtr::default(),
        grass_visible_percent_mul_value: F32(1.0),
        grass_fade_begin_distance: F32(10.0),
        grass_fade_end_distance: F32(20.0),
        performance_flag: 0,
    })));
    assert_s1_rt(&StageAdjoinList::V2(AdjoinListV2 {
        stage_no: 100,
        adjoins: List(vec![AdjoinInfoV2 {
            destination_stage_no: 101,
            next_stage_no: 102,
            jump_positions: List(vec![Array([F32(1.0), F32(2.0), F32(3.0)])]),
        }]),
    }));
    assert_s1_rt(&StageCustom::V7(CustomV7 {
        parts: ResPtr::default(),
        param: F32(1.5),
        areas: List(vec![AreaV7 {
            area_no: 1,
            filter_no: 2,
        }]),
    }));
}

#[test]
fn stage_joint_v13_round_trip() {
    use ddon_schema::stage_connect::{JointInfoV13, JointParam, JointV13, StageJoint};
    use ddon_schema::stage_custom::Sbc;

    assert_s1_rt(&StageJoint::V13(Box::new(JointV13 {
        format_version: 0x101,
        param: JointParam {
            start_x: F32(0.0),
            start_z: F32(0.0),
            delta_x: F32(10.0),
            delta_z: F32(10.0),
            area_num_x: 1,
            area_num_z: 1,
            area: vec![0],
        },
        infos: List(vec![JointInfoV13 {
            model: Text::from(""),
            sbc: Array(core::array::from_fn(|_| Sbc::default())),
            light: Text::from(""),
            navi_mesh: Text::from(""),
            plant_tree: Text::from(""),
            snd_info: Text::from(""),
            joint: [-1, 0, 1, 2],
            color: 0,
            epv: Text::from(""),
            epv_index_always: -1,
            epv_index_day: -1,
            epv_index_night: -1,
            efc_color_zone: ddon_schema::dti::ResPathId(0),
            efc_ctrl_zone: ddon_schema::dti::ResPathId(0),
            indoor_zone_scr: ddon_schema::dti::ResPathId(0),
            indoor_zone_efc: ddon_schema::dti::ResPathId(0),
            light_and_fog_zone: ddon_schema::dti::ResPathId(0),
            zone_unit_ctrl: Array([ddon_schema::dti::ResPathId(0); 3]),
            zone_status: ddon_schema::dti::ResPathId(0),
        }]),
    })));
}

#[test]
fn char_param_enemy_v3_round_trip() {
    use ddon_schema::char_param_enemy::{
        CharParamEnemy, CharParamV3, EnemyV3, GuardCounter, JumpAttackSpeed,
    };

    assert_s1_rt(&CharParamEnemy::V3(Box::new(CharParamV3 {
        enemy: EnemyV3 {
            attack_base_phys: F32(100.0),
            attack_base_magic: F32(0.0),
            attack_wep_phys: F32(0.0),
            attack_wep_magic: F32(0.0),
            defence_base_phys: F32(0.0),
            defence_base_magic: F32(0.0),
            defence_wep_phys: F32(0.0),
            defence_wep_magic: F32(0.0),
            power: F32(1.0),
            weight: F32(1.0),
            guard_attack_base: F32(0.0),
            guard_defence_base: F32(0.0),
            guard_defence_wep: F32(0.0),
            weapon_type_se: 0,
            enemy_body_size_se: 0,
            push_group: 0,
            scr_adjust_type: 0,
            scr_adjust_size: 0,
            shake_cure_rate_rage: F32(1.0),
            jump_attack_speed: Array(
                [JumpAttackSpeed {
                    is_valid: Bool(false),
                    speed_z: F32(0.0),
                    speed_y: F32(0.0),
                    gravity: F32(0.0),
                }; 4],
            ),
            fall_damage_check_height: F32(0.0),
            use_motion_blend_num: 0,
            use_motion_history: Bool(false),
            use_motion_history_num: 0,
            return_territory_cont_time: F32(0.0),
            beardown_effective: 0,
            guard_counter: Array(
                [GuardCounter {
                    times: 0,
                    percent: 0,
                }; 10],
            ),
            guard_reaction_check_type: 0,
            enemy_scale_base: F32(1.0),
            enemy_scale_think_table: F32(1.0),
            is_shaked_action_enemy: Bool(false),
            hangd_type: 0,
            think_mgr_scale_param: F32(1.0),
            enemy_link_radius_a: F32(1.0),
            enemy_link_radius_b_on: Bool(false),
            enemy_link_radius_b: F32(0.0),
            evaluation_pl_jobs: List(vec![F32(1.0); 10]),
            evaluation_pl_sex: List(vec![F32(1.0); 2]),
            down_performance_off: Bool(false),
            is_disp_down_guage: Bool(true),
            is_none_adbantage_bgm: Bool(false),
        },
        fly: None,
    })));
}

#[test]
fn effect_provider_v16_round_trip() {
    use ddon_schema::effect_provider::{EffectElementV16, EffectIndexV16, EffectProvider, InfoV16};

    assert_s1_rt(&EffectProvider::V16(InfoV16 {
        effect_indices: List(vec![EffectIndexV16 {
            elements: List(vec![EffectElementV16 {
                effect_release_ver: 1,
                effect_lists: Array(core::array::from_fn(|_| Text::from(""))),
                effect_2d: Text::from(""),
                projection_texture: Text::from("proj"),
                resource_type: 0,
                effect_type: 0,
                set_type: 0,
                end_type: 0,
                group_flag: 0,
                material_flag: 0,
                position: Array([F32(0.0); 3]),
                cam_ofs: Array([F32(0.0); 3]),
                direction: Array([F32(0.0); 3]),
                direction_amp: Array([F32(0.0); 3]),
                axis_type: 0,
                order: 0,
                parent_no: 0,
                joint_no: 0,
                pos_type: 0,
                rot_type: 0,
                default_color: 0,
                default_color_rate: F32(1.0),
                default_color_mode: 0,
                alpha_scale: F32(1.0),
                light_priority: 0,
                scale: F32(1.0),
                scale_amp: F32(0.0),
                delta_time_coef: F32(1.0),
                incidence_angle_enable: Bool32(false),
                land_set_enable: Bool32(false),
                land_dir_enable: Bool32(false),
                om_material_enable: Bool32(false),
                bit4_enable: Bool32(false),
                zone_correct_type: 0,
                loop_frame: 0,
                e2d_type: 0,
                land_length: F32(0.0),
                custom_flag: 0,
                parent_relation_flag: 0,
                adhesion_divide_max: 0,
                weather_on_bit: Words(vec![]),
                zone_on_bit: 0,
                quake_type: 0,
                create_cost: 0,
                bit_words: Array([0; 24]),
            }]),
        }]),
        mot_syncs: List(vec![]),
        events: List(vec![]),
    }));
}

#[test]
fn custom_s1_field_tables_stay_unique() {
    use ddon_schema::char_param_enemy::CharParamEnemy;
    use ddon_schema::effect_provider::EffectProvider;
    use ddon_schema::location::LocationData;
    use ddon_schema::map::{FieldMapData, GuiMapSetting};
    use ddon_schema::stage_adjoin::StageAdjoinList;
    use ddon_schema::stage_connect::StageJoint;
    use ddon_schema::stage_custom::StageCustom;
    use ddon_schema::stage_info::StageInfo;
    use ddon_schema::stage_list::StageList;

    assert_unique_rows::<StageList>("StageList");
    assert_unique_rows::<LocationData>("LocationData");
    assert_unique_rows::<GuiMapSetting>("GuiMapSetting");
    assert_unique_rows::<FieldMapData>("FieldMapData");
    assert_unique_rows::<StageInfo>("StageInfo");
    assert!(
        StageAdjoinList::field_table(Layout::Pc)
            .iter()
            .all(|row| !row.record.contains("version 2")),
        "StageAdjoinList::V2 must be skipped from the field table"
    );
    assert_unique_rows::<StageCustom>("StageCustom");
    assert_unique_rows::<StageJoint>("StageJoint");
    assert_unique_rows::<CharParamEnemy>("CharParamEnemy");
    assert_unique_rows::<EffectProvider>("EffectProvider");
    assert_unique_rows::<SoundAreaInfo>("SoundAreaInfo");
}

#[test]
fn obj_collision_v105_round_trips_and_extracts_shapes() {
    use ddon_schema::obj_collision::{CollNode, CollNodes, CollisionTables, ObjCollision};
    use ddon_schema::tbl2::{CCollGeom, CollGeom, CollIndex};

    let model = ObjCollision::V105(CollisionTables {
        dmy: 0,
        index: CollIndex::V105(Tbl2Body {
            head: (),
            records: vec![],
        }),
        nodes: CollNodes::V105(Tbl2Body {
            head: (),
            records: vec![CollNode {
                geometry: CollGeom::V105(Tbl2Body {
                    head: (),
                    records: vec![CCollGeom {
                        shape: 0,
                        option: 0,
                        scale_option: 0,
                        priority: 0,
                        layer: 0,
                        dmy0: 0,
                        index: 0,
                        jnt0: 1,
                        jnt1: 2,
                        region_no: 0,
                        range_check_base_jnt: 0,
                        radius: F32(1.25),
                        angle0_x: F32(0.0),
                        angle0_y: F32(0.0),
                        angle1_x: F32(0.0),
                        angle1_y: F32(0.0),
                        offset0: Array([F32(0.0); 3]),
                        offset1: Array([F32(0.0); 3]),
                        extent: Array([F32(0.0); 3]),
                        is_use_data: Bool(true),
                    }],
                }),
                attr: 0,
                node_id: 42,
                index: 0,
                col_node_flag: 0,
                hit_collision_flag: 0,
            }],
        }),
        attack: AttackParam::V105(Tbl2Body {
            head: (),
            records: vec![sample_attack_s1()],
        }),
    });
    assert_s1_rt(&model);
    let shapes = model.shapes().expect("extracts v105 shapes");
    assert_eq!(shapes.len(), 1);
    assert_eq!(shapes[0].node_id, 42);
    assert_eq!(shapes[0].joints, [1, 2]);
    assert_unique_rows::<ObjCollision>("ObjCollision");
}
