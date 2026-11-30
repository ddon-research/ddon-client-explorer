//! rTexture (`.tex`): MT Framework's own texture container, 81,927 loose files on the PC client.
//!
//! `rTexture::load` (`recompilation/src/XFramework/rTexture.cpp:38`, its types in `rTexture.h`
//! from DWARF) reads, through an `MtDataReader`:
//!
//! 1. `HEADER`, 16 bytes: the magic `TEX\0` and three `u32` words of bit fields ([`BITS`]);
//!    the load refuses a version other than `getDataVersion()`, `0x2000 | 157` with sRGB and
//!    `0xa000 | 157` without.
//! 2. for a cube map (`type == TT_CUBE`, 6), `SHFACTOR`: nine `f32` each of red, green, blue;
//! 3. `level_count × array_count` subresource offsets, each a `uintptr`: a `u32` in the PC
//!    files, a `u64` in the PS4 ones.
//!
//! The offsets are the file offsets of each subresource's pixels, array layer by array layer,
//! each layer's mip levels in order; the pixels follow the table with no gap, the last running
//! to the end of the file. The model keeps the pixels per subresource, so the writer's layout
//! pass computes every offset from the table's width: at the PS4 width each offset moves by
//! the table's growth.

use crate::core::{Ctx, Family, FieldTable, Parsed, Ps4Route, Resource, version16};
use crate::stream::{Reader, Writer, u32_bit_field};
use crate::{Error, FieldRow, Layout, expect, wide};
use serde::{Deserialize, Serialize};

/// `HEADER::magic`, `TEX\0`.
pub const MAGIC: u32 = 0x0058_4554;
/// `rTexture::DATA_VERSION`.
const DATA_VERSION: u16 = 157;
/// The versions `getDataVersion()` returns: with sRGB, then without.
pub const VERSIONS: [u16; 2] = [0x2000 | DATA_VERSION, 0xa000 | DATA_VERSION];
/// `nDraw::TT_CUBE`: the type whose file holds the spherical-harmonics factors.
pub const TYPE_CUBE: u8 = 6;
/// `sizeof(HEADER)`.
const HEADER_SIZE: usize = 16;

/// `rTexture::HEADER`'s bit fields after the magic, in declaration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Header {
    pub version: u16,
    pub attr: u8,
    /// The mip levels the stored width, height and depth are shifted right by.
    pub prebias: u8,
    /// `nDraw::TEXTURE_TYPE`: 2 for 2D, [`TYPE_CUBE`] for a cube map.
    #[serde(rename = "type")]
    pub kind: u8,
    pub level_count: u8,
    pub width: u16,
    pub height: u16,
    pub array_count: u8,
    /// `nDraw::FORMAT_TYPE`.
    pub format: u8,
    pub depth: u16,
    pub auto_resize: bool,
    pub render_target: bool,
    pub use_vtf: bool,
}

/// One bit field of the header: its word (1 to 3, after the magic), first bit and width.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct BitField {
    pub name: &'static str,
    pub word: usize,
    pub shift: u32,
    pub bits: u32,
}

const fn bits(name: &'static str, word: usize, shift: u32, bits: u32) -> BitField {
    BitField {
        name,
        word,
        shift,
        bits,
    }
}

/// `rTexture::HEADER`'s fields after the magic, as DWARF declares them.
pub const BITS: [BitField; 13] = [
    bits("version", 1, 0, 16),
    bits("attr", 1, 16, 8),
    bits("prebias", 1, 24, 4),
    bits("type", 1, 28, 4),
    bits("level_count", 2, 0, 6),
    bits("width", 2, 6, 13),
    bits("height", 2, 19, 13),
    bits("array_count", 3, 0, 8),
    bits("format", 3, 8, 8),
    bits("depth", 3, 16, 13),
    bits("auto_resize", 3, 29, 1),
    bits("render_target", 3, 30, 1),
    bits("use_vtf", 3, 31, 1),
];

