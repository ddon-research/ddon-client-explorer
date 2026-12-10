//! Conformance of `export --enrich` on the real client folder `DDON_CLIENT_DIR` names:
//! the enum and bitflag rules name real game records, while plain `export` writes no `enriched`
//! section.

use crate::support::run_cli;
use ddon_client_fs::{ClientDirs, ClientFolder};
use rstest::rstest;
use serde_json::Value;
use tempfile::TempDir;

#[rstest]
#[case::enemy_blood_stain(
    "EM/EM020402/obj/em/em020402/params/em020402_blood.ebs",
    "em020402_blood.ebs.json",
    &[(".blood_stain_type", "nEnemy::ENEMY_BLOOD_STAIN_TYPE")]
)]
#[case::em_damage_dir_info(
    "em_common/obj/em/emParams/emDamageDirInfo.edv",
    "emDamageDirInfo.edv.json",
    &[
        (".dir_judge_type", "nEnemy::DM_DIR_JUDGE_TYPE"),
        (".em_category", "nEnemy::EM_CLASS_TYPE"),
    ]
)]
#[case::em_dmg_timer_tbl(
    "EM/EM010111/obj/em/em010100/params/em010100.dtt",
    "em010100.dtt.json",
    &[(".type_", "nEnemy::DMG_TIMER_TYPE")]
)]
#[case::named_param(
    "game_common/param/named_param.ndp",
    "named_param.ndp.json",
    &[(".type_", "cNamedParam::NAMED_TYPE")]
)]
#[case::shrink_blow_value(
    "game_common/etc/shrinkBlowValue.sbv",
    "shrinkBlowValue.sbv.json",
    &[(".damage_type", "nObjCollision::SHRINK_BLOW_TYPE")]
)]
#[case::catch_info_param(
    "Human/obj/catchparam/pl000000.cip",
    "pl000000.cip.json",
    &[(".catch_type", "nCatch::CATCH_TYPE")]
)]
#[case::caught_info_param(
    "Human/obj/catchparam/pl000000.caip",
    "pl000000.caip.json",
    &[(".catch_type", "nCatch::CATCH_TYPE")]
)]
#[case::event_param(
    "base/event/event_list.evp",
    "event_list.evp.json",
    &[
        (".type_", "cEventParam::EVENT_TYPE"),
        (".light_ctrl", "cEventParam::LIGHT_CTRL_TYPE"),
        (".flag", "cEventParam::EVENT_FLAG"),
        (".ctrl_type", "cEventParam::OM_CTRL_TYPE"),
    ]
)]
#[case::pawn_quest_talk(
    "MyRoom/etc/npc/PawnQuestTalk.pqt",
    "PawnQuestTalk.pqt.json",
    &[
        (".msg_type", "rPawnQuestTalk::MSGTYPE"),
        (".res_type", "rPawnQuestTalk::RESTYPE"),
    ]
)]
#[case::em_base_info_sv(
    "em_common/obj/em/emParams/emBaseInfo.ebi_sv",
    "emBaseInfo.ebi_sv.json",
    &[(".em_category", "nEnemy::ENEMY_CATEGORY")]
)]
#[case::quest_text_data(
    "quest/q90020301/ui/00_param/quest_text/q90020301_00.qtd",
    "q90020301_00.qtd.json",
    &[(".kind", "nQuest::QUEST_TEXT_TYPE")]
)]
#[case::scenario(
    "stage/st0200/st0200/scr/st0200/etc/st0200_door.sce",
    "st0200_door.sce.json",
    &[
        (".mTaskType", "SCENARIO_TASK_ENUM"),
        (".mBootType", "SCENARIO_BOOT_ENUM"),
        (".mPriority", "SCENARIO_PRIO_ENUM"),
    ]
)]
#[case::scheduler(
    "base/fade/white_in.sdl",
    "white_in.sdl.json",
    &[
        (".track_type", "rScheduler::TRACK::TYPE"),
        (".prop_type", "MtProperty::TYPE"),
        (".mode", "rScheduler::KEY::MODE"),
    ]
)]
#[case::gui_message(
    "ui/gui_cmn/ui/00_message/common/stage_list.gmd",
    "stage_list.gmd.json",
    &[(".language_id", "nGUI::LANGUAGE")]
)]
#[case::item_list(
    "base/etc/itemlist.ipa",
    "itemlist.ipa.json",
    &[
        (".category", "rItemList::ITEM_CATEGORY"),
        (".wep_category", "nWeapon::WEAPON_CATEGORY"),
        (".sex", "rItemList::SEX_TYPE"),
        (".physical_type", "rItemList::rItemParam::PHYSICAL_TYPE"),
        (".element_type", "rItemList::rItemParam::ELEMENT_TYPE"),
        (".kind_type", "rItemList::rParam::PARAM_KIND"),
        (".kind_type", "rItemList::rVsEnemyParam::EM_PHYLOGENY_KIND"),
        (".kind_type", "rItemList::KIND_TYPE"),
        (".is_use_job", "nHuman::JOB_ENUM"),
        (".flag", "rItemList::rItemParam::FLAG_TYPE"),
    ]
)]
#[case::rage_table(
    "EM/EM015000/obj/em/em015000/params/em015000.rag",
    "em015000.rag.json",
    &[(".mind_status", "cRage::MIND_STATUS")]
)]
#[case::shop_goods(
    "sg300000/etc/goods_dogma01.spg_tbl",
    "goods_dogma01.spg_tbl.json",
    &[
        (".category", "cShopGoods::CATEGORY_TYPE"),
        (".sale_type", "cShopGoods::SALE_TYPE"),
        (".replenish_type", "cShopGoods::REPLENISH_TYPE"),
    ]
)]
#[case::tex_detail_edit(
    "base/etc/ddo_texture_detail.tde",
    "ddo_texture_detail.tde.json",
    &[(".mType", "rTexDetailEdit::DETAIL_TYPE")]
)]
#[case::sound_opt_data(
    "sound/sound_common/sound/set/option.sot",
    "option.sot.json",
    &[(".category", "rSoundRequest::SOUND_REQUEST_CATEGORY")]
)]
#[case::ai_pawn_skill_param_tbl(
    "game_common/pw/pw_skl_prm.aps",
    "pw_skl_prm.aps.json",
    &[(".skill_ocd[0]", "nObjCondition::OCD_BAD_TYPE")]
)]
#[case::ai_pawn_act_no_switch(
    "pawn/pw/pw_act_sw_00.pas",
    "pw_act_sw_00.pas.json",
    &[(".type_flag[0]", "PW_ACT_SW_TYPE")]
)]
#[case::scenario_out_of_closure(
    "stage/st0100/st0100_00/scr/st0100/etc/st0100_door_00.sce",
    "st0100_door_00.sce.json",
    &[
        (".mCheckType", "SCENARIO_CHECK_ENUM"),
        (".mStatus", "SCENARIO_STATUS_FLAG"),
    ]
)]
#[case::stage_info_load_flag(
    "stage/st0100/st0100/scr/st0100/etc/st0100.sti",
    "st0100.sti.json",
    &[(".sce_load_flag", "rStageInfo::LOAD_FLAG")]
)]
#[case::enemy_status_change(
    "EM/EM100104/obj/em/em020700/params/em020700.est",
    "em020700.est.json",
    &[(".bit_contrl_command", "cEnemyStatusChange::BIT_COMMAND_TYPE")]
)]
#[case::bit_table(
    "EM/EM010152/obj/em/em010152/params/montageBit.btb",
    "montageBit.btb.json",
    &[(".command_type", "cEnemyStatusChange::BIT_COMMAND_TYPE")]
)]
#[case::shot_req_info2(
    "EM/EM022000/obj/em/em022000/params/em022000.sri2",
    "em022000.sri2.json",
    &[
        (".data_elems_0_shot_flag", "cShotReqInfo2::SHOT_REQ_TYPE"),
        (".data_elems_0_enchant_element_type", "nDDOGame::ELEMENT_TYPE"),
    ]
)]
fn enum_and_flag_rules_enrich_real_files(
    #[case] relative: &str,
    #[case] output_name: &str,
    #[case] expectations: &[(&str, &str)],
) {
    let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: enrich: unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let input = rom.join(relative);
    let root = TempDir::new().expect("temporary folder");
    let out = root.path().join("out");
    let input_str = input.to_str().expect("UTF-8 input path");
    let out_str = out.to_str().expect("UTF-8 out path");
    let rom_str = rom.to_str().expect("UTF-8 rom path");

    let (result, printed) = run_cli(&[
        "export",
        input_str,
        "--to",
        "json",
        "--out",
        out_str,
        "--enrich",
        rom_str,
    ]);
    assert!(result.is_ok(), "{result:?}\n{printed}");

    let bytes = std::fs::read(out.join(output_name)).expect("exported JSON");
    let document: Value = serde_json::from_slice(&bytes).expect("valid JSON");
    let enriched = document["enriched"]
        .as_object()
        .expect("enriched section present");
    for &(suffix, enumeration) in expectations {
        let matched = enriched.iter().any(|(path, entry)| {
            path.ends_with(suffix)
                && entry["kind"].as_str() == Some("enum")
                && entry["enumeration"].as_str() == Some(enumeration)
        });
        assert!(
            matched,
            "expected enriched entry ending with `{suffix}` for `{enumeration}` in {output_name}"
        );
    }
}

