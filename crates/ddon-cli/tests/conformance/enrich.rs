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
