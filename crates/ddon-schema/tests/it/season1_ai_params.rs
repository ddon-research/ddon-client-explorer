//! Synthetic round trips for the season 1 layouts of `rAreaMasterSpotDetailData`,
//! `rHumanEnemyParam`, `rJobBaseParam`, `rPawnAIAction` and `rPriorityThink`.
#![expect(
    clippy::expect_used,
    reason = "synthetic test builders assert valid round-trips through expect"
)]

use ddon_schema::core::{FieldTable, ReadContext, Resource, VersionStatus};
use ddon_schema::tbl2::season1::{
    CAreaMasterSpotDetailDataS1, CHumanEnemyParamS1, CPawnAIActInterS1, CPawnAIActionS1,
    CPawnActInterActChantS1, CPawnActInterBaseByDtiS1, CPawnActInterDisableMgr,
    CPawnActInterEnemyClimbAttackS1, CPawnActInterEnemyClimbMoveS1, CPawnActInterRecoverS1,
    CPawnActInterSearchCorePointS1, CPrioThkCmdAddHiPrioEnemyS1, CPrioThkCmdAddPartyStaminaS1,
    CPrioThkCmdByDtiS1, CPrioThkCodeS1, CSpotItemDataS1, NJobParamCJobInfoS1,
};
use ddon_schema::tbl2::types::{Bool, F32, List, Tbl2Body, Words};
use ddon_schema::tbl2::{
    AreaMasterSpotDetailData, CPawnActInterRot, CPrioThkCmdIsBase, CSpotEnemyData, HumanEnemyParam,
    JobBaseParam, PawnAIAction, PawnAIActionHead, PriorityThink, PriorityThinkHead,
};
use ddon_schema::{BuildNumber, ClientBuild, FieldRow, Layout, Platform, SEASON1};
use rstest::rstest;

fn ctx(build: &str) -> ReadContext {
    ReadContext::new(ClientBuild {
        platform: Platform::Pc,
        number: Some(build.parse::<BuildNumber>().expect("eight digits")),
    })
}

/// A model's written length beside the length its season 1 load reads.
struct Width {
    written: usize,
    expected: usize,
}

/// Writes `model` for season 1, reads it back, and checks the bytes and the version status;
/// the written length.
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

fn spot_detail() -> Width {
    let model = AreaMasterSpotDetailData::V3(Tbl2Body {
        head: (),
        records: vec![CAreaMasterSpotDetailDataS1 {
            spot_id: 7,
            item_array: List(vec![
                CSpotItemDataS1 {
                    item_id: 1,
                    is_feature: Bool(true),
                },
                CSpotItemDataS1 {
                    item_id: 2,
                    is_feature: Bool(false),
                },
            ]),
            enemy_array: List(vec![CSpotEnemyData {
                enemy_group_id: 3,
                enemy_named_id: 4,
                level: 5,
                rank: 6,
            }]),
        }],
    });
    Width {
        written: round_trip(&model),
        expected: 8 + 4 + (4 + 2 * 5) + (4 + 11),
    }
}

fn human_enemy() -> Width {
    let model = HumanEnemyParam::V9(Tbl2Body {
        head: (),
        records: vec![CHumanEnemyParamS1 {
            lv_pri: 1,
            max_hp: 2,
            atk_pri: 3,
            wep_atk: 4,
            def_pri: 5,
            m_atk_pri: 6,
            wep_m_atk: 7,
            m_def_pri: 8,
            strength_pri: 9,
            stan_power_pri: 10,
            constitution_pri: 11,
            fire_resist_pri: -1,
            ice_resist_pri: -2,
            thunder_resist_pri: -3,
            holy_resist_pri: -4,
            dark_resist_pri: -5,
            spread_resist_pri: 1,
            freeze_resist_pri: 2,
            shock_resist_pri: 3,
            absorb_resist_pri: 4,
            dark_elm_resist_pri: 5,
            poison_resist_pri: 6,
            slow_resist_pri: 7,
            sleep_resist_pri: 8,
            stun_resist_pri: 9,
            wet_resist_pri: 10,
            oil_resist_pri: 11,
            seal_resist_pri: 12,
            curse_resist_pri: 13,
            soft_resist_pri: 14,
            stone_resist_pri: 15,
            gold_resist_pri: 16,
            fire_reduce_resist_pri: 17,
            ice_reduce_resist_pri: 18,
            thunder_reduce_resist_pri: 19,
            holy_reduce_resist_pri: 20,
            dark_reduce_resist_pri: 21,
            atk_down_resist_pri: 22,
            def_down_resist_pri: 23,
            m_atk_down_resist_pri: 24,
            m_def_down_resist_pri: 25,
            guard_def: 12,
            return_territory_cont_time: F32(1.5),
            beardown_effective: 1,
            guard_counter_cnt: 3,
        }],
    });
    Width {
        written: round_trip(&model),
        expected: 8 + 90,
    }
}

