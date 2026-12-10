//! An enemy's resources and the montages it shows when it appears.
//!
//! `uEnemy::registResource` names an enemy's archive `EM%06X` of its enemy id
//! (`nEnemy::makeAltPath`); the archive's tag is the name's jamcrc
//! (`rArchiveListArray::convTagId`), and the archive list that holds the tag is the file
//! `ala\%02x` of `tag & SPLIT_MASK` (`loadAlaFile`, `rArchiveListArray::convTargetTagtNo`). For
//! each resource type of its table ([`RESOURCE_NAMES`]) the load takes the tag's node whose
//! `mSearchId` is the jamcrc of the type's name (`rArchiveListArray::searchListNode`), and the
//! resource of the tag's archive whose resource id is the node's `mResId`. A type with no node
//! has no resource.
//!
//! The montages an enemy shows ([`spawn_bits`]): `uEnemy::setupBeforeContext` applies the spawn
//! montage `no % 5` (`cpStatusChange::applyMontageFirstSet`) and sets its bit; then each status
//! change of `mChangeStatus` 10 (`cpStatusChange::setChangeStatusBit`) changes the montage
//! bits by the montage bit table's record `mSelectNo` (`cBitCtrl::doBitCommand`).

use crate::Error;
use crate::archive_list::{ArchiveList, ArchiveListNode, ArchiveListTag, SPLIT_MASK, tag_id};
use crate::core::JAMCRC;
use crate::montage_em::{MontageBits, MontageEm, MontageRecord};
use crate::tbl2::{BitTable, CEnemyStatusChange, EnemyStatusChange};

