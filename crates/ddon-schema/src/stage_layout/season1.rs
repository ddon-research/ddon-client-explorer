//! `rLayout` version 82, the season 1 build's layout: `rLayout::load` reads the magic, the
//! version, a `u32` the load reads before `mSetInfoNeedNums` (22 `u32`s), the record count and
//! each record by `SetInfo::load`. Season 1's `nLayout::SetInfoDtiTable` holds 21 classes; its
//! `cSetInfoOm` has no area release, `mIsNoSbc` or `mIsMyQuest` members, so every object kind
//! here carries [`OmV82`] in place of season 2's base.

use super::set_info::{
    Coord, Enemy, GeneralPoint, LinkParam, Npc, Om, OmBoard, OmBowlOfLife, OmCtrl, OmDoor, OmElfSw,
    OmFall, OmGather, OmHakuryuu, OmHeal, OmLadder, OmLever, OmNav, OmRange, OmText, OmTreasureBox,
    OmWall, OmWarp,
};
use super::{Info, NEED_NUMS, SetInfo};
use crate::Text;
use crate::core::model;
use crate::core::{FieldTable, count};
use crate::tbl2::types::{Array, Bool, F32, Words};
use binrw::binrw;

/// Version 82's members: the header word, the reservation counts and the records.
#[derive(FieldTable)]
#[field_table(record = "rLayout")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct SetInfosV82 {
    /// The `u32` the load reads after the version, kept as the file holds it.
    #[field(name = "format_version")]
    pub format_version: u32,
    /// `mSetInfoNeedNums`, kept as the file holds them.
    #[field(name = "mSetInfoNeedNums", kind = "u32[22]")]
    pub need_nums: [u32; NEED_NUMS],
    #[field(name = "count")]
    #[br(temp)]
    #[bw(try_calc = count(records.len(), "the record count"))]
    record_count: u32,
    #[field(name = "mpArray", kind = "SetInfo[count]", elements)]
    #[br(count = record_count)]
    pub records: Vec<SetInfoV82>,
}

/// `rLayout::SetInfo` in version 82: its id, then its class's kind and reads.
#[derive(FieldTable)]
#[field_table(record = "rLayout::SetInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct SetInfoV82 {
    #[field(name = "mID")]
    pub id: i32,
    /// `mpInfo`: the class the kind names and its reads.
    #[field(record)]
    pub info: InfoV82,
}

/// A record's class in version 82, each at its kind, the index of its class in season 1's
/// `nLayout::SetInfoDtiTable`.
#[derive(FieldTable)]
#[field_table(record = "rLayout::SetInfo", version = "kind")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum InfoV82 {
    #[brw(magic = 0i32)]
    Om(OmV82),
    #[brw(magic = 1i32)]
    Enemy(EnemyV82),
    #[brw(magic = 2i32)]
    Npc(NpcV82),
    #[brw(magic = 3i32)]
    GeneralPoint(GeneralPoint),
    #[brw(magic = 4i32)]
    OmGather(OmGatherV82),
    #[brw(magic = 5i32)]
    OmLadder(OmLadderV82),
    #[brw(magic = 6i32)]
    OmWarp(OmWarpV82),
    #[brw(magic = 7i32)]
    OmTreasureBox(OmTreasureBoxV82),
    #[brw(magic = 8i32)]
    OmBoard(OmBoardV82),
    #[brw(magic = 9i32)]
    OmCtrl(OmCtrlV82),
    #[brw(magic = 10i32)]
    OmElfSw(OmElfSwV82),
    #[brw(magic = 11i32)]
    OmFall(OmFallV82),
    #[brw(magic = 12i32)]
    OmLever(OmLeverV82),
    #[brw(magic = 13i32)]
    OmRange(OmRangeV82),
    #[brw(magic = 14i32)]
    OmText(OmTextV82),
    #[brw(magic = 15i32)]
    OmWall(OmWallV82),
    #[brw(magic = 16i32)]
    OmHakuryuu(OmHakuryuuV82),
    #[brw(magic = 17i32)]
    OmDoor(OmDoorV82),
    #[brw(magic = 18i32)]
    OmBowlOfLife(OmBowlOfLifeV82),
    #[brw(magic = 19i32)]
    OmNav(OmNavV82),
    #[brw(magic = 20i32)]
    OmHeal(OmHealV82),
}

