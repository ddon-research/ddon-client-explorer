//! The objects `rShader2::load` maps no pointer of past `nDraw::OBJECT`: a texture, a sampler,
//! a comparison sampler and a rasterizer state, read field by field in the PC and PS4 layouts.
//!
//! Each holds, after its `nDraw::OBJECT`, its desc, then the object's annotations: an array of
//! `nDraw::VARIABLE`s, each followed in turn by its own annotations and initial values
//! (`rShader2::mapVariables`), which the object's `annotations` points at.
//!
//! - A **sampler** (`OT_SAMPLER`) and a **comparison sampler** (`OT_SAMPLERCMP`) hold
//!   `nDraw::SAMPLER_DESC` (`nDrawSamplerState.h`): a word of `filter:8`, `address_u:3`,
//!   `address_v:3`, `address_w:3`, `max_aniso:5` and `cmp_func:4`, then `lod_bias`, `lod_min`,
//!   `lod_max` and `border_color[4]`, 32 bytes. The PS4 layout's desc adds `padding1` after
//!   `lod_bias` and `padding2` and `padding3` before `border_color`.
//! - A **rasterizer state** (`OT_RASTERIZER`) holds `nDraw::RASTERIZER_DESC`
//!   (`nDrawRasterizerState.h`): a word of `fill_mode:3`, `cull_mode:3`, `front_counter:1`,
//!   `dclip_enable:1`, `scissor_enable:1`, `msaa_enable:1` and `aline_enable:1`, then `dbias`,
//!   `dbias_clamp` and `dbias_slope`, 16 bytes.
//! - A **texture** (`OT_TEXTURE`) holds a word whose low 4 bits are its `nDraw::TEXTURE_TYPE`
//!   (`nDrawTexture.h`), then four 32-bit floats, 20 bytes.
//!
//! An object of these kinds whose bytes do not read this way (including non-zero PS4 padding) is
//! kept as bytes.

use super::function::FunctionObject;
use super::pool::Builder;
use super::records::{Out, Place, Variable};
use super::structure::Structure;
use super::technique::Technique;
use super::{
    FUNCTION, RASTERIZER, SAMPLER, SAMPLERCMP, STRUCT, TECHNIQUE, TEXTURE, position, seek,
};
use crate::Layout;
use crate::core::{Bits, bit_field, model, pack_bits, refused};
use binrw::{BinRead, BinResult, BinWrite, binrw};
use std::io::{Read, Seek, Write};

/// `nDraw::SAMPLER_DESC`'s size in the PC layout.
pub const SAMPLER_DESC_SIZE: u64 = 32;
/// `nDraw::RASTERIZER_DESC`'s size.
pub const RASTERIZER_DESC_SIZE: u64 = 16;
/// A texture's desc's size in the PC layout.
pub const TEXTURE_DESC_SIZE: u64 = 20;

/// A sampler or a comparison sampler: `nDraw::SAMPLER_DESC` and the object's annotations.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Sampler {
    /// `filter`, 8 bits.
    pub filter: u8,
    /// `address_u`, 3 bits.
    pub address_u: u8,
    /// `address_v`, 3 bits.
    pub address_v: u8,
    /// `address_w`, 3 bits.
    pub address_w: u8,
    /// `max_aniso`, 5 bits.
    pub max_aniso: u8,
    /// `cmp_func`, 4 bits: an `nDraw::COMPARISON_FUNC`.
    pub cmp_func: u8,
    /// The word's top 6 bits, which no field takes.
    pub reserved: u8,
    pub lod_bias: f32,
    pub lod_min: f32,
    pub lod_max: f32,
    pub border_color: [f32; 4],
    pub annotations: Vec<Variable>,
}

/// `nDraw::FILL_MODE` (`nDrawRasterizerState.h`): `0` is `Solid` and `1`/`2` follow D3D9 ordering
/// (`Point`, `Wireframe`), while `nDraw::CULL_MODE` uses `None` (`0`) and `Back` (`2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub enum FillMode {
    Solid,
    Point,
    Wireframe,
    /// A value the enumeration does not name.
    Other(u8),
}

