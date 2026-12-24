//! rkThinkData (`.pen`): an enemy's or NPC's think tables: up to 128 tables of rows, each row
//! the distance, angle and height windows it holds in, up to three condition functions and
//! the action it picks.
//!
//! `rkThinkData::save` (`rkThinkData.cpp`) writes, through an `MtDataWriter`: the magic
//! `pen\0` and `DATA_VERSION` 20 (`u32` each), `mArrayListNum` (`u32`), then per table its row
//! count (`nInfoNum`, `u32`), the size in bytes of its rows in memory (`nSizeBinary`, `u32`:
//! the count times `sizeof(kTHINKDATA)`, rounded up to a multiple of 16) and each row by
//! `kTHINKDATA::save`: `tbltype` (`u32`), `flg` and `userflg` (`u64`), `lengA`, `lengB`,
//! `angleA`, `angleB`, `heightA` and `heightB` (`f32`), `actionNo` and `thintblListIdx`
//! (`s32`), `functype`, `funcno`, `exevalue`, `exectype`, `execfuncno`, `value`, `functype2`,
//! `funcno2`, `value2`, `functype3`, `funcno3` and `value3` (`u32`), `bitOnce`, `bit` and
//! `freework` (`u64`), `fsys_param` (three `f32`s) and `fusr_param` (five). `rkThinkData::load`
//! and `kTHINKDATA::load` read the same values in the same order; the load allocates
//! `nSizeBinary` bytes for a table's rows, and reads none where it is zero.
//!
//! The writer computes the table count, each row count and each size. `kTHINKDATA` begins
//! with a pointer, so its size in memory is 160 bytes in the PC client and 168 in the PS4's,
//! and a PC file's `nSizeBinary` is its row count times 160; the PS4's sizes are not written
//! here.

use crate::core::model;
use crate::core::{FieldRows, FieldTable, FieldType, Ps4Route, ReadContext, Rest};
use crate::core::{at, position, refused, resource, stream_end};
use crate::tbl2::types::{Array, F32, List};
use crate::{Error, FieldRow, Layout};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use std::io::{Read, Seek, Write};

/// `sizeof(kTHINKDATA)` in the PC client: the pointer, `tbltype`, and the members from `flg`
/// on, which are 152 bytes.
const ROW_IN_MEMORY: u32 = 160;
/// A row's width in the file.
const ROW_IN_FILE: u64 = 156;
/// A table's row count, in a refusal.
const ROW_COUNT: &str = "nInfoNum";
/// A table's size in memory, in a refusal.
const BINARY_SIZE: &str = "nSizeBinary";

/// A think data file: the magic, then the version that selects its layout.
#[resource(
    class = "rkThinkData",
    ext = "pen",
    magic = 0x006e_6570_u32,
    ps4 = Ps4Route::Refused {
        what: "rkThinkData",
        why: "a table's size counts the rows as the PS4's memory holds them, which is not written here",
    },
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rkThinkData", magic = "Magic", version = "DATA_VERSION")]
pub enum ThinkData {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 20u32)]
    V20(ThinkTables),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 20's tables.
#[derive(FieldTable)]
#[field_table(record = "rkThinkData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ThinkTables {
    /// `mpArray`: the tables, `mArrayListNum` of them.
    #[field(name = "mArrayListNum", member_offset = 0x670, elements)]
    pub tables: List<ThinkTable>,
}

/// One think table: its rows, after their count and their size in memory.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
#[serde(transparent)]
pub struct ThinkTable(pub Vec<ThinkRow>);

/// `count` rows' size in memory as `rkThinkData::save` writes it, `None` past a `u32`.
fn binary_size(count: u32) -> Option<u32> {
    Some(count.checked_mul(ROW_IN_MEMORY)?.checked_add(15)? & !15)
}

/// Reads the row count, the size and the rows; a count past the end of the file and a size
/// that is not the count's are refused.
impl BinRead for ThinkTable {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, (): ()) -> BinResult<Self> {
        let start = position(reader)?;
        let count = u32::read_options(reader, endian, ())?;
        let size_at = position(reader)?;
        let size = u32::read_options(reader, endian, ())?;
        let here = position(reader)?;
        let room = stream_end(reader)?.saturating_sub(here);
        if u64::from(count).saturating_mul(ROW_IN_FILE) > room {
            let (what, at) = (ROW_COUNT, at(start));
            return Err(refused(start, Error::Truncated { what, at }));
        }
        let expected = binary_size(count).unwrap_or_default();
        if size != expected {
            return Err(refused(
                size_at,
                Error::Unexpected {
                    what: BINARY_SIZE,
                    at: at(size_at),
                    found: size.into(),
                    expected: expected.into(),
                },
            ));
        }
        (0..count)
            .map(|_| ThinkRow::read_options(reader, endian, ()))
            .collect::<BinResult<_>>()
            .map(Self)
    }
}