/// The `cSetInfoOm` base of `$info`, a record of an object kind in version 82, as `$reference`.
macro_rules! om_v82_of {
    ($info:expr, $($reference:tt)+) => {{
        use InfoV82 as I;
        Some(match $info {
            I::Om(om) => om,
            I::OmGather(kind) => $($reference)+ kind.om,
            I::OmLadder(kind) => $($reference)+ kind.om,
            I::OmWarp(kind) => $($reference)+ kind.om,
            I::OmTreasureBox(kind) => $($reference)+ kind.om,
            I::OmBoard(kind) => $($reference)+ kind.om,
            I::OmCtrl(kind) => $($reference)+ kind.om,
            I::OmElfSw(kind) => $($reference)+ kind.om,
            I::OmFall(kind) => $($reference)+ kind.om,
            I::OmLever(kind) => $($reference)+ kind.om,
            I::OmRange(kind) => $($reference)+ kind.om,
            I::OmText(kind) => $($reference)+ kind.om,
            I::OmWall(kind) => $($reference)+ kind.om,
            I::OmHakuryuu(kind) => $($reference)+ kind.om,
            I::OmDoor(kind) => $($reference)+ kind.om,
            I::OmBowlOfLife(kind) => $($reference)+ kind.om,
            I::OmNav(kind) => $($reference)+ kind.om,
            I::OmHeal(kind) => $($reference)+ kind.om,
            I::Enemy(_) | I::Npc(_) | I::GeneralPoint(_) => return None,
        })
    }};
}

impl InfoV82 {
    /// The `cSetInfoOm` base of a record of an object kind in version 82, `None` for another kind.
    pub fn om(&self) -> Option<&OmV82> {
        om_v82_of!(self, &)
    }

    /// The `cSetInfoOm` base of a record of an object kind in version 82 to change, `None` for
    /// another kind.
    pub fn om_mut(&mut self) -> Option<&mut OmV82> {
        om_v82_of!(self, &mut)
    }
}

/// `cSetInfoOm::load` in version 82: an object model without the area release, `mIsNoSbc`
/// and `mIsMyQuest` members, then its `cSetInfoCoord` base.
#[derive(FieldTable)]
#[field_table(record = "cSetInfoOm")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OmV82 {
    #[field(name = "mDisableEffect")]
    pub disable_effect: Bool,
    #[field(name = "mDisableOnlyEffect")]
    pub disable_only_effect: Bool,
    #[field(name = "mOpenFlag")]
    pub open_flag: Bool,
    #[field(name = "mEnableSyncLight")]
    pub enable_sync_light: Bool,
    #[field(name = "mEnableZone")]
    pub enable_zone: Bool,
    #[field(name = "mInitMtnNo")]
    pub init_mtn_no: u32,
    #[field(name = "mAreaMasterNo")]
    pub area_master_no: u32,
    #[field(name = "mWarpPointId")]
    pub warp_point_id: u32,
    #[field(name = "mKeyNo")]
    pub key_no: u32,
    #[field(name = "mIsBreakLink")]
    pub is_break_link: Bool,
    #[field(name = "mIsBreakQuest")]
    pub is_break_quest: Bool,
    #[field(name = "mBreakKind")]
    pub break_kind: u16,
    #[field(name = "mBreakGroup")]
    pub break_group: u16,
    #[field(name = "mBreakID")]
    pub break_id: u16,
    #[field(name = "mQuestFlag")]
    pub quest_flag: u32,
    #[field(record)]
    pub coord: Coord,
}

/// `cSetInfoEnemy::load` in version 82: an enemy without `mReturnPoint2nd`, then its
/// `cSetInfoCoord` base.
#[derive(FieldTable)]
#[field_table(record = "cSetInfoEnemy")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnemyV82 {
    #[field(name = "mGroup")]
    pub group: i32,
    #[field(name = "mPresetKind")]
    pub preset_kind: i32,
    #[field(name = "mEmReactNo")]
    pub em_react_no: u32,
    #[field(name = "mSubGroupNo")]
    pub sub_group_no: i32,
    #[field(record)]
    pub coord: Coord,
}

