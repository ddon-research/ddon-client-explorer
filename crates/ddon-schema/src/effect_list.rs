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
//! The parameter buffer is kept as its bytes, and the offsets as the header holds them: the
//! load copies it whole and walks none of it, so no load body states its layout. Its records
//! are some 75 `EFL_*` structs (`rEffectList.h`), chosen per unit by type codes and linked by
//! offsets that the effect's run-time code (`cEffect*`, `cParticle*`) follows; decoding them by
//! fields needs those readers. The PC client loads its files in the PS4 layout, untranslated,
//! so the two layouts are the same bytes.

use crate::core::{Bits, FieldTable, Ps4Route, Rest, bit_field, count, pack_bits, resource};
use binrw::binrw;
use serde::{Deserialize, Serialize};

/// An effect list file: `Magic`, then the version that selects its layout.
#[resource(
    class = "rEffectList",
    ext = "efl",
    magic = 0x004c_4645_u32,
    ps4 = Ps4Route::Same,
    season2 = V20120306
)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FieldTable)]
#[field_table(record = "EFL_HEADER", magic = "Magic", version = "Version")]
pub enum EffectList {
    /// `EFL_HEADER::Version`, the version the season 2 build loads.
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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Header {
    #[field(name = "ParamBuffSize", member_offset = 8)]
    #[br(temp)]
    #[bw(try_calc = count(params.len(), "ParamBuffSize"))]
    param_buff_size: u32,
    /// `BaseFps`.
    #[field(name = "BaseFps", member_offset = 0xc)]
    #[serde(with = "crate::float")]
    pub base_fps: f32,
    /// `ListNum`, the low 16 bits of the word at 0x10.
    #[field(name = "ListNum", kind = "u32 : 16", member_offset = 0x10)]
    pub list_num: u16,
    /// `JointNum`, its high 16 bits.
    #[field(name = "JointNum", kind = "u32 : 16", member_offset = 0x10)]
    pub joint_num: u16,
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
    /// `mpParamBuff`, `ParamBuffSize` bytes.
    #[field(name = "mpParamBuff", kind = "u8[ParamBuffSize]")]
    #[br(count = param_buff_size)]
    #[serde(with = "crate::bytes")]
    pub params: Vec<u8>,
}
