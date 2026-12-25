//! rLayout (`.lot`): what a stage places and where, one set-info record each.
//!
//! `rLayout::load` (`rLayout.cpp`) reads, through an `MtDataReader`: the magic `lot\0` and the
//! version (`u32` each), then, at version 0x75 (117), `mSetInfoNeedNums` (22 `u32`s), a record
//! count (`u32`) and each `rLayout::SetInfo` by `SetInfo::load`: `mID` (`s32`), a kind
//! (`s32`) that `nLayout::getSetInfoDtiFromTable` (`nLayout.cpp`, the 27 classes of
//! `SetInfoDtiTable`) turns into a `cSetInfo` class, then that class's `load` ([`set_info`]).
//! A kind past the table's 27 classes has no layout, and the record is refused
//! ([`UNKNOWN_KIND`]).
//!
//! The writer computes the record count; `mSetInfoNeedNums` is kept as the file holds it. No
//! record holds a pointer, so the PC and PS4 layouts are the same bytes.

mod reserve;
mod season1;
pub mod set_info;

pub use reserve::Overrun;
pub use season1::{
    EnemyV82, InfoV82, NpcV82, OmBoardV82, OmBowlOfLifeV82, OmCtrlV82, OmDoorV82, OmElfSwV82,
    OmFallV82, OmGatherV82, OmHakuryuuV82, OmHealV82, OmLadderV82, OmLeverV82, OmNavV82,
    OmRangeV82, OmTextV82, OmTreasureBoxV82, OmV82, OmWallV82, OmWarpV82, SetInfoV82, SetInfosV82,
};

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, count, resource};
use crate::{Error, Layout};
use binrw::binrw;
use set_info::{
    Enemy, GeneralPoint, Npc, Om, OmBadStatus, OmBlock, OmBoard, OmBowlOfLife, OmBreakTarget,
    OmCtrl, OmDoor, OmElfSw, OmEx, OmFall, OmGather, OmHakuryuu, OmHeal, OmLadder, OmLever, OmNav,
    OmOldDoor, OmOneWay, OmRange, OmText, OmTreasureBox, OmWall, OmWarp,
};

/// `mSetInfoNeedNums`'s length.
pub const NEED_NUMS: usize = 22;

/// The number of classes in `nLayout::SetInfoDtiTable`: the kinds a record may name.
pub const KINDS: i32 = 27;

/// A kind past `SetInfoDtiTable`'s classes, which has no layout.
pub const UNKNOWN_KIND: Error = Error::Invalid {
    what: "the set-info kind",
    why: "it is not one of nLayout::SetInfoDtiTable's 27 classes",
};

/// A layout file: the magic, then the version that selects its layout.
#[resource(
    class = "rLayout",
    ext = "lot",
    magic = 0x0074_6f6c_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rLayout")]
pub enum StageLayout {
    /// The version the season 2 build loads.
    #[brw(magic = 117u32)]
    V117(SetInfos),
    /// The version the season 1 build loads (`rLayout::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 82u32)]
    V82(SetInfosV82),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl StageLayout {
    /// Projects any known layout version into the canonical [`SetInfo`] record list, returning
    /// `None` for [`Self::Unknown`].
    pub fn to_records(self) -> Option<Vec<SetInfo>> {
        match self {
            Self::V117(set_infos) => Some(set_infos.records),
            Self::V82(set_infos) => Some(
                set_infos
                    .records
                    .into_iter()
                    .map(SetInfoV82::to_v117)
                    .collect(),
            ),
            Self::Unknown { .. } => None,
        }
    }
}

/// Version 117's members: the reservation counts and the records.
#[derive(FieldTable)]
#[field_table(record = "rLayout")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct SetInfos {
    /// `mSetInfoNeedNums`: the records the load reserves per `SET_INFO_ALLOC` slot, kept as
    /// the file holds them; a file may hold records of a kind whose slot is 0.
    #[field(name = "mSetInfoNeedNums", kind = "u32[22]")]
    pub need_nums: [u32; NEED_NUMS],
    #[field(name = "count")]
    #[br(temp)]
    #[bw(try_calc = count(records.len(), "the record count"))]
    record_count: u32,
    #[field(name = "mpArray", kind = "SetInfo[count]", elements)]
    #[br(count = record_count)]
    pub records: Vec<SetInfo>,
}