impl Header {
    /// The fields' values in [`BITS`]'s order.
    fn values(&self) -> [u32; 13] {
        [
            u32::from(self.version),
            u32::from(self.attr),
            u32::from(self.prebias),
            u32::from(self.kind),
            u32::from(self.level_count),
            u32::from(self.width),
            u32::from(self.height),
            u32::from(self.array_count),
            u32::from(self.format),
            u32::from(self.depth),
            u32::from(self.auto_resize),
            u32::from(self.render_target),
            u32::from(self.use_vtf),
        ]
    }

    pub(crate) fn from_words(words: [u32; 3]) -> Self {
        let field = |index: usize| {
            let field = BITS[index];
            let word = words[field.word - 1];
            (word >> field.shift) & mask(field.bits)
        };
        // Each field is masked to at most 16 bits, so every narrowing below is exact.
        let small = |index| u8::try_from(field(index)).unwrap_or(u8::MAX);
        let wide = |index| u16::try_from(field(index)).unwrap_or(u16::MAX);
        Self {
            version: wide(0),
            attr: small(1),
            prebias: small(2),
            kind: small(3),
            level_count: small(4),
            width: wide(5),
            height: wide(6),
            array_count: small(7),
            format: small(8),
            depth: wide(9),
            auto_resize: field(10) != 0,
            render_target: field(11) != 0,
            use_vtf: field(12) != 0,
        }
    }

    /// The three words, refusing a value its field cannot hold.
    pub(crate) fn words(&self) -> Result<[u32; 3], Error> {
        let mut words = [0; 3];
        for (field, value) in BITS.iter().zip(self.values()) {
            if value > mask(field.bits) {
                return Err(Error::Overflow { what: field.name });
            }
            words[field.word - 1] |= value << field.shift;
        }
        Ok(words)
    }

    /// The subresources the table lists: `level_count × array_count`.
    pub fn subresource_count(&self) -> usize {
        usize::from(self.level_count) * usize::from(self.array_count)
    }

    /// Whether the file holds `SHFACTOR`.
    pub const fn is_cube(&self) -> bool {
        self.kind == TYPE_CUBE
    }
}

const fn mask(bits: u32) -> u32 {
    if bits >= 32 {
        u32::MAX
    } else {
        (1 << bits) - 1
    }
}

/// `rTexture::SHFACTOR`, 0x6c bytes: a cube map's spherical-harmonics coefficients.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShFactor {
    #[serde(with = "crate::float::array")]
    pub r: [f32; 9],
    #[serde(with = "crate::float::array")]
    pub g: [f32; 9],
    #[serde(with = "crate::float::array")]
    pub b: [f32; 9],
}

/// A texture: its header, a cube map's SH factors, and each subresource's pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Texture {
    pub header: Header,
    /// Present exactly when the header's type is [`TYPE_CUBE`].
    pub sh_factor: Option<ShFactor>,
    /// `level_count × array_count` pixel blocks, layer by layer, each layer's levels in order.
    pub subresources: Vec<Vec<u8>>,
}

impl Texture {
    /// The pixels of mip `level` of array layer `layer`, if the file has them.
    pub fn subresource(&self, layer: usize, level: usize) -> Option<&[u8]> {
        let levels = usize::from(self.header.level_count);
        if level >= levels {
            return None;
        }
        let index = layer.checked_mul(levels)?.checked_add(level)?;
        self.subresources.get(index).map(Vec::as_slice)
    }

