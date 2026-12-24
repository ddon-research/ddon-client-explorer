//! rSoundBossBgm (`.sbb`): the music a boss enemy's battle plays, by enemy.
//!
//! `rSoundBossBgm::load` (`rSoundBossBgm.cpp`) reads the magic `SBB\0` (`NativeFileMagic`) and
//! `NativeVersion`, refusing another of either, then a `u32` count and that many
//! `cSoundBossBgm`, whose `load` (`rSoundBossBgm.h`) reads `mEnemyId` and `mBgmNo` (`u32`
//! each) and `mSrqrId` (`u64`). `rSoundBossBgm::save` writes them in that order.
//!
//! The writer computes the count. No value is a pointer, so the PC and PS4 layouts are the
//! same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, resource};
use crate::tbl2::types::List;
use binrw::binrw;

/// A boss music file: the magic, then the version that selects its layout.
#[resource(
    class = "rSoundBossBgm",
    ext = "sbb",
    magic = 0x0042_4253_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rSoundBossBgm")]
pub enum SoundBossBgm {
    /// `NativeVersion`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 1u32)]
    V1(BossBgms),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 1's members: the records, behind their count.
#[derive(FieldTable)]
#[field_table(record = "rSoundBossBgm")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BossBgms {
    /// `mpArrayData`: the records, `mArrayDataNum` of them, in the file's order.
    #[field(name = "mpArrayData", member_offset = 0x70, elements)]
    pub bgms: List<BossBgm>,
}

/// `rSoundBossBgm::cSoundBossBgm` as a file holds it.
#[derive(FieldTable)]
#[field_table(record = "rSoundBossBgm::cSoundBossBgm")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BossBgm {
    /// `mEnemyId`: the enemy whose battle plays the music.
    #[field(name = "mEnemyId", member_offset = 0x8)]
    pub enemy_id: u32,
    #[field(name = "mBgmNo", member_offset = 0xc)]
    pub bgm_no: u32,
    /// `mSrqrId`: the sound request the music is in.
    #[field(name = "mSrqrId", member_offset = 0x10)]
    pub srqr_id: u64,
}