/// `rLayout::SetInfo`: its id, then its class's kind and reads.
#[derive(FieldTable)]
#[field_table(record = "rLayout::SetInfo")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct SetInfo {
    #[field(name = "mID")]
    pub id: i32,
    /// The kind, read ahead to refuse one with no class before the class's reads.
    #[field(skip)]
    #[br(temp, restore_position, assert((0..KINDS).contains(&kind), UNKNOWN_KIND))]
    #[bw(ignore)]
    kind: i32,
    /// `mpInfo`: the class the kind names and its reads.
    #[field(record)]
    pub info: Info,
}

/// A record's class, each at its kind, the index of its class in
/// `nLayout::SetInfoDtiTable`.
#[derive(FieldTable)]
#[field_table(record = "rLayout::SetInfo", version = "kind")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum Info {
    #[brw(magic = 0i32)]
    Om(Om),
    #[brw(magic = 1i32)]
    Enemy(Enemy),
    #[brw(magic = 2i32)]
    Npc(Npc),
    #[brw(magic = 3i32)]
    GeneralPoint(GeneralPoint),
    #[brw(magic = 4i32)]
    OmGather(OmGather),
    #[brw(magic = 5i32)]
    OmLadder(OmLadder),
    #[brw(magic = 6i32)]
    OmWarp(OmWarp),
    #[brw(magic = 7i32)]
    OmTreasureBox(OmTreasureBox),
    #[brw(magic = 8i32)]
    OmBoard(OmBoard),
    #[brw(magic = 9i32)]
    OmCtrl(OmCtrl),
    #[brw(magic = 10i32)]
    OmElfSw(OmElfSw),
    #[brw(magic = 11i32)]
    OmFall(OmFall),
    #[brw(magic = 12i32)]
    OmLever(OmLever),
    #[brw(magic = 13i32)]
    OmRange(OmRange),
    #[brw(magic = 14i32)]
    OmText(OmText),
    #[brw(magic = 15i32)]
    OmWall(OmWall),
    #[brw(magic = 16i32)]
    OmHakuryuu(OmHakuryuu),
    #[brw(magic = 17i32)]
    OmDoor(OmDoor),
    #[brw(magic = 18i32)]
    OmBowlOfLife(OmBowlOfLife),
    #[brw(magic = 19i32)]
    OmNav(OmNav),
    #[brw(magic = 20i32)]
    OmHeal(OmHeal),
    #[brw(magic = 21i32)]
    OmBadStatus(OmBadStatus),
    #[brw(magic = 22i32)]
    OmBlock(OmBlock),
    #[brw(magic = 23i32)]
    OmEx(OmEx),
    #[brw(magic = 24i32)]
    OmOldDoor(OmOldDoor),
    #[brw(magic = 25i32)]
    OmOneWay(OmOneWay),
    #[brw(magic = 26i32)]
    OmBreakTarget(OmBreakTarget),
}

/// What the layout `bytes` in `layout` holds that its load would not take as written: each
/// slot whose records outnumber its reservation ([`SetInfos::reservation_overruns`]).
pub fn findings(bytes: &[u8], layout: Layout) -> Result<Vec<String>, Error> {
    use crate::core::Resource;
    Ok(match StageLayout::read(bytes, layout)? {
        StageLayout::V117(set_infos) => set_infos
            .reservation_overruns()
            .iter()
            .map(ToString::to_string)
            .collect(),
        StageLayout::V82(_) | StageLayout::Unknown { .. } => Vec::new(),
    })
}

/// The `cSetInfoOm` base of `$info`, a record of an object kind, as `$reference`.
macro_rules! om_of {
    ($info:expr, $($reference:tt)+) => {{
        use Info as I;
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
            I::OmBadStatus(kind) => $($reference)+ kind.om,
            I::OmBlock(kind) => $($reference)+ kind.om,
            I::OmEx(kind) => $($reference)+ kind.om,
            I::OmOldDoor(kind) => $($reference)+ kind.om,
            I::OmOneWay(kind) => $($reference)+ kind.om,
            I::OmBreakTarget(kind) => $($reference)+ kind.om,
            I::Enemy(_) | I::Npc(_) | I::GeneralPoint(_) => return None,
        })
    }};
}

impl Info {
    /// The `cSetInfoOm` base of a record of an object kind, `None` for another kind.
    pub fn om(&self) -> Option<&Om> {
        om_of!(self, &)
    }

    /// The `cSetInfoOm` base of a record of an object kind to change, `None` for another
    /// kind.
    pub fn om_mut(&mut self) -> Option<&mut Om> {
        om_of!(self, &mut)
    }
}