/// `uEnemy::registResource`'s resource types, by number: the names whose jamcrc is a node's
/// `mSearchId`.
pub const RESOURCE_NAMES: [&str; 121] = [
    "RES_ID_MODEL",
    "RES_ID_MATERIAL_CHANGE",
    "RES_ID_MOTION_CO",
    "RES_ID_MOTION_AT",
    "RES_ID_MOTION_AT_FLY",
    "RES_ID_MOTION_DM",
    "RES_ID_MOTION_EX",
    "RES_ID_MOTION_NP",
    "RES_ID_MOTION_CO2",
    "RES_ID_MOTION_AT2",
    "RES_ID_MOTION_DM2",
    "RES_ID_MOTION_EX2",
    "RES_ID_MOTION_WEP_CO",
    "RES_ID_MOTION_WEP_AT",
    "RES_ID_MOTION_WEP_DM",
    "RES_ID_MOTION_WEP_EX",
    "RES_ID_MOTPARAM_CO",
    "RES_ID_MOTPARAM_AT",
    "RES_ID_MOTPARAM_AT_FLY",
    "RES_ID_MOTPARAM_DM",
    "RES_ID_MOTPARAM_EX",
    "RES_ID_MOTPARAM_NP",
    "RES_ID_MOTPARAM_CO2",
    "RES_ID_MOTPARAM_AT2",
    "RES_ID_MOTPARAM_DM2",
    "RES_ID_MOTPARAM_EX2",
    "RES_ID_MOTPARAM_WEP_CO",
    "RES_ID_MOTPARAM_WEP_AT",
    "RES_ID_MOTPARAM_WEP_DM",
    "RES_ID_MOTPARAM_WEP_EX",
    "RES_ID_THINK",
    "RES_ID_OBJCOL",
    "RES_ID_ATKCOL",
    "RES_ID_ORGCOL",
    "RES_ID_STATUS_CHANGE",
    "RES_ID_LOCAL_EST",
    "RES_ID_SENSOR",
    "RES_ID_C_REGION",
    "RES_ID_P_REGION",
    "RES_ID_CHARA_PARAM",
    "RES_ID_LOCK_ON",
    "RES_ID_BIT_COL",
    "RES_ID_BIT_PARTS",
    "RES_ID_BIT_WORKRATE",
    "RES_ID_BIT_SCALE",
    "RES_ID_BIT_LOCALTABLE",
    "RES_ID_BIT_LOCALTABLE2",
    "RES_ID_TABLE_PARTS",
    "RES_ID_TABLE_WORKRATE",
    "RES_ID_TABLE_SCALE",
    "RES_ID_TABLE_RAGE",
    "RES_ID_SHELL_PARAM_LIST",
    "RES_ID_SHOT_REQ_INFO",
    "RES_ID_SHELL_GROUP_PARAM_0",
    "RES_ID_SHELL_GROUP_PARAM_1",
    "RES_ID_CATCH_INFO_PARAM",
    "RES_ID_CAUGHT_INFO_PARAM",
    "RES_ID_EM_DMG_TIMER_TBL",
    "RES_ID_SE",
    "RES_ID_VO_A",
    "RES_ID_VO_B",
    "RES_ID_VO_C",
    "RES_ID_MOTION_SE",
    "RES_ID_EFFECT_COMMON",
    "RES_ID_EFFECT_ORIGINAL",
    "RES_ID_SHELL_SE",
    "RES_ID_TABLE_EMSOUND",
    "RES_ID_TABLE_EMEFFECT",
    "RES_ID_TABLE_MATERIAL",
    "RES_ID_OCD_STATUS_PARAM",
    "RES_ID_OCD_IMMUNE_PARAM",
    "RES_ID_LV_UP_PARAM",
    "RES_ID_JOINTEX2",
    "RES_ID_TINYCHAIN",
    "RES_ID_CAMERA",
    "RES_ID_AIPAWNEM_TBL",
    "RES_ID_AIPAWNEM_PARAM",
    "RES_ID_HM_EM_PARAM",
    "RES_ID_MONTAGE",
    "RES_ID_BIT_MONTAGE",
    "RES_ID_JOINT_ORDER",
    "RES_ID_HEAD_CTRL",
    "RES_ID_LEG_CTRL",
    "RES_ID_SHAKE_CTRL_DAMAGE",
    "RES_ID_SHAKE_CTRL_SHAKE",
    "RES_ID_IK_CTRL",
    "RES_ID_SOFT_BODY",
    "RES_ID_VIBLATION_ONLY",
    "RES_ID_OCD_ELECTRIC",
    "RES_ID_EM_STATUS_ADJ",
    "RES_ID_EM_SYNCBIT",
    "RES_ID_HMEM_MGC_CHANT",
    "RES_ID_CONST_MODEL_PARAM",
    "RES_ID_EM_REACT_RES00",
    "RES_ID_EM_REACT_RES01",
    "RES_ID_EM_REACT_RES02",
    "RES_ID_EM_REACT_RES03",
    "RES_ID_EM_REACT_RES04",
    "RES_ID_EM_REACT_RES05",
    "RES_ID_EM_REACT_RES06",
    "RES_ID_EM_REACT_RES07",
    "RES_ID_STATUSCHECK",
    "RES_ID_EM_LOCAL_SHEL",
    "RES_ID_C_REGION_HMEM",
    "RES_ID_EM_EPV_ORIGINAL_EX",
    "RES_ID_REACTION_RES",
    "RES_ID_EM_WARP_PARAM_RES",
    "RES_ID_EM_EROSION_REGON",
    "RES_ID_EM_EROSION_SHL",
    "RES_ID_EM_EROSION_ATTACK_0",
    "RES_ID_EM_EROSION_ATTACK_1",
    "RES_ID_EM_EROSION_ATTACK_2",
    "RES_ID_EM_EROSION_ATTACK_3",
    "RES_ID_EM_EROSION_ATTACK_4",
    "RES_ID_EM_EROSION_SOUND",
    "RES_ID_EM_BLOOD_STAIN",
    "RES_ID_SHOT_REQ_INFO2",
    "RES_ID_EROSION_INFO",
    "RES_ID_WALL_MARIA",
    "RES_ID_EROSION_SMALL_INFO",
    "RES_ID_EROSION_SUPER_INFO",
];

