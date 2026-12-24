//! Season 1 pawn table records (`rAIPawnAutoWordTbl`, `rAIPawnEmParam`, `rAIPawnOrder`).

use crate::core::{FieldTable, model};
use crate::tbl2::types as t;
use binrw::binrw;

/// `cAIPawnAutoWordNode`'s reads in `rAIPawnAutoWordTbl::loadData` (version 3).
#[derive(FieldTable)]
#[field_table(record = "cAIPawnAutoWordNode")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CAIPawnAutoWordNodeS1 {
    #[field(name = "mAutoWordSituationID", member_offset = 0x04)]
    pub auto_word_situation_id: u32,
    #[field(name = "mAutoCommonSituationID", member_offset = 0x08)]
    pub auto_common_situation_id: u32,
    #[field(name = "mLinkAutoMotionType", member_offset = 0x0c)]
    pub link_auto_motion_type: u32,
    #[field(name = "mPersonalityMsgNos", kind = "u32[9]", member_offset = 0x10)]
    pub personality_msg_nos: t::Array<u32, 9>,
}

/// `cAIPawnEmNode`'s reads in `rAIPawnEmParam::loadData` (version 12).
#[derive(FieldTable)]
#[field_table(record = "cAIPawnEmNode")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CAIPawnEmNodeS1 {
    #[field(name = "mEmStatusNo", member_offset = 0x04)]
    pub em_status_no: u32,
    #[field(name = "mWeakAttrFlag", member_offset = 0x08)]
    pub weak_attr_flag: t::Words,
    #[field(name = "mDisableAttrFlag", member_offset = 0x18)]
    pub disable_attr_flag: t::Words,
    #[field(name = "mTargetPosFlag", member_offset = 0x28)]
    pub target_pos_flag: t::Words,
    #[field(name = "mActiveCoreRegionNo", member_offset = 0x30)]
    pub active_core_region_no: i32,
    #[field(name = "mAddPrio", member_offset = 0x34)]
    pub add_prio: i32,
    #[field(name = "mAIPawnEmParamFlag", member_offset = 0x38)]
    pub ai_pawn_em_param_flag: t::Words,
    #[field(name = "mFlgDefaultAttr", member_offset = 0x3c)]
    pub flg_default_attr: t::Bool,
    #[field(name = "mAttackNoInterval", member_offset = 0x3d)]
    pub attack_no_interval: t::Bool,
}

/// `cAIPawnOrderParam`'s reads in `rAIPawnOrder::loadData` (version 13).
#[derive(FieldTable)]
#[field_table(record = "cAIPawnOrderParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct CAIPawnOrderParamS1 {
    #[field(name = "mID", member_offset = 0x04)]
    pub id: u32,
    #[field(name = "mOrderType", member_offset = 0x08)]
    pub order_type: u32,
    #[field(name = "mOrderGroup", member_offset = 0x0c)]
    pub order_group: u32,
    #[field(name = "mOrderCategory", member_offset = 0x10)]
    pub order_category: u32,
    #[field(name = "mEnableFrame", member_offset = 0x14)]
    pub enable_frame: t::F32,
    #[field(name = "mOrderAttrFlag", member_offset = 0x1c)]
    pub order_attr_flag: u32,
    #[field(name = "mOrderSpID", member_offset = 0x18)]
    pub order_sp_id: u32,
    #[field(name = "mOrderAttrActID", member_offset = 0x20)]
    pub order_attr_act_id: u32,
    #[field(name = "mOrderAttrActGroup", member_offset = 0x24)]
    pub order_attr_act_group: t::Words,
}
