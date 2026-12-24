//! The tables that give a value of a kind the number its name is found by.

use super::{AREA_STAGES, ENEMY_GROUPS, FIELD_AREA_LIST, ITEM_LIST, NPC_LEDGER, STAGE_LIST};
use crate::core::Resource;
use crate::field_area::FieldAreaList;
use crate::framed::AreaInfoStage;
use crate::item_list::ItemList;
use crate::npc_ledger_list::NpcLedgerList;
use crate::stage_list::StageList;
use crate::tbl2::EnemyGroup;
use crate::{Layout, Text};
use rustc_hash::FxHashMap;

/// A table that gives a value of one kind the number its name is found by, read from one file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Table {
    /// `rStageList`: stage number to `mMessageId`.
    Stages,
    /// `rStageList`: stage id (from `STAGE_NAMES` key `STAGE_NAME_<id>`) to `mMessageId`.
    StageIds,
    /// `rItemList`: item id to `mNameId`.
    Items,
    /// `rNpcLedgerList`: NPC id to `mNameId`.
    Npcs,
    /// `rEnemyGroup`: each `mEmList` enemy id to its group's `mMsgIndex`.
    Enemies,
    /// `rEnemyGroup`: group id to `mMsgIndex`.
    EnemyGroups,
    /// `rAreaInfoStage`: stage number to `mAreaId`.
    AreaStages,
    /// `rFieldAreaList`: field area id to `mGmdIdx`.
    FieldAreas,
}

impl Table {
    /// The table's file.
    pub(super) const fn path(self) -> &'static str {
        match self {
            Self::Stages | Self::StageIds => STAGE_LIST,
            Self::Items => ITEM_LIST,
            Self::Npcs => NPC_LEDGER,
            Self::Enemies | Self::EnemyGroups => ENEMY_GROUPS,
            Self::AreaStages => AREA_STAGES,
            Self::FieldAreas => FIELD_AREA_LIST,
        }
    }

    /// The table's pairs in the file's order, or none when the file does not read.
    pub(super) fn pairs(self, bytes: &[u8]) -> Option<Vec<(u32, u32)>> {
        Some(match self {
            Self::Stages => stage_pairs(bytes)?,
            Self::StageIds => return None,
            Self::Items => match ItemList::read(bytes, Layout::Pc).ok()? {
                ItemList::V58(items) => items
                    .items
                    .iter()
                    .map(|item| (item.item_id, item.name_id))
                    .collect(),
                ItemList::V47(items) => items
                    .items
                    .0
                    .iter()
                    .map(|item| (item.item_id, item.name_id))
                    .collect(),
                ItemList::Unknown { .. } => return None,
            },
            Self::Npcs => {
                let (NpcLedgerList::V6(ledger) | NpcLedgerList::V4(ledger)) =
                    NpcLedgerList::read(bytes, Layout::Pc).ok()?
                else {
                    return None;
                };
                ledger
                    .items
                    .0
                    .iter()
                    .map(|npc| (npc.npc_id, npc.name_id))
                    .collect()
            }
            Self::Enemies => {
                let EnemyGroup::V1(groups) = EnemyGroup::read(bytes, Layout::Pc).ok()? else {
                    return None;
                };
                groups
                    .records
                    .iter()
                    .flat_map(|group| {
                        group
                            .em_list
                            .0
                            .iter()
                            .map(|enemy| (enemy.em_id, group.msg_index))
                    })
                    .collect()
            }
            Self::EnemyGroups => {
                let EnemyGroup::V1(groups) = EnemyGroup::read(bytes, Layout::Pc).ok()? else {
                    return None;
                };
                groups
                    .records
                    .iter()
                    .map(|group| (group.enemy_group_id, group.msg_index))
                    .collect()
            }
            Self::AreaStages => {
                let AreaInfoStage::V2(stages) = AreaInfoStage::read(bytes, Layout::Pc).ok()? else {
                    return None;
                };
                stages
                    .area_info_stage
                    .0
                    .iter()
                    .map(|stage| (stage.stage_no, stage.area_id))
                    .collect()
            }
            Self::FieldAreas => {
                let FieldAreaList::V2(areas) = FieldAreaList::read(bytes, Layout::Pc).ok()? else {
                    return None;
                };
                areas
                    .areas
                    .0
                    .iter()
                    .map(|area| (area.field_area_id, area.gmd_idx))
                    .collect()
            }
        })
    }
}

/// `rStageList` pairs mapping `mStageNo` to `mMessageId`.
fn stage_pairs(bytes: &[u8]) -> Option<Vec<(u32, u32)>> {
    match StageList::read(bytes, Layout::Pc).ok()? {
        StageList::V34(stages) => Some(
            stages
                .stages
                .0
                .iter()
                .map(|info| (info.stage_no, info.message_id))
                .collect(),
        ),
        StageList::V26(stages) => Some(
            stages
                .stages
                .0
                .iter()
                .map(|info| (info.stage_no, info.message_id))
                .collect(),
        ),
        StageList::Unknown { .. } => None,
    }
}

/// `rStageList` pairs mapping `stage_id` (parsed from `STAGE_NAME_<id>` keys in `STAGE_NAMES`)
/// to `mMessageId`.
pub(super) fn stage_id_pairs(
    bytes: &[u8],
    names: &FxHashMap<u32, Text>,
) -> Option<Vec<(u32, u32)>> {
    let message_ids: Vec<u32> = match StageList::read(bytes, Layout::Pc).ok()? {
        StageList::V34(stages) => stages.stages.0.iter().map(|info| info.message_id).collect(),
        StageList::V26(stages) => stages.stages.0.iter().map(|info| info.message_id).collect(),
        StageList::Unknown { .. } => return None,
    };
    Some(
        message_ids
            .into_iter()
            .filter_map(|message_id| {
                let key = names.get(&message_id)?;
                let key_str = std::str::from_utf8(key.as_bytes()).ok()?;
                let stage_id = key_str.strip_prefix("STAGE_NAME_")?.parse::<u32>().ok()?;
                Some((stage_id, message_id))
            })
            .collect(),
    )
}
