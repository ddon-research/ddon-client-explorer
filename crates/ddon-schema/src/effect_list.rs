//! rEffectList (`.efl`): an effect's units and their parameters, 17,181 loose files on the PC
//! client.
//!
//! `rEffectList::load` (its types in `rEffectList.h`) reads the whole file, checks
//! `EFL_HEADER` (0x30 bytes: `Magic` `EFL\0`, `Version` 0x20120306, `ParamBuffSize`, `BaseFps`,
//! two words of bit fields, two reserved words and four offsets into the parameter buffer) and
//! copies `ParamBuffSize` bytes from byte 0x30 into `mpParamBuff`; `rEffectList::save` writes
//! the header and those bytes, nothing more, so a byte after them is refused here. `save`
//! writes zero to the header's fields the class does not keep (`EFLHeader0415`,
//! `EFLHeader1616`, `EFLHeader3218`, `EFLHeader321c`); the model keeps the file's, so the round
//! trip gives them back.
//!
//! The parameter buffer ([`Params`]) holds the index, the joint index and the records, each
//! at the offset the file gives it ([`index`] states the layout and what is typed). The PC
//! client loads its files in the PS4 layout, untranslated, so the two layouts are the same
//! bytes.

use crate::core::model;
use crate::core::{
    Bits, FieldTable, Ps4Route, Rest, bit_field, count, pack_bits, position, refused, resource,
};

pub mod index;
mod kinds;
pub mod life;
pub mod moves;
pub mod params;
pub mod particles;
pub mod records;

use binrw::{BinResult, binrw};
pub use index::{Heads, Index, Params, ParamsArgs, Placed, Record};
use std::io::SeekFrom;

/// Header bytes from `ParamBuffSize` (0x08) to `mpParamBuff` (0x30).
const PARAM_BUFF_SIZE_BACK: u64 = 0x28;

/// An effect list file: `Magic`, then the version that selects its layout.
#[resource(
    class = "rEffectList",
    ext = "efl",
    magic = 0x004c_4645_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "EFL_HEADER", magic = "Magic", version = "Version")]
pub enum EffectList {
    /// `EFL_HEADER::Version`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 0x2012_0306_u32)]
    V20120306(Header),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 0x20120306's header after `Version`, and its parameter buffer.
#[derive(FieldTable)]
#[field_table(record = "EFL_HEADER")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Header {
    #[field(name = "ParamBuffSize", member_offset = 8)]
    #[br(temp)]
    #[bw(calc = 0u32)]
    param_buff_size: u32,
    /// `BaseFps`.
    #[field(name = "BaseFps", member_offset = 0xc)]
    #[serde(with = "crate::float")]
    pub base_fps: f32,
    /// `ListNum`, the low 16 bits of the word at 0x10: the index's entries.
    #[field(name = "ListNum", kind = "u32 : 16", member_offset = 0x10)]
    #[br(temp)]
    #[bw(try_calc = count(params.index.len(), "ListNum"))]
    list_num: u16,
    /// `JointNum`, its high 16 bits: the joint index's words.
    #[field(name = "JointNum", kind = "u32 : 16", member_offset = 0x10)]
    #[br(temp)]
    #[bw(try_calc = count(params.joints.len(), "JointNum"))]
    joint_num: u16,
    #[field(
        bits = "UnitGeneratorType:4, UnitMoveType:4, JointShare:4, EFLHeader0415:4, EFLHeader1616:16",
        member_offset = 0x14
    )]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "UnitGeneratorType", value: (*unit_generator_type).into(), width: 4 },
        Bits { name: "UnitMoveType", value: (*unit_move_type).into(), width: 4 },
        Bits { name: "JointShare", value: (*joint_share).into(), width: 4 },
        Bits { name: "EFLHeader0415", value: (*header_0415).into(), width: 4 },
        Bits { name: "EFLHeader1616", value: (*header_1616).into(), width: 16 },
    ]))]
    units: u32,
    /// `UnitGeneratorType`, 4 bits.
    #[field(skip)]
    #[br(calc = bit_field(units, 0, 4))]
    #[bw(ignore)]
    pub unit_generator_type: u8,
    /// `UnitMoveType`, 4 bits.
    #[field(skip)]
    #[br(calc = bit_field(units, 4, 4))]
    #[bw(ignore)]
    pub unit_move_type: u8,
    /// `JointShare`, 4 bits.
    #[field(skip)]
    #[br(calc = bit_field(units, 8, 4))]
    #[bw(ignore)]
    pub joint_share: u8,
    /// `EFLHeader0415`, 4 bits.
    #[field(skip)]
    #[br(calc = bit_field(units, 12, 4))]
    #[bw(ignore)]
    pub header_0415: u8,
    /// `EFLHeader1616`, 16 bits.
    #[field(skip)]
    #[br(calc = bit_field(units, 16, 16))]
    #[bw(ignore)]
    pub header_1616: u16,
    /// `EFLHeader3218`.
    #[field(name = "EFLHeader3218", member_offset = 0x18)]
    pub header_3218: u32,
    /// `EFLHeader321c`.
    #[field(name = "EFLHeader321c", member_offset = 0x1c)]
    pub header_321c: u32,
    /// `UnitGeneratorParamOffset`, `UnitMoveParamOffset`, `UnitJointParamOffset` and
    /// `UnitParamOffset`: offsets into the parameter buffer.
    #[field(name = "UnitParamOffsets", kind = "u32[4]", member_offset = 0x20)]
    pub offsets: [u32; 4],
    /// `mpParamBuff`, `ParamBuffSize` bytes: the index, the joint index and the records.
    #[field(name = "mpParamBuff", kind = "u8[ParamBuffSize]")]
    #[br(args_raw = ParamsArgs { list_num, joint_num, buff_size: param_buff_size, heads: heads(unit_move_type, &offsets) })]
    #[bw(write_with = write_params_and_size, args(heads(*unit_move_type, offsets)))]
    pub params: Params,
}

/// Serializes `params` once, writes `mpParamBuff`, and patches `ParamBuffSize` in the header.
#[binrw::writer(writer)]
fn write_params_and_size(params: &Params, heads: Heads) -> BinResult<()> {
    let pos = position(writer)?;
    let size_pos = pos.saturating_sub(PARAM_BUFF_SIZE_BACK);
    let bytes = params
        .to_bytes(&heads)
        .map_err(|error| refused(size_pos, error))?;
    let size: u32 =
        count(bytes.len(), "ParamBuffSize").map_err(|error| refused(size_pos, error))?;
    writer.write_all(&bytes).map_err(binrw::Error::Io)?;
    let end = position(writer)?;
    writer
        .seek(SeekFrom::Start(size_pos))
        .map_err(binrw::Error::Io)?;
    writer
        .write_all(&size.to_le_bytes())
        .map_err(binrw::Error::Io)?;
    writer
        .seek(SeekFrom::Start(end))
        .map_err(binrw::Error::Io)?;
    Ok(())
}

/// The heads the buffer's offsets are checked with.
fn heads(unit_move_type: u8, offsets: &[u32; 4]) -> Heads {
    Heads {
        unit_move_type,
        offsets: *offsets,
    }
}
