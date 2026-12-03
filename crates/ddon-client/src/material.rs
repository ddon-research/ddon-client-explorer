//! rMaterial (`.mrl`): a model's materials and the textures they sample.
//!
//! `rMaterial::load` (its types in `rMaterial.h`) reads the whole file as one block, `mpHeader`,
//! checks `version` (`DATA_VERSION`, 34) and turns its offsets into pointers; `loadEnd` builds
//! each material from its `MATERIAL_INFO`, its states and its animation list. The file is that
//! block:
//!
//! 1. `HEADER`: `magic` (`MRL\0`), `version`, `material_num`, `texture_num`, `shader_version`
//!    (the shader archive's version, which the load compares with its own) and the offsets of
//!    the texture and material tables; 0x1c bytes on the PC, whose 32-bit build has no
//!    `padding1`;
//! 2. `texture_num` `TEXTURE_INFO`s: `dti`, the `ptex` and `plut` pointers the load fills (zero
//!    in the file) and a union of `rpath[64]`, a texture's path, for a `dti` that is not zero
//!    and `LUT_INFO`, a lookup table's curve, for a `dti` of zero; 0x4c bytes on the PC;
//! 3. `material_num` `MATERIAL_INFO`s: `dti`, `name`, `state_bufsize`, the three state
//!    handles, two words of bit fields, `blend_factor`, `animation_bufsize` and the offsets of
//!    the material's states and animation list; 0x3c bytes on the PC;
//! 4. the data the materials' offsets point into: each material's state block (`state_num`
//!    `nDraw::Material::STATE`s and its constant buffers) and animation list.
//!
//! The tables follow one another, and the writer computes their offsets and counts. The data
//! after them is kept as bytes in the PC layout, each material's offsets into it relative to
//! its start, and the sizes and counts that describe it (`state_bufsize`, `state_num`,
//! `animation_bufsize`) as the file holds them. The PS4 layout is the PC image widened by
//! [`crate::pc32`]'s rMaterial rules (the records, each state block's
//! `nDraw::Material::STATE`s, 0xc bytes on the PC and 0x18 on the PS4, and each animation
//! list's `nDraw::Animation` records), and a PS4 file is read through the PC image it narrows
//! to. In a path the bytes after its NUL are the tool's fill and are kept.

mod named;
mod state;

pub use named::{
    BLOCK_PAST_THE_DATA, BUFFER_PAST_THE_BLOCK, ClassName, EffectNames, MEMBER_PAST_THE_BUFFER,
    MaterialClass, NamedMaterial, TextureRef, Unnamed, UnnamedState,
};
pub use state::{STATES_PAST_THE_DATA, State, StateKind, name_hash};

use crate::core::model;
use crate::core::{
    Bits, Ctx, FieldTable, FieldType, Place, Placed, Ps4Route, RelBounds, RelOffset, Rest, Zeros,
    bit_field, count, pack_bits, position, refused, resource,
};
use crate::pc32::material::CROSSING;
use crate::{Error, Text};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use std::io::{Read, Seek, Write};

/// `sizeof(HEADER)` in the PC layout: where the texture table starts.
const HEADER: u64 = 0x1c;
/// `sizeof(TEXTURE_INFO)` in the PC layout.
const TEXTURE_INFO: u64 = 0x4c;
/// `sizeof(MATERIAL_INFO)` in the PC layout.
const MATERIAL_INFO: u64 = 0x3c;
/// `rpath`'s and `LUT_INFO`'s size.
const PATH: usize = 64;

