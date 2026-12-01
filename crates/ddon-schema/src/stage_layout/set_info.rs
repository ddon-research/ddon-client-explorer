//! The `cSetInfo` classes a layout's records hold, each its `load`'s reads in order: the class's
//! own members, then its base's (`cSetInfoGeneralPoint::load` reads its base's first). Every
//! read is `nDDOIO`'s or `MtDataReader`'s: a bool as one byte, a string to its NUL, `cResPath`
//! as a `u64`, a `cBitSet` as a word count and its words, an `MtVector3` as three `f32`s.
//! Each member's offset is its offset in the class in memory.

use crate::Text;
use crate::core::{Ctx, FieldTable, FieldType};
use crate::tbl2::types::{Array, Bool, F32, Words};
use binrw::binrw;
use serde::{Deserialize, Serialize};

/// `cSetInfoCoord::load` (`cSetInfoCoord.cpp`): where a unit stands. `cSetInfoCharacter`'s
/// `load` is this one.
#[derive(FieldTable)]
#[field_table(record = "cSetInfoCoord")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Coord {
    #[field(name = "mName", member_offset = 0x8)]
    pub name: Text,
    #[field(name = "mUnitID", member_offset = 0x34)]
    pub unit_id: i32,
    #[field(name = "mPosition", kind = "vector3", member_offset = 0x10)]
    pub position: Array<F32, 3>,
    #[field(name = "mAngle", kind = "vector3", member_offset = 0x1c)]
    pub angle: Array<F32, 3>,
    #[field(name = "mScale", kind = "vector3", member_offset = 0x28)]
    pub scale: Array<F32, 3>,
    #[field(name = "mAreaHitNo", member_offset = 0x38)]
    pub area_hit_no: i32,
}

/// `cSetInfoOm::load` (`cSetInfoOm.cpp`): an object model, then its `cSetInfoCoord` base.
#[derive(FieldTable)]
#[field_table(record = "cSetInfoOm")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Om {
    #[field(name = "mDisableEffect", member_offset = 0x44)]
    pub disable_effect: Bool,
    #[field(name = "mDisableOnlyEffect", member_offset = 0x45)]
    pub disable_only_effect: Bool,
    #[field(name = "mOpenFlag", member_offset = 0x46)]
    pub open_flag: Bool,
    #[field(name = "mEnableSyncLight", member_offset = 0x47)]
    pub enable_sync_light: Bool,
    #[field(name = "mEnableZone", member_offset = 0x48)]
    pub enable_zone: Bool,
    #[field(name = "mInitMtnNo", member_offset = 0x4c)]
    pub init_mtn_no: u32,
    #[field(name = "mAreaMasterNo", member_offset = 0x50)]
    pub area_master_no: u32,
    #[field(name = "mAreaReleaseNo", member_offset = 0x54)]
    pub area_release_no: u16,
    #[field(name = "mAreaReleaseON", member_offset = 0x56)]
    pub area_release_on: Bool,
    #[field(name = "mAreaReleaseOFF", member_offset = 0x57)]
    pub area_release_off: Bool,
    #[field(name = "mWarpPointId", member_offset = 0x58)]
    pub warp_point_id: u32,
    #[field(name = "mKeyNo", member_offset = 0x5c)]
    pub key_no: u32,
    #[field(name = "mIsBreakLink", member_offset = 0x60)]
    pub is_break_link: Bool,
    #[field(name = "mIsBreakQuest", member_offset = 0x61)]
    pub is_break_quest: Bool,
    #[field(name = "mBreakKind", member_offset = 0x62)]
    pub break_kind: u16,
    #[field(name = "mBreakGroup", member_offset = 0x64)]
    pub break_group: u16,
    #[field(name = "mBreakID", member_offset = 0x66)]
    pub break_id: u16,
    #[field(name = "mQuestFlag", member_offset = 0x68)]
    pub quest_flag: u32,
    #[field(name = "mIsNoSbc", member_offset = 0x6c)]
    pub is_no_sbc: Bool,
    #[field(name = "mIsMyQuest", member_offset = 0x6d)]
    pub is_my_quest: Bool,
    #[field(record)]
    pub coord: Coord,
}

/// `cSetInfoEnemy::load` (`cSetInfoEnemy.cpp`): an enemy, then its `cSetInfoCoord` base.
#[derive(FieldTable)]
#[field_table(record = "cSetInfoEnemy")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Enemy {
    #[field(name = "mGroup", member_offset = 0x48)]
    pub group: i32,
    #[field(name = "mPresetKind", member_offset = 0x44)]
    pub preset_kind: i32,
    #[field(name = "mEmReactNo", member_offset = 0x4c)]
    pub em_react_no: u32,
    #[field(name = "mSubGroupNo", member_offset = 0x50)]
    pub sub_group_no: i32,
    #[field(name = "mReturnPoint2nd", member_offset = 0x54)]
    pub return_point_2nd: Bool,
    #[field(record)]
    pub coord: Coord,
}