impl FillMode {
    /// The fill mode of desc value `value`.
    #[must_use]
    pub const fn of(value: u8) -> Self {
        match value {
            0 => Self::Solid,
            1 => Self::Point,
            2 => Self::Wireframe,
            other => Self::Other(other),
        }
    }
}

impl std::fmt::Display for FillMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Solid => f.write_str("Solid"),
            Self::Point => f.write_str("Point"),
            Self::Wireframe => f.write_str("Wireframe"),
            Self::Other(other) => write!(f, "Other({other})"),
        }
    }
}

/// `nDraw::CULL_MODE` (`nDrawRasterizerState.h`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub enum CullMode {
    /// `0`: no face culling (double-sided).
    None,
    /// `1`: cull front-facing triangles.
    Front,
    /// `2`: cull back-facing triangles.
    Back,
    /// A value the enumeration does not name.
    Other(u8),
}

impl CullMode {
    /// The cull mode of desc value `value`.
    #[must_use]
    pub const fn of(value: u8) -> Self {
        match value {
            0 => Self::None,
            1 => Self::Front,
            2 => Self::Back,
            other => Self::Other(other),
        }
    }
}

impl std::fmt::Display for CullMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::Front => f.write_str("Front"),
            Self::Back => f.write_str("Back"),
            Self::Other(other) => write!(f, "Other({other})"),
        }
    }
}

/// A rasterizer state: `nDraw::RASTERIZER_DESC` and the object's annotations.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Rasterizer {
    /// `fill_mode`, 3 bits.
    pub fill_mode: u8,
    /// `cull_mode`, 3 bits.
    pub cull_mode: u8,
    /// `front_counter`, `dclip_enable`, `scissor_enable`, `msaa_enable` and `aline_enable`, a
    /// bit each from bit 6, in that order.
    pub switches: RasterizerSwitches,
    /// The word's top 21 bits, which no field takes.
    pub reserved: u32,
    pub dbias: i32,
    pub dbias_clamp: f32,
    pub dbias_slope: f32,
    pub annotations: Vec<Variable>,
}

impl Rasterizer {
    /// Decoded fill mode ([`FillMode`]).
    #[must_use]
    pub const fn fill(&self) -> FillMode {
        FillMode::of(self.fill_mode)
    }

    /// Decoded cull mode ([`CullMode`]).
    #[must_use]
    pub const fn cull(&self) -> CullMode {
        CullMode::of(self.cull_mode)
    }

    /// Whether this rasterizer state disables face culling ([`CullMode::None`]).
    #[must_use]
    pub const fn is_double_sided(&self) -> bool {
        matches!(self.cull(), CullMode::None)
    }
}

/// A rasterizer state's switches, a bit each.
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each bool is one bit of the desc's word"
)]
pub struct RasterizerSwitches {
    pub front_counter: bool,
    pub dclip_enable: bool,
    pub scissor_enable: bool,
    pub msaa_enable: bool,
    pub aline_enable: bool,
}

/// A texture: its type, the rest of its word, its four floats and the object's annotations.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Texture {
    /// The word's low 4 bits: an `nDraw::TEXTURE_TYPE` (`TT_2D` 2, `TT_CUBE` 6…).
    pub ttype: u8,
    /// The word's top 28 bits, as read.
    pub bits: u32,
    /// The four floats after the word, as read.
    pub values: [f32; 4],
    pub annotations: Vec<Variable>,
}

/// `nDraw::SAMPLER_DESC` as the PC layout holds it.
#[binrw]
#[brw(little)]
struct SamplerRecord {
    bits: u32,
    lod_bias: f32,
    lod_min: f32,
    lod_max: f32,
    border_color: [f32; 4],
}