/// A material file: `magic`, then the version that selects its layout.
#[resource(
    class = "rMaterial",
    ext = "mrl",
    magic = 0x004c_524d_u32,
    ps4 = Ps4Route::ViaPc(&CROSSING),
    season2 = V34,
    region = V34.data
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
pub enum Material {
    /// `rMaterial::DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 34u32)]
    V34(#[brw(args_raw = ctx)] Materials),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 34's header after `version`, its tables and the data they point into.
#[derive(FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Materials {
    #[field(member_offset = 8)]
    #[br(temp)]
    #[bw(try_calc = count(materials.len(), "material_num"))]
    material_num: u32,
    #[field(member_offset = 0xc)]
    #[br(temp)]
    #[bw(try_calc = count(textures.len(), "texture_num"))]
    texture_num: u32,
    /// `shader_version`: the shader archive's version.
    #[field(member_offset = 0x10)]
    pub shader_version: u32,
    #[field(name = "textures", member_offset = 0x18)]
    #[br(temp)]
    #[bw(try_calc = offset32(HEADER, "textures"))]
    textures_at: u32,
    #[field(name = "materials", member_offset = 0x20)]
    #[br(temp)]
    #[bw(try_calc = offset32(tables_end(textures.len(), 0), "materials"))]
    materials_at: u32,
    #[field(skip)]
    #[br(temp, args_raw = Place { offset: textures_at.into(), at: 0x14, what: "textures" })]
    #[bw(calc = Placed)]
    textures_placed: Placed,
    /// The `TEXTURE_INFO` table.
    #[field(skip, elements)]
    #[br(count = texture_num)]
    pub textures: Vec<TextureInfo>,
    #[field(skip)]
    #[br(temp, args_raw = Place { offset: materials_at.into(), at: 0x18, what: "materials" })]
    #[bw(calc = Placed)]
    materials_placed: Placed,
    /// The `MATERIAL_INFO` table.
    #[field(skip, elements)]
    #[br(count = material_num, args { inner: bounds(ctx, tables_end(texture_num, material_num), None) })]
    #[bw(args_raw = bounds(ctx, tables_end(textures.len(), materials.len()), Some(data)))]
    pub materials: Vec<MaterialInfo>,
    /// The state blocks and animation lists the materials point into, from the end of the
    /// material table to the end of the file.
    #[field(skip)]
    pub data: Rest,
}

/// `rMaterial::TEXTURE_INFO`: a texture by its class and path, or a lookup table.
#[derive(FieldTable)]
#[field_table(record = "TEXTURE_INFO")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct TextureInfo {
    /// The texture's class, by DTI id; zero for a lookup table.
    #[field(member_offset = 0)]
    pub dti: u32,
    #[field(name = "ptex", kind = "u32", member_offset = 8)]
    #[br(temp)]
    #[bw(calc = Zeros)]
    ptex: Zeros<4>,
    #[field(name = "plut", kind = "u32", member_offset = 0x10)]
    #[br(temp)]
    #[bw(calc = Zeros)]
    plut: Zeros<4>,
    /// The union after the pointers, chosen by `dti`.
    #[field(
        name = "rpath",
        kind = "char[64]",
        member_offset = 0x18,
        elements = "LutInfo"
    )]
    #[br(args_raw = dti)]
    #[bw(args_raw = *dti)]
    pub data: TextureData,
}

/// `TEXTURE_INFO`'s union: `rpath` for a `dti` that is not zero, `lutinfo` for a `dti` of zero.
#[model]
#[derive(Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum TextureData {
    /// `rpath`: the texture's path.
    Path {
        /// `rpath` to its NUL.
        path: Text,
        /// The bytes of `rpath` after the NUL, as the file holds them.
        #[serde(with = "crate::bytes")]
        fill: Vec<u8>,
    },
    /// `lutinfo`.
    Lut(LutInfo),
}

impl FieldType for TextureData {
    fn kind(_: Ctx) -> &'static str {
        "char[64]"
    }

    fn width(_: Ctx) -> Option<usize> {
        Some(PATH)
    }
}

/// A refusal of `TEXTURE_INFO`'s `what`.
const fn texture_info(what: &'static str, why: &'static str) -> Error {
    Error::Invalid { what, why }
}

impl BinRead for TextureData {
    /// The record's `dti`.
    type Args<'a> = u32;

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, dti: u32) -> BinResult<Self> {
        if dti == 0 {
            return LutInfo::read_options(reader, endian, ()).map(Self::Lut);
        }
        let pos = position(reader)?;
        let bytes = <[u8; PATH]>::read_options(reader, endian, ())?;
        let length = bytes.iter().position(|byte| *byte == 0).ok_or_else(|| {
            refused(
                pos,
                texture_info("TEXTURE_INFO::rpath", "it has no NUL in its 64 bytes"),
            )
        })?;
        Ok(Self::Path {
            path: Text::from(&bytes[..length]),
            fill: bytes[length + 1..].to_vec(),
        })
    }
}