/// `cSetInfoNpc::load` in version 82: a non-player character, then its `cSetInfoCoord` base.
#[derive(FieldTable)]
#[field_table(record = "cSetInfoNpc")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NpcV82 {
    #[field(name = "mNpcId")]
    pub npc_id: i32,
    #[field(name = "mFilePath")]
    pub file_path: Text,
    #[field(name = "mIsCommunicate")]
    pub is_communicate: Bool,
    #[field(name = "mClothType")]
    pub cloth_type: u8,
    #[field(name = "mDefNPCMotCategory")]
    pub def_npc_mot_category: i8,
    #[field(name = "mDefNPCMotNo")]
    pub def_npc_mot_no: i8,
    #[field(name = "mThinkIndex")]
    pub think_index: u16,
    #[field(name = "mJobLv")]
    pub job_lv: u16,
    #[field(name = "mLantern")]
    pub lantern: u8,
    #[field(name = "mDisableScrAdj")]
    pub disable_scr_adj: Bool,
    #[field(name = "mDisableLedgerFinger")]
    pub disable_ledger_finger: Bool,
    #[field(name = "mIsForceListTalk")]
    pub is_force_list_talk: Bool,
    #[field(name = "mIsAttand")]
    pub is_attand: Bool,
    #[field(name = "mDisableTouchAction")]
    pub disable_touch_action: Bool,
    #[field(name = "mDispElseQuestTalk")]
    pub disp_else_quest_talk: Bool,
    #[field(record)]
    pub coord: Coord,
}

