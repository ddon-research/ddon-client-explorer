//! Synthetic round-trip, build-disambiguation, and DTI tests for season 1 schemas.
#![expect(
    clippy::expect_used,
    reason = "synthetic test builders assert valid round-trips through expect"
)]

use ddon_schema::core::{FieldTable, ReadContext, Resource, Rest, VersionStatus};
use ddon_schema::craft_s1::{
    CraftArmQualityParam, CraftArmQualityParamData, CraftMaterialData, CraftRecipe,
    CraftRecipeEntry, CraftRecipeV6, CraftSkillBurst, CraftSkillBurstData, CraftSkillGain,
    CraftSkillGainData, CraftSkillStr, CraftSkillStrData, CraftWepQualityParam,
    CraftWepQualityParamData,
};
use ddon_schema::dti;
use ddon_schema::framed::{
    AreaInfo, AreaInfoEntryS1, AreaInfoV2, AreaInfoV2S1, RAreaInfoCAreaInfo,
};
use ddon_schema::npc_motion_set::{Info, MotData, NpcMotionSet, Sets, Types, Types7};
use ddon_schema::tbl2::types::{Array, Bool, F32, List, Tbl2Body};
use ddon_schema::{BuildNumber, ClientBuild, Error, Layout, Platform, SEASON1};
use rstest::rstest;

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

#[test]
fn area_info_disambiguates_season1_and_season2_version_2() {
    let s1_model = AreaInfo::V2S1(Box::new(AreaInfoV2S1 {
        area_info: List(vec![
            AreaInfoEntryS1 { area_id: 10 },
            AreaInfoEntryS1 { area_id: 25 },
        ]),
    }));
    let s1_bytes = s1_model.write(s1()).expect("writes s1");
    assert_eq!(s1_bytes.len(), 4 + 4 + 4 + 2 * 4);
    let read_s1 = AreaInfo::read(&s1_bytes, s1()).expect("reads s1");
    assert_eq!(read_s1, s1_model);
    assert_eq!(read_s1.version_status(&s1()), VersionStatus::Expected);
    assert_eq!(
        read_s1.version_status(&s2()),
        VersionStatus::OtherBuild(SEASON1)
    );
    assert_eq!(read_s1.write(s1()), Ok(s1_bytes.clone()));

    let s2_model = AreaInfo::V2(Box::new(AreaInfoV2 {
        area_info: List(vec![RAreaInfoCAreaInfo {
            area_id: 10,
            pos_x: -3,
            pos_y: 7,
        }]),
    }));
    let s2_bytes = s2_model.write(s2()).expect("writes s2");
    assert_eq!(s2_bytes.len(), 4 + 4 + 4 + 12);
    let read_s2 = AreaInfo::read(&s2_bytes, s2()).expect("reads s2");
    assert_eq!(read_s2, s2_model);
    assert_eq!(read_s2.version_status(&s2()), VersionStatus::Expected);
    assert_eq!(read_s2.write(s2()), Ok(s2_bytes.clone()));

    assert_eq!(
        AreaInfo::read(&s1_bytes, Layout::Pc),
        Err(Error::UnknownBuild {
            class: "rAreaInfo",
            build: ClientBuild {
                platform: Platform::Pc,
                number: None,
            },
        })
    );

    let mut unknown = s1_bytes;
    unknown[4..8].copy_from_slice(&9u32.to_le_bytes());
    let read_unk = AreaInfo::read(&unknown, s1()).expect("reads unknown");
    assert_eq!(
        read_unk,
        AreaInfo::Unknown {
            version: 9,
            bytes: Rest(unknown[8..].to_vec()),
        }
    );
    assert_eq!(read_unk.write(s1()), Ok(unknown));
}

#[test]
fn npc_motion_set_disambiguates_season1_and_season2_version_14() {
    let one_set = Sets {
        sets: vec![Info {
            trans_off: Bool(true),
            random_on: Bool(false),
            talk_mot: 1,
            head_ctrl: 2,
            turn_type: 3,
            motions: List(vec![MotData {
                bank_no: 4,
                motion_no: 5,
                wait: 6,
                rand_wait: 7,
                start_frame: 8,
                probability: 9,
                next: 10,
                frame: 11,
                disp_item: Bool(true),
                play_music: Bool(false),
                disable_cancel: Bool(true),
            }]),
        }],
    };
    let mut types7 = core::array::from_fn(|_| Sets::default());
    types7[0] = one_set.clone();
    let s1_model = NpcMotionSet::V14S1(Types7 {
        types: Array(types7),
    });
    let s1_bytes = s1_model.write(s1()).expect("writes s1");
    let read_s1 = NpcMotionSet::read(&s1_bytes, s1()).expect("reads s1");
    assert_eq!(read_s1, s1_model);
    assert_eq!(read_s1.version_status(&s1()), VersionStatus::Expected);
    assert_eq!(
        read_s1.version_status(&s2()),
        VersionStatus::OtherBuild(SEASON1)
    );
    assert_eq!(read_s1.write(s1()), Ok(s1_bytes.clone()));

    let mut types8 = core::array::from_fn(|_| Sets::default());
    types8[0] = one_set;
    let s2_model = NpcMotionSet::V14(Types {
        types: Array(types8),
    });
    let s2_bytes = s2_model.write(s2()).expect("writes s2");
    assert_eq!(s2_bytes.len(), s1_bytes.len() + 8);
    assert_eq!(NpcMotionSet::read(&s2_bytes, s2()), Ok(s2_model));
    assert_eq!(
        NpcMotionSet::read(&s1_bytes, Layout::Pc),
        Err(Error::UnknownBuild {
            class: "rNPCMotionSet",
            build: ClientBuild {
                platform: Platform::Pc,
                number: None,
            },
        })
    );
}

