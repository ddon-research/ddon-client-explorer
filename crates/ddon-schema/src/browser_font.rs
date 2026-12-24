//! rBrowserFont (`.bft`): the launcher browser's font, the coverage of its glyphs on four pages
//! packed into one texture.
//!
//! `rBrowserFont::load` (`rBrowserFont.h`) reads, through an `MtDataReader` with no pointer,
//! `DATA_VERSION` (0x20140000), `mFontSize` (`u32`) and `mFontSize` bytes into `mpFontData`;
//! `rBrowserFont::save` writes nothing. The writer computes `mFontSize` from the bytes it holds.
//! No value is a pointer, so the PC and PS4 layouts are the same bytes.
//!
//! The bytes are the texture the browser draws its glyphs from (`snj_browser_font_load` and its
//! font information `s_fntinf`): [`SIDE`] by [`SIDE`] texels of 16 bits, row after row, each
//! stored high byte first. A texel holds [`PAGES`] glyph pages, page `p` in its bits `4p` to
//! `4p + 3`, a coverage from 0 to 15. A page is a grid of [`CELL`]-texel cells, each a
//! [`GLYPH`] by [`GLYPH`] glyph one texel in from its cell's corner.
//!
//! The glyphs are in slots, numbered over the code ranges `snj_browser_font_put1code` walks
//! ([`RANGES`], Shift-JIS codes) in order: a code takes the next slot when it is a Shift-JIS
//! double-byte code or below 0x100, and is not 0, 0x0A or 0x8140. The font's files
//! (`fontjpn00`, `fontjpn01`) hold [`SLOTS_PER_FILE`] slots each, [`SLOTS_PER_PAGE`] per page,
//! cell after cell along each row of the grid ([`cell_of`]).

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, count, resource};
use binrw::binrw;
use std::sync::LazyLock;

/// The texture's width and height in texels.
pub const SIDE: usize = 1024;
/// The glyph pages a texel holds.
pub const PAGES: usize = 4;
/// A glyph cell's width and height in texels: the glyph and its margin.
pub const CELL: u32 = 32;
/// A glyph's width and height in texels.
pub const GLYPH: u32 = 30;
/// The cells along each row and column of a page.
const CELLS_PER_ROW: u32 = 32;
/// The slots of a page.
pub const SLOTS_PER_PAGE: u32 = CELLS_PER_ROW * CELLS_PER_ROW;
/// The slots of a file.
pub const SLOTS_PER_FILE: u32 = SLOTS_PER_PAGE * 4;
/// The Shift-JIS code ranges whose codes take slots, each from its first code to its last.
pub const RANGES: [(u16, u16); 9] = [
    (0x0021, 0x007e),
    (0x00a1, 0x00df),
    (0x8140, 0x84be),
    (0x8740, 0x879c),
    (0x889f, 0x9872),
    (0x989f, 0x9ffc),
    (0xe040, 0xeaa4),
    (0xed40, 0xeefc),
    (0xfa40, 0xfc4b),
];

/// A browser font file: `DATA_VERSION`, which selects its layout.
#[resource(
    class = "rBrowserFont",
    ext = "bft",
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq, FieldTable)]
#[field_table(record = "rBrowserFont", version = "DATA_VERSION")]
pub enum BrowserFont {
    /// `rBrowserFont::DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 0x2014_0000_u32)]
    V20140000(BrowserFontData),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 0x20140000's members after the version.
#[derive(FieldTable)]
#[field_table(record = "rBrowserFont")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserFontData {
    #[field(name = "mFontSize", member_offset = 0x70)]
    #[br(temp)]
    #[bw(try_calc = count(texels.len(), "mFontSize"))]
    font_size: u32,
    /// `mpFontData`: the texture, as the file holds it.
    #[field(name = "mpFontData", kind = "u8[mFontSize]", member_offset = 0x78)]
    #[br(count = font_size)]
    #[serde(with = "crate::bytes")]
    #[schemars(extend("x-edit" = {"kind": "payload", "route": "font import"}))]
    pub texels: Vec<u8>,
}

/// Where a slot's glyph lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlyphCell {
    /// The font's file: 0 for `fontjpn00`, 1 for `fontjpn01`.
    pub file: u32,
    /// The page, below [`PAGES`].
    pub page: u8,
    /// The glyph's left column on the page, in texels.
    pub x: u32,
    /// The glyph's top row on the page, in texels.
    pub y: u32,
}