/// The model.
pub const MODEL: usize = 0;
/// The material file that replaces the model's.
pub const MATERIAL_CHANGE: usize = 1;
/// The motion lists: `RES_ID_MOTION_CO` to `RES_ID_MOTION_WEP_EX`.
pub const MOTIONS: std::ops::RangeInclusive<usize> = 2..=15;
/// The status changes.
pub const STATUS_CHANGE: usize = 34;
/// The model montage.
pub const MONTAGE: usize = 78;
/// The montage bit table.
pub const BIT_MONTAGE: usize = 79;
/// The small-enemy erosion table (`rErosionSmallInfoRes`, `.eroSmall_info`).
pub const EROSION_SMALL_INFO: usize = 119;
/// The super-enemy erosion table (`rErosionSuperInfoRes`, `.eroSuper_info`).
pub const EROSION_SUPER_INFO: usize = 120;

/// The montages `applyMontageFirstSet`'s spawn number is taken modulo.
pub const SPAWN_MONTAGES: u32 = 5;
/// `mChangeStatus`'s value that changes the montage bits.
const CHANGE_MONTAGE: u32 = 10;
/// `nStatusEnemy::CHECK_STATUS_TYPE`'s frame check and setup check.
const TYPE_FRAME: u32 = 11;
const TYPE_SETUP: u32 = 13;

/// A row of `nEnemy::EM_BASIC_INFO` (`i_6`, 0x1befe40): an enemy id and its `enemyFlag`.
struct BasicInfo {
    id: u32,
    enemy_flag: u32,
}

/// The `enemyFlag` bit under which `uEnemy::update` sets `mFlgEyelidsMontage` (the test at
/// 0x8f53b5, the store at 0x8f53f9).
const EYELIDS_FLAG: u32 = 0x400;

/// The rows of `nEnemy::EM_BASIC_INFO` (`i_6`, 0x1befe40) whose `enemyFlag` has
/// [`EYELIDS_FLAG`]; every other row's flag lacks it.
const EYELIDS_ROWS: [BasicInfo; 4] = [
    BasicInfo {
        id: 0x01_5720,
        enemy_flag: 0x460,
    },
    BasicInfo {
        id: 0x01_5721,
        enemy_flag: 0x460,
    },
    BasicInfo {
        id: 0x08_0600,
        enemy_flag: 0x460,
    },
    BasicInfo {
        id: 0x07_0950,
        enemy_flag: 0x460,
    },
];

/// Whether the eyelids montage 70 can apply to the enemy `id`: `uEnemy::update` sets
/// `mFlgEyelidsMontage` only for an enemy whose `EM_BASIC_INFO` flag has `EYELIDS_FLAG`, and
/// then from the motion being played and an effect state, so for any other enemy the montage
/// never applies.
pub fn eyelids_montage(id: u32) -> bool {
    EYELIDS_ROWS
        .iter()
        .any(|row| row.id == id && row.enemy_flag & EYELIDS_FLAG != 0)
}

/// An enemy's archive name: `EM%06X` of its id.
pub fn archive_name(id: u32) -> String {
    format!("EM{id:06X}")
}

/// The archive list file that holds the tag `tag`: `ala\%02x` of `tag & SPLIT_MASK`.
pub fn list_path(tag: u32) -> String {
    format!("ala\\{:02x}", tag & SPLIT_MASK)
}

/// An enemy's tag in its archive list.
pub fn tag(id: u32) -> u32 {
    tag_id(&archive_name(id))
}

/// A node of an enemy's tag, with the resource type whose name it is searched by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resource {
    /// The resource type's number in [`RESOURCE_NAMES`]; `None` for a node no name searches.
    pub kind: Option<usize>,
    pub node: ArchiveListNode,
}