impl BinWrite for TextureData {
    /// The record's `dti`.
    type Args<'a> = u32;

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        dti: u32,
    ) -> BinResult<()> {
        let pos = position(writer)?;
        let refusal = match self {
            Self::Path { .. } if dti == 0 => Some(texture_info(
                "TEXTURE_INFO::dti",
                "a path's dti of 0 reads back as a lookup table",
            )),
            Self::Lut(_) if dti != 0 => Some(texture_info(
                "TEXTURE_INFO::dti",
                "a lookup table's dti that is not 0 reads back as a path",
            )),
            Self::Path { path, fill } if path.as_bytes().len() + 1 + fill.len() != PATH => {
                Some(texture_info(
                    "TEXTURE_INFO::rpath",
                    "the path, its NUL and the fill are not 64 bytes",
                ))
            }
            _ => None,
        };
        if let Some(refusal) = refusal {
            return Err(refused(pos, refusal));
        }
        match self {
            Self::Path { path, fill } => {
                path.write_options(writer, endian, ())?;
                writer.write_all(fill).map_err(binrw::Error::Io)
            }
            Self::Lut(lut) => lut.write_options(writer, endian, ()),
        }
    }
}

/// `rMaterial::LUT_INFO`.
#[derive(FieldTable)]
#[field_table(record = "LUT_INFO")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LutInfo {
    /// `type`.
    #[field(name = "type", member_offset = 0)]
    pub kind: u32,
    #[field(member_offset = 4)]
    pub format: u32,
    #[field(member_offset = 8)]
    pub width: u32,
    #[field(member_offset = 0xc)]
    pub height: u32,
    #[field(member_offset = 0x10)]
    #[serde(with = "crate::float")]
    pub min_value: f32,
    #[field(member_offset = 0x14)]
    #[serde(with = "crate::float")]
    pub max_value: f32,
    #[field(member_offset = 0x18)]
    #[serde(with = "crate::float")]
    pub param1: f32,
    #[field(member_offset = 0x1c)]
    #[serde(with = "crate::float")]
    pub param2: f32,
    #[field(kind = "u16[8]", member_offset = 0x20)]
    pub hermite_x: [u16; 8],
    #[field(kind = "u16[8]", member_offset = 0x30)]
    pub hermite_y: [u16; 8],
}