fn job_base() -> Width {
    let model = JobBaseParam::V262(Tbl2Body {
        head: (),
        records: vec![NJobParamCJobInfoS1 {
            lv_pri: 1,
            exp_pri: 2,
            atk_pri: 3,
            def_pri: 4,
            m_atk_pri: 5,
            m_def_pri: 6,
            strength_pri: 7,
            down_power_pri: 8,
            shake_power_pri: 9,
            stan_power_pri: 10,
            constitution_pri: 11,
            guts_pri: 12,
            job_point_pri: 13,
            fire_resist_pri: -1,
            ice_resist_pri: -2,
            thunder_resist_pri: -3,
            holy_resist_pri: -4,
            dark_resist_pri: -5,
            spread_resist_pri: 1,
            freeze_resist_pri: 2,
            shock_resist_pri: 3,
            absorb_resist_pri: 4,
            dark_elm_resist_pri: 5,
            poison_resist_pri: 6,
            slow_resist_pri: 7,
            sleep_resist_pri: 8,
            stun_resist_pri: 9,
            wet_resist_pri: 10,
            oil_resist_pri: 11,
            seal_resist_pri: 12,
            curse_resist_pri: 13,
            soft_resist_pri: 14,
            stone_resist_pri: 15,
            gold_resist_pri: 16,
            fire_reduce_resist_pri: 17,
            ice_reduce_resist_pri: 18,
            thunder_reduce_resist_pri: 19,
            holy_reduce_resist_pri: 20,
            dark_reduce_resist_pri: 21,
            atk_down_resist_pri: 22,
            def_down_resist_pri: 23,
            m_atk_down_resist_pri: 24,
            m_def_down_resist_pri: 25,
        }],
    });
    Width {
        written: round_trip(&model),
        expected: 8 + 93,
    }
}

/// A `cPawnAIAction` with every bit set empty and the act interfaces `inters`.
fn action(inters: Vec<CPawnAIActInterS1>) -> CPawnAIActionS1 {
    CPawnAIActionS1 {
        pawn_act_id: 1,
        group: Words(vec![]),
        life_frame: F32(2.0),
        stand_off_frame: F32(3.0),
        pawn_ai_act_com_ctrl_flag: Words(vec![]),
        pawn_ai_act_com_ctrl_order_id: 4,
        pawn_ai_act_cancel_flag: Words(vec![]),
        mp_act_inters: List(inters),
        pawn_ai_act_com_enable_flag: Words(vec![]),
        pawn_ai_act_com_disable_flag: Words(vec![]),
        proper_target_type: 5,
        stamina_rate_min: F32(0.0),
        stamina_rate_max: F32(1.0),
        support_hp_rate_min: F32(0.25),
        support_hp_rate_max: F32(0.75),
        support_pawn_act_flag: Words(vec![]),
        enable_job_flag: 6,
        use_rate: -7,
        use_range_min: F32(1.0),
        use_range_max: F32(8.0),
        enable_job_charge: 9,
        just_range_act_no: -1,
        just_range_job: -2,
        ai_pawn_group_think_id: 10,
    }
}

fn inter(name_id: u32, mp_cmd_inter: CPawnActInterBaseByDtiS1) -> CPawnAIActInterS1 {
    CPawnAIActInterS1 {
        name_id,
        mp_cmd_inter,
    }
}

fn pawn_action_empty() -> Width {
    let model = PawnAIAction::V52(Tbl2Body {
        head: PawnAIActionHead {
            unused: 0,
            unused_2: 0,
        },
        records: vec![action(vec![])],
    });
    Width {
        written: round_trip(&model),
        expected: 16 + 96,
    }
}

