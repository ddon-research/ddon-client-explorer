//! Conformance of `export --enrich` on the real client folder `DDON_CLIENT_DIR` names:
//! the enum and bitflag rules name real game records beside their fields, plain `export` writes
//! no mark, and the import refuses an enriched document while the plain one comes back byte for
//! byte.

use crate::support::{find_translation_csv, run_cli, shared_enrich, with_enriched_keys};
use ddon_client_fs::{ClientDirs, ClientFolder};
use rstest::rstest;
use serde_json::Value;
use std::collections::BTreeSet;
use tempfile::TempDir;

#[rstest]
#[case::enemy_blood_stain(
    "EM/EM020402/obj/em/em020402/params/em020402_blood.ebs",
    "em020402_blood.ebs.json",
    &["blood_stain_type"]
)]
#[case::em_damage_dir_info(
    "em_common/obj/em/emParams/emDamageDirInfo.edv",
    "emDamageDirInfo.edv.json",
    &[
        "dir_judge_type",
        "em_category",
    ]
)]
#[case::em_dmg_timer_tbl(
    "EM/EM010111/obj/em/em010100/params/em010100.dtt",
    "em010100.dtt.json",
    &["type_"]
)]
#[case::named_param(
    "game_common/param/named_param.ndp",
    "named_param.ndp.json",
    &["type_"]
)]
#[case::shrink_blow_value(
    "game_common/etc/shrinkBlowValue.sbv",
    "shrinkBlowValue.sbv.json",
    &["damage_type", "lv"]
)]
#[case::catch_info_param(
    "Human/obj/catchparam/pl000000.cip",
    "pl000000.cip.json",
    &["catch_type"]
)]
#[case::caught_info_param(
    "Human/obj/catchparam/pl000000.caip",
    "pl000000.caip.json",
    &["catch_type"]
)]
#[case::event_param(
    "base/event/event_list.evp",
    "event_list.evp.json",
    &[
        "type_",
        "light_ctrl",
        "flag",
        "ctrl_type",
        "lot_type",
    ]
)]
#[case::pawn_quest_talk(
    "MyRoom/etc/npc/PawnQuestTalk.pqt",
    "PawnQuestTalk.pqt.json",
    &[
        "msg_type",
        "res_type",
        "parsonality",
    ]
)]
#[case::em_base_info_sv(
    "em_common/obj/em/emParams/emBaseInfo.ebi_sv",
    "emBaseInfo.ebi_sv.json",
    &["em_category"]
)]
#[case::quest_text_data(
    "quest/q90020301/ui/00_param/quest_text/q90020301_00.qtd",
    "q90020301_00.qtd.json",
    &["kind"]
)]
#[case::scenario(
    "stage/st0200/st0200/scr/st0200/etc/st0200_door.sce",
    "st0200_door.sce.json",
    &[
        "mTaskType",
        "mBootType",
        "mPriority",
    ]
)]
#[case::scheduler(
    "base/fade/white_in.sdl",
    "white_in.sdl.json",
    &[
        "track_type",
        "prop_type",
        "mode",
    ]
)]
#[case::gui_message(
    "ui/gui_cmn/ui/00_message/common/stage_list.gmd",
    "stage_list.gmd.json",
    &["language_id"]
)]
#[case::item_list(
    "base/etc/itemlist.ipa",
    "itemlist.ipa.json",
    &[
        "category",
        "wep_category",
        "sex",
        "physical_type",
        "element_type",
        "kind_type",
        "kind_type",
        "kind_type",
        "is_use_job",
        "flag",
    ]
)]
#[case::rage_table(
    "EM/EM015000/obj/em/em015000/params/em015000.rag",
    "em015000.rag.json",
    &["mind_status"]
)]
#[case::shop_goods(
    "sg300000/etc/goods_dogma01.spg_tbl",
    "goods_dogma01.spg_tbl.json",
    &[
        "category",
        "sale_type",
        "replenish_type",
    ]
)]
#[case::tex_detail_edit(
    "base/etc/ddo_texture_detail.tde",
    "ddo_texture_detail.tde.json",
    &["mType"]
)]
#[case::sound_opt_data(
    "sound/sound_common/sound/set/option.sot",
    "option.sot.json",
    &["category"]
)]
#[case::ai_pawn_skill_param_tbl(
    "game_common/pw/pw_skl_prm.aps",
    "pw_skl_prm.aps.json",
    &["skill_ocd", "input_info", "ai_pawn_skill_param_flag"]
)]
#[case::ai_pawn_act_no_switch(
    "pawn/pw/pw_act_sw_00.pas",
    "pw_act_sw_00.pas.json",
    &["type_flag"]
)]
#[case::scenario_out_of_closure(
    "stage/st0100/st0100_00/scr/st0100/etc/st0100_door_00.sce",
    "st0100_door_00.sce.json",
    &[
        "mCheckType",
        "mStatus",
    ]
)]
#[case::stage_info_load_flag(
    "stage/st0100/st0100/scr/st0100/etc/st0100.sti",
    "st0100.sti.json",
    &["sce_load_flag", "flag"]
)]
#[case::enemy_status_change(
    "EM/EM100104/obj/em/em020700/params/em020700.est",
    "em020700.est.json",
    &["bit_contrl_command"]
)]
#[case::bit_table(
    "EM/EM010152/obj/em/em010152/params/montageBit.btb",
    "montageBit.btb.json",
    &["command_type"]
)]
#[case::shot_req_info2(
    "EM/EM022000/obj/em/em022000/params/em022000.sri2",
    "em022000.sri2.json",
    &[
        "data_elems_0_shot_flag",
        "data_elems_0_enchant_element_type",
    ]
)]
#[case::wep_cate_res_tbl(
    "character_edit_select/etc/wepCateResTbl.wcrt",
    "wepCateResTbl.wcrt.json",
    &["category"]
)]
#[case::ability_list(
    "base/obj/pl/pl000000/param/etc/abilityinfo.abl",
    "abilityinfo.abl.json",
    &["param_type", "correct_type"]
)]
#[case::ai_pawn_auto_motion_tbl(
    "game_common/pw/talk_m.pam",
    "talk_m.pam.json",
    &["mot_type", "group_no", "group_select_type", "enable_situation"]
)]
#[case::ai_pawn_auto_word_tbl(
    "game_common/pw/talk_w.paw",
    "talk_w.paw.json",
    &["auto_word_situation_id", "link_auto_motion_type"]
)]
#[case::ai_pawn_em_param(
    "game_common/pw/pw_emprm_def.pep",
    "pw_emprm_def.pep.json",
    &["em_sp_status"]
)]
#[case::ai_pawn_order(
    "game_common/pw/pw_odr.pao",
    "pw_odr.pao.json",
    &[
        "order_type",
        "order_group",
        "order_category",
        "order_attr_flag",
        "order_sp_id",
        "order_attr_act_group",
        "action_cancel_flag",
    ]
)]
#[case::ai_sensor(
    "EM/EM100105/obj/em/em022000/params/em022000.sn2",
    "em022000.sn2.json",
    &["status_flag"]
)]
#[case::area_master_rank_data(
    "ui/uGUIAreaMaster/ui/00_param/master/am_rank_17.amr",
    "am_rank_17.amr.json",
    &["bonus_type"]
)]
#[case::magic_chant_param(
    "job04/obj/pl/pl000000/param/magicchantparam/job04.chant",
    "job04.chant.json",
    &["end_type", "shot_option", "chant_command_level"]
)]
#[case::navigation_mesh(
    "stage/st0952/st0952/scr/rm/rm012/etc/rm012_nav.nav",
    "rm012_nav.nav.json",
    &["kind"]
)]
#[case::partner_pawn_talk(
    "MyRoom/etc/npc/PartnerPawnTalk.ppt",
    "PartnerPawnTalk.ppt.json",
    &["kind"]
)]
#[case::weapon_offset(
    "Human/obj/pl/pl000000/param/weapon_offset/secondary.wpn_ofs",
    "secondary.wpn_ofs.json",
    &["const_type"]
)]
#[case::npc_ledger_list(
    "npc/npc_common/etc/npc/npc.nll",
    "npc.nll.json",
    &["sex", "voice_type", "unit_type"]
)]
#[case::om_param(
    "base/obj/om/pmparam.omp",
    "pmparam.omp.json",
    &["om_set_type", "blink_type"]
)]
#[case::location_data(
    "stage/st0910/st0910/scr/st0910/etc/st0910.lcd",
    "st0910.lcd.json",
    &["kind"]
)]
#[case::field_map_data(
    "ui/gui_cmn/scr/st0100/etc/st0100.fmd",
    "st0100.fmd.json",
    &["kind"]
)]
#[case::stage_map(
    "ui/gui_cmn/param/stage_map.smp",
    "stage_map.smp.json",
    &["stage_flag"]
)]
#[case::stage_list(
    "base/scr/stage_list.slt",
    "stage_list.slt.json",
    &["stage_type"]
)]
#[case::room_wear_param(
    "MyRoom/etc/npc/roomwear.rwr",
    "roomwear.rwr.json",
    &["type_"]
)]
#[case::weapon_res_table(
    "character_edit_select/etc/wepResTable.wrt",
    "wepResTable.wrt.json",
    &["sex"]
)]
#[case::quest_list_set(
    "quest/q90020202/quest/90020202/q90020202_st0203.qst",
    "q90020202_st0203.qst.json",
    &["mKind"]
)]
#[case::fsm_call_message(
    "event/st0889/st0889ev000/event/st0889/ev000/fsm/st0889ev000.fsm",
    "st0889ev000.fsm.json",
    &["mMsgType"]
)]
#[case::fsm_call_announce(
    "stage/st0100/st0100/scr/st0100/fsm/fix_0002.fsm",
    "fix_0002.fsm.json",
    &["mType", "mQuestId"]
)]
#[case::fsm_call_event(
    "stage/st0200/st0200/scr/st0200/fsm/exe_st0200ev005.fsm",
    "exe_st0200ev005.fsm.json",
    &["mStageNo"]
)]
#[case::fsm_location_name(
    "stage/st0200/st0200/scr/st0200/fsm/st0200ev090.fsm",
    "st0200ev090.fsm.json",
    &["mStageNo"]
)]
#[case::fsm_set_action(
    "event/st0940/st0940ev005/event/st0940/ev005/fsm/n6000.fsm",
    "n6000.fsm.json",
    &["mActionType"]
)]
#[case::fsm_set_change_think_and_quest_msg(
    "quest/q90000120/quest/90000120/n0011.fsm",
    "n0011.fsm.json",
    &["mThink", "mMsgType", "mQstNo"]
)]
#[case::fsm_set_neck(
    "event/st0940/st0940ev005/event/st0940/ev005/fsm/n6000b.fsm",
    "n6000b.fsm.json",
    &["mTargetType"]
)]
#[case::fsm_set_waypoint(
    "quest/q90000120/quest/90000120/n0214.fsm",
    "n0214.fsm.json",
    &["mType"]
)]
#[case::obj_collision_element(
    "EM/EM010100/obj/em/em010100/collision/em010100.col",
    "em010100.col.json",
    &["element_type2"]
)]
#[case::parent_region_status_param(
    "EM/EM010100/obj/em/em010100/params/em010100.prs",
    "em010100.prs.json",
    &["region_category", "regenerate_proprirty"]
)]
#[case::child_region_status_param_list(
    "EM/EM010100/obj/em/em010100/params/em010100.rsl",
    "em010100.rsl.json",
    &["status_type", "core_point_type"]
)]
#[case::erosion_region(
    "EM/EM015012/obj/em/em015012/params/em015012.reg_ersion",
    "em015012.reg_ersion.json",
    &["region_category"]
)]
#[case::erosion_super_info(
    "EM/EM015017/obj/em/em015017/params/em015017.eroSuper_info",
    "em015017.eroSuper_info.json",
    &["region_category", "corepoint_type"]
)]
#[case::em_work_rate_table(
    "EM/EM010211/obj/em/em010211/params/em010211.ewk",
    "em010211.ewk.json",
    &["work_rate_status"]
)]
#[case::evaluation_table(
    "em_common/obj/em/emParams/evaluation.evl",
    "evaluation.evl.json",
    &["evalution_category"]
)]
#[case::pawn_ai_action(
    "pawn/pw/pwact_tbl.paa",
    "pwact_tbl.paa.json",
    &["enable_job_flag", "just_range_job", "element_type"]
)]
#[case::priority_think(
    "pawn/pw/priothk.ptk",
    "priothk.ptk.json",
    &["target_party_flag", "do_act_no_job"]
)]
fn enum_and_flag_rules_enrich_real_files(
    #[case] relative: &'static str,
    #[case] output_name: &str,
    #[case] fields: &[&str],
) {
    let Some(shared) = shared_enrich() else {
        return;
    };
    with_enriched_keys(shared, relative, false, keys, |keys| {
        for field in fields {
            let named = [format!("{field}_name"), format!("{field}_names")];
            assert!(
                named.iter().any(|name| keys.contains(name)),
                "expected `{field}` named beside it in {output_name}"
            );
        }
    });
}

