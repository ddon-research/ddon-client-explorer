//! rTexture (`.tex`): MT Framework's own texture container.
//!
//! `rTexture::load` (its types in `rTexture.h`) reads, through an `MtDataReader`:
//!
//! 1. `HEADER`, 16 bytes: the magic `TEX\0` and three `u32` words of bit fields, `version:16,
//!    attr:8, prebias:4, type:4`, then `level_count:6, width:13, height:13`, then
//!    `array_count:8, format:8, depth:13, auto_resize:1, render_target:1, use_vtf:1`. The
//!    version is the first word's low half, so it is read as the `u16` after the magic and
//!    selects the layout: `getDataVersion()` is `0x2000 | DATA_VERSION` (157) with sRGB, the
//!    season 2 build's, and `0xa000 | DATA_VERSION` without, the same layout.
//! 2. for a cube map (`type == TT_CUBE`, 6), `SHFACTOR`: nine `f32` each of red, green, blue;
//! 3. `level_count × array_count` subresource offsets, each a `uintptr`: a `u32` in the PC
//!    files, a `u64` in the PS4 ones.
//!
//! The offsets are the file offsets of each subresource's pixels, array layer by array layer,
//! each layer's mip levels in order; the pixels follow the table with no gap, each running to
//! the next offset and the last to the end of the file. The model keeps the pixels per
//! subresource, so the writer computes every offset from the table's width: at the PS4 width
//! each offset moves by the table's growth.

use crate::Error;
use crate::core::model;
use crate::core::{
    Bits, Family, FieldTable, Ps4Route, ReadContext, Rest, Word, at, bit_field, pack_bits,
    position, refused, resource, stream_end,
};
use binrw::{BinRead, BinResult, BinWrite, binrw};
use std::io::Read;

/// `HEADER::magic`, `TEX\0`.
pub const MAGIC: u32 = 0x0058_4554;
/// `getDataVersion()` with sRGB, the version the season 2 build loads.
pub const VERSION: u16 = 0x209d;
/// `getDataVersion()` without sRGB.
pub const VERSION_LINEAR: u16 = 0xa09d;
/// `nDraw::TT_CUBE`: the type whose file holds the spherical-harmonics factors.
pub const TYPE_CUBE: u8 = 6;

/// Summary fields extracted from a 16-byte `rTexture::HEADER` prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureHeaderInfo {
    /// Header format version (`VERSION` or `VERSION_LINEAR`).
    pub version: u16,
    /// `nDraw::FORMAT_TYPE` from word 2 (`format:8 @ 8..16`).
    pub format: u8,
    /// Whether the texture is a render target (`VERSION_LINEAR` or `render_target` bit 30).
    pub render_target: bool,
}

/// Parses the 16-byte `rTexture::HEADER` prefix (`TEX\0`, version, format, and render-target flag).
pub fn header_info(head: &[u8]) -> Option<TextureHeaderInfo> {
    let head: &[u8; 16] = head.get(..16)?.try_into().ok()?;
    if &head[..4] != b"TEX\0" {
        return None;
    }
    let version = u16::from_le_bytes([head[4], head[5]]);
    if version != VERSION && version != VERSION_LINEAR {
        return None;
    }
    let render_target = version == VERSION_LINEAR || (head[0x0f] & 0x40) != 0;
    Some(TextureHeaderInfo {
        version,
        format: head[0x0d],
        render_target,
    })
}

/// The refusal of a model whose SH factors do not follow its type.
pub const SH_FACTOR_TYPE: Error = Error::Invalid {
    what: "the SH factors",
    why: "a cube map holds them and no other type does",
};

/// The refusal of a model whose subresources are not the header's count.
pub const SUBRESOURCE_COUNT: Error = Error::Invalid {
    what: "the subresources",
    why: "their count is not level_count × array_count",
};

