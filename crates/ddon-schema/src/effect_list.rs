//! rEffectList (`.efl`): an effect's units and their parameters, 17,181 loose files on the PC
//! client.
//!
//! `rEffectList::load` (`recompilation/src/XFramework/rEffectList.cpp:45`, its types in
//! `rEffectList.h` from DWARF) reads the whole file, checks `EFL_HEADER` (0x30 bytes: `Magic`
//! `EFL\0`, `Version` 0x20120306, `ParamBuffSize`, `BaseFps`, two words of bit fields, two
//! reserved words and four offsets into the parameter buffer) and copies `ParamBuffSize` bytes
//! from byte 0x30 into `mpParamBuff`; `rEffectList::save` (line 86) writes the header and those
//! bytes, nothing more, so a byte after them is refused here. `save` writes zero to the header's
//! fields the class does not keep (`EFLHeader0415`, `EFLHeader1616`, `EFLHeader3218`,
//! `EFLHeader321c`); the model keeps the file's, so the round trip gives them back.
//!
//! The parameter buffer is kept as its bytes, and the offsets as the header holds them: the
//! load copies it whole and walks none of it, so no load body states its layout. Its records
//! are some 75 `EFL_*` structs in DWARF (`rEffectList.h:584-659`), chosen per unit by type
//! codes and linked by offsets that the effect's run-time code (`cEffect*`, `cParticle*`)
//! follows; decoding them by fields needs those readers. The PC client loads its files in the
//! PS4 layout, untranslated (rEffectList is not among the classes the PC build translates),
//! so the two layouts are the same bytes.

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource};
use crate::stream::{Reader, Writer, u32_bit_field};
use crate::{Error, FieldRow, Layout, expect};
use serde::{Deserialize, Serialize};

/// `EFL_HEADER::Magic`, `EFL\0`.
pub const MAGIC: u32 = 0x004c_4645;
/// `EFL_HEADER::Version`.
pub const VERSION: u32 = 0x2012_0306;
/// `sizeof(EFL_HEADER)`.
const HEADER_SIZE: usize = 0x30;

/// An effect list: its header's own fields and its parameter buffer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectList {
    /// `BaseFps`.
    #[serde(with = "crate::float")]
    pub base_fps: f32,
    /// `ListNum`, 16 bits.
    pub list_num: u16,
    /// `JointNum`, 16 bits.
    pub joint_num: u16,
    /// `UnitGeneratorType`, 4 bits.
    pub unit_generator_type: u8,
    /// `UnitMoveType`, 4 bits.
    pub unit_move_type: u8,
    /// `JointShare`, 4 bits.
    pub joint_share: u8,
    /// `EFLHeader0415`, 4 bits.
    pub header_0415: u8,
    /// `EFLHeader1616`, 16 bits.
    pub header_1616: u16,
    /// `EFLHeader3218`.
    pub header_3218: u32,
    /// `EFLHeader321c`.
    pub header_321c: u32,
    /// `UnitGeneratorParamOffset`, `UnitMoveParamOffset`, `UnitJointParamOffset` and
    /// `UnitParamOffset`: offsets into the parameter buffer.
    pub offsets: [u32; 4],
    /// `mpParamBuff`, `ParamBuffSize` bytes.
    #[serde(with = "crate::bytes")]
    pub params: Vec<u8>,
}

/// The word at 0x14: (name, first bit, bits).
const UNIT_BITS: [(&str, u32, u32); 5] = [
    ("UnitGeneratorType", 0, 4),
    ("UnitMoveType", 4, 4),
    ("JointShare", 8, 4),
    ("EFLHeader0415", 12, 4),
    ("EFLHeader1616", 16, 16),
];