    /// Reads a `.tex` file in `layout`.
    fn read_file(bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("the magic")?;
        expect("the magic", 0, magic.into(), MAGIC.into())?;
        let words = [
            reader.u32("the header")?,
            reader.u32("the header")?,
            reader.u32("the header")?,
        ];
        let header = Header::from_words(words);
        if !VERSIONS.contains(&header.version) {
            return Err(Error::Unexpected {
                what: "the version",
                at: 4,
                found: header.version.into(),
                expected: VERSIONS[0].into(),
            });
        }
        let sh_factor = if header.is_cube() {
            Some(read_sh_factor(&mut reader)?)
        } else {
            None
        };
        let count = header.subresource_count();
        let mut offsets = Vec::with_capacity(count);
        for _ in 0..count {
            let at = reader.at();
            let offset = match layout {
                Layout::Pc => u64::from(reader.u32("a subresource offset")?),
                Layout::Ps4 => reader.u64("a subresource offset")?,
            };
            let offset = usize::try_from(offset).map_err(|_| Error::Invalid {
                what: "a subresource offset",
                why: "it does not fit this machine's addresses",
            })?;
            offsets.push((at, offset));
        }
        let mut subresources = Vec::with_capacity(count);
        let ends = offsets.iter().skip(1).map(|(_, offset)| *offset);
        for (&(at, offset), end) in offsets.iter().zip(ends.chain([bytes.len()])) {
            expect("a subresource offset", at, wide(offset), wide(reader.at()))?;
            let length = end.checked_sub(offset).ok_or(Error::Invalid {
                what: "the subresource offsets",
                why: "they decrease",
            })?;
            subresources.push(reader.take(length, "a subresource")?.to_vec());
        }
        reader.finish()?;
        Ok(Self {
            header,
            sh_factor,
            subresources,
        })
    }

    /// Writes the texture in `layout`, its offsets computed from the table's width there.
    fn write_file(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        if self.header.is_cube() != self.sh_factor.is_some() {
            return Err(Error::Invalid {
                what: "the SH factors",
                why: "a cube map holds them and no other type does",
            });
        }
        if self.subresources.len() != self.header.subresource_count() {
            return Err(Error::Invalid {
                what: "the subresources",
                why: "their count is not level_count × array_count",
            });
        }
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        for word in self.header.words()? {
            writer.u32(word);
        }
        if let Some(sh_factor) = &self.sh_factor {
            for value in sh_factor.r.iter().chain(&sh_factor.g).chain(&sh_factor.b) {
                writer.f32(*value);
            }
        }
        let table = self.subresources.len() * layout.pointer_width();
        let mut offset = writer.bytes.len() + table;
        for subresource in &self.subresources {
            match layout {
                Layout::Pc => writer.u32(Writer::len32(offset, "a subresource offset")?),
                Layout::Ps4 => writer.u64(wide(offset)),
            }
            offset += subresource.len();
        }
        for subresource in &self.subresources {
            writer.bytes.extend_from_slice(subresource);
        }
        Ok(writer.bytes)
    }

    /// The field table of the header, the SH factors and the offset table in `layout`.
    fn fields(layout: Layout) -> Vec<FieldRow> {
        let row = |record, name, kind, offset, width| FieldRow {
            record,
            name,
            kind,
            offset: Some(offset),
            width: Some(width),
            member_offset: Some(offset),
        };
        let mut rows = vec![row("HEADER", "magic", "u32", 0, 4)];
        rows.extend(BITS.iter().map(|field| {
            row(
                "HEADER",
                field.name,
                u32_bit_field(field.bits),
                field.word * 4,
                4,
            )
        }));
        for (index, name) in ["r", "g", "b"].into_iter().enumerate() {
            rows.push(row("SHFACTOR", name, "f32[9]", index * 0x24, 0x24));
        }
        let offset = match layout {
            Layout::Pc => "u32",
            Layout::Ps4 => "u64",
        };
        rows.push(FieldRow {
            record: "rTexture",
            name: "subresource_ofs",
            kind: offset,
            offset: Some(HEADER_SIZE),
            width: Some(layout.pointer_width()),
            member_offset: None,
        });
        rows
    }
}

fn read_sh_factor(reader: &mut Reader<'_>) -> Result<ShFactor, Error> {
    let mut channels = [[0.0; 9]; 3];
    for channel in &mut channels {
        for value in channel.iter_mut() {
            *value = reader.f32("the SH factors")?;
        }
    }
    let [r, g, b] = channels;
    Ok(ShFactor { r, g, b })
}

#[cfg(test)]
mod tests;

impl Resource for Texture {
    const CLASS: &'static str = "rTexture";
    const EXTENSION: &'static str = "tex";
    const FAMILY: Family = Family::Texture;
    const PS4: Ps4Route = Ps4Route::Direct;
    const SEASON2_VERSION: Option<u32> = Some(version16(VERSIONS[0]));

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }
}

impl FieldTable for Texture {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        Self::fields(layout)
    }
}