/// A texture file: `HEADER::magic`, then the version that selects its layout.
#[resource(
    class = "rTexture",
    ext = "tex",
    magic = 0x0058_4554_u32,
    ps4 = Ps4Route::Direct,
    family = Family::Texture
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "HEADER", version_kind = "u32 : 16")]
pub enum Texture {
    /// [`VERSION`], with sRGB: the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 0x209du16)]
    V209d(#[brw(args_raw = ctx)] Image),
    /// [`VERSION_LINEAR`], without sRGB: the same layout, so the same rows.
    #[field(skip)]
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 0xa09du16)]
    Va09d(#[brw(args_raw = ctx)] Image),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

impl Texture {
    /// The image of a version with a layout; `None` for one kept as bytes.
    pub const fn image(&self) -> Option<&Image> {
        match self {
            Self::V209d(image) | Self::Va09d(image) => Some(image),
            Self::Unknown { .. } => None,
        }
    }
}

/// One version's header after the version, a cube map's SH factors and each subresource's
/// pixels.
#[derive(FieldTable)]
#[field_table(record = "HEADER")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    #[field(record)]
    pub header: Header,
    /// Present exactly when the header's type is [`TYPE_CUBE`].
    #[field(skip, elements = "ShFactor")]
    #[br(if(header.is_cube()))]
    #[bw(assert(header.is_cube() == sh_factor.is_some(), SH_FACTOR_TYPE))]
    pub sh_factor: Option<ShFactor>,
    /// `level_count × array_count` pixel blocks, layer by layer, each layer's levels in order.
    #[field(name = "subresource_ofs", kind = "uintptr[level_count × array_count]")]
    #[br(parse_with = read_subresources, args(header.subresource_count(), ctx))]
    #[bw(write_with = write_subresources, args(header.subresource_count(), ctx))]
    pub subresources: Vec<Vec<u8>>,
}

impl Image {
    /// The pixels of mip `level` of array layer `layer`, if the file has them.
    pub fn subresource(&self, layer: usize, level: usize) -> Option<&[u8]> {
        let levels = usize::from(self.header.level_count);
        if level >= levels {
            return None;
        }
        let index = layer.checked_mul(levels)?.checked_add(level)?;
        self.subresources.get(index).map(Vec::as_slice)
    }
}

/// `rTexture::HEADER`'s bit fields after the version, each at its word's offset in memory.
#[derive(FieldTable)]
#[field_table(record = "HEADER")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Header {
    #[field(bits = "attr:8, prebias:4, type:4", kind = "u32", member_offset = 4)]
    #[br(temp)]
    #[bw(try_calc = half(&[
        Bits { name: "attr", value: (*attr).into(), width: 8 },
        Bits { name: "prebias", value: (*prebias).into(), width: 4 },
        Bits { name: "type", value: (*kind).into(), width: 4 },
    ]))]
    first: u16,
    #[field(skip)]
    #[br(calc = bit_field(first.into(), 0, 8))]
    #[bw(ignore)]
    pub attr: u8,
    /// The mip levels the stored width, height and depth are shifted right by.
    #[field(skip)]
    #[br(calc = bit_field(first.into(), 8, 4))]
    #[bw(ignore)]
    pub prebias: u8,
    /// `nDraw::TEXTURE_TYPE`: 2 for 2D, [`TYPE_CUBE`] for a cube map.
    #[field(skip)]
    #[br(calc = bit_field(first.into(), 12, 4))]
    #[bw(ignore)]
    #[serde(rename = "type")]
    pub kind: u8,
    #[field(bits = "level_count:6, width:13, height:13", member_offset = 8)]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "level_count", value: (*level_count).into(), width: 6 },
        Bits { name: "width", value: (*width).into(), width: 13 },
        Bits { name: "height", value: (*height).into(), width: 13 },
    ]))]
    second: u32,
    #[field(skip)]
    #[br(calc = bit_field(second, 0, 6))]
    #[bw(ignore)]
    pub level_count: u8,
    #[field(skip)]
    #[br(calc = bit_field(second, 6, 13))]
    #[bw(ignore)]
    pub width: u16,
    #[field(skip)]
    #[br(calc = bit_field(second, 19, 13))]
    #[bw(ignore)]
    pub height: u16,
    #[field(
        bits = "array_count:8, format:8, depth:13, auto_resize:1, render_target:1, use_vtf:1",
        member_offset = 0xc
    )]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "array_count", value: (*array_count).into(), width: 8 },
        Bits { name: "format", value: (*format).into(), width: 8 },
        Bits { name: "depth", value: (*depth).into(), width: 13 },
        Bits { name: "auto_resize", value: (*auto_resize).into(), width: 1 },
        Bits { name: "render_target", value: (*render_target).into(), width: 1 },
        Bits { name: "use_vtf", value: (*use_vtf).into(), width: 1 },
    ]))]
    third: u32,
    #[field(skip)]
    #[br(calc = bit_field(third, 0, 8))]
    #[bw(ignore)]
    pub array_count: u8,
    /// `nDraw::FORMAT_TYPE`.
    #[field(skip)]
    #[br(calc = bit_field(third, 8, 8))]
    #[bw(ignore)]
    pub format: u8,
    #[field(skip)]
    #[br(calc = bit_field(third, 16, 13))]
    #[bw(ignore)]
    pub depth: u16,
    #[field(skip)]
    #[br(calc = bit_field::<u8>(third, 29, 1) != 0)]
    #[bw(ignore)]
    pub auto_resize: bool,
    #[field(skip)]
    #[br(calc = bit_field::<u8>(third, 30, 1) != 0)]
    #[bw(ignore)]
    pub render_target: bool,
    #[field(skip)]
    #[br(calc = bit_field::<u8>(third, 31, 1) != 0)]
    #[bw(ignore)]
    pub use_vtf: bool,
}