#[rstest]
#[case::skill_gain(0x3fd5_1519, "rCraftSkillGain", "ckg")]
#[case::skill_str(0x46ec_e09c, "rCraftSkillStr", "ckst")]
#[case::skill_burst(0x4bb8_a7c5, "rCraftSkillBurst", "ckb")]
#[case::recipe(0x5810_d1f1, "rCraftRecipe", "rcp")]
#[case::wep_quality(0x60ba_5e0b, "rCraftWepQualityParam", "cqw")]
#[case::arm_quality(0x7676_45be, "rCraftArmQualityParam", "cqa")]
fn craft_s1_dti_ids_resolve(#[case] id: u32, #[case] class: &str, #[case] ext: &str) {
    assert_eq!(dti::class_id(class), id);
    let found = dti::class_of(id).expect("resolves via catalog READ_CLASSES");
    assert_eq!((found.name, found.extension), (class, ext));
}

fn assert_s1_round_trip<T: Resource + PartialEq + std::fmt::Debug>(model: &T) {
    let bytes = model.write(s1()).expect("writes");
    let read = T::read(&bytes, s1()).expect("reads");
    assert_eq!(&read, model);
    assert_eq!(read.version_status(&s1()), VersionStatus::Expected);
    assert_eq!(
        read.version_status(&s2()),
        VersionStatus::OtherBuild(SEASON1)
    );
    assert_eq!(read.write(s1()), Ok(bytes));
}

#[test]
fn craft_s1_tables_and_recipe_round_trip_and_check_build() {
    let arm = CraftArmQualityParam::V3(Tbl2Body {
        head: (),
        records: vec![CraftArmQualityParamData {
            item_rank: 1,
            equip: 2,
            defense: 3,
            magic_defense: 4,
            durability: 5,
            lv: 6,
        }],
    });
    assert_s1_round_trip(&arm);

    let burst = CraftSkillBurst::V2(Tbl2Body {
        head: (),
        records: vec![CraftSkillBurstData {
            total: 10,
            spd_rate1: F32(1.0),
            spd_rate2: F32(1.25),
            spd_rate3: F32(1.5),
            spd_rate4: F32(2.0),
        }],
    });
    assert_s1_round_trip(&burst);

    let gain = CraftSkillGain::V2(Tbl2Body {
        head: (),
        records: vec![CraftSkillGainData {
            main_point: 1,
            sub_point: 2,
            rate: 3,
        }],
    });
    assert_s1_round_trip(&gain);

    let str_tbl = CraftSkillStr::V4(Tbl2Body {
        head: (),
        records: vec![CraftSkillStrData {
            main_rate: 10,
            sub_rate: 20,
            main_great_rate: 30,
            sub_great_rate: 40,
        }],
    });
    assert_s1_round_trip(&str_tbl);

    let wep = CraftWepQualityParam::V2(Tbl2Body {
        head: (),
        records: vec![CraftWepQualityParamData {
            item_rank: 1,
            wep_category: 2,
            attack: 3,
            magic_attack: 4,
            power_rev: 5,
            stan_sav: 6,
            chance: 7,
            shield_stagger: 8,
            shield_stamina: 9,
            t_shield_storage: 10,
            lv: 11,
        }],
    });
    assert_s1_round_trip(&wep);
}

#[test]
fn craft_recipe_v6_round_trips_and_checks_build() {
    let recipe = CraftRecipe::V6(CraftRecipeV6 {
        recipes: List(vec![
            CraftRecipeEntry {
                recipe_id: 100,
                item_id: 200,
                create_time: 30,
                create_num: 1,
                gold: 500,
                exp: 25,
                rank: 2,
                npc_action: 1,
                materials: List(vec![
                    CraftMaterialData {
                        item_id: 300,
                        num: 4,
                        is_sp: Bool(false),
                    },
                    CraftMaterialData {
                        item_id: 301,
                        num: 1,
                        is_sp: Bool(true),
                    },
                ]),
            },
            CraftRecipeEntry {
                recipe_id: 101,
                item_id: 201,
                create_time: 0,
                create_num: 2,
                gold: 0,
                exp: 0,
                rank: 1,
                npc_action: 0,
                materials: List(vec![]),
            },
        ]),
    });
    let b = recipe.write(s1()).expect("writes recipe");
    assert_eq!(&b[..4], b"RCP\0");
    let r = CraftRecipe::read(&b, s1()).expect("reads recipe");
    assert_eq!(r, recipe);
    assert_eq!(r.version_status(&s1()), VersionStatus::Expected);
    assert_eq!(r.version_status(&s2()), VersionStatus::OtherBuild(SEASON1));
    assert_eq!(r.write(s1()), Ok(b));
}