/// Every key of every object `value` holds.
fn keys(value: &Value) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    let mut values = vec![value];
    while let Some(value) = values.pop() {
        match value {
            Value::Object(fields) => {
                keys.extend(fields.keys().cloned());
                values.extend(fields.values());
            }
            Value::Array(items) => values.extend(items),
            _ => {}
        }
    }
    keys
}

#[test]
fn plain_export_leaves_no_mark() {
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
fn import_refuses_an_enriched_document_and_takes_the_plain_one(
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
    assert_eq!(enriched_json.get("enriched"), Some(&Value::Bool(true)));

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
    assert!(result.is_err(), "{printed}");
    assert!(printed.contains("--enrich"), "{printed}");
    assert!(!enriched_in.join(imported_name).exists());

    let original_bytes = std::fs::read(&input).expect("original file");
    let plain_bytes = std::fs::read(plain_in.join(imported_name)).expect("plain imported");
    assert_eq!(plain_bytes, original_bytes);
}

#[rstest]
#[case::area_master_spot(
    "ui/uGUIAreaMaster/ui/00_param/master/am_spot_01.ams",
    "am_spot_01.ams.json",
    &[
        "category_no_text",
        "stage_no_map_name",
        "stage_no_map_area_name",
    ]
)]
#[case::named_param(
    "game_common/param/named_param.ndp",
    "named_param.ndp.json",
    &["id_name"]
)]
#[case::stage_info_area(
    "stage/st0100/st0100/scr/st0100/etc/st0100.sti",
    "st0100.sti.json",
    &[
        "stage_no_name",
        "stage_no_area_name",
    ]
)]
#[case::human_enemy_equip(
    "game_common/param/hmem/equiplist.hmeq",
    "equiplist.hmeq.json",
    &[
        "main_weapon_id_name",
        "wear_top_id_name",
    ]
)]
#[case::weapon_res_table(
    "wep_res_table/etc/wepResTable.wrt",
    "wepResTable.wrt.json",
    &["mp_model_res_path"]
)]
#[case::wep_cate_res_table_paths(
    "character_edit_select/etc/wepCateResTbl.wcrt",
    "wepCateResTbl.wcrt.json",
    &["category_name", "mp_eff_res_path"]
)]
#[case::character_edit_model_palette(
    "character_edit_common/obj/pl/pl000000/edit/palette/pl/pl_hair.edt_mod_pal",
    "pl_hair.edt_mod_pal.json",
    &["path_path"]
)]
#[case::furniture_layout(
    "MyRoom/param/furniture_layout.fnl",
    "furniture_layout.fnl.json",
    &["gmd_idx_text"]
)]
#[case::item_list_skill_learn(
    "base/etc/itemlist.ipa",
    "itemlist.ipa.json",
    &["param1_name", "param2_name", "item_index", "category2_name", "sub_category_name"]
)]
#[case::player_exp_table(
    "game_common/param/PlayerExpTable.exp",
    "PlayerExpTable.exp.json",
    &["level"]
)]
#[case::craft_element_exp(
    "craft_common/craft/craft_element_exp.cee",
    "craft_element_exp.cee.json",
    &["level"]
)]
#[case::craft_upgrade_exp(
    "craft_common/craft/craft_upgrade_exp.cuex",
    "craft_upgrade_exp.cuex.json",
    &["level"]
)]
#[case::em_base_info_sv_enemy_no(
    "em_common/obj/em/emParams/emBaseInfo.ebi_sv",
    "emBaseInfo.ebi_sv.json",
    &["enemy_no"]
)]
#[case::stage_list_stage_id(
    "base/scr/stage_list.slt",
    "stage_list.slt.json",
    &["stage_id"]
)]
#[case::om_param_unit_type(
    "base/obj/om/pmparam.omp",
    "pmparam.omp.json",
    &["unit_type_name"]
)]
#[case::scheduler_resource_name(
    "base/fade/white_in.sdl",
    "white_in.sdl.json",
    &["resource_name"]
)]
#[case::npc_ledger_institution(
    "npc/npc_common/etc/npc/npc.nll",
    "npc.nll.json",
    &["function_id_type", "kind_name"]
)]
#[case::texture_pitch_or_linear_size(
    "base/fade/NullWhite.tex",
    "NullWhite.tex.json",
    &["pitch_or_linear_size"]
)]
#[case::replace_ward_gmd_list(
    "ui/gui_cmn/ui/00_param/same_letter_list.repgmdlist",
    "same_letter_list.repgmdlist.json",
    &["path_crc", "type_", "type_name"]
)]
#[case::archive_list_array(
    "launcher/ala/ala_launcher/16.ala",
    "16.ala.json",
    &["path_crc", "type_name"]
)]
#[case::magic_command_word(
    "job06/obj/pl/pl000000/param/chantcommand/magicword.mcw",
    "magicword.mcw.json",
    &["word_name"]
)]
#[case::material_dti(
    "armor/aa200000_00/obj/aa/aa200000/model/aa200000_00.mrl",
    "aa200000_00.mrl.json",
    &["dti_name"]
)]
#[case::gui_dti(
    "event/st0110/st0110ev000/ui/04_event/event_title.gui",
    "event_title.gui.json",
    &["dti_name"]
)]
#[case::sound_bank_dti(
    "character_edit_select/sound/se/id/id_com/id_com.sbkr",
    "id_com.sbkr.json",
    &["dti_name"]
)]
#[case::zone_dti(
    "om/om502530/obj/om/om502530/etc/tri_om502530.zon",
    "tri_om502530.zon.json",
    &["dti_name"]
)]
fn derived_cross_table_joins_enrich_real_files(
    #[case] relative: &'static str,
    #[case] output_name: &str,
    #[case] fields: &[&str],
) {
    let Some(shared) = shared_enrich() else {
        return;
    };
    with_enriched_keys(shared, relative, false, keys, |keys| {
        for field in fields {
            assert!(keys.contains(*field), "expected `{field}` in {output_name}");
        }
    });
}