/// The code of each slot, in slot order (so in code order, since the ranges ascend).
static SLOT_CODES: LazyLock<Vec<u16>> = LazyLock::new(|| {
    RANGES
        .iter()
        .flat_map(|&(first, last)| first..=last)
        .filter(|&code| (is_sjis(code) || code <= 0xff) && !matches!(code, 0 | 0x0a | 0x8140))
        .collect()
});

/// Whether `code` is a Shift-JIS double-byte code: a lead byte 0x81 to 0x9f or from 0xe0, and
/// a trail byte 0x40 to 0x7e or 0x80 to 0xfc.
const fn is_sjis(code: u16) -> bool {
    let [lead, trail] = code.to_be_bytes();
    matches!(lead, 0x81..=0x9f | 0xe0..=0xff) && matches!(trail, 0x40..=0x7e | 0x80..=0xfc)
}

/// The code of each slot, in slot order.
pub fn slot_codes() -> &'static [u16] {
    &SLOT_CODES
}

/// The slot of `code`, if it has one.
pub fn slot_of(code: u16) -> Option<u32> {
    let slot = SLOT_CODES.binary_search(&code).ok()?;
    u32::try_from(slot).ok()
}

/// The code of `slot`, if the font has that slot.
pub fn code_of(slot: u32) -> Option<u16> {
    SLOT_CODES.get(usize::try_from(slot).ok()?).copied()
}

/// Where `slot`'s glyph lies, if the font has that slot.
pub fn cell_of(slot: u32) -> Option<GlyphCell> {
    code_of(slot)?;
    let in_file = slot % SLOTS_PER_FILE;
    let cell = in_file % SLOTS_PER_PAGE;
    Some(GlyphCell {
        file: slot / SLOTS_PER_FILE,
        page: u8::try_from(in_file / SLOTS_PER_PAGE).ok()?,
        x: 1 + CELL * (cell % CELLS_PER_ROW),
        y: 1 + CELL * (cell / CELLS_PER_ROW),
    })
}

/// The refusal of a texture that is not [`SIDE`] by [`SIDE`] texels of 16 bits.
pub const NOT_THE_TEXTURE: Error = Error::Invalid {
    what: "mpFontData",
    why: "it is not 1024 by 1024 texels of 16 bits",
};

impl BrowserFontData {
    /// Page `page`'s coverage, one value from 0 to 15 per texel, row after row.
    pub fn coverage_page(&self, page: usize) -> Result<Vec<u8>, Error> {
        if page >= PAGES {
            return Err(Error::Invalid {
                what: "the page",
                why: "a texel holds pages 0 to 3",
            });
        }
        if self.texels.len() != SIDE * SIDE * 2 {
            return Err(NOT_THE_TEXTURE);
        }
        let shift = 4 * page;
        Ok(self
            .texels
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&texel| {
                let texel = u16::from_be_bytes(texel);
                u8::try_from((texel >> shift) & 0xf).unwrap_or_default()
            })
            .collect())
    }

    /// The texture of [`PAGES`] coverage pages, each [`SIDE`] by [`SIDE`] values from 0 to 15,
    /// [`BrowserFontData::coverage_page`]'s inverse.
    pub fn from_coverage_pages(pages: &[Vec<u8>; PAGES]) -> Result<Self, Error> {
        if pages.iter().any(|page| page.len() != SIDE * SIDE) {
            return Err(Error::Invalid {
                what: "a coverage page",
                why: "it is not 1024 by 1024 values",
            });
        }
        let mut texels = Vec::with_capacity(SIDE * SIDE * 2);
        for at in 0..SIDE * SIDE {
            let mut texel = 0u16;
            for (page, values) in pages.iter().enumerate() {
                let value = values.get(at).copied().unwrap_or_default();
                if value > 0xf {
                    return Err(Error::Overflow {
                        what: "a coverage, which holds 0 to 15",
                    });
                }
                texel |= u16::from(value) << (4 * page);
            }
            texels.extend_from_slice(&texel.to_be_bytes());
        }
        Ok(Self { texels })
    }
}
