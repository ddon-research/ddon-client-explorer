//! Season 1 record structs for framed resource classes whose wire layout differs from season 2.

use crate::core::{FieldTable, FieldType, ReadContext, model};
use crate::tbl2::types as t;
use binrw::binrw;

/// One attribute toggle and its optional `STQ` resource reference in `rSoundAreaInfo::load`.
#[derive(FieldTable)]
#[field_table(record = "rSoundAreaInfo::Attribute")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct SoundAreaAttributeS1 {
    #[field(name = "mIsAttribute")]
    pub is_attribute: t::Bool,
    #[field(name = "mpAttributeSTQRes")]
    pub stq_res: t::ResPtr,
}

impl FieldType for SoundAreaAttributeS1 {
    fn kind(_: ReadContext) -> &'static str {
        "attribute"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

/// `rSoundAreaInfo`'s reads in `rSoundAreaInfo::load` (version 11).
#[derive(FieldTable)]
#[field_table(record = "rSoundAreaInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct SoundAreaInfoV11 {
    #[field(name = "mStageNo", member_offset = 0x68)]
    pub stage_no: i32,
    #[field(name = "mAreaNo", member_offset = 0x6c)]
    pub area_no: i32,
    #[field(name = "mIsAmb", member_offset = 0x70)]
    pub is_amb: t::Bool,
    #[field(name = "mBgmNo", member_offset = 0x74)]
    pub bgm_no: u32,
    #[field(name = "mDayBgmNo", member_offset = 0x78)]
    pub day_bgm_no: u32,
    #[field(name = "mNightBgmNo", member_offset = 0x7c)]
    pub night_bgm_no: u32,
    #[field(name = "mIsCycle", member_offset = 0x8c)]
    pub is_cycle: t::Bool,
    #[field(name = "mCycleBgmNo", member_offset = 0x80)]
    pub cycle_bgm_no: u32,
    #[field(name = "mBtlBgmNo", member_offset = 0x84)]
    pub btl_bgm_no: u32,
    #[field(name = "mBtlBgmOutroNo", member_offset = 0x88)]
    pub btl_bgm_outro_no: u32,
    #[field(name = "mEqLength", kind = "f32[4]")]
    pub eq_length: t::Array<t::F32, 4>,
    #[field(name = "mpSndZoneRes", kind = "resource[3]")]
    pub mp_snd_zone_res: t::Array<t::ResPtr, 3>,
    #[field(name = "mAttributes", kind = "attribute[32]")]
    pub attributes: t::Array<SoundAreaAttributeS1, 32>,
    #[field(name = "mpAmbientRes", member_offset = 0x14c)]
    pub mp_ambient_res: t::ResPtr,
    #[field(name = "mpBgmSTQRes", member_offset = 0x150)]
    pub mp_bgm_stq_res: t::ResPtr,
    #[field(name = "mpCycleBgmSTQRes", member_offset = 0x154)]
    pub mp_cycle_bgm_stq_res: t::ResPtr,
    #[field(name = "mpBtlBgmSTQRes", member_offset = 0x158)]
    pub mp_btl_bgm_stq_res: t::ResPtr,
}
