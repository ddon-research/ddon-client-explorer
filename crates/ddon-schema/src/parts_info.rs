//! rPlPartsInfo (`.psi`) and rEquipPartsInfo (`.epi`): lists of part numbers, one list per
//! body region or equipment slot.
//!
//! `rPlPartsInfo::load` (`rPlPartsInfo.h`) and `rEquipPartsInfo::load` read the whole file as
//! one block, check `magic` (`PSI\0`, `EPI\0`) and `version` (`DATA_VERSION`, 1), and turn the
//! header's `parts` offset into a pointer. `HEADER` is `magic`, `version`, `parts_num` and
//! `s16* parts`: on the PC a `u32` offset at 0xc, on the PS4 a pointer at 0x10 after four
//! bytes of padding. At `parts` lie `parts_num` `s16` starts, each counted in `s16`s from
//! `parts`, and each start begins a run of `s16` part numbers that the first negative value
//! ends (`rPlPartsInfo::setParts` stops there).
//!
//! The game has no `save`. The writer derives the counts, the offset and every start: the
//! lists follow the starts in order, each straight after the one before it, which is how every
//! file is laid out, and the reader refuses a file laid out otherwise.

use crate::core::model;
use crate::core::{
    Computed, FieldTable, Ps4Route, Ps4Zeros, ReadContext, Rest, Word, count, position, refused,
    resource,
};
use crate::{Error, Layout};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use std::io::{Read, Seek};

/// The table `rEquipPartsInfo::setEquipPartsDispFlag` reads its list from: entry `s` is the
/// list of cpEquip's armour slot `s` (`WEAR_BODY` 0, `WEAR_LEG` 1, `ARMOR_HELM` 2,
/// `ARMOR_BODY` 3, `ARMOR_ARM` 4, `ARMOR_LEG` 5, `ARMOR_ACCESSORY` 6).
pub const EQUIP_SLOT_LIST: [usize; 7] = [4, 5, 0, 1, 3, 2, 6];

/// A body-part list file: `magic`, then the version that selects its layout.
#[resource(
    class = "rPlPartsInfo",
    ext = "psi",
    magic = 0x0049_5350_u32,
    ps4 = Ps4Route::Direct,
)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq, FieldTable)]
#[field_table(record = "HEADER")]
pub enum PlPartsInfo {
    /// `rPlPartsInfo::DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 1u32)]
    V1(#[brw(args_raw = ctx)] PartsTable),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// An equipment-part list file: `magic`, then the version that selects its layout.
#[resource(
    class = "rEquipPartsInfo",
    ext = "epi",
    magic = 0x0049_5045_u32,
    ps4 = Ps4Route::Direct,
)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq, FieldTable)]
#[field_table(record = "HEADER")]
pub enum EquipPartsInfo {
    /// `rEquipPartsInfo::DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 1u32)]
    V1(#[brw(args_raw = ctx)] PartsTable),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl PlPartsInfo {
    /// The lists, `None` for a version with no layout.
    pub const fn table(&self) -> Option<&PartsTable> {
        match self {
            Self::V1(table) => Some(table),
            Self::Unknown { .. } => None,
        }
    }
}

impl EquipPartsInfo {
    /// The lists, `None` for a version with no layout.
    pub const fn table(&self) -> Option<&PartsTable> {
        match self {
            Self::V1(table) => Some(table),
            Self::Unknown { .. } => None,
        }
    }
}

/// Version 1's header after `version`, and the lists `parts` points to.
#[derive(FieldTable)]
#[field_table(record = "HEADER")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartsTable {
    #[field(member_offset = 8)]
    #[br(temp)]
    #[bw(try_calc = count(lists.len(), "parts_num"))]
    parts_num: u32,
    #[field(kind = "u32", member_offset = 0xc)]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Ps4Zeros, ctx))]
    padding: Computed<Ps4Zeros<4>>,
    /// `parts`: the starts' offset, straight after the header.
    #[field(member_offset = 0x10)]
    #[br(temp, args_raw = ctx, assert(parts.value.0 == header_size(ctx), misplaced(ctx, parts)))]
    #[bw(calc = Computed::new(Word(header_size(ctx)), ctx))]
    parts: Computed<Word>,
    /// The lists, in the order of their starts.
    #[field(skip)]
    #[br(parse_with = read_lists, args(parts_num))]
    #[bw(write_with = write_lists)]
    pub lists: Vec<PartList>,
}