/// `cSetInfoNpc::load` (`cSetInfoNpc.cpp`): a non-player character, then its `cSetInfoCoord`
/// base.
#[derive(FieldTable)]
#[field_table(record = "cSetInfoNpc")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Npc {
    #[field(name = "mNpcId", member_offset = 0x44)]
    pub npc_id: i32,
    #[field(name = "mFilePath", member_offset = 0x48)]
    pub file_path: Text,
    #[field(name = "mIsCommunicate", member_offset = 0x68)]
    pub is_communicate: Bool,
    #[field(name = "mClothType", member_offset = 0x69)]
    pub cloth_type: u8,
    #[field(name = "mDefNPCMotCategory", member_offset = 0x6a)]
    pub def_npc_mot_category: i8,
    #[field(name = "mDefNPCMotNo", member_offset = 0x6b)]
    pub def_npc_mot_no: i8,
    #[field(name = "mThinkIndex", member_offset = 0x6e)]
    pub think_index: u16,
    #[field(name = "mJobLv", member_offset = 0x70)]
    pub job_lv: u16,
    #[field(name = "mLantern", member_offset = 0x6c)]
    pub lantern: u8,
    #[field(name = "mDisableScrAdj", member_offset = 0x72)]
    pub disable_scr_adj: Bool,
    #[field(name = "mDisableLedgerFinger", member_offset = 0x73)]
    pub disable_ledger_finger: Bool,
    #[field(name = "mIsForceListTalk", member_offset = 0x74)]
    pub is_force_list_talk: Bool,
    #[field(name = "mIsAttand", member_offset = 0x75)]
    pub is_attand: Bool,
    #[field(name = "mDisableTouchAction", member_offset = 0x76)]
    pub disable_touch_action: Bool,
    #[field(name = "mDispElseQuestTalk", member_offset = 0x77)]
    pub disp_else_quest_talk: Bool,
    #[field(record)]
    pub coord: Coord,
}

/// `cSetInfoGeneralPoint::load` (`cSetInfoGeneralPoint.cpp`): its `cSetInfoCoord` base first,
/// then a point's radius and group.
#[derive(FieldTable)]
#[field_table(record = "cSetInfoGeneralPoint")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GeneralPoint {
    #[field(record)]
    pub coord: Coord,
    #[field(name = "mRadius", member_offset = 0x44)]
    pub radius: F32,
    #[field(name = "mObjectID", member_offset = 0x48)]
    pub object_id: i32,
    #[field(name = "mGroup", member_offset = 0x4c)]
    pub group: i32,
}