impl Header {
    /// The subresources the table lists: `level_count × array_count`.
    pub fn subresource_count(&self) -> usize {
        usize::from(self.level_count) * usize::from(self.array_count)
    }

    /// Whether the file holds `SHFACTOR`.
    pub const fn is_cube(&self) -> bool {
        self.kind == TYPE_CUBE
    }
}

/// The first word's upper half, packed as [`pack_bits`] packs a word.
fn half(fields: &[Bits]) -> Result<u16, Error> {
    let word = pack_bits(fields)?;
    u16::try_from(word).map_err(|_| Error::Overflow {
        what: "the header's first word",
    })
}

/// `rTexture::SHFACTOR`, 0x6c bytes: a cube map's spherical-harmonics coefficients.
#[derive(FieldTable)]
#[field_table(record = "SHFACTOR")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShFactor {
    #[field(kind = "f32[9]", member_offset = 0)]
    #[serde(with = "crate::float::array")]
    pub r: [f32; 9],
    #[field(kind = "f32[9]", member_offset = 0x24)]
    #[serde(with = "crate::float::array")]
    pub g: [f32; 9],
    #[field(kind = "f32[9]", member_offset = 0x48)]
    #[serde(with = "crate::float::array")]
    pub b: [f32; 9],
}

/// The offset table and the pixels: `count` pointer-width offsets, each the file position its
/// subresource starts at, the first right after the table; each subresource runs to the next
/// offset, the last to the end of the file.
#[binrw::parser(reader, endian)]
fn read_subresources(count: usize, ctx: ReadContext) -> BinResult<Vec<Vec<u8>>> {
    let mut offsets = Vec::new();
    for _ in 0..count {
        let at = position(reader)?;
        offsets.push((at, Word::read_options(reader, endian, ctx)?.0));
    }
    let end = stream_end(reader)?;
    let nexts = offsets.iter().skip(1).map(|&(_, offset)| offset);
    let mut subresources = Vec::with_capacity(offsets.len());
    for (&(at_offset, offset), next) in offsets.iter().zip(nexts.chain([end])) {
        let pos = position(reader)?;
        if offset != pos {
            return Err(refused(
                at_offset,
                Error::Unexpected {
                    what: "a subresource offset",
                    at: at(at_offset),
                    found: offset,
                    expected: pos,
                },
            ));
        }
        if next < offset {
            return Err(refused(
                at_offset,
                Error::Invalid {
                    what: "the subresource offsets",
                    why: "they decrease",
                },
            ));
        }
        if next > end {
            return Err(refused(
                pos,
                Error::Truncated {
                    what: "a subresource",
                    at: at(pos),
                },
            ));
        }
        let mut pixels = Vec::new();
        reader
            .take(next - offset)
            .read_to_end(&mut pixels)
            .map_err(binrw::Error::Io)?;
        subresources.push(pixels);
    }
    Ok(subresources)
}

/// The offset table, each offset the running file position from the table's end, then the
/// pixels.
#[binrw::writer(writer, endian)]
fn write_subresources(
    subresources: &Vec<Vec<u8>>,
    count: usize,
    ctx: ReadContext,
) -> BinResult<()> {
    let pos = position(writer)?;
    if subresources.len() != count {
        return Err(refused(pos, SUBRESOURCE_COUNT));
    }
    let wide = |len: usize| u64::try_from(len).unwrap_or(u64::MAX);
    let table = wide(count).saturating_mul(wide(ctx.pointer_width()));
    let mut offset = pos.saturating_add(table);
    for subresource in subresources {
        Word(offset).write_options(writer, endian, ctx)?;
        offset = offset.saturating_add(wide(subresource.len()));
    }
    for subresource in subresources {
        writer.write_all(subresource).map_err(binrw::Error::Io)?;
    }
    Ok(())
}
