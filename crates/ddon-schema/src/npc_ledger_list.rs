//! rNpcLedgerList (`.nll`): the ledger of NPCs: each NPC's id, sex, name and class name ids,
//! job, finger, voice and unit type, and the institutions it serves (a shop, a quest board),
//! each with the flags that open it.
//!
//! `rNpcLedgerList::save` (`rNpcLedgerList.cpp`) writes, through an `MtDataWriter`: the magic
//! `nll\0` and the version 6 (`u32` each), the length of `mArray` (`u32`), then each
//! `rNpcLedgerList::cItem` by its `save`: `mNpcId` (`u32`), `mSex` (`u8`), `mNameId` and
//! `mClassNameId` (`u32`), `mJobId`, `mFinger`, `mVoiceType` and `mUnitType` (`u8`),
//! `mUnitTypeParam` (`u32`) and `mInstitutionList` by `nDDOIO::writeMtArray`
//! (`rNpcLedgerList.h`), a `u32` length and each `cItem::cInstitution` by its `save`:
//! `mInstitutionId` and `mInstitutionParam` (`u32`) and `mInstitutionOpenList`, a `u32`
//! length and each `cItem::cInstitutionOpenData`'s `mType` and `mFlagNo` (`u32`).
//! `rNpcLedgerList::load` and the three records' `load`s read the same values in the same
//! order.
//!
//! The writer computes each length from the records it holds. No value is a pointer, so the
//! PC and PS4 layouts are the same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, resource};
use crate::tbl2::types::List;
use binrw::binrw;

/// An NPC ledger file: the magic, then the version that selects its layout.
#[resource(
    class = "rNpcLedgerList",
    ext = "nll",
    magic = 0x006c_6c6e_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rNpcLedgerList", magic = "Magic", version = "Version")]
pub enum NpcLedgerList {
    /// The version the season 2 build loads.
    #[brw(magic = 6u32)]
    V6(Ledger),
    /// The version the season 1 build loads (`rNpcLedgerList::load`).
    #[field(skip)]
    #[builds(from = 01010004, to = 01020003)]
    #[brw(magic = 4u32)]
    V4(Ledger),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 6's NPCs.
#[derive(FieldTable)]
#[field_table(record = "rNpcLedgerList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Ledger {
    /// `mArray`: the NPCs, after their count.
    #[field(name = "mArray", member_offset = 0x70, elements)]
    pub items: List<Item>,
}

/// `rNpcLedgerList::cItem`: one NPC, in its `save`'s order.
#[derive(FieldTable)]
#[field_table(record = "rNpcLedgerList::cItem")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    #[field(name = "mNpcId", member_offset = 0x28)]
    pub npc_id: u32,
    #[field(name = "mSex", member_offset = 0x38)]
    pub sex: u8,
    #[field(name = "mNameId", member_offset = 0x30)]
    pub name_id: u32,
    #[field(name = "mClassNameId", member_offset = 0x2c)]
    pub class_name_id: u32,
    #[field(name = "mJobId", member_offset = 0x39)]
    pub job_id: u8,
    #[field(name = "mFinger", member_offset = 0x3a)]
    pub finger: u8,
    #[field(name = "mVoiceType", member_offset = 0x3b)]
    pub voice_type: u8,
    #[field(name = "mUnitType", member_offset = 0x3c)]
    pub unit_type: u8,
    #[field(name = "mUnitTypeParam", member_offset = 0x34)]
    pub unit_type_param: u32,
    /// `mInstitutionList`: the institutions the NPC serves, after their count.
    #[field(name = "mInstitutionList", member_offset = 0x8, elements)]
    pub institutions: List<Institution>,
}

/// `rNpcLedgerList::cItem::cInstitution`: one institution an NPC serves.
#[derive(FieldTable)]
#[field_table(record = "rNpcLedgerList::cItem::cInstitution")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Institution {
    #[field(name = "mInstitutionId", member_offset = 0x28)]
    pub institution_id: u32,
    #[field(name = "mInstitutionParam", member_offset = 0x2c)]
    pub institution_param: u32,
    /// `mInstitutionOpenList`: what opens the institution, after its count.
    #[field(name = "mInstitutionOpenList", member_offset = 0x8, elements)]
    pub open_list: List<InstitutionOpenData>,
}

/// `rNpcLedgerList::cItem::cInstitutionOpenData`: a flag that opens an institution.
#[derive(FieldTable)]
#[field_table(record = "rNpcLedgerList::cItem::cInstitutionOpenData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstitutionOpenData {
    #[field(name = "mType", member_offset = 0x8)]
    pub kind: u32,
    #[field(name = "mFlagNo", member_offset = 0xc)]
    pub flag_no: u32,
}
