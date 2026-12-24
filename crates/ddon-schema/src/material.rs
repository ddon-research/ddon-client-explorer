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
//! The tables follow one another, and the data after them is each material's state block
//! ([`StateBlock`]) and animation list ([`AnimationList`]), laid out as the files lay them: every
//! state block in the materials' order, each at the next 16-byte boundary, then every
//! animation list in the materials' order, each straight after the block before it and the bytes
//! its last `PARAM_LEGACY` runs past it. The file ends at the 16-byte boundary after a last
//! state block, straight after a last animation list; the bytes between are zeros. A state block of no bytes is placed where the
//! next would start and takes no room. The writer computes the tables' offsets and counts and
//! each material's `state_bufsize`, `state_num`, `animation_bufsize` and offsets from the
//! blocks, and a file whose offsets or sizes name another layout is refused. The PS4 layout is
//! the PC image widened by `crate::pc32`'s rMaterial rules (the records, each state block's
//! `nDraw::Material::STATE`s, 0xc bytes on the PC and 0x18 on the PS4, and each animation list's
//! `nDraw::Animation` records), and a PS4 file is read through the PC image it narrows to. In a
//! path the bytes after its NUL are the fill 0xCD, which the writer writes.

mod animation;
mod edit;
mod keys;
mod named;
mod region;
mod state;

pub use animation::{
    ANIMATION_BUFSIZE, ANIMATION_OFFSET, Animation, AnimationList, LAST_LEGACY, Param,
};
pub use edit::MaterialEditError;

pub use keys::{KeyFloat, KeyInt, KeyLegacy, KeyTexCoord, KeyVector, KeyWord, Keys, PARAM_KEYS};
pub use named::{
    BUFFER_PAST_THE_BLOCK, ClassName, EffectNames, MEMBER_PAST_THE_BUFFER, MaterialClass,
    NamedMaterial, TextureRef, Unnamed, UnnamedState,
};
pub use region::ANIMATION_LIST;
pub use state::{CONSTANTS, STATE_BUFSIZE, STATE_TYPE, State, StateBlock, StateKind, name_hash};

use crate::core::model;
use crate::core::{
    FieldTable, FieldType, Place, Placed, Ps4Route, ReadContext, Rest, Zeros, count, position,
    refused, resource,
};
use crate::pc32::material::CROSSING;
use crate::{Error, Text};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use region::MaterialRecord;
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
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
pub enum Material {
    /// `rMaterial::DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 34u32)]
    V34(#[brw(args_raw = ctx)] Materials),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 34's header after `version`, its tables and each material's blocks.
#[derive(FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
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
    /// The `MATERIAL_INFO` table, each material with its state block and animation list.
    #[field(skip, elements = "MaterialRecord")]
    #[br(parse_with = region::read, args(material_num, ctx, tables_end(texture_num, material_num)))]
    #[bw(write_with = region::write, args(ctx, tables_end(textures.len(), materials.len())))]
    pub materials: Vec<MaterialInfo>,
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
    /// `rpath`: the texture's path to its NUL. The bytes after the NUL are the fill 0xCD in all
    /// 194,760 paths of the client's 28,244 mrl files (14,122 loose, 14,122 archive entries):
    /// the writer writes it, and a path with another byte after its NUL is refused.
    Path {
        /// `rpath` to its NUL.
        path: Text,
    },
    /// `lutinfo`.
    Lut(LutInfo),
}

/// The byte `rpath` holds after its NUL.
const PATH_FILL: u8 = 0xcd;

impl FieldType for TextureData {
    fn kind(_: ReadContext) -> &'static str {
        "char[64]"
    }

    fn width(_: ReadContext) -> Option<usize> {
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
        let fill = length + 1;
        if let Some(index) = bytes[fill..].iter().position(|byte| *byte != PATH_FILL) {
            let at = pos + crate::wide(fill + index);
            return Err(refused(
                at,
                Error::Unexpected {
                    what: "TEXTURE_INFO::rpath's fill",
                    at: crate::core::at(at),
                    found: bytes[fill + index].into(),
                    expected: PATH_FILL.into(),
                },
            ));
        }
        Ok(Self::Path {
            path: Text::from(&bytes[..length]),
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
            Self::Path { path } if path.as_bytes().len() >= PATH => Some(texture_info(
                "TEXTURE_INFO::rpath",
                "the path and its NUL are past 64 bytes",
            )),
            _ => None,
        };
        if let Some(refusal) = refusal {
            return Err(refused(pos, refusal));
        }
        match self {
            Self::Path { path } => {
                path.write_options(writer, endian, ())?;
                let fill = vec![PATH_FILL; PATH - path.as_bytes().len() - 1];
                writer.write_all(&fill).map_err(binrw::Error::Io)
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

/// `rMaterial::MATERIAL_INFO` with the blocks its offsets point to, its bit fields apart; the
/// writer computes `state_bufsize`, `state_num`, `animation_bufsize` and the two offsets.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the one-bit fields of MATERIAL_INFO, as rMaterial.h declares them"
)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialInfo {
    /// The material's class, by DTI id.
    pub dti: u32,
    /// The hash of its name.
    pub name: u32,
    /// `bsstate`, an `SO_HANDLE`.
    pub bsstate: u32,
    /// `dsstate`, an `SO_HANDLE`.
    pub dsstate: u32,
    /// `rsstate`, an `SO_HANDLE`.
    pub rsstate: u32,
    /// `reserved1`, 1 bit.
    pub reserved1: bool,
    /// `id`, 16 bits.
    pub id: u16,
    /// `fog`, 1 bit.
    pub fog: bool,
    /// `tangent`, 1 bit.
    pub tangent: bool,
    /// `half_lambert`, 1 bit.
    pub half_lambert: bool,
    /// `stencil_ref`, 8 bits.
    pub stencil_ref: u8,
    /// `alphatest_ref`, 8 bits.
    pub alphatest_ref: u8,
    /// `polygon_offset`, 4 bits.
    pub polygon_offset: u8,
    /// `alphatest`, 1 bit.
    pub alphatest: bool,
    /// `alphatest_func`, 3 bits.
    pub alphatest_func: u8,
    /// `draw_pass`, 5 bits.
    pub draw_pass: u8,
    /// `layer_id`, 2 bits.
    pub layer_id: u8,
    /// `deferred_lighting`, 1 bit.
    pub deferred_lighting: bool,
    #[serde(with = "crate::float::array")]
    pub blend_factor: [f32; 4],
    /// `states`: the state block, its STATEs `state_num` and its size `state_bufsize`.
    pub states: StateBlock,
    /// `animation_list`: the animation list, its size `animation_bufsize`; `None` for a null
    /// pointer.
    pub animation: Option<AnimationList>,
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