#[test]
fn craft_s1_unknown_version_is_preserved() {
    let mut bytes = CraftSkillGain::V2(Tbl2Body {
        head: (),
        records: vec![],
    })
    .write(s1())
    .expect("writes empty");
    bytes[..4].copy_from_slice(&99u32.to_le_bytes());
    let read = CraftSkillGain::read(&bytes, s1()).expect("reads unknown");
    assert_eq!(
        read,
        CraftSkillGain::Unknown {
            version: 99,
            bytes: Rest(bytes[4..].to_vec()),
        }
    );
    assert_eq!(read.version_status(&s1()), VersionStatus::Uncited(99));
    assert_eq!(read.write(s1()), Ok(bytes));
}

#[test]
fn disambiguated_field_tables_do_not_duplicate_root_rows() {
    let ari_rows = AreaInfo::field_table(Layout::Pc);
    let ari_keys: Vec<_> = ari_rows.iter().map(|r| (r.record, r.name)).collect();
    let ari_unique: std::collections::BTreeSet<_> = ari_keys.iter().copied().collect();
    assert_eq!(ari_keys.len(), ari_unique.len());
    assert_eq!(ari_rows.len(), 6);

    let nms_rows = NpcMotionSet::field_table(Layout::Pc);
    let nms_keys: Vec<_> = nms_rows.iter().map(|r| (r.record, r.name)).collect();
    let nms_unique: std::collections::BTreeSet<_> = nms_keys.iter().copied().collect();
    assert_eq!(nms_keys.len(), nms_unique.len());
    assert_eq!(nms_rows.len(), 23);
}

#[test]
fn season1_malformed_inputs_are_refused() {
    let mut bad_ari = AreaInfo::V2S1(Box::new(AreaInfoV2S1 {
        area_info: List(vec![AreaInfoEntryS1 { area_id: 1 }]),
    }))
    .write(s1())
    .expect("writes s1 ari");
    bad_ari.pop();
    assert!(AreaInfo::read(&bad_ari, s1()).is_err());

    let mut bad_rcp = CraftRecipe::V6(CraftRecipeV6 {
        recipes: List(vec![CraftRecipeEntry {
            recipe_id: 1,
            item_id: 2,
            create_time: 3,
            create_num: 1,
            gold: 4,
            exp: 5,
            rank: 1,
            npc_action: 0,
            materials: List(vec![CraftMaterialData {
                item_id: 9,
                num: 1,
                is_sp: Bool(true),
            }]),
        }]),
    })
    .write(s1())
    .expect("writes rcp");
    let last = bad_rcp.len() - 1;
    bad_rcp[last] = 2;
    assert_eq!(
        CraftRecipe::read(&bad_rcp, s1()),
        Err(Error::Unexpected {
            what: "a bool",
            at: last,
            found: 2,
            expected: 1,
        })
    );
    bad_rcp[0] = b'X';
    assert!(CraftRecipe::read(&bad_rcp, s1()).is_err());
}

#[cfg(feature = "document")]
#[test]
fn export_viewed_keeps_build_number_for_area_info() {
    use ddon_schema::catalog;
    use ddon_schema::document::{self, Plain, TextForm, Views};

    let info = catalog::by_class("rAreaInfo").expect("rAreaInfo registered");
    let s1_bytes = AreaInfo::V2S1(Box::new(AreaInfoV2S1 {
        area_info: List(vec![AreaInfoEntryS1 { area_id: 10 }]),
    }))
    .write(s1())
    .expect("writes s1");
    let s2_bytes = AreaInfo::V2(Box::new(AreaInfoV2 {
        area_info: List(vec![RAreaInfoCAreaInfo {
            area_id: 10,
            pos_x: 1,
            pos_y: 2,
        }]),
    }))
    .write(s2())
    .expect("writes s2");
    let views = Views::<Plain> {
        effect: None,
        enricher: None,
        file: None,
    };
    assert!(
        document::export_viewed(
            info,
            &s1_bytes,
            s1().build,
            TextForm::Json,
            "area_info",
            &views
        )
        .is_ok()
    );
    assert!(
        document::export_viewed(
            info,
            &s2_bytes,
            s2().build,
            TextForm::Json,
            "area_info",
            &views
        )
        .is_ok()
    );
}