#[test]
fn plain_export_leaves_no_enriched_section() {
    let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: enrich: unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let input = rom.join("base/event/event_list.evp");
    let root = TempDir::new().expect("temporary folder");
    let out = root.path().join("out");
    let input_str = input.to_str().expect("UTF-8 input path");
    let out_str = out.to_str().expect("UTF-8 out path");

    let (result, printed) = run_cli(&["export", input_str, "--to", "json", "--out", out_str]);
    assert!(result.is_ok(), "{result:?}\n{printed}");

    let bytes = std::fs::read(out.join("event_list.evp.json")).expect("exported JSON");
    let document: Value = serde_json::from_slice(&bytes).expect("valid JSON");
    assert!(document.get("enriched").is_none());
}

#[rstest]
#[case::xfs_scenario("stage/st0200/st0200/scr/st0200/etc/st0200_door.sce", "st0200_door.sce.json", "st0200_door.sce")]
#[case::tbl2_event_param("base/event/event_list.evp", "event_list.evp.json", "event_list.evp")]
#[case::area_master_spot("ui/uGUIAreaMaster/ui/00_param/master/am_spot_01.ams", "am_spot_01.ams.json", "am_spot_01.ams")]
#[case::ai_pawn_act_switch("pawn/pw/pw_act_sw_00.pas", "pw_act_sw_00.pas.json", "pw_act_sw_00.pas")]
fn import_ignores_enriched_section_byte_for_byte(
    #[case] relative: &str,
    #[case] document_name: &str,
    #[case] imported_name: &str,
) {
    let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: enrich: unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let input = rom.join(relative);
    let root = TempDir::new().expect("temporary folder");
    let plain_out = root.path().join("plain_out");
    let enriched_out = root.path().join("enriched_out");
    let plain_in = root.path().join("plain_in");
    let enriched_in = root.path().join("enriched_in");
    let input_str = input.to_str().expect("UTF-8 input path");
    let rom_str = rom.to_str().expect("UTF-8 rom path");

    let (result, printed) = run_cli(&[
        "export",
        input_str,
        "--to",
        "json",
        "--out",
        plain_out.to_str().expect("UTF-8"),
    ]);
    assert!(result.is_ok(), "{result:?}\n{printed}");

    let (result, printed) = run_cli(&[
        "export",
        input_str,
        "--to",
        "json",
        "--out",
        enriched_out.to_str().expect("UTF-8"),
        "--enrich",
        rom_str,
    ]);
    assert!(result.is_ok(), "{result:?}\n{printed}");

    let plain_doc = plain_out.join(document_name);
    let enriched_doc = enriched_out.join(document_name);
    let enriched_json: Value =
        serde_json::from_slice(&std::fs::read(&enriched_doc).expect("enriched JSON"))
            .expect("valid JSON");
    assert!(enriched_json.get("enriched").is_some());

    let (result, printed) = run_cli(&[
        "import",
        plain_doc.to_str().expect("UTF-8"),
        "--out",
        plain_in.to_str().expect("UTF-8"),
    ]);
    assert!(result.is_ok(), "{result:?}\n{printed}");

    let (result, printed) = run_cli(&[
        "import",
        enriched_doc.to_str().expect("UTF-8"),
        "--out",
        enriched_in.to_str().expect("UTF-8"),
    ]);
    assert!(result.is_ok(), "{result:?}\n{printed}");

    let original_bytes = std::fs::read(&input).expect("original file");
    let plain_bytes = std::fs::read(plain_in.join(imported_name)).expect("plain imported");
    let enriched_bytes = std::fs::read(enriched_in.join(imported_name)).expect("enriched imported");
    assert_eq!(plain_bytes, original_bytes);
    assert_eq!(enriched_bytes, plain_bytes);
}