/// One list: its part numbers and the negative value that ends it.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartList {
    /// The part numbers, each 0 or more.
    pub parts: Vec<i16>,
    /// The value that ends the list, below 0.
    pub end: i16,
}

impl PartsTable {
    /// List `index`'s part numbers, `None` past the lists.
    pub fn list(&self, index: usize) -> Option<&[i16]> {
        self.lists.get(index).map(|list| list.parts.as_slice())
    }
}

/// The header's size in `ctx`'s layout: where the starts lie.
fn header_size(ctx: ReadContext) -> u64 {
    match ctx.layout() {
        Layout::Pc => 0x10,
        Layout::Ps4 => 0x18,
    }
}

/// The refusal of a `parts` offset that is not the header's size.
fn misplaced(ctx: ReadContext, parts: Computed<Word>) -> Error {
    Error::Unexpected {
        what: "parts",
        at: match ctx.layout() {
            Layout::Pc => 0xc,
            Layout::Ps4 => 0x10,
        },
        found: parts.value.0,
        expected: header_size(ctx),
    }
}

/// The starts and the lists after them: each list must start where the one before it ended.
#[binrw::parser(reader, endian)]
fn read_lists(parts_num: u32) -> BinResult<Vec<PartList>> {
    let pos = position(reader)?;
    let count = usize::try_from(parts_num)
        .map_err(|_| refused(pos, Error::Overflow { what: "parts_num" }))?;
    let mut starts = Vec::with_capacity(count.min(0x1_0000));
    for _ in 0..count {
        starts.push(i16::read_options(reader, endian, ())?);
    }
    let mut next = parts_num;
    let mut lists = Vec::with_capacity(starts.len());
    for start in starts {
        let pos = position(reader)?;
        if i64::from(start) != i64::from(next) {
            return Err(refused(
                pos,
                Error::Invalid {
                    what: "parts",
                    why: "a list does not start where the one before it ends",
                },
            ));
        }
        let list = read_list(reader, endian)?;
        next = next.saturating_add(u32::try_from(list.parts.len() + 1).unwrap_or(u32::MAX));
        lists.push(list);
    }
    Ok(lists)
}

/// One run of part numbers, to the first negative value.
fn read_list<R: Read + Seek>(reader: &mut R, endian: Endian) -> BinResult<PartList> {
    let mut parts = Vec::new();
    loop {
        let value = i16::read_options(reader, endian, ())?;
        if value < 0 {
            return Ok(PartList { parts, end: value });
        }
        parts.push(value);
    }
}

/// The starts, derived from the lists' lengths, then the lists.
#[binrw::writer(writer, endian)]
fn write_lists(lists: &Vec<PartList>) -> BinResult<()> {
    let pos = position(writer)?;
    let overflow = || {
        refused(
            pos,
            Error::Overflow {
                what: "a list's start",
            },
        )
    };
    let mut next = i16::try_from(lists.len()).map_err(|_| overflow())?;
    for list in lists {
        next.write_options(writer, endian, ())?;
        let len = i16::try_from(list.parts.len() + 1).map_err(|_| overflow())?;
        next = next.checked_add(len).ok_or_else(overflow)?;
    }
    for (index, list) in lists.iter().enumerate() {
        let field = |field: &'static str, why: &str| Error::Field {
            record: format!("list {index}"),
            field,
            why: why.to_owned(),
        };
        if list.parts.iter().any(|part| *part < 0) {
            return Err(refused(
                pos,
                field("parts", "holds a value below 0, which ends a list"),
            ));
        }
        if list.end >= 0 {
            return Err(refused(
                pos,
                field("end", "is 0 or more, which does not end a list"),
            ));
        }
        list.parts.write_options(writer, endian, ())?;
        list.end.write_options(writer, endian, ())?;
    }
    Ok(())
}