/// A `cSetInfoOm` kind in version 82: the class's own reads, each `name: type => "member"`,
/// then its [`OmV82`] base's.
macro_rules! om_kind_v82 {
    ($(
        $(#[$doc:meta])*
        $name:ident = $record:literal {
            $(
                $(#[$field_doc:meta])*
                $field:ident: $ty:ty => $member:literal $(as $kind:literal)?;
            )*
        }
    )*) => {$(
        $(#[$doc])*
        #[derive(FieldTable)]
        #[field_table(record = $record)]
        #[binrw]
        #[brw(little)]
        #[model]
        #[derive(Clone, Debug, Default, PartialEq)]
        pub struct $name {
            $(
                $(#[$field_doc])*
                #[field(name = $member $(, kind = $kind)?)]
                pub $field: $ty,
            )*
            #[field(record)]
            pub om: OmV82,
        }
    )*};
}

om_kind_v82! {
    /// `cSetInfoOmGather::load` in version 82: a gathering point without `mIsGatherEnemy`.
    OmGatherV82 = "cSetInfoOmGather" {
        item_list_id: u32 => "mItemListID";
        gathering_type: u32 => "mGatheringType";
    }
    /// `cSetInfoOmLadder::load` in version 82.
    OmLadderV82 = "cSetInfoOmLadder" {
        height: u32 => "mHeight";
    }
    /// `cSetInfoOmWarp::load` in version 82.
    OmWarpV82 = "cSetInfoOmWarp" {
        stage_no: Words => "mStageNo";
        start_pos_no: Words => "mStartPosNo";
        quest_no: Words => "mQuestNo";
        flag_no: Words => "mFlagNo";
        spot_id: Words => "mSpotId";
        text_type: u32 => "mTextType";
        text_quest_no: u32 => "mTextQuestNo";
        text_no: u32 => "mTextNo";
    }
    /// `cSetInfoOmTreasureBox::load` in version 82: a treasure chest without `mIsGatherEnemy`.
    OmTreasureBoxV82 = "cSetInfoOmTreasureBox" {
        item_list_id: u32 => "mItemListID";
        gathering_type: u32 => "mGatheringType";
    }
    /// `cSetInfoOmBoard::load` in version 82.
    OmBoardV82 = "cSetInfoOmBoard" {
        board_id: u32 => "mBoardID";
    }
    /// `cSetInfoOmElfSW::load` in version 82.
    OmElfSwV82 = "cSetInfoOmElfSW" {
        pl_count: u32 => "mPLCount";
    }
    /// `cSetInfoOmFall::load` in version 82.
    OmFallV82 = "cSetInfoOmFall" {
        fall_height: F32 => "mFallHeight";
    }
    /// `cSetInfoOmLever::load` in version 82.
    OmLeverV82 = "cSetInfoOmLever" {
        req_lever: Bool => "mbReqLever";
        cam_ev_no: i32 => "mCamEvNo";
        fsm_cam_ev: u64 => "mFSMCamEv";
    }
    /// `cSetInfoOmRange::load` in version 82.
    OmRangeV82 = "cSetInfoOmRange" {
        range: F32 => "mRange";
        grp: u32 => "mGrp";
        is_all: Bool => "mIsAll";
        is_one_time: Bool => "mIsOneTime";
    }
    /// `cSetInfoOmText::load` in version 82.
    OmTextV82 = "cSetInfoOmText" {
        text_no: u32 => "mTextNo";
        text_quest_no: u32 => "mTextQuestNo";
        text_type: u32 => "mTextType";
    }
    /// `cSetInfoOmWall::load` in version 82: the matrix's four rows by `readV4`, then the
    /// extent.
    OmWallV82 = "cSetInfoOmWall" {
        wall_type: u32 => "mWallType";
        nav_obb_coord: Array<Array<F32, 4>, 4> => "mNavOBB.coord" as "vector4[4]";
        nav_obb_extent: Array<F32, 3> => "mNavOBB.extent" as "vector3";
    }
    /// `cSetInfoOmHakuryuu::load` in version 82.
    OmHakuryuuV82 = "cSetInfoOmHakuryuu" {
        stone_level: u32 => "mStoneLevel";
    }
    /// `cSetInfoOmDoor::load` in version 82: a door and its text, without `mQuestID` and the
    /// second `mQuestFlag`.
    OmDoorV82 = "cSetInfoOmDoor" {
        prt: Bool => "mbPRT";
        prt_pos: Array<F32, 3> => "mPRTPos" as "vector3";
        prt_scale: F32 => "mPRTScale";
        text_type: u32 => "mTextType";
        text_quest_no: u32 => "mTextQuestNo";
        text_no: u32 => "mTextNo";
    }
    /// `cSetInfoOmBowlOfLife::load` in version 82.
    OmBowlOfLifeV82 = "cSetInfoOmBowlOfLife" {
        wait_bowl_of_life: Bool => "mbWaitBowlOfLife";
        full_bowl_of_life: Bool => "mbFullBowlOfLife";
        set_em: Bool => "mbSetEM";
        invisible: Bool => "mbInvisible";
        is_quest: Bool => "mIsQuest";
        quest_id: u32 => "mQuestId";
        kind: u16 => "mKind";
        group: u16 => "mGroup";
        id: u16 => "mID";
    }
    /// `cSetInfoOmNav::load` in version 82.
    OmNavV82 = "cSetInfoOmNav" {
        nav_obb_extent: Array<F32, 3> => "mNavOBBExtent" as "vector3";
    }
    /// `cSetInfoOmHeal::load` in version 82.
    OmHealV82 = "cSetInfoOmHeal" {
        heal_type: u32 => "mHealType";
    }
}

/// `cSetInfoOmCtrl::load` in version 82: a controller and the four units it links, then its
/// [`OmV82`] base.
#[derive(FieldTable)]
#[field_table(record = "cSetInfoOmCtrl")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OmCtrlV82 {
    #[field(name = "mKeyItemNo")]
    pub key_item_no: u32,
    #[field(name = "mIsQuest")]
    pub is_quest: Bool,
    #[field(name = "mQuestId")]
    pub quest_id: u32,
    #[field(name = "mLinkParam", kind = "cLinkParam[4]", elements = "LinkParam")]
    pub link_params: [LinkParam; 4],
    #[field(name = "mAddGroupNo")]
    pub add_group_no: i32,
    #[field(name = "mAddSubGroupNo")]
    pub add_sub_group_no: i32,
    #[field(record)]
    pub om: OmV82,
}

impl SetInfoV82 {
    /// Widens a version 82 record into [`SetInfo`] (version 117), defaulting members added in
    /// season 2.
    pub fn to_v117(self) -> SetInfo {
        SetInfo {
            id: self.id,
            info: self.info.to_v117(),
        }
    }
}

impl OmV82 {
    /// Widens a version 82 `cSetInfoOm` base into [`Om`] (version 117), defaulting the area
    /// release, `is_no_sbc`, and `is_my_quest` members.
    pub fn to_v117(self) -> Om {
        Om {
            disable_effect: self.disable_effect,
            disable_only_effect: self.disable_only_effect,
            open_flag: self.open_flag,
            enable_sync_light: self.enable_sync_light,
            enable_zone: self.enable_zone,
            init_mtn_no: self.init_mtn_no,
            area_master_no: self.area_master_no,
            area_release_no: 0,
            area_release_on: Bool(false),
            area_release_off: Bool(false),
            warp_point_id: self.warp_point_id,
            key_no: self.key_no,
            is_break_link: self.is_break_link,
            is_break_quest: self.is_break_quest,
            break_kind: self.break_kind,
            break_group: self.break_group,
            break_id: self.break_id,
            quest_flag: self.quest_flag,
            is_no_sbc: Bool(false),
            is_my_quest: Bool(false),
            coord: self.coord,
        }
    }
}

/// Wraps a `cSetInfoOm` subclass conversion into [`Info`] (version 117), reusing `om.to_v117()`.
macro_rules! om_wrap_v117 {
    ($v:ident => $variant:ident { $($field:ident),* $(,)? }) => {
        Info::$variant($variant {
            $($field: $v.$field,)*
            om: $v.om.to_v117(),
        })
    };
}

impl InfoV82 {
    /// Widens a version 82 record body into [`Info`] (version 117), defaulting members added in
    /// season 2.
    pub fn to_v117(self) -> Info {
        match self {
            Self::Om(om) => Info::Om(om.to_v117()),
            Self::Enemy(e) => Info::Enemy(Enemy {
                group: e.group,
                preset_kind: e.preset_kind,
                em_react_no: e.em_react_no,
                sub_group_no: e.sub_group_no,
                return_point_2nd: Bool(false),
                coord: e.coord,
            }),
            Self::Npc(n) => Info::Npc(npc_to_v117(n)),
            Self::GeneralPoint(pt) => Info::GeneralPoint(pt),
            Self::OmGather(v) => Info::OmGather(OmGather {
                item_list_id: v.item_list_id,
                gathering_type: v.gathering_type,
                is_gather_enemy: Bool(false),
                om: v.om.to_v117(),
            }),
            Self::OmLadder(v) => om_wrap_v117!(v => OmLadder { height }),
            Self::OmWarp(v) => om_wrap_v117!(v => OmWarp {
                stage_no, start_pos_no, quest_no, flag_no, spot_id,
                text_type, text_quest_no, text_no,
            }),
            Self::OmTreasureBox(v) => Info::OmTreasureBox(OmTreasureBox {
                item_list_id: v.item_list_id,
                gathering_type: v.gathering_type,
                is_gather_enemy: Bool(false),
                om: v.om.to_v117(),
            }),
            Self::OmBoard(v) => om_wrap_v117!(v => OmBoard { board_id }),
            Self::OmCtrl(v) => om_wrap_v117!(v => OmCtrl {
                key_item_no, is_quest, quest_id, link_params, add_group_no, add_sub_group_no,
            }),
            Self::OmElfSw(v) => om_wrap_v117!(v => OmElfSw { pl_count }),
            Self::OmFall(v) => om_wrap_v117!(v => OmFall { fall_height }),
            Self::OmLever(v) => om_wrap_v117!(v => OmLever { req_lever, cam_ev_no, fsm_cam_ev }),
            Self::OmRange(v) => om_wrap_v117!(v => OmRange { range, grp, is_all, is_one_time }),
            Self::OmText(v) => om_wrap_v117!(v => OmText { text_no, text_quest_no, text_type }),
            Self::OmWall(v) => om_wrap_v117!(v => OmWall {
                wall_type, nav_obb_coord, nav_obb_extent,
            }),
            Self::OmHakuryuu(v) => om_wrap_v117!(v => OmHakuryuu { stone_level }),
            Self::OmDoor(v) => {
                let om = v.om.to_v117();
                Info::OmDoor(OmDoor {
                    prt: v.prt,
                    prt_pos: v.prt_pos,
                    prt_scale: v.prt_scale,
                    text_type: v.text_type,
                    text_quest_no: v.text_quest_no,
                    text_no: v.text_no,
                    quest_id: 0,
                    quest_flag: om.quest_flag,
                    om,
                })
            }
            Self::OmBowlOfLife(v) => om_wrap_v117!(v => OmBowlOfLife {
                wait_bowl_of_life, full_bowl_of_life, set_em, invisible,
                is_quest, quest_id, kind, group, id,
            }),
            Self::OmNav(v) => om_wrap_v117!(v => OmNav { nav_obb_extent }),
            Self::OmHeal(v) => om_wrap_v117!(v => OmHeal { heal_type }),
        }
    }
}

fn npc_to_v117(n: NpcV82) -> Npc {
    Npc {
        npc_id: n.npc_id,
        file_path: n.file_path,
        is_communicate: n.is_communicate,
        cloth_type: n.cloth_type,
        def_npc_mot_category: n.def_npc_mot_category,
        def_npc_mot_no: n.def_npc_mot_no,
        think_index: n.think_index,
        job_lv: n.job_lv,
        lantern: n.lantern,
        disable_scr_adj: n.disable_scr_adj,
        disable_ledger_finger: n.disable_ledger_finger,
        is_force_list_talk: n.is_force_list_talk,
        is_attand: n.is_attand,
        disable_touch_action: n.disable_touch_action,
        disp_else_quest_talk: n.disp_else_quest_talk,
        coord: n.coord,
    }
}