/// `nDraw::SAMPLER_DESC` as the PS4 layout holds it (`0x38` bytes).
#[binrw]
#[brw(little)]
struct SamplerPs4Record {
    bits: u32,
    lod_bias: f32,
    pad1: u32,
    lod_min: f32,
    lod_max: f32,
    align_pad: u32,
    pad2: u64,
    pad3: u64,
    border_color: [f32; 4],
}

/// `nDraw::RASTERIZER_DESC` as the file holds it.
#[binrw]
#[brw(little)]
struct RasterizerRecord {
    bits: u32,
    dbias: i32,
    dbias_clamp: f32,
    dbias_slope: f32,
}

/// A texture's desc as the PC layout holds it.
#[binrw]
#[brw(little)]
struct TextureRecord {
    bits: u32,
    values: [f32; 4],
}

/// A texture's desc as the PS4 layout holds it (`0x18` bytes, 4-byte trailing pad).
#[binrw]
#[brw(little)]
struct TexturePs4Record {
    bits: u32,
    values: [f32; 4],
    tail_pad: u32,
}

/// The flat body of an object, its annotations not yet read.
enum Desc {
    Texture(Texture),
    Sampler(Sampler),
    Rasterizer(Rasterizer),
}

/// An object's annotations as its `nDraw::OBJECT` gives them.
#[derive(Clone, Copy)]
pub(super) struct Annotations {
    pub(super) num: u16,
    pub(super) pointer: u64,
}

impl Annotations {
    /// The object's annotations at the reader's position, refused where the pointer does not
    /// match.
    pub(super) fn read<R: Read + Seek>(
        self,
        reader: &mut R,
        place: Place<'_, '_>,
    ) -> BinResult<Vec<Variable>> {
        let here = position(reader)?;
        let count = usize::from(self.num);
        let expected = if count == 0 { 0 } else { here };
        super::expect_at("an object's annotations", here, self.pointer, expected)?;
        Variable::read_list(reader, place, count)
    }
}

/// The body of a `kind` object read field by field from the reader's position to `end`, or
/// `None` where its kind is not flat or its bytes do not read so (including non-zero PS4 padding);
/// the reader is then where it was.
pub(super) fn read_flat<R: Read + Seek>(
    reader: &mut R,
    kind: u8,
    annotations: Annotations,
    end: u64,
    place: Place<'_, '_>,
) -> BinResult<Option<super::ObjectBody>> {
    if !matches!(
        kind,
        FUNCTION | TEXTURE | SAMPLER | SAMPLERCMP | RASTERIZER | STRUCT | TECHNIQUE
    ) {
        return Ok(None);
    }
    let start = position(reader)?;
    let read = read_body(reader, kind, annotations, place);
    match read {
        Ok(body) if position(reader)? == end => Ok(Some(body)),
        _ => {
            seek(reader, start)?;
            Ok(None)
        }
    }
}

fn read_body<R: Read + Seek>(
    reader: &mut R,
    kind: u8,
    annotations: Annotations,
    place: Place<'_, '_>,
) -> BinResult<super::ObjectBody> {
    match kind {
        STRUCT => {
            return Ok(super::ObjectBody::Structure(Structure::read(
                reader,
                annotations,
                place,
            )?));
        }
        TECHNIQUE => {
            return Ok(super::ObjectBody::Technique(Technique::read(
                reader,
                annotations,
                place,
            )?));
        }
        FUNCTION => {
            return Ok(super::ObjectBody::Function(Box::new(FunctionObject::read(
                reader,
                annotations,
                place,
            )?)));
        }
        _ => {}
    }
    let desc = read_desc(reader, kind, place.ctx.layout())?;
    let list = annotations.read(reader, place)?;
    Ok(match desc {
        Desc::Texture(mut texture) => {
            texture.annotations = list;
            super::ObjectBody::Texture(texture)
        }
        Desc::Rasterizer(mut rasterizer) => {
            rasterizer.annotations = list;
            super::ObjectBody::Rasterizer(rasterizer)
        }
        Desc::Sampler(mut sampler) => {
            sampler.annotations = list;
            if kind == SAMPLERCMP {
                super::ObjectBody::SamplerCmp(sampler)
            } else {
                super::ObjectBody::Sampler(sampler)
            }
        }
    })
}