fn pawn_action_changed_inters() -> Width {
    let model = PawnAIAction::V52(Tbl2Body {
        head: PawnAIActionHead {
            unused: 1,
            unused_2: 2,
        },
        records: vec![action(vec![
            inter(
                1,
                CPawnActInterBaseByDtiS1::CPawnActInterActChant(CPawnActInterActChantS1 {
                    life_frame: F32(1.0),
                    disable_notice: 2,
                    do_act_type: 3,
                    do_act_no: 4,
                    do_auto_situation: 5,
                    do_end_min_frame: F32(6.0),
                    opt_flag: Words(vec![7]),
                }),
            ),
            inter(
                2,
                CPawnActInterBaseByDtiS1::CPawnActInterEnemyClimbAttack(
                    CPawnActInterEnemyClimbAttackS1 {
                        life_frame: F32(1.0),
                        disable_notice: 2,
                        type_: 3,
                        trg_type: 4,
                        climb_target_only: Bool(true),
                    },
                ),
            ),
            inter(
                3,
                CPawnActInterBaseByDtiS1::CPawnActInterEnemyClimbMove(
                    CPawnActInterEnemyClimbMoveS1 {
                        life_frame: F32(1.0),
                        disable_notice: 2,
                    },
                ),
            ),
        ])],
    });
    Width {
        written: round_trip(&model),
        expected: 16 + 96 + (8 + 32) + (8 + 17) + (8 + 8),
    }
}

fn pawn_action_other_inters() -> Width {
    let base = (F32(1.0), 2);
    let model = PawnAIAction::V52(Tbl2Body {
        head: PawnAIActionHead {
            unused: 0,
            unused_2: 0,
        },
        records: vec![action(vec![
            inter(
                1,
                CPawnActInterBaseByDtiS1::CPawnActInterRecover(CPawnActInterRecoverS1 {
                    life_frame: base.0,
                    disable_notice: base.1,
                }),
            ),
            inter(
                2,
                CPawnActInterBaseByDtiS1::CPawnActInterSearchCorePoint(
                    CPawnActInterSearchCorePointS1 {
                        life_frame: base.0,
                        disable_notice: base.1,
                    },
                ),
            ),
            inter(
                3,
                CPawnActInterBaseByDtiS1::CPawnActInterRot(CPawnActInterRot {
                    life_frame: base.0,
                    disable_notice: base.1,
                }),
            ),
            inter(
                4,
                CPawnActInterBaseByDtiS1::CPawnActInterDisableMgr(CPawnActInterDisableMgr {}),
            ),
            inter(5, CPawnActInterBaseByDtiS1::None),
        ])],
    });
    Width {
        written: round_trip(&model),
        expected: 16 + 96 + 3 * (8 + 8) + 8 + 8,
    }
}

fn priority_think() -> Width {
    let model = PriorityThink::V40(Tbl2Body {
        head: PriorityThinkHead { magic_act: 3 },
        records: vec![CPrioThkCodeS1 {
            commands: List(vec![
                CPrioThkCmdByDtiS1::CPrioThkCmdAddHiPrioEnemy(CPrioThkCmdAddHiPrioEnemyS1 {
                    filter: Bool(true),
                }),
                CPrioThkCmdByDtiS1::CPrioThkCmdAddPartyStamina(CPrioThkCmdAddPartyStaminaS1 {
                    filter: Bool(false),
                    target_party_flag: 1,
                    target_range: F32(2.0),
                    add_sort_type: 3,
                    stamina_rate_min: F32(0.0),
                    stamina_rate_max: F32(1.0),
                }),
                CPrioThkCmdByDtiS1::CPrioThkCmdIsBase(CPrioThkCmdIsBase { is: Bool(true) }),
            ]),
            prio: -1,
            id: 2,
            disable_order: Words(vec![]),
            disable_type_flag: Words(vec![1]),
            code_flag: 4,
        }],
    });
    Width {
        written: round_trip(&model),
        expected: 12 + 4 + (4 + 1) + (4 + 21) + (4 + 1) + 4 + 4 + 4 + 8 + 4,
    }
}