#[rstest]
#[case::area_master_spot(
    "ui/uGUIAreaMaster/ui/00_param/master/am_spot_01.ams",
    "am_spot_01.ams.json",
    &[
        (".category_no", "message"),
        (".stage_no_map", "stage"),
        (".stage_no_map.area", "stage_area"),
    ]
)]
#[case::named_param(
    "game_common/param/named_param.ndp",
    "named_param.ndp.json",
    &[(".id", "named_enemy")]
)]
#[case::stage_info_area(
    "stage/st0100/st0100/scr/st0100/etc/st0100.sti",
    "st0100.sti.json",
    &[
        (".stage_no", "stage"),
        (".stage_no.area", "stage_area"),
    ]
)]
fn derived_cross_table_joins_enrich_real_files(
    #[case] relative: &str,
    #[case] output_name: &str,
    #[case] expectations: &[(&str, &str)],
) {
    let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: enrich: unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let input = rom.join(relative);
    let root = TempDir::new().expect("temporary folder");
    let out = root.path().join("out");
    let (result, printed) = run_cli(&[
        "export",
        input.to_str().expect("UTF-8 input path"),
        "--to",
        "json",
        "--out",
        out.to_str().expect("UTF-8 out path"),
        "--enrich",
        rom.to_str().expect("UTF-8 rom path"),
    ]);
    assert!(result.is_ok(), "{result:?}\n{printed}");

    let bytes = std::fs::read(out.join(output_name)).expect("exported JSON");
    let document: Value = serde_json::from_slice(&bytes).expect("valid JSON");
    let enriched = document["enriched"]
        .as_object()
        .expect("enriched section present");
    for &(suffix, kind) in expectations {
        let matched = enriched
            .iter()
            .any(|(path, entry)| path.ends_with(suffix) && entry["kind"].as_str() == Some(kind));
        assert!(
            matched,
            "expected enriched entry ending with `{suffix}` of kind `{kind}` in {output_name}"
        );
    }
}
