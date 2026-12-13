//! Enrichment of message indices and enum values through its public entries: a message of a
//! fixed file, by index or by key; a message of the file a document's own path names; an
//! enumerator of the enum a field is declared as; and each value no file or enum names left
//! unnamed.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::Resource;
use ddon_client::enrich::{ACHIEVEMENT_NAMES, Enricher, NameKind, Named, TUTORIAL_GUIDE, Unnamed};
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::{Layout, Text};
use rstest::rstest;
use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use std::collections::BTreeMap;

/// A record of struct `shape` holding `value` in `field`.
struct Record {
    shape: &'static str,
    field: &'static str,
    value: i64,
}

impl Serialize for Record {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut record = serializer.serialize_struct(self.shape, 1)?;
        record.serialize_field(self.field, &self.value)?;
        record.end()
    }
}

/// A message file of `texts` whose message `index` is keyed by each `(key, index)` of `keys`.
fn messages(texts: &[&str], keys: &[(&str, u32)]) -> Vec<u8> {
    GuiMessage::V10302(Package {
        language_id: 1,
        update_time: 0,
        package_name: Text::from("names"),
        indices: keys
            .iter()
            .map(|&(name, index)| Index {
                index,
                same_hash_different_name: None,
                hash_a: None,
                hash_b: None,
                name: Text::from(name),
                link: None,
            })
            .collect(),
        hash_table: None,
        messages: texts.iter().copied().map(Text::from).collect(),
    })
    .write(Layout::Pc)
    .expect("writes")
}

const NORMAL_SKILLS: &str = "ui/gui_cmn/ui/00_message/skill/normal_skill_name_01.gmd";
const CUSTOM_SKILLS: &str = "ui/gui_cmn/ui/00_message/skill/custom_skill_name_04.gmd";
const MSG_SET: &str = "npc/n0001/ui/00_message/npc/base/n0001";
const QUEST_INFO: &str = "quest/q00000015/ui/00_message/quest_info/q00000015_00.gmd";
const TUTORIAL_STEPS: &str =
    "tguide/tutorial_guide_97/ui/00_message/tutorial_guide/steps/tutorial_guide_step97.gmd";
const SPOT_INFO: &str = "ui/uGUIAreaMaster/ui/00_message/master/area7_spot_info.gmd";

/// A client folder with each message file the rows read, its message 1 named after the file.
fn folder() -> BTreeMap<String, Vec<u8>> {
    let msg_set = format!("{MSG_SET}.gmd");
    [
        ACHIEVEMENT_NAMES,
        NORMAL_SKILLS,
        CUSTOM_SKILLS,
        &msg_set,
        QUEST_INFO,
        TUTORIAL_STEPS,
        SPOT_INFO,
    ]
    .into_iter()
    .map(|path| (path.to_owned(), messages(&["", path], &[])))
    .chain([(
        TUTORIAL_GUIDE.to_owned(),
        messages(&["Party Play", "Crafting"], &[("TUTORIAL_5", 1)]),
    )])
    .collect()
}

fn message(gmd: &str, index: u32, key: Option<&str>, name: &str) -> Named {
    Named {
        kind: NameKind::Message,
        name: Text::from(name),
        gmd: Some(gmd.to_owned()),
        message: Some(index),
        enumeration: None,
        class: None,
        document: None,
        key: key.map(Text::from),
        description: None,
        description_japanese: None,
        description_english: None,
        japanese: None,
        english: None,
        derived: None,
    }
}

/// Message 1 of the file at `gmd`, named after its file.
fn beside(gmd: &str) -> Named {
    message(gmd, 1, None, gmd)
}

/// The enumerators of a flag set's bits.
fn flags(enumeration: &str, name: &str) -> Named {
    Named {
        kind: NameKind::Flags,
        ..enumerator(enumeration, name)
    }
}

fn enumerator(enumeration: &str, name: &str) -> Named {
    Named {
        kind: NameKind::Enum,
        name: Text::from(name),
        gmd: None,
        message: None,
        enumeration: Some(enumeration.to_owned()),
        class: None,
        document: None,
        key: None,
        description: None,
        description_japanese: None,
        description_english: None,
        japanese: None,
        english: None,
        derived: None,
    }
}

