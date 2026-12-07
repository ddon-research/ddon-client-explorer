//! The catalogue's tables, in the order the server reads them: items; stages and areas; jobs
//! and levels; enemies; gathering and abilities; crafting; non-player characters and quests;
//! the shops' goods. Each key is a field of the class's record as its reader names it, or the
//! record's place where the reader names no id.

use super::{Key, Records, Table};

/// A table of `extension` whose records are the list `records`, keyed by `key`.
const fn table(name: &'static str, extension: &'static str, records: Records, key: Key) -> Table {
    Table {
        name,
        extension,
        records,
        key,
        lead_only: false,
    }
}

/// An rTbl2 class's table: its records under `records`.
const fn tbl2(name: &'static str, extension: &'static str, key: Key) -> Table {
    table(name, extension, Records::List("records"), key)
}

/// The catalogue's tables.
pub static TABLES: &[Table] = &[
    // Items: `rItemList::ItemParam`s, by `mItemId`.
    table(
        "item_list",
        "ipa",
        Records::List("items"),
        Key::Field("item_id"),
    ),
    // Stages and areas.
    table(
        "stage_list",
        "slt",
        Records::List("stages"),
        Key::Field("stage_no"),
    ),
    table(
        "area_info",
        "ari",
        Records::List("area_info"),
        Key::Field("area_id"),
    ),
    table(
        "area_info_stage",
        "ars",
        Records::List("area_info_stage"),
        Key::Pair("stage_no", "area_id"),
    ),
    table(
        "land_info",
        "lai",
        Records::List("land_info"),
        Key::Field("land_id"),
    ),
    tbl2("stage_to_spot", "sts", Key::Pair("stage_no", "spot_id")),
    table(
        "field_area_list",
        "fal",
        Records::List("areas"),
        Key::Field("field_area_id"),
    ),
    // `rMapSpotData`'s spots carry no id of their own: their place in the file's list.
    table("map_spot_data", "msd", Records::List("data"), Key::Place),
    tbl2("warp_location", "wal", Key::Field("id")),
    // `rAreaMasterRankData`'s rows carry no id: their place.
    tbl2("area_master_rank_data", "amr", Key::Place),
    tbl2("area_master_spot_data", "ams", Key::Field("spot_id")),
    tbl2(
        "area_master_spot_detail_data",
        "amsd",
        Key::Field("spot_id"),
    ),
    // Jobs and levels. `rJobBaseParam`'s rows and `rPlayerExpTable`'s levels carry no id: their
    // place.
    tbl2("job_base_param", "jobbase", Key::Place),
    tbl2("job_level_up", "jlt2", Key::Field("lv")),
    tbl2("job_master_ctrl", "jmc", Key::Field("job_id")),
    tbl2("player_exp_table", "exp", Key::Place),
    // Enemies.
    tbl2("enemy_group", "emg", Key::Field("enemy_group_id")),
    tbl2("named_param", "ndp", Key::Field("id")),
    tbl2("em_base_info_sv", "ebi_sv", Key::Field("enemy_id")),
    tbl2("em_lv_up_param", "lup", Key::Field("lv")),
    // `rCharParamEnemy` is one record a file.
    table("char_param_enemy", "cpe", Records::One, Key::Place),
    // `rHumanEnemyParam`'s rows carry no id: their place.
    tbl2("human_enemy_param", "hmeparam", Key::Place),
    tbl2("dogma_orb", "dgm", Key::Field("element_id")),
    // Gathering and abilities. `rAbilityList`'s abilities carry no id, and `cGatheringItem`'s
    // `item_no` repeats in its file: their place.
    tbl2("gathering_item", "gat", Key::Place),
    table(
        "ability_list",
        "abl",
        Records::List("abilities"),
        Key::Place,
    ),
    tbl2("custom_skill_data", "csd", Key::Field("id")),
    // `rAcquirement::cNormalSkillData`'s `skill_no` repeats in its file: their place.
    tbl2("normal_skill_data", "nsd", Key::Place),
    tbl2("ability_data", "abd", Key::Field("id")),
    tbl2("ability_add_data", "aad", Key::Field("id")),
    // Crafting. `rCraftElementExp`, `rCraftUpGradeExp`, `rCraftSkillCost` and `rCraftSkillSpd`
    // rows carry no id: their place.
    tbl2("craft_cap_pass", "ccp", Key::Field("recipe_id")),
    tbl2("craft_element_exp", "cee", Key::Place),
    tbl2("craft_upgrade_exp", "cuex", Key::Place),
    tbl2("craft_skill_cost", "ckc", Key::Place),
    tbl2("craft_quality", "cqr", Key::Field("item_no")),
    tbl2("craft_skill_speed", "cks", Key::Place),
    // Non-player characters and quests.
    table(
        "npc_ledger_list",
        "nll",
        Records::List("items"),
        Key::Field("npc_id"),
    ),
    tbl2("npc_meeting_place", "nmp", Key::Field("npc_id")),
    // `cNpcConstItem`'s `m_tag` repeats in its file: their place.
    tbl2("npc_const_item", "nci", Key::Place),
    tbl2("quest_sequence_list", "qsq", Key::Pair("qst_id", "seq_no")),
    table(
        "cycle_quest_info",
        "cqi",
        Records::List("cycle_quest_info"),
        Key::Pair("cycle_no", "cycle_sub_no"),
    ),
    tbl2("event_param", "evp", Key::Place),
    // A stage's start positions: the `rStartPos::Info` objects of its file. The type table gives
    // them no id among their properties, so each is its place in the file's write order.
    table(
        "start_position",
        "stp",
        Records::Objects("rStartPos::Info"),
        Key::Place,
    ),
    // The shops' goods: the season's shop code does not read them.
    Table {
        lead_only: true,
        ..tbl2("shop_goods", "spg_tbl", Key::Field("id"))
    },
];