/// `rMaterial::MATERIAL_INFO`, its bit fields apart.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the one-bit fields of MATERIAL_INFO, as rMaterial.h declares them"
)]
#[derive(FieldTable)]
#[field_table(record = "MATERIAL_INFO")]
#[binrw]
#[brw(little, import_raw(data: RelBounds))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialInfo {
    /// The material's class, by DTI id.
    #[field(member_offset = 0)]
    pub dti: u32,
    /// The hash of its name.
    #[field(member_offset = 8)]
    pub name: u32,
    /// The size of its state block in [`Materials::data`], as the file holds it.
    #[field(member_offset = 0xc)]
    pub state_bufsize: u32,
    #[field(kind = "SO_HANDLE", member_offset = 0x10)]
    pub bsstate: u32,
    #[field(kind = "SO_HANDLE", member_offset = 0x14)]
    pub dsstate: u32,
    #[field(kind = "SO_HANDLE", member_offset = 0x18)]
    pub rsstate: u32,
    #[field(
        bits = "state_num:12, reserved1:1, id:16, fog:1, tangent:1, half_lambert:1",
        member_offset = 0x1c
    )]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "state_num", value: (*state_num).into(), width: 12 },
        Bits { name: "reserved1", value: (*reserved1).into(), width: 1 },
        Bits { name: "id", value: (*id).into(), width: 16 },
        Bits { name: "fog", value: (*fog).into(), width: 1 },
        Bits { name: "tangent", value: (*tangent).into(), width: 1 },
        Bits { name: "half_lambert", value: (*half_lambert).into(), width: 1 },
    ]))]
    first: u32,
    /// `state_num`, 12 bits: the STATEs of its state block, as the file holds it.
    #[field(skip)]
    #[br(calc = bit_field(first, 0, 12))]
    #[bw(ignore)]
    pub state_num: u16,
    /// `reserved1`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(first, 12, 1) != 0)]
    #[bw(ignore)]
    pub reserved1: bool,
    /// `id`, 16 bits.
    #[field(skip)]
    #[br(calc = bit_field(first, 13, 16))]
    #[bw(ignore)]
    pub id: u16,
    /// `fog`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(first, 29, 1) != 0)]
    #[bw(ignore)]
    pub fog: bool,
    /// `tangent`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(first, 30, 1) != 0)]
    #[bw(ignore)]
    pub tangent: bool,
    /// `half_lambert`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(first, 31, 1) != 0)]
    #[bw(ignore)]
    pub half_lambert: bool,
    #[field(
        bits = "stencil_ref:8, alphatest_ref:8, polygon_offset:4, alphatest:1, alphatest_func:3, \
                draw_pass:5, layer_id:2, deferred_lighting:1",
        member_offset = 0x20
    )]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "stencil_ref", value: (*stencil_ref).into(), width: 8 },
        Bits { name: "alphatest_ref", value: (*alphatest_ref).into(), width: 8 },
        Bits { name: "polygon_offset", value: (*polygon_offset).into(), width: 4 },
        Bits { name: "alphatest", value: (*alphatest).into(), width: 1 },
        Bits { name: "alphatest_func", value: (*alphatest_func).into(), width: 3 },
        Bits { name: "draw_pass", value: (*draw_pass).into(), width: 5 },
        Bits { name: "layer_id", value: (*layer_id).into(), width: 2 },
        Bits { name: "deferred_lighting", value: (*deferred_lighting).into(), width: 1 },
    ]))]
    second: u32,
    /// `stencil_ref`, 8 bits.
    #[field(skip)]
    #[br(calc = bit_field(second, 0, 8))]
    #[bw(ignore)]
    pub stencil_ref: u8,
    /// `alphatest_ref`, 8 bits.
    #[field(skip)]
    #[br(calc = bit_field(second, 8, 8))]
    #[bw(ignore)]
    pub alphatest_ref: u8,
    /// `polygon_offset`, 4 bits.
    #[field(skip)]
    #[br(calc = bit_field(second, 16, 4))]
    #[bw(ignore)]
    pub polygon_offset: u8,
    /// `alphatest`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(second, 20, 1) != 0)]
    #[bw(ignore)]
    pub alphatest: bool,
    /// `alphatest_func`, 3 bits.
    #[field(skip)]
    #[br(calc = bit_field(second, 21, 3))]
    #[bw(ignore)]
    pub alphatest_func: u8,
    /// `draw_pass`, 5 bits.
    #[field(skip)]
    #[br(calc = bit_field(second, 24, 5))]
    #[bw(ignore)]
    pub draw_pass: u8,
    /// `layer_id`, 2 bits.
    #[field(skip)]
    #[br(calc = bit_field(second, 29, 2))]
    #[bw(ignore)]
    pub layer_id: u8,
    /// `deferred_lighting`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(second, 31, 1) != 0)]
    #[bw(ignore)]
    pub deferred_lighting: bool,
    #[field(kind = "MtFloat4", member_offset = 0x24)]
    #[serde(with = "crate::float::array")]
    pub blend_factor: [f32; 4],
    /// The size of its animation list in [`Materials::data`], as the file holds it.
    #[field(member_offset = 0x34)]
    pub animation_bufsize: u32,
    /// `states`: the state block's offset in [`Materials::data`], `None` for a null pointer.
    #[field(member_offset = 0x38)]
    #[brw(args_raw = RelBounds { what: "states", ..data })]
    pub states: RelOffset,
    /// `animation_list`: the animation list's offset in [`Materials::data`], `None` for none.
    #[field(member_offset = 0x40)]
    #[brw(args_raw = RelBounds { what: "animation_list", ..data })]
    pub animation_list: RelOffset,
}

/// The end of the material table, where the data starts: the header, then `textures` and
/// `materials` records.
fn tables_end<T: TryInto<u64>>(textures: T, materials: T) -> u64 {
    let wide = |count: T| count.try_into().unwrap_or(u64::MAX);
    HEADER
        .saturating_add(wide(textures).saturating_mul(TEXTURE_INFO))
        .saturating_add(wide(materials).saturating_mul(MATERIAL_INFO))
}

/// `at` as the `u32` offset the header holds, refused as an overflow of `what`.
fn offset32(at: u64, what: &'static str) -> Result<u32, Error> {
    u32::try_from(at).map_err(|_| Error::Overflow { what })
}

/// Where the data the materials' offsets point into lies: from `start`, `data` long when it is
/// known (on write) or to the end of the file.
fn bounds(ctx: Ctx, start: u64, data: Option<&Rest>) -> RelBounds {
    let len = |data: &Rest| u64::try_from(data.0.len()).unwrap_or(u64::MAX);
    RelBounds::new(
        ctx,
        start,
        data.map(|data| start.saturating_add(len(data))),
        "the material data",
    )
}
