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
        japanese: None,
        english: None,
    }
}

/// Message 1 of the file at `gmd`, named after its file.
fn beside(gmd: &str) -> Named {
    message(gmd, 1, None, gmd)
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
        japanese: None,
        english: None,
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