/// The desc of a `kind` object at the reader's position.
fn read_desc<R: Read + Seek>(reader: &mut R, kind: u8, layout: Layout) -> BinResult<Desc> {
    let check_pad = |at: u64, what: &'static str, found: u64| -> BinResult<()> {
        super::expect_at(what, at, found, 0)
    };
    Ok(match kind {
        TEXTURE => {
            let here = position(reader)?;
            let record = match layout {
                Layout::Pc => TextureRecord::read(reader)?,
                Layout::Ps4 => {
                    let ps4 = TexturePs4Record::read(reader)?;
                    check_pad(
                        here + 20,
                        "a PS4 texture's tail padding",
                        ps4.tail_pad.into(),
                    )?;
                    TextureRecord {
                        bits: ps4.bits,
                        values: ps4.values,
                    }
                }
            };
            Desc::Texture(Texture {
                ttype: bit_field(record.bits, 0, 4),
                bits: bit_field(record.bits, 4, 28),
                values: record.values,
                annotations: Vec::new(),
            })
        }
        RASTERIZER => {
            let record = RasterizerRecord::read(reader)?;
            let bit = |at: u32| bit_field::<u8>(record.bits, at, 1) != 0;
            Desc::Rasterizer(Rasterizer {
                fill_mode: bit_field(record.bits, 0, 3),
                cull_mode: bit_field(record.bits, 3, 3),
                switches: RasterizerSwitches {
                    front_counter: bit(6),
                    dclip_enable: bit(7),
                    scissor_enable: bit(8),
                    msaa_enable: bit(9),
                    aline_enable: bit(10),
                },
                reserved: bit_field(record.bits, 11, 21),
                dbias: record.dbias,
                dbias_clamp: record.dbias_clamp,
                dbias_slope: record.dbias_slope,
                annotations: Vec::new(),
            })
        }
        _ => {
            let here = position(reader)?;
            let record = match layout {
                Layout::Pc => SamplerRecord::read(reader)?,
                Layout::Ps4 => {
                    let ps4 = SamplerPs4Record::read(reader)?;
                    check_pad(here + 8, "a PS4 sampler's padding1", ps4.pad1.into())?;
                    check_pad(here + 20, "a PS4 sampler's align pad", ps4.align_pad.into())?;
                    check_pad(here + 24, "a PS4 sampler's padding2", ps4.pad2)?;
                    check_pad(here + 32, "a PS4 sampler's padding3", ps4.pad3)?;
                    SamplerRecord {
                        bits: ps4.bits,
                        lod_bias: ps4.lod_bias,
                        lod_min: ps4.lod_min,
                        lod_max: ps4.lod_max,
                        border_color: ps4.border_color,
                    }
                }
            };
            Desc::Sampler(Sampler {
                filter: bit_field(record.bits, 0, 8),
                address_u: bit_field(record.bits, 8, 3),
                address_v: bit_field(record.bits, 11, 3),
                address_w: bit_field(record.bits, 14, 3),
                max_aniso: bit_field(record.bits, 17, 5),
                cmp_func: bit_field(record.bits, 22, 4),
                reserved: bit_field(record.bits, 26, 6),
                lod_bias: record.lod_bias,
                lod_min: record.lod_min,
                lod_max: record.lod_max,
                border_color: record.border_color,
                annotations: Vec::new(),
            })
        }
    })
}

/// The annotations of a flat body.
pub(super) fn annotations(body: &super::ObjectBody) -> Option<&[Variable]> {
    match body {
        super::ObjectBody::Texture(texture) => Some(&texture.annotations),
        super::ObjectBody::Sampler(sampler) | super::ObjectBody::SamplerCmp(sampler) => {
            Some(&sampler.annotations)
        }
        super::ObjectBody::Rasterizer(rasterizer) => Some(&rasterizer.annotations),
        _ => None,
    }
}