#[rstest]
#[case::gui_message(
    "ui/gui_cmn/ui/00_message/common/stage_list.gmd",
    "stage_list.gmd.json",
    &["messages_japanese", "messages_english"]
)]
#[case::msg_set(
    "clankyoten/ui/00_message/pawn/clan/ppo005.mss",
    "ppo005.mss.json",
    &["gmd_index_text", "gmd_index_text_japanese", "gmd_index_text_english"]
)]
#[case::quest_text_data(
    "quest/q00000001/ui/00_param/quest_text/q00000001_00.qtd",
    "q00000001_00.qtd.json",
    &["msg_gmd_idx_text", "msg_gmd_idx_text_japanese", "msg_gmd_idx_text_english"]
)]
#[case::item_list_descriptions(
    "base/etc/itemlist.ipa",
    "itemlist.ipa.json",
    &[
        "item_id_name_japanese",
        "item_id_name_english",
        "item_id_description_japanese",
        "item_id_description_english",
    ]
)]
fn translation_csv_enriches_real_files_inline(
    #[case] relative: &'static str,
    #[case] output_name: &str,
    #[case] fields: &[&str],
) {
    let Some(shared) = shared_enrich() else {
        return;
    };
    if shared.translated.is_none() {
        eprintln!("conformance: enrich: unavailable (gmd.csv not beside DDON_CLIENT_DIR)");
        return;
    }
    with_enriched_keys(shared, relative, true, keys, |keys| {
        for field in fields {
            assert!(keys.contains(*field), "expected `{field}` in {output_name}");
        }
    });
}

#[test]
fn translation_cli_smoke_enriches_stage_list() {
    let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: enrich: unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let Some(csv) = find_translation_csv(&rom) else {
        eprintln!("conformance: enrich: unavailable (gmd.csv not beside DDON_CLIENT_DIR)");
        return;
    };
    let input = rom.join("ui/gui_cmn/ui/00_message/common/stage_list.gmd");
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
        "--translation",
        csv.to_str().expect("UTF-8 csv path"),
    ]);
    assert!(result.is_ok(), "{result:?}\n{printed}");
    let bytes = std::fs::read(out.join("stage_list.gmd.json")).expect("exported JSON");
    let document: Value = serde_json::from_slice(&bytes).expect("valid JSON");
    let keys = keys(&document);
    assert!(keys.contains("messages_japanese"));
    assert!(keys.contains("messages_english"));
}