impl Resource {
    /// The type's name, or the node's `mSearchId` where no name searches it.
    pub fn name(&self) -> String {
        self.kind
            .and_then(|kind| RESOURCE_NAMES.get(kind))
            .map_or_else(
                || format!("0x{:08x}", self.node.search_id),
                |name| (*name).to_owned(),
            )
    }
}

/// `tag`'s nodes in `list`, each with the resource type that searches it, in the list's order.
pub fn resources(list: &ArchiveList, tag: &ArchiveListTag) -> Vec<Resource> {
    list.nodes(tag)
        .iter()
        .map(|node| Resource {
            kind: RESOURCE_NAMES
                .iter()
                .position(|name| JAMCRC.checksum(name.as_bytes()) == node.search_id),
            node: *node,
        })
        .collect()
}

/// The montage bits an enemy shows when it appears, and the status changes that set them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpawnBits {
    pub bits: MontageBits,
    /// The status changes applied, by their index in the table.
    pub applied: Vec<usize>,
    /// The status changes of `mChangeStatus` 10 that a later trigger applies, by their index.
    pub later: Vec<usize>,
}

/// The montage bits after the spawn montage `spawn` and the montage status changes that apply
/// at once: bit `spawn % 5`, then, in the table's order, each status change of
/// `mChangeStatus` 10 in group 0, sub-group 0, of the frame check with no wait or of the setup
/// check, applies the bit table's record `mSelectNo` with its `mBitContrlCommand`
/// ([`MontageBits::command`]). Without a bit table no status change applies.
pub fn spawn_bits(
    spawn: u32,
    changes: Option<&EnemyStatusChange>,
    table: Option<&BitTable>,
) -> Result<SpawnBits, Error> {
    let mut bits = MontageBits(1 << (spawn % SPAWN_MONTAGES));
    let mut applied = Vec::new();
    let mut later = Vec::new();
    let records: &[CEnemyStatusChange] = match changes {
        Some(EnemyStatusChange::V9(body)) => &body.records,
        Some(EnemyStatusChange::Unknown { .. }) => {
            return Err(Error::Invalid {
                what: "rEnemyStatusChange",
                why: "a version with no layout",
            });
        }
        None => &[],
    };
    for (index, change) in records.iter().enumerate() {
        if change.change_status != CHANGE_MONTAGE {
            continue;
        }
        let first = change.group_no == 0 && change.group_sub_no == 0;
        let at_once = match change.type_ {
            TYPE_FRAME => change.system_param_wait.0 == 0.0,
            TYPE_SETUP => true,
            _ => false,
        };
        match table {
            Some(table) if first && at_once => {
                let select = usize::try_from(change.select_no).unwrap_or(usize::MAX);
                let command = i32::try_from(change.bit_contrl_command).unwrap_or(-1);
                bits = bits.command(table, select, command)?;
                applied.push(index);
            }
            _ => later.push(index),
        }
    }
    Ok(SpawnBits {
        bits,
        applied,
        later,
    })
}

/// The montage whose colours `applyMontageFirstSet(spawn)` writes: `mindex[spawn % max]`, or
/// `mindex[0]` when that is null, where `max` is the montage table's length for a spawn of 5
/// or more, else 1 and one more for each of `mindex[1]` to `mindex[4]` not null in a row;
/// `None` when both entries are null.
pub fn first_set(montage: &MontageEm, spawn: u32) -> Option<&MontageRecord> {
    let length = montage.mindex.len();
    let max = if spawn >= SPAWN_MONTAGES {
        length
    } else {
        let mut max = 1;
        while max < length && max <= 4 && montage.mindex.get(max).copied().flatten().is_some() {
            max += 1;
        }
        max
    };
    let at = usize::try_from(spawn).ok()?.checked_rem(max)?;
    let entry = montage
        .mindex
        .get(at)
        .copied()
        .flatten()
        .or_else(|| montage.mindex.first().copied().flatten())?;
    montage.montages.get(usize::try_from(entry).ok()?)
}
