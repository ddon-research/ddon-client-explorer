//! rSoundHitInfo (`.shi`): the sounds a weapon's hits make: one record per kind of hit, each
//! naming the sound for every material the hit can land on.
//!
//! `rSoundHitInfo::save` (`rSoundHitInfo.cpp`) writes, through an `MtDataWriter`:
//! `NativeFileMagic` (`SHI\0`) and `NativeVersion` 5 (`u32` each), `mArrayDataNum` (`u32`),
//! then each `rSoundHitInfo::cSoundHitInfo` by its `save`: `mBody`, `mBone`, `mIron`,
//! `mStone`, `mWood`, `mWater`, `mSmoke`, `mAalche`, `mIce`, `mWeek1`, `mWeek2` and `mEtc00`
//! to `mEtc06`, an `s32` each. `rSoundHitInfo::load` and `cSoundHitInfo::load` read the same
//! values in the same order.
//!
//! The writer computes the record count from the records it holds. No value is a pointer, so
//! the PC and PS4 layouts are the same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, resource};
use crate::tbl2::types::List;
use binrw::binrw;

/// A hit sound file: the magic, then the version that selects its layout.
#[resource(
    class = "rSoundHitInfo",
    ext = "shi",
    magic = 0x0049_4853_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(
    record = "rSoundHitInfo",
    magic = "NativeFileMagic",
    version = "mVersion"
)]
pub enum SoundHitInfo {
    /// `NativeVersion`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 5u32)]
    V5(HitInfos),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 5's records.
#[derive(FieldTable)]
#[field_table(record = "rSoundHitInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct HitInfos {
    /// `mpArrayData`: the records, `mArrayDataNum` of them. `rSoundHitInfo::getHitInfo`
    /// picks one by the attack's type, level and reaction.
    #[field(name = "mArrayDataNum", member_offset = 0x78, elements)]
    pub hits: List<HitInfo>,
}

/// `rSoundHitInfo::cSoundHitInfo`: one kind of hit's sound on each material.
#[derive(FieldTable)]
#[field_table(record = "rSoundHitInfo::cSoundHitInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HitInfo {
    #[field(name = "mBody", member_offset = 0x8)]
    pub body: i32,
    #[field(name = "mBone", member_offset = 0xc)]
    pub bone: i32,
    #[field(name = "mIron", member_offset = 0x10)]
    pub iron: i32,
    #[field(name = "mStone", member_offset = 0x14)]
    pub stone: i32,
    #[field(name = "mWood", member_offset = 0x18)]
    pub wood: i32,
    #[field(name = "mWater", member_offset = 0x1c)]
    pub water: i32,
    #[field(name = "mSmoke", member_offset = 0x20)]
    pub smoke: i32,
    #[field(name = "mAalche", member_offset = 0x24)]
    pub aalche: i32,
    #[field(name = "mIce", member_offset = 0x28)]
    pub ice: i32,
    #[field(name = "mWeek1", member_offset = 0x2c)]
    pub week1: i32,
    #[field(name = "mWeek2", member_offset = 0x30)]
    pub week2: i32,
    #[field(name = "mEtc00", member_offset = 0x34)]
    pub etc00: i32,
    #[field(name = "mEtc01", member_offset = 0x38)]
    pub etc01: i32,
    #[field(name = "mEtc02", member_offset = 0x3c)]
    pub etc02: i32,
    #[field(name = "mEtc03", member_offset = 0x40)]
    pub etc03: i32,
    #[field(name = "mEtc04", member_offset = 0x44)]
    pub etc04: i32,
    #[field(name = "mEtc05", member_offset = 0x48)]
    pub etc05: i32,
    #[field(name = "mEtc06", member_offset = 0x4c)]
    pub etc06: i32,
}
