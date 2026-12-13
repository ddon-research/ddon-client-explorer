//! Client folder paths of the tables and message files [`Enricher`](super::Enricher) reads.

/// The stage list's file.
pub const STAGE_LIST: &str = "base/scr/stage_list.slt";
/// The stage names' message file.
pub const STAGE_NAMES: &str = "ui/gui_cmn/ui/00_message/common/stage_list.gmd";
/// The item list's file.
pub const ITEM_LIST: &str = "base/etc/itemlist.ipa";
/// The item names' message file.
pub const ITEM_NAMES: &str = "ui/gui_cmn/ui/00_message/common/item_name.gmd";
/// The item descriptions' message file, a message per item name.
pub const ITEM_INFO: &str = "ui/item_info/ui/00_message/common/item_info.gmd";
/// The NPC ledger's file.
pub const NPC_LEDGER: &str = "npc/npc_common/etc/npc/npc.nll";
/// The NPC names' message file.
pub const NPC_NAMES: &str = "npc/npc_common/ui/00_message/npc/npc_name.gmd";
/// The enemy groups' file.
pub const ENEMY_GROUPS: &str = "game_common/param/enemy_group.emg";
/// The enemy names' message file.
pub const ENEMY_NAMES: &str = "ui/gui_cmn/ui/00_message/enemy/enemy_name.gmd";
/// The named enemies' message file.
pub const NAMED_PARAMS: &str = "ui/gui_cmn/ui/00_message/named/named_param.gmd";
/// The job names' message file.
pub const JOB_NAMES: &str = "ui/gui_cmn/ui/00_message/common/job_name.gmd";
/// The area names' message file.
pub const AREA_NAMES: &str = "ui/gui_cmn/ui/00_message/common/area_list.gmd";
/// The stages' areas' file.
pub const AREA_STAGES: &str = "game_common/scr/area_stage_list.ars";
/// The field area list's file.
pub const FIELD_AREA_LIST: &str = "game_common/etc/FieldArea/field_area_list.fal";
/// The field area names' message file.
pub const FIELD_AREA_NAMES: &str = "game_common/ui/00_message/common/field_area_name.gmd";
/// The spot names' message file.
pub const SPOT_NAMES: &str = "ui/gui_cmn/ui/00_message/common/spot_name.gmd";
/// The land names' message file.
pub const LAND_NAMES: &str = "ui/gui_cmn/ui/00_message/common/land_name.gmd";
/// The NPC classes' names' message file.
pub const NPC_CLASS_NAMES: &str = "npc/npc_common/ui/00_message/npc/npc_class_name.gmd";
/// The achievements' names' message file.
pub const ACHIEVEMENT_NAMES: &str = "ui/gui_cmn/ui/00_message/achievement/achievement_name.gmd";
/// The achievements' descriptions' message file, a message per achievement name.
pub const ACHIEVEMENT_INFO: &str =
    "ui/uGUIAchievement/ui/00_message/achievement/achievement_info.gmd";
/// The abilities' names' message file.
pub const ABILITY_NAMES: &str = "ui/gui_cmn/ui/00_message/skill/ability_name.gmd";
/// The abilities' descriptions' message file.
pub const ABILITY_INFO: &str = "ui/uGUIJobMaster/ui/00_message/skill/ability_info.gmd";
/// The furniture groups' names' message file.
pub const FURNITURE_GROUP_NAMES: &str = "MyRoom/ui/00_message/common/furniture_group_name.gmd";
/// The furniture layouts' names' message file.
pub const FURNITURE_LAYOUT_NAMES: &str = "MyRoom/ui/00_message/common/furniture_layout_name.gmd";
/// The clan base furniture layouts' names' message file.
pub const CLAN_FURNITURE_LAYOUT_NAME: &str =
    "clankyoten/ui/00_message/common/clan_furniture_layout_name.gmd";
/// The UI parameter names' message file.
pub const PARAMETER: &str = "ui/menu_cmn/ui/00_message/ui/parameter.gmd";
/// The UI parameter names' message file in earlier builds (`ui/gui_cmn`).
pub const PARAMETER_GUI_CMN: &str = "ui/gui_cmn/ui/00_message/ui/parameter.gmd";
/// The event names' message file.
pub const EVENT_NAME: &str = "EventViewRoom/ui/00_message/event/event_name.gmd";
/// The tutorials' titles' message file, each keyed `TUTORIAL_<number>`.
pub const TUTORIAL_GUIDE: &str = "tutorial_guide/ui/00_message/tutorial_guide/tutorial_guide.gmd";
/// The tutorials' categories' message file.
pub const TUTORIAL_GUIDE_CATEGORY: &str =
    "ui/uGUIMenuTutorial/ui/00_message/tutorial_guide/tutorial_guide_category.gmd";
/// The achievements' categories' message file, each keyed `ACHIEVEMENT_CATEGORY_<category>`.
pub const ACHIEVEMENT_CATEGORIES: &str =
    "ui/uGUIAchievement/ui/00_message/achievement/achievement_category.gmd";
/// The NPC institutions' names' message file, each keyed `FUNC_SELECT_NAME_<institution>`.
pub const INSTITUTION_NAMES: &str = "game_common/ui/00_message/npc/func_select_name.gmd";
/// The area master spot categories' message file, indexed one-based (`category_no - 1`).
pub const SPOT_CATEGORY: &str = "ui/uGUIAreaMaster/ui/00_message/master/spot_category.gmd";

/// Quest `id`'s message file, which names the quest in message 0.
pub fn quest_names(id: u32) -> String {
    format!("quest/q{id:08}/ui/00_message/quest_info/q{id:08}_00.gmd")
}

/// Job `job_id`'s normal skill names' message file.
pub fn normal_skill_names_for_job(job_id: u32) -> String {
    format!("ui/gui_cmn/ui/00_message/skill/normal_skill_name_{job_id:02}.gmd")
}

/// Job `job_id`'s custom skill names' message file.
pub fn custom_skill_names_for_job(job_id: u32) -> String {
    format!("ui/gui_cmn/ui/00_message/skill/custom_skill_name_{job_id:02}.gmd")
}