/// Writes a flat body's desc and annotations; the offset the annotations are written at, 0
/// for none.
pub(super) fn write_flat<W: Write + Seek>(
    writer: &mut W,
    body: &super::ObjectBody,
    out: Out,
    pool: &mut Builder,
) -> BinResult<u64> {
    let here = position(writer)?;
    let field = |name: &'static str, value: u32, width: u32| Bits { name, value, width };
    match body {
        super::ObjectBody::Texture(texture) => {
            let bits = pack_bits(&[
                field("ttype", texture.ttype.into(), 4),
                field("a texture's bits", texture.bits, 28),
            ])
            .map_err(|error| refused(here, error))?;
            match out.ctx.layout() {
                Layout::Pc => TextureRecord {
                    bits,
                    values: texture.values,
                }
                .write(writer)?,
                Layout::Ps4 => TexturePs4Record {
                    bits,
                    values: texture.values,
                    tail_pad: 0,
                }
                .write(writer)?,
            }
        }
        super::ObjectBody::Rasterizer(state) => {
            let switch = |name, set: bool| field(name, set.into(), 1);
            let switches = state.switches;
            let bits = pack_bits(&[
                field("fill_mode", state.fill_mode.into(), 3),
                field("cull_mode", state.cull_mode.into(), 3),
                switch("front_counter", switches.front_counter),
                switch("dclip_enable", switches.dclip_enable),
                switch("scissor_enable", switches.scissor_enable),
                switch("msaa_enable", switches.msaa_enable),
                switch("aline_enable", switches.aline_enable),
                field("a rasterizer's reserved bits", state.reserved, 21),
            ])
            .map_err(|error| refused(here, error))?;
            RasterizerRecord {
                bits,
                dbias: state.dbias,
                dbias_clamp: state.dbias_clamp,
                dbias_slope: state.dbias_slope,
            }
            .write(writer)?;
        }
        super::ObjectBody::Sampler(sampler) | super::ObjectBody::SamplerCmp(sampler) => {
            write_sampler_desc(writer, here, sampler, out.ctx.layout())?;
        }
        _ => return Ok(0),
    }
    let list = annotations(body).unwrap_or_default();
    let at = if list.is_empty() {
        0
    } else {
        position(writer)?
    };
    Variable::write_list(list, writer, out, pool)?;
    Ok(at)
}

fn write_sampler_desc<W: Write + Seek>(
    writer: &mut W,
    here: u64,
    sampler: &Sampler,
    layout: Layout,
) -> BinResult<()> {
    let field = |name: &'static str, value: u32, width: u32| Bits { name, value, width };
    let bits = pack_bits(&[
        field("filter", sampler.filter.into(), 8),
        field("address_u", sampler.address_u.into(), 3),
        field("address_v", sampler.address_v.into(), 3),
        field("address_w", sampler.address_w.into(), 3),
        field("max_aniso", sampler.max_aniso.into(), 5),
        field("cmp_func", sampler.cmp_func.into(), 4),
        field("a sampler's reserved bits", sampler.reserved.into(), 6),
    ])
    .map_err(|error| refused(here, error))?;
    match layout {
        Layout::Pc => SamplerRecord {
            bits,
            lod_bias: sampler.lod_bias,
            lod_min: sampler.lod_min,
            lod_max: sampler.lod_max,
            border_color: sampler.border_color,
        }
        .write(writer),
        Layout::Ps4 => SamplerPs4Record {
            bits,
            lod_bias: sampler.lod_bias,
            pad1: 0,
            lod_min: sampler.lod_min,
            lod_max: sampler.lod_max,
            align_pad: 0,
            pad2: 0,
            pad3: 0,
            border_color: sampler.border_color,
        }
        .write(writer),
    }
}