#[rstest]
#[case::a_fixed_file_s_message(
    "rAchievement",
    "CAchievementData",
    "message_index",
    1,
    None,
    Ok(beside(ACHIEVEMENT_NAMES))
)]
#[case::a_fixed_file_s_message_by_key(
    "rTutorialDialogMessage",
    "TutorialDialogMessageV2",
    "title_gmd_idx",
    5,
    None,
    Ok(message(TUTORIAL_GUIDE, 1, Some("TUTORIAL_5"), "Crafting"))
)]
#[case::a_key_the_file_lacks(
    "rTutorialDialogMessage",
    "TutorialDialogMessageV2",
    "title_gmd_idx",
    6,
    None,
    Err(NameKind::Message)
)]
#[case::an_index_past_the_messages(
    "rAchievement",
    "CAchievementData",
    "message_index",
    2,
    None,
    Err(NameKind::Message)
)]
#[case::an_empty_message(
    "rAchievement",
    "CAchievementData",
    "message_index",
    0,
    None,
    Err(NameKind::Message)
)]
#[case::a_job_s_normal_skills(
    "rAcquirement-rNormalSkillData",
    "RAcquirementCNormalSkillData",
    "msg_index",
    1,
    Some("skill/normal_skill_data_01/ui/00_param/skill_ability/normal_skill_data_01.nsd"),
    Ok(beside(NORMAL_SKILLS))
)]
#[case::a_job_s_custom_skills(
    "rAcquirement-rCustomSkillData",
    "RAcquirementCCustomSkillData",
    "msg_name_index",
    1,
    Some("skill/custom_skill_data_04/ui/00_param/skill_ability/costom_skill_data_04.csd"),
    Ok(beside(CUSTOM_SKILLS))
)]
#[case::a_message_set_s_own_file(
    "rMsgSet", "MsgData", "gmd_index", 1,
    Some("npc/n0001/ui/00_message/npc/base/n0001.mss"),
    Ok(beside(&format!("{MSG_SET}.gmd")))
)]
#[case::a_quest_s_text(
    "rQuestTextData",
    "TextData",
    "msg_gmd_idx",
    1,
    Some("quest/q00000015/ui/00_param/quest_text/q00000015_00.qtd"),
    Ok(beside(QUEST_INFO))
)]
#[case::a_tutorial_s_pages(
    "rTutorialDialogMessage",
    "RTutorialDialogMessageCDialogPage",
    "text_gmd_idx",
    1,
    Some("tguide/tutorial_guide_97/ui/00_param/tutorial_guide/tutorial_guide_97.tdm"),
    Ok(beside(TUTORIAL_STEPS))
)]
#[case::an_area_s_spots_without_leading_zeros(
    "rAreaMasterSpotData",
    "CAreaMasterSpotData",
    "message_id",
    1,
    Some("ui/uGUIAreaMaster/ui/00_param/master/am_spot_07.ams"),
    Ok(beside(SPOT_INFO))
)]
#[case::a_message_set_with_uppercase_suffix(
    "rMsgSet", "MsgData", "gmd_index", 1,
    Some("npc/n0001/ui/00_message/npc/base/n0001.MSS"),
    Ok(beside(&format!("{MSG_SET}.gmd")))
)]
#[case::a_quest_text_with_uppercase_suffix(
    "rQuestTextData",
    "TextData",
    "msg_gmd_idx",
    1,
    Some("quest/q00000015/UI/00_PARAM/QUEST_TEXT/q00000015_00.QTD"),
    Ok(beside(QUEST_INFO))
)]
#[case::a_tutorial_with_uppercase_suffix(
    "rTutorialDialogMessage",
    "RTutorialDialogMessageCDialogPage",
    "text_gmd_idx",
    1,
    Some("tguide/tutorial_guide_97/UI/00_PARAM/TUTORIAL_GUIDE/TUTORIAL_GUIDE_97.TDM"),
    Ok(beside(TUTORIAL_STEPS))
)]
#[case::an_area_spot_with_uppercase_suffix(
    "rAreaMasterSpotData",
    "CAreaMasterSpotData",
    "message_id",
    1,
    Some("ui/uGUIAreaMaster/ui/00_PARAM/MASTER/AM_SPOT_07.AMS"),
    Ok(beside(SPOT_INFO))
)]
#[case::a_document_from_no_path(
    "rAcquirement-rNormalSkillData",
    "RAcquirementCNormalSkillData",
    "msg_index",
    1,
    None,
    Err(NameKind::Message)
)]
#[case::a_document_named_otherwise(
    "rAcquirement-rNormalSkillData",
    "RAcquirementCNormalSkillData",
    "msg_index",
    1,
    Some("skill/my_skills.nsd"),
    Err(NameKind::Message)
)]
#[case::a_file_the_folder_lacks(
    "rAcquirement-rNormalSkillData",
    "RAcquirementCNormalSkillData",
    "msg_index",
    1,
    Some("skill/normal_skill_data_02/ui/00_param/skill_ability/normal_skill_data_02.nsd"),
    Err(NameKind::Message)
)]
#[case::a_kill_area_type(
    "rLayoutGroupParamList",
    "GroupParam",
    "kill_area_type",
    1,
    None,
    Ok(enumerator("cGroupParam::KILL_AREA_TYPE", "KILL_AREA_SHAPE"))
)]
#[case::a_texture_format(
    "rGUIFont",
    "DynamicTextures",
    "texture_format",
    19,
    None,
    Ok(enumerator("nDraw::FORMAT_TYPE", "FORMAT_BC1_UNORM"))
)]
#[case::a_stamina_value_type(
    "rStaminaDecTbl",
    "StaminaDecList",
    "value_type",
    1,
    None,
    Ok(enumerator("nStamina::VALUE_TYPE", "TYPE_RATE"))
)]
#[case::a_stamina_continuation(
    "rStaminaDecTbl",
    "StaminaDecList",
    "c_type",
    0,
    None,
    Ok(enumerator("nStamina::CONTINUATION_TYPE", "TYPE_ALWAYS"))
)]
#[case::a_stamina_update(
    "rStaminaDecTbl",
    "StaminaDecList",
    "execute_type",
    1,
    None,
    Ok(enumerator("nStamina::UPDATE_TYPE", "TYPE_RECOVERY"))
)]
#[case::an_attack_s_element(
    "rAttackParam",
    "CAttackParam",
    "element_type2",
    4,
    None,
    Ok(enumerator("nDDOGame::ELEMENT_TYPE", "ELEMENT_TYPE_THUNDER"))
)]
#[case::a_value_two_enumerators_share(
    "rChildRegionStatusParam",
    "CChildRegionStatusParam",
    "core_point_type",
    6,
    None,
    Ok(enumerator(
        "nRegionStatus::CORE_POINT_TYPE",
        "CORE_POINT_TYPE_EROSION_TENTACLE_INIT / CORE_POINT_TYPE_EROSION_TENTACLE_1"
    ))
)]
#[case::a_value_with_no_enumerator(
    "rStaminaDecTbl", "StaminaDecList", "execute_type", -1, None,
    Err(NameKind::Enum)
)]
#[case::an_enemy_blood_stain_type(
    "rEnemyBloodStain",
    "CEnemyBloodStain",
    "blood_stain_type",
    1,
    None,
    Ok(enumerator("nEnemy::ENEMY_BLOOD_STAIN_TYPE", "ENEMY_BLOOD_STAIN_TYPE_REGION"))
)]
#[case::an_enemy_damage_dir_judge_type(
    "rEmDamageDirInfo",
    "CEmDamageDirInfo",
    "dir_judge_type",
    3,
    None,
    Ok(enumerator("nEnemy::DM_DIR_JUDGE_TYPE", "DIR_TYPE_4DIR"))
)]
#[case::an_enemy_damage_dir_em_category(
    "rEmDamageDirInfo",
    "CEmDamageDirInfo",
    "em_category",
    10,
    None,
    Ok(enumerator("nEnemy::EM_CLASS_TYPE", "EM_CLASS_HUMAN"))
)]
#[case::an_enemy_damage_timer_type(
    "rEmDmgTimerTbl",
    "CEmDmgTimerTbl",
    "type_",
    2,
    None,
    Ok(enumerator("nEnemy::DMG_TIMER_TYPE", "DTT_FROM_CRUSH"))
)]
#[case::a_named_enemy_type(
    "rNamedParam",
    "CNamedParam",
    "type_",
    4,
    None,
    Ok(enumerator("cNamedParam::NAMED_TYPE", "NAMED_TYPE_REPLACE"))
)]
#[case::a_shrink_blow_damage_type(
    "rShrinkBlowValue",
    "CShrinkBlowValue",
    "damage_type",
    258,
    None,
    Ok(enumerator("nObjCollision::SHRINK_BLOW_TYPE", "SHRINK_BLOW_TYPE_BLOW_BLOW_AIR"))
)]
#[case::a_catch_info_type(
    "rCatchInfoParam",
    "CCatchInfoParam",
    "catch_type",
    11,
    None,
    Ok(enumerator("nCatch::CATCH_TYPE", "CATCH_TYPE_SYMBOL_DRAGON"))
)]
#[case::a_caught_info_type(
    "rCaughtInfoParam",
    "CCaughtInfoParam",
    "catch_type",
    2,
    None,
    Ok(enumerator("nCatch::CATCH_TYPE", "CATCH_TYPE_CYCLOPS"))
)]
#[case::an_event_type(
    "rEventParam",
    "CEventParam",
    "type_",
    2,
    None,
    Ok(enumerator("cEventParam::EVENT_TYPE", "TYPE_FSM"))
)]
#[case::an_event_light_ctrl(
    "rEventParam",
    "CEventParam",
    "light_ctrl",
    3,
    None,
    Ok(enumerator("cEventParam::LIGHT_CTRL_TYPE", "LIGHT_CTRL_ONLY_NIGHT"))
)]
#[case::an_event_om_ctrl_type(
    "rEventParam",
    "CEventParamCOmList",
    "ctrl_type",
    4,
    None,
    Ok(enumerator("cEventParam::OM_CTRL_TYPE", "OM_CTRL_ARC_LOAD"))
)]
#[case::a_pawn_quest_talk_msg_type(
    "rPawnQuestTalk",
    "RPawnQuestTalkCTalkData",
    "msg_type",
    13,
    None,
    Ok(enumerator("rPawnQuestTalk::MSGTYPE", "MSGTYPE_PHOTO_CLEAR"))
)]
#[case::a_pawn_quest_talk_res_type(
    "rPawnQuestTalk",
    "RPawnQuestTalkCTalkData",
    "res_type",
    1,
    None,
    Ok(enumerator("rPawnQuestTalk::RESTYPE", "RESTYPE_QUEST"))
)]
#[case::a_quest_text_kind(
    "rQuestTextData",
    "TextData",
    "kind",
    6,
    None,
    Ok(enumerator("nQuest::QUEST_TEXT_TYPE", "QUEST_TEXT_TYPE_REWARD_NAME"))
)]
#[case::event_flags_none(
    "rEventParam",
    "CEventParam",
    "flag",
    0,
    None,
    Ok(flags("cEventParam::EVENT_FLAG", "FLAG_NONE"))
)]
#[case::event_flags_one_bit(
    "rEventParam",
    "CEventParam",
    "flag",
    1,
    None,
    Ok(flags("cEventParam::EVENT_FLAG", "FLAG_LIGHT1"))
)]
#[case::event_flags_many_bits(
    "rEventParam",
    "CEventParam",
    "flag",
    20,
    None,
    Ok(flags("cEventParam::EVENT_FLAG", "FLAG_NO_FSM_SDL / FLAG_CHG_SUB_MIXER"))
)]
#[case::event_flags_unknown_bit(
    "rEventParam",
    "CEventParam",
    "flag",
    129,
    None,
    Err(NameKind::Flags)
)]
#[case::event_flags_negative(
    "rEventParam",
    "CEventParam",
    "flag",
    -1,
    None,
    Err(NameKind::Flags)
)]
#[case::enemy_categories_empty(
    "rEmBaseInfoSv",
    "CEmBaseInfoSv",
    "em_category",
    0,
    None,
    Err(NameKind::Flags)
)]
#[case::enemy_categories_aliased_bit(
    "rEmBaseInfoSv",
    "CEmBaseInfoSv",
    "em_category",
    2,
    None,
    Ok(flags("nEnemy::ENEMY_CATEGORY", "EM_CATEGORY_INIT / EM_CATEGORY_DEMI_HUMAN"))
)]
#[case::enemy_categories_many_bits(
    "rEmBaseInfoSv",
    "CEmBaseInfoSv",
    "em_category",
    (1 << 2) | (1 << 14),
    None,
    Ok(flags("nEnemy::ENEMY_CATEGORY", "EM_CATEGORY_BEAST / EM_CATEGORY_DRAGON"))
)]
#[case::enemy_categories_unknown_bit(
    "rEmBaseInfoSv",
    "CEmBaseInfoSv",
    "em_category",
    (1 << 2) | (1 << 20),
    None,
    Err(NameKind::Flags)
)]
#[case::enemy_categories_negative(
    "rEmBaseInfoSv",
    "CEmBaseInfoSv",
    "em_category",
    -1,
    None,
    Err(NameKind::Flags)
)]
fn each_message_and_enum_value_is_named(
    #[case] class: &str,
    #[case] shape: &'static str,
    #[case] field: &'static str,
    #[case] value: i64,
    #[case] file: Option<&str>,
    #[case] expected: Result<Named, NameKind>,
) {
    let files = folder();
    let enricher = Enricher::new(|path: &str| files.get(path).cloned(), None);
    let records = vec![Record {
        shape,
        field,
        value,
    }];
    let enrichment = enricher.enrich_file(class, file, &records, "data");
    let place = format!("data[0].{field}");
    let (named, unnamed) = match expected {
        Ok(named) => (vec![(place, named)], vec![]),
        Err(kind) => (
            vec![],
            vec![Unnamed {
                kind,
                path: place,
                value: i128::from(value),
            }],
        ),
    };
    assert_eq!(enrichment.named.into_iter().collect::<Vec<_>>(), named);
    assert_eq!(enrichment.unnamed, unnamed);
}