/// A `cSetInfoOm` kind: the class's own reads, each `name: type => "member" at offset`, then
/// its `cSetInfoOm` base's.
macro_rules! om_kind {
    ($(
        $(#[$doc:meta])*
        $name:ident = $record:literal {
            $(
                $(#[$field_doc:meta])*
                $field:ident: $ty:ty => $member:literal at $offset:literal $(as $kind:literal)?;
            )*
        }
    )*) => {$(
        $(#[$doc])*
        #[derive(FieldTable)]
        #[field_table(record = $record)]
        #[binrw]
        #[brw(little)]
        #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
        pub struct $name {
            $(
                $(#[$field_doc])*
                #[field(name = $member, member_offset = $offset $(, kind = $kind)?)]
                pub $field: $ty,
            )*
            #[field(record)]
            pub om: Om,
        }
    )*};
}

om_kind! {
    /// `cSetInfoOmGather::load`: a gathering point.
    OmGather = "cSetInfoOmGather" {
        item_list_id: u32 => "mItemListID" at 0x70;
        gathering_type: u32 => "mGatheringType" at 0x74;
        is_gather_enemy: Bool => "mIsGatherEnemy" at 0x78;
    }
    /// `cSetInfoOmLadder::load`: a ladder.
    OmLadder = "cSetInfoOmLadder" {
        height: u32 => "mHeight" at 0x70;
    }
    /// `cSetInfoOmWarp::load`: a warp point; each `cBitSet` its destinations' words.
    OmWarp = "cSetInfoOmWarp" {
        stage_no: Words => "mStageNo" at 0x70;
        start_pos_no: Words => "mStartPosNo" at 0x7c;
        quest_no: Words => "mQuestNo" at 0x88;
        flag_no: Words => "mFlagNo" at 0x94;
        spot_id: Words => "mSpotId" at 0xa0;
        text_type: u32 => "mTextType" at 0xac;
        text_quest_no: u32 => "mTextQuestNo" at 0xb0;
        text_no: u32 => "mTextNo" at 0xb4;
    }
    /// `cSetInfoOmTreasureBox::load`: a treasure chest, read as a gathering point is.
    OmTreasureBox = "cSetInfoOmTreasureBox" {
        item_list_id: u32 => "mItemListID" at 0x70;
        gathering_type: u32 => "mGatheringType" at 0x74;
        is_gather_enemy: Bool => "mIsGatherEnemy" at 0x78;
    }
    /// `cSetInfoOmBoard::load`: a quest board.
    OmBoard = "cSetInfoOmBoard" {
        board_id: u32 => "mBoardID" at 0x70;
    }
    /// `cSetInfoOmElfSW::load`: a switch for a number of players.
    OmElfSw = "cSetInfoOmElfSW" {
        pl_count: u32 => "mPLCount" at 0x70;
    }
    /// `cSetInfoOmFall::load`: a place to fall from.
    OmFall = "cSetInfoOmFall" {
        fall_height: F32 => "mFallHeight" at 0x70;
    }
    /// `cSetInfoOmLever::load`: a lever and the camera event it plays.
    OmLever = "cSetInfoOmLever" {
        req_lever: Bool => "mbReqLever" at 0x6e;
        cam_ev_no: i32 => "mCamEvNo" at 0x70;
        fsm_cam_ev: u64 => "mFSMCamEv" at 0x78;
    }
    /// `cSetInfoOmRange::save`'s writes: the class's `load` is not known, so its fields are
    /// read as its `save` writes them.
    OmRange = "cSetInfoOmRange" {
        range: F32 => "mRange" at 0x70;
        grp: u32 => "mGrp" at 0x74;
        is_all: Bool => "mIsAll" at 0x78;
        is_one_time: Bool => "mIsOneTime" at 0x79;
    }
    /// `cSetInfoOmText::load`: a message point.
    OmText = "cSetInfoOmText" {
        text_no: u32 => "mTextNo" at 0x70;
        text_quest_no: u32 => "mTextQuestNo" at 0x74;
        text_type: u32 => "mTextType" at 0x78;
    }
    /// `cSetInfoOmWall::load`: a wall and its box, `mNavOBB` (`MtOBB`): the matrix's four rows
    /// by `readV4`, then the extent.
    OmWall = "cSetInfoOmWall" {
        wall_type: u32 => "mWallType" at 0x70;
        nav_obb_coord: Array<Array<F32, 4>, 4> => "mNavOBB.coord" at 0x80 as "vector4[4]";
        nav_obb_extent: Array<F32, 3> => "mNavOBB.extent" at 0xc0 as "vector3";
    }
    /// `cSetInfoOmHakuryuu::load`: a Hakuryuu stone.
    OmHakuryuu = "cSetInfoOmHakuryuu" {
        stone_level: u32 => "mStoneLevel" at 0x70;
    }
    /// `cSetInfoOmDoor::load`: a door, its quest and its text.
    OmDoor = "cSetInfoOmDoor" {
        prt: Bool => "mbPRT" at 0x6e;
        prt_pos: Array<F32, 3> => "mPRTPos" at 0x70 as "vector3";
        prt_scale: F32 => "mPRTScale" at 0x80;
        text_type: u32 => "mTextType" at 0x84;
        text_quest_no: u32 => "mTextQuestNo" at 0x88;
        text_no: u32 => "mTextNo" at 0x8c;
        quest_id: u32 => "mQuestID" at 0x90;
        /// `cSetInfoOm`'s `mQuestFlag`, which this `load` reads again after its own members.
        quest_flag: u32 => "mQuestFlag" at 0x68;
    }
    /// `cSetInfoOmBowlOfLife::load`: a bowl of life and the unit it names.
    OmBowlOfLife = "cSetInfoOmBowlOfLife" {
        wait_bowl_of_life: Bool => "mbWaitBowlOfLife" at 0x6e;
        full_bowl_of_life: Bool => "mbFullBowlOfLife" at 0x6f;
        set_em: Bool => "mbSetEM" at 0x70;
        invisible: Bool => "mbInvisible" at 0x71;
        is_quest: Bool => "mIsQuest" at 0x72;
        quest_id: u32 => "mQuestId" at 0x74;
        kind: u16 => "mKind" at 0x78;
        group: u16 => "mGroup" at 0x7a;
        id: u16 => "mID" at 0x7c;
    }
    /// `cSetInfoOmNav::load`: a box that changes the navigation mesh.
    OmNav = "cSetInfoOmNav" {
        nav_obb_extent: Array<F32, 3> => "mNavOBBExtent" at 0x70 as "vector3";
    }
    /// `cSetInfoOmHeal::load`: a healing object.
    OmHeal = "cSetInfoOmHeal" {
        heal_type: u32 => "mHealType" at 0x70;
    }
    /// `cSetInfoOmBadStatus::load`: an area that inflicts a bad status.
    OmBadStatus = "cSetInfoOmBadStatus" {
        bad_radius: F32 => "mBadRadius" at 0x70;
        bad_height: F32 => "mBadHeight" at 0x74;
        bad_pos: Array<F32, 3> => "mBadPos" at 0x80 as "vector3";
        break_hit_num: u32 => "mBreakHitNum" at 0x90;
    }
    /// `cSetInfoOmBlock::load`: an object a quest releases.
    OmBlock = "cSetInfoOmBlock" {
        quest_id: u32 => "mQuestID" at 0x70;
    }
    /// `cSetInfoOmEx::load`: an object tied to a quest.
    OmEx = "cSetInfoOmEx" {
        quest_id: u32 => "mQuestID" at 0x70;
    }
    /// `cSetInfoOmOldDoor::load`: a door and the three units it links, each unit's `mKind`,
    /// `mGroup` and `mID` in turn, each field's suffix the unit's index.
    OmOldDoor = "cSetInfoOmOldDoor" {
        is_quest: Bool => "mIsQuest" at 0x6e;
        quest_id: u32 => "mQuestId" at 0x70;
        kind_0: u16 => "mKind[0]" at 0x74;
        group_0: u16 => "mGroup[0]" at 0x7a;
        id_0: u16 => "mID[0]" at 0x80;
        kind_1: u16 => "mKind[1]" at 0x76;
        group_1: u16 => "mGroup[1]" at 0x7c;
        id_1: u16 => "mID[1]" at 0x82;
        kind_2: u16 => "mKind[2]" at 0x78;
        group_2: u16 => "mGroup[2]" at 0x7e;
        id_2: u16 => "mID[2]" at 0x84;
    }
    /// `cSetInfoOmOneWay::load`: a one-way passage, its four warp positions and its quest.
    OmOneWay = "cSetInfoOmOneWay" {
        warp_pos_0: Array<F32, 3> => "mWarpPos[0]" at 0x80 as "vector3";
        warp_pos_1: Array<F32, 3> => "mWarpPos[1]" at 0x90 as "vector3";
        warp_pos_2: Array<F32, 3> => "mWarpPos[2]" at 0xa0 as "vector3";
        warp_pos_3: Array<F32, 3> => "mWarpPos[3]" at 0xb0 as "vector3";
        quest_id: u32 => "mQuestID" at 0x70;
    }
    /// `cSetInfoOmBreakTarget::load`: an object that breaks after a number of hits.
    OmBreakTarget = "cSetInfoOmBreakTarget" {
        break_hit_num: u32 => "mBreakHitNum" at 0x70;
    }
}

/// `cSetInfoOmCtrl::load`: a controller and the four units it links, then its `cSetInfoOm`
/// base.
#[derive(FieldTable)]
#[field_table(record = "cSetInfoOmCtrl")]
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OmCtrl {
    #[field(name = "mKeyItemNo", member_offset = 0x70)]
    pub key_item_no: u32,
    #[field(name = "mIsQuest", member_offset = 0x118)]
    pub is_quest: Bool,
    #[field(name = "mQuestId", member_offset = 0x11c)]
    pub quest_id: u32,
    #[field(
        name = "mLinkParam",
        kind = "cLinkParam[4]",
        member_offset = 0x78,
        elements = "LinkParam"
    )]
    pub link_params: [LinkParam; 4],
    #[field(name = "mAddGroupNo", member_offset = 0x120)]
    pub add_group_no: i32,
    #[field(name = "mAddSubGroupNo", member_offset = 0x124)]
    pub add_sub_group_no: i32,
    #[field(record)]
    pub om: Om,
}

/// `cSetInfoOmCtrl::cLinkParam`: a unit the controller links and how.
#[derive(FieldTable)]
#[field_table(record = "cSetInfoOmCtrl::cLinkParam")]
#[binrw]
#[brw(little)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkParam {
    #[field(name = "mKind", member_offset = 0x8)]
    pub kind: u16,
    #[field(name = "mGroup", member_offset = 0xa)]
    pub group: u16,
    #[field(name = "mID", member_offset = 0xc)]
    pub id: u16,
    #[field(name = "mTransition", member_offset = 0x10)]
    pub transition: u32,
    #[field(name = "mState", member_offset = 0x14)]
    pub state: u32,
    #[field(name = "mCamEvNo", member_offset = 0x18)]
    pub cam_ev_no: i32,
    /// `mrFSMCam`, a `cResPath`.
    #[field(name = "mrFSMCam", member_offset = 0x20)]
    pub fsm_cam: u64,
}

impl FieldType for LinkParam {
    fn kind(_: Ctx) -> &'static str {
        "cLinkParam"
    }

    /// The sum of its fields' widths.
    fn width(ctx: Ctx) -> Option<usize> {
        Self::field_table(ctx.layout)
            .iter()
            .try_fold(0, |sum: usize, row| sum.checked_add(row.width?))
    }
}
