//! rLanguageResIDConverter (`.lrc`): for a language, the resources that replace the base
//! language's, each a class and two path hashes.
//!
//! `rLanguageResIDConverter::load` (`rLanguageResIDConverter.cpp`) reads `stHeader`
//! (`rLanguageResIDConverter.h`: `version`, which it refuses unless it is 1, `num`, and the two
//! tables `topOfs` and `nodeNum` of 256 `u16`s each, 1032 bytes together), then the rest of the
//! file behind it: `stResList`s of `dtiId`, `hashBase` and `hashLng`, twelve bytes each, `num`
//! of them.
//!
//! The model keeps the two tables as the file holds them, and the writer computes `num` from
//! the resources. No value is a pointer, so the PC and PS4 layouts are the same bytes.

use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, count, resource};
use crate::tbl2::types::Array;
use binrw::binrw;

/// A converter file: the version that selects its layout.
#[resource(
    class = "rLanguageResIDConverter",
    ext = "lrc",
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rLanguageResIDConverter::stHeader")]
pub enum LanguageResIdConverter {
    /// The version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 1u32)]
    V1(Box<Converter>),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 1's members: the header's two tables around the resources' count, then the
/// resources.
#[derive(FieldTable)]
#[field_table(record = "rLanguageResIDConverter::stHeader")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Converter {
    #[field(name = "num", member_offset = 0x4)]
    #[br(temp)]
    #[bw(try_calc = count(resources.len(), "num"))]
    num: u32,
    /// `topOfs`, 256 slots.
    #[field(name = "topOfs", kind = "u16[256]", member_offset = 0x8)]
    pub top_ofs: Array<u16, 256>,
    /// `nodeNum`, 256 slots.
    #[field(name = "nodeNum", kind = "u16[256]", member_offset = 0x208)]
    pub node_num: Array<u16, 256>,
    /// `dat`: the resources, in the file's order.
    #[field(name = "dat", kind = "stResList[num]", member_offset = 0x408, elements)]
    #[br(count = num)]
    pub resources: Vec<ResList>,
}

/// `rLanguageResIDConverter::stResList`: one replaced resource.
#[derive(FieldTable)]
#[field_table(record = "rLanguageResIDConverter::stResList")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResList {
    /// `dtiId`: the resource's class.
    #[field(name = "dtiId", member_offset = 0x0)]
    pub dti_id: u32,
    /// `hashBase`: the hash of the base language's path.
    #[field(name = "hashBase", member_offset = 0x4)]
    pub hash_base: u32,
    /// `hashLng`: the hash of this language's path.
    #[field(name = "hashLng", member_offset = 0x8)]
    pub hash_lng: u32,
}