impl EffectList {
    /// Reads a `.efl` file; both layouts are the same bytes.
    fn read_file(bytes: &[u8], _layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("Magic")?;
        expect("Magic", 0, magic.into(), MAGIC.into())?;
        let version = reader.u32("Version")?;
        expect("Version", 4, version.into(), VERSION.into())?;
        let size = reader.u32("ParamBuffSize")?;
        let base_fps = reader.f32("BaseFps")?;
        let list_num = reader.u16("ListNum")?;
        let joint_num = reader.u16("JointNum")?;
        let units = reader.u32("UnitGeneratorType")?;
        let field = |index: usize| {
            let (_, shift, bits) = UNIT_BITS[index];
            (units >> shift) & ((1 << bits) - 1)
        };
        let header_3218 = reader.u32("EFLHeader3218")?;
        let header_321c = reader.u32("EFLHeader321c")?;
        let mut offsets = [0; 4];
        for offset in &mut offsets {
            *offset = reader.u32("a unit parameter offset")?;
        }
        let size = usize::try_from(size).map_err(|_| Error::Overflow {
            what: "ParamBuffSize",
        })?;
        let params = reader.take(size, "the parameter buffer")?.to_vec();
        reader.finish()?;
        Ok(Self {
            base_fps,
            list_num,
            joint_num,
            unit_generator_type: low_byte(field(0)),
            unit_move_type: low_byte(field(1)),
            joint_share: low_byte(field(2)),
            header_0415: low_byte(field(3)),
            header_1616: u16::try_from(field(4)).unwrap_or(u16::MAX),
            header_3218,
            header_321c,
            offsets,
            params,
        })
    }

    /// Writes the file; both layouts are the same bytes.
    fn write_file(&self, _layout: Layout) -> Result<Vec<u8>, Error> {
        let values = [
            u32::from(self.unit_generator_type),
            u32::from(self.unit_move_type),
            u32::from(self.joint_share),
            u32::from(self.header_0415),
            u32::from(self.header_1616),
        ];
        let mut units = 0;
        for ((name, shift, bits), value) in UNIT_BITS.into_iter().zip(values) {
            if value >> bits != 0 {
                return Err(Error::Overflow { what: name });
            }
            units |= value << shift;
        }
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u32(VERSION);
        writer.u32(Writer::len32(self.params.len(), "ParamBuffSize")?);
        writer.f32(self.base_fps);
        writer.u16(self.list_num);
        writer.u16(self.joint_num);
        writer.u32(units);
        writer.u32(self.header_3218);
        writer.u32(self.header_321c);
        for offset in self.offsets {
            writer.u32(offset);
        }
        writer.bytes.extend_from_slice(&self.params);
        Ok(writer.bytes)
    }

    /// The field table of `EFL_HEADER` and the buffer.
    fn fields(_layout: Layout) -> Vec<FieldRow> {
        let row = |name, kind, offset, width| FieldRow {
            record: "EFL_HEADER",
            name,
            kind,
            offset: Some(offset),
            width: Some(width),
            member_offset: Some(offset),
        };
        let mut rows = vec![
            row("Magic", "u32", 0, 4),
            row("Version", "u32", 4, 4),
            row("ParamBuffSize", "u32", 8, 4),
            row("BaseFps", "f32", 0xc, 4),
            row("ListNum", "u32 : 16", 0x10, 4),
            row("JointNum", "u32 : 16", 0x10, 4),
        ];
        rows.extend(UNIT_BITS.map(|(name, _, width)| row(name, u32_bit_field(width), 0x14, 4)));
        rows.push(row("EFLHeader3218", "u32", 0x18, 4));
        rows.push(row("EFLHeader321c", "u32", 0x1c, 4));
        let offsets = [
            "UnitGeneratorParamOffset",
            "UnitMoveParamOffset",
            "UnitJointParamOffset",
            "UnitParamOffset",
        ];
        for (at, name) in offsets.into_iter().enumerate() {
            rows.push(row(name, "u32", 0x20 + 4 * at, 4));
        }
        rows.push(FieldRow {
            record: "rEffectList",
            name: "mpParamBuff",
            kind: "u8[ParamBuffSize]",
            offset: Some(HEADER_SIZE),
            width: None,
            member_offset: None,
        });
        rows
    }
}

/// The low byte of a value already masked to at most eight bits.
fn low_byte(value: u32) -> u8 {
    value.to_le_bytes()[0]
}

#[cfg(test)]
mod tests;

impl Resource for EffectList {
    const CLASS: &'static str = "rEffectList";
    const EXTENSION: &'static str = "efl";
    const PS4: Ps4Route = Ps4Route::Same;
    const SEASON2_VERSION: Option<u32> = Some(VERSION);

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }
}

impl FieldTable for EffectList {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}