const NORMAL_SKILL_INFO: &str =
    "skill/normal_skill_data_01/ui/00_message/skill/normal_skill_info_01.gmd";
const NORMAL_SKILL_COMMAND: &str =
    "skill/normal_skill_data_01/ui/00_message/skill/normal_skill_command_01.gmd";
const CUSTOM_SKILL_INFO: &str =
    "skill/custom_skill_data_04/ui/00_message/skill/custom_skill_info_04.gmd";
const CUSTOM_SKILL_COMMAND: &str =
    "skill/custom_skill_data_04/ui/00_message/skill/custom_skill_command_04.gmd";

#[rstest]
#[case::a_normal_skill(
    "rAcquirement-rNormalSkillData",
    "RAcquirementCNormalSkillData",
    "msg_index",
    "skill/normal_skill_data_01/ui/00_param/skill_ability/normal_skill_data_01.nsd",
    1,
    Some(("Strikes twice.", "Press <KC ATTACK1>"))
)]
#[case::a_custom_skill(
    "rAcquirement-rCustomSkillData",
    "RAcquirementCCustomSkillData",
    "msg_name_index",
    "skill/custom_skill_data_04/ui/00_param/skill_ability/costom_skill_data_04.csd",
    1,
    Some(("Strikes twice.", "Press <KC ATTACK1>"))
)]
#[case::a_skill_past_the_texts(
    "rAcquirement-rNormalSkillData",
    "RAcquirementCNormalSkillData",
    "msg_index",
    "skill/normal_skill_data_01/ui/00_param/skill_ability/normal_skill_data_01.nsd",
    2,
    None
)]
fn a_skill_s_description_and_command_follow_its_name(
    #[case] class: &str,
    #[case] shape: &'static str,
    #[case] field: &'static str,
    #[case] file: &str,
    #[case] value: i64,
    #[case] expected: Option<(&str, &str)>,
) {
    let mut files = folder();
    for (path, text) in [
        (NORMAL_SKILLS, "Double Strike"),
        (CUSTOM_SKILLS, "Double Strike"),
        (NORMAL_SKILL_INFO, "Strikes twice."),
        (CUSTOM_SKILL_INFO, "Strikes twice."),
        (NORMAL_SKILL_COMMAND, "Press <KC ATTACK1>"),
        (CUSTOM_SKILL_COMMAND, "Press <KC ATTACK1>"),
    ] {
        // The names reach message 2; the descriptions and commands stop at 1.
        let mut texts = vec!["", text];
        if path.contains("_skill_name_") {
            texts.push("Third");
        }
        files.insert(path.to_owned(), messages(&texts, &[]));
    }
    let csv = "#Index,Key,MsgJp,MsgEn,GmdPath,ArcPath,ArcName,ReadIndex\n\
        1,,ボタンを押す,Press the button,ui\\00_message\\skill\\normal_skill_command_01.gmd,\
        \\skill\\normal_skill_data_01.arc,normal_skill_data_01.arc,1\n\
        1,,ボタンを押す,Press the button,ui\\00_message\\skill\\custom_skill_command_04.gmd,\
        \\skill\\custom_skill_data_04.arc,custom_skill_data_04.arc,1\n";
    let translation = ddon_client::enrich::Translation::read(csv.as_bytes()).expect("reads");
    let enricher = Enricher::new(|path: &str| files.get(path).cloned(), Some(translation));
    let records = vec![Record {
        shape,
        field,
        value,
    }];
    let enrichment = enricher.enrich_file(class, Some(file), &records, "data");
    let name = enrichment.named.get(&format!("data[0].{field}"));
    let command = enrichment.named.get(&format!("data[0].{field}.command"));
    let found = (
        name.map(|name| name.description.clone()),
        command.map(|command| {
            (
                command.kind,
                command.name.clone(),
                command.japanese.clone(),
                command.english.clone(),
            )
        }),
    );
    let wanted = expected.map_or((Some(None), None), |(description, text)| {
        (
            Some(Some(Text::from(description))),
            Some((
                NameKind::Command,
                Text::from(text),
                Some("ボタンを押す".to_owned()),
                Some("Press the button".to_owned()),
            )),
        )
    });
    assert_eq!(found, wanted);
}