impl BinWrite for ThinkTable {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        let pos = position(writer)?;
        let overflow = |what| refused(pos, Error::Overflow { what });
        let count = u32::try_from(self.0.len()).map_err(|_| overflow(ROW_COUNT))?;
        let size = binary_size(count).ok_or_else(|| overflow(BINARY_SIZE))?;
        count.write_options(writer, endian, ())?;
        size.write_options(writer, endian, ())?;
        self.0
            .iter()
            .try_for_each(|row| row.write_options(writer, endian, ()))
    }
}

impl FieldTable for ThinkTable {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        let mut rows = FieldRows::new(layout, "rkThinkData table");
        rows.field::<u32>(ROW_COUNT, None, Some(0x470));
        rows.field::<u32>(BINARY_SIZE, None, None);
        rows.push("mpArray", "kTHINKDATA[nInfoNum]", None, Some(0x70));
        rows.elements::<ThinkRow>();
        rows.finish()
    }
}

impl FieldType for ThinkTable {
    fn kind(_: ReadContext) -> &'static str {
        "table"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

/// `kTHINKDATA`: one row of a think table, in `kTHINKDATA::save`'s order.
#[derive(FieldTable)]
#[field_table(record = "kTHINKDATA")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct ThinkRow {
    #[field(name = "tbltype", member_offset = 0x8)]
    pub tbltype: u32,
    #[field(name = "flg", member_offset = 0x10)]
    pub flg: u64,
    #[field(name = "userflg", member_offset = 0x18)]
    pub userflg: u64,
    #[field(name = "lengA", member_offset = 0x20)]
    pub leng_a: F32,
    #[field(name = "lengB", member_offset = 0x24)]
    pub leng_b: F32,
    #[field(name = "angleA", member_offset = 0x28)]
    pub angle_a: F32,
    #[field(name = "angleB", member_offset = 0x2c)]
    pub angle_b: F32,
    #[field(name = "heightA", member_offset = 0x30)]
    pub height_a: F32,
    #[field(name = "heightB", member_offset = 0x34)]
    pub height_b: F32,
    #[field(name = "actionNo", member_offset = 0x38)]
    pub action_no: i32,
    #[field(name = "thintblListIdx", member_offset = 0x3c)]
    pub thintbl_list_idx: i32,
    #[field(name = "functype", member_offset = 0x40)]
    pub functype: u32,
    #[field(name = "funcno", member_offset = 0x44)]
    pub funcno: u32,
    #[field(name = "exevalue", member_offset = 0x54)]
    pub exevalue: u32,
    #[field(name = "exectype", member_offset = 0x4c)]
    pub exectype: u32,
    #[field(name = "execfuncno", member_offset = 0x50)]
    pub execfuncno: u32,
    #[field(name = "value", member_offset = 0x48)]
    pub value: u32,
    #[field(name = "functype2", member_offset = 0x58)]
    pub functype2: u32,
    #[field(name = "funcno2", member_offset = 0x5c)]
    pub funcno2: u32,
    #[field(name = "value2", member_offset = 0x60)]
    pub value2: u32,
    #[field(name = "functype3", member_offset = 0x64)]
    pub functype3: u32,
    #[field(name = "funcno3", member_offset = 0x68)]
    pub funcno3: u32,
    #[field(name = "value3", member_offset = 0x6c)]
    pub value3: u32,
    #[field(name = "bitOnce", member_offset = 0x70)]
    pub bit_once: u64,
    #[field(name = "bit", member_offset = 0x78)]
    pub bit: u64,
    #[field(name = "freework", member_offset = 0x80)]
    pub freework: u64,
    #[field(name = "fsys_param", kind = "f32[3]", member_offset = 0x88)]
    pub fsys_param: Array<F32, 3>,
    #[field(name = "fusr_param", kind = "f32[5]", member_offset = 0x94)]
    pub fusr_param: Array<F32, 5>,
}