#[rstest]
#[case::spot_detail_items_without_pawn_take(spot_detail as fn() -> Width)]
#[case::human_enemy_without_erosion_resists(human_enemy as fn() -> Width)]
#[case::job_base_without_erosion_resists(job_base as fn() -> Width)]
#[case::pawn_action_without_inters(pawn_action_empty as fn() -> Width)]
#[case::pawn_action_with_changed_inters(pawn_action_changed_inters as fn() -> Width)]
#[case::pawn_action_with_short_and_empty_inters(pawn_action_other_inters as fn() -> Width)]
#[case::priority_think_with_changed_commands(priority_think as fn() -> Width)]
fn season1_layout_round_trips_at_its_load_width(#[case] build: fn() -> Width) {
    let width = build();
    assert_eq!(width.written, width.expected);
}

/// Little-endian bytes of `words`, one `u32` each.
fn words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

#[rstest]
#[case::hi_prio_enemy_reads_its_filter_alone(
    words(&[0x3355_8939]).into_iter().chain([1]).collect(),
    CPrioThkCmdByDtiS1::CPrioThkCmdAddHiPrioEnemy(CPrioThkCmdAddHiPrioEnemyS1 { filter: Bool(true) })
)]
#[case::is_base_reads_as_in_season2(
    words(&[0x0366_9abc]).into_iter().chain([0]).collect(),
    CPrioThkCmdByDtiS1::CPrioThkCmdIsBase(CPrioThkCmdIsBase { is: Bool(false) })
)]
fn priority_think_command_is_chosen_by_its_dti_id(
    #[case] command: Vec<u8>,
    #[case] expected: CPrioThkCmdByDtiS1,
) {
    let mut bytes = words(&[40, 0, 1, 1]);
    bytes.extend(command);
    bytes.extend(words(&[5, 6, 0, 0, 7]));
    let s1 = ctx("01010004");
    let read = PriorityThink::read(&bytes, s1).expect("reads s1");
    let model = PriorityThink::V40(Tbl2Body {
        head: PriorityThinkHead { magic_act: 0 },
        records: vec![CPrioThkCodeS1 {
            commands: List(vec![expected]),
            prio: 5,
            id: 6,
            disable_order: Words(vec![]),
            disable_type_flag: Words(vec![]),
            code_flag: 7,
        }],
    });
    assert_eq!(read, model);
    assert_eq!(read.write(s1).expect("writes s1"), bytes);
}

#[rstest]
#[case::disable_mgr_reads_nothing(
    0x4a1e_e0c0,
    CPawnActInterBaseByDtiS1::CPawnActInterDisableMgr(CPawnActInterDisableMgr {})
)]
#[case::object_none_reads_nothing(0x2ea1_0ceb, CPawnActInterBaseByDtiS1::None)]
fn pawn_action_inter_without_reads_is_chosen_by_its_dti_id(
    #[case] dti: u32,
    #[case] expected: CPawnActInterBaseByDtiS1,
) {
    let s1 = ctx("01010004");
    let model = PawnAIAction::V52(Tbl2Body {
        head: PawnAIActionHead {
            unused: 0,
            unused_2: 0,
        },
        records: vec![action(vec![inter(9, expected)])],
    });
    let bytes = model.write(s1).expect("writes s1");
    let inters_at = 16 + 4 + 4 + 8 + 4 + 4 + 4;
    assert_eq!(bytes[inters_at..inters_at + 12], words(&[1, 9, dti]));
    assert_eq!(PawnAIAction::read(&bytes, s1).expect("reads s1"), model);
}

#[rstest]
#[case::human_enemy(CHumanEnemyParamS1::field_table as fn(Layout) -> Vec<FieldRow>, 45)]
#[case::job_base(NJobParamCJobInfoS1::field_table as fn(Layout) -> Vec<FieldRow>, 43)]
#[case::spot_item(CSpotItemDataS1::field_table as fn(Layout) -> Vec<FieldRow>, 2)]
fn season1_param_field_table_lists_each_read(
    #[case] table: fn(Layout) -> Vec<FieldRow>,
    #[case] reads: usize,
) {
    assert_eq!(table(Layout::Pc).len(), reads);
}
