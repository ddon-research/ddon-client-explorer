//! rGUIFont (`.gfd`): a GUI font, each character's place on the font's texture pages and its
//! metrics.
//!
//! `rGUIFont::load` and `rGUIFont::save` (`rGUIFont.h`) read and write, through an
//! `MtDataReader` with no pointer:
//!
//! 1. the magic `GFD\0` and `mVersion` (`rGUIFont::VERSION`, 0x10c06), then `mAttr`,
//!    `mSuffix`, `mFontType`, `mFontSize`, `mTextureNum`, `mCharNum` and `mDescentNum` (`u32`
//!    each), then `mMaxAscent` and `mMaxDescent` (`f32`);
//! 2. `mDescentNum` descents (`f32`), then the texture path's length (`u32`), the path and its
//!    NUL;
//! 3. `mCharNum` `CHAR`s, 16 bytes each, copied whole: `code`, then three words of bit fields,
//!    each packed from the word's lowest bit in the order `rGUIFont.h` declares them;
//! 4. with `mAttr`'s bit 0 (`ATTR_DYNAMIC`) set, `mDynamicTextureNum`, `mDynamicTextureSize`,
//!    `mDynamicTextureFormat` and `mDynamicTextureMisc` (`u32` each) and `mCharNum`
//!    `SRC_CHAR`s, 12 bytes each.
//!
//! The writer computes `mCharNum`, `mDescentNum` and the path's length from the lists it holds,
//! and refuses a dynamic part that `mAttr` does not announce, or one whose source characters
//! are not one per character. The file holds `mSuffix`, `mFontType` and `mFontSize` as whole
//! `u32`s, which the model keeps, though memory holds them in bit fields. No value is a pointer
//! and every field has the same width in both clients, so the PC and PS4 layouts are the same
//! bytes.
//!
//! A font that is not dynamic draws from `mTextureNum` texture pages the load names from the
//! path ([`Font::page_paths`]).

use crate::core::model;
use crate::core::{
    Bits, FieldTable, Ps4Route, Resource, Rest, Zeros, bit_field, count, pack_bits, position,
    refused, resource,
};
use crate::tbl2::types::F32;
use crate::texture::Texture;
use crate::{Error, Text};
use binrw::{BinResult, BinWrite, binrw};

/// `rGUIFont::ATTR_DYNAMIC`: `mAttr`'s bit for a font that lays its characters out on textures
/// of its own, whose file carries the dynamic part.
pub const ATTR_DYNAMIC: u32 = 1;

/// `rGUIFont::getSuffixString`: each `SUFFIX`'s text in a page's texture path; a suffix past
/// the table has none.
pub const SUFFIXES: [&str; 8] = [
    "",
    "_ID",
    "_HQ",
    "_ID_HQ",
    "_IDL",
    "_IDL_HQ",
    "_AM_NOMIP",
    "_DUMMY3",
];

/// A GUI font file: the magic, then the version that selects its layout.
#[resource(
    class = "rGUIFont",
    ext = "gfd",
    magic = 0x0044_4647_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rGUIFont", magic = "magic", version = "mVersion")]
pub enum GuiFont {
    /// `rGUIFont::VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 0x0001_0c06_u32)]
    V10C06(Font),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 0x10c06's members after `mVersion`.
#[derive(FieldTable)]
#[field_table(record = "rGUIFont")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    /// `mAttr`: [`ATTR_DYNAMIC`] and the font's other attribute bits.
    #[field(name = "mAttr", member_offset = 0xf4)]
    pub attr: u32,
    /// `mSuffix`: the `SUFFIX` of the pages' texture paths ([`SUFFIXES`]).
    #[field(name = "mSuffix", member_offset = 0xf0)]
    pub suffix: u32,
    /// `mFontType`: a `FONT_TYPE` (`FONT_TEXTURED`, `FONT_IMAGE_BASED`,
    /// `FONT_MARGE_TEXTURE`).
    #[field(name = "mFontType", member_offset = 0xf0)]
    pub font_type: u32,
    #[field(name = "mFontSize", member_offset = 0xf0)]
    pub font_size: u32,
    /// `mTextureNum`: the texture pages.
    #[field(name = "mTextureNum", member_offset = 0xbc)]
    pub texture_num: u32,
    #[field(name = "mCharNum", member_offset = 0xc0)]
    #[br(temp)]
    #[bw(try_calc = count(chars.len(), "mCharNum"))]
    char_num: u32,
    #[field(name = "mDescentNum", member_offset = 0xc4)]
    #[br(temp)]
    #[bw(try_calc = count(descents.len(), "mDescentNum"))]
    descent_num: u32,
    #[field(name = "mMaxAscent", member_offset = 0xf8)]
    #[serde(with = "crate::float")]
    pub max_ascent: f32,
    #[field(name = "mMaxDescent", member_offset = 0xfc)]
    #[serde(with = "crate::float")]
    pub max_descent: f32,
    /// `mpDescent`: the descents a character's `descentIndex` picks.
    #[field(name = "mpDescent", kind = "f32[mDescentNum]", member_offset = 0xc8)]
    #[br(count = descent_num)]
    pub descents: Vec<F32>,
    #[field(name = "the texture path's length")]
    #[br(temp)]
    #[bw(try_calc = count(texture_path.as_bytes().len(), "the texture path's length"))]
    path_length: u32,
    /// `mpTexturePath`, without its NUL: the pages' path before their number and suffix.
    #[field(name = "mpTexturePath", kind = "string", member_offset = 0xd8)]
    #[br(count = path_length, try_map = |bytes: Vec<u8>| path_text(&bytes))]
    #[bw(map = |path: &Text| path.as_bytes().to_vec())]
    pub texture_path: Text,
    #[field(name = "the texture path's NUL")]
    #[br(temp)]
    #[bw(calc = Zeros)]
    path_nul: Zeros<1>,
    /// `mpChar`: the characters, in the file's order.
    #[field(
        name = "mpChar",
        kind = "CHAR[mCharNum]",
        member_offset = 0xd0,
        elements
    )]
    #[br(count = char_num)]
    pub chars: Vec<FontChar>,
    /// The dynamic part, present when `mAttr` has [`ATTR_DYNAMIC`].
    #[field(skip, elements = "DynamicTextures, SourceChar")]
    #[br(if(attr & ATTR_DYNAMIC != 0), args(char_num))]
    #[bw(write_with = write_dynamic, args(*attr, chars.len()))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamic: Option<DynamicTextures>,
}

/// `rGUIFont::CHAR`: a character's code, its place on a texture page and its metrics.
#[derive(FieldTable)]
#[field_table(record = "rGUIFont::CHAR")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FontChar {
    /// `code`: the character's code point.
    #[field(name = "code", member_offset = 0)]
    pub code: u32,
    #[field(bits = "textureIndex:8, u:12, v:12", member_offset = 4)]
    #[br(temp)]
    #[bw(try_calc = place_word(*texture_index, *u, *v))]
    place: u32,
    #[field(bits = "offset:8, tw:12, th:12", member_offset = 8)]
    #[br(temp)]
    #[bw(try_calc = size_word(*offset, *tw, *th))]
    size: u32,
    #[field(
        bits = "w:12, descentIndex:4, isValid:1, requestLayout:1, invisible:1, padding:13",
        member_offset = 0xc
    )]
    #[br(temp)]
    #[bw(try_calc = metrics_word(self))]
    metrics: u32,
    /// `textureIndex`: the texture page.
    #[field(skip)]
    #[br(calc = bit_field(place, 0, 8))]
    #[bw(ignore)]
    pub texture_index: u8,
    /// `u`: the left edge on the page, in texels.
    #[field(skip)]
    #[br(calc = bit_field(place, 8, 12))]
    #[bw(ignore)]
    pub u: u16,
    /// `v`: the top edge on the page, in texels.
    #[field(skip)]
    #[br(calc = bit_field(place, 20, 12))]
    #[bw(ignore)]
    pub v: u16,
    /// `offset`: the glyph's horizontal offset.
    #[field(skip)]
    #[br(calc = bit_field(size, 0, 8))]
    #[bw(ignore)]
    pub offset: u8,
    /// `tw`: the glyph's width on the page.
    #[field(skip)]
    #[br(calc = bit_field(size, 8, 12))]
    #[bw(ignore)]
    pub tw: u16,
    /// `th`: the glyph's height on the page.
    #[field(skip)]
    #[br(calc = bit_field(size, 20, 12))]
    #[bw(ignore)]
    pub th: u16,
    /// `w`: the advance.
    #[field(skip)]
    #[br(calc = bit_field(metrics, 0, 12))]
    #[bw(ignore)]
    pub w: u16,
    /// `descentIndex`: the character's descent in `mpDescent`.
    #[field(skip)]
    #[br(calc = bit_field(metrics, 12, 4))]
    #[bw(ignore)]
    pub descent_index: u8,
    #[field(skip)]
    #[br(calc = bit_field::<u8>(metrics, 16, 1) != 0)]
    #[bw(ignore)]
    pub is_valid: bool,
    #[field(skip)]
    #[br(calc = bit_field::<u8>(metrics, 17, 1) != 0)]
    #[bw(ignore)]
    pub request_layout: bool,
    /// `invisible`: a character that draws nothing, such as a space.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(metrics, 18, 1) != 0)]
    #[bw(ignore)]
    pub invisible: bool,
    /// `padding`, the word's top 13 bits, kept as the file holds them.
    #[field(skip)]
    #[br(calc = bit_field(metrics, 19, 13))]
    #[bw(ignore)]
    pub padding: u16,
}

/// The dynamic part of a font with [`ATTR_DYNAMIC`]: its own textures and each character's
/// source.
#[derive(FieldTable)]
#[field_table(record = "rGUIFont")]
#[binrw]
#[brw(little)]
#[br(import(char_num: u32))]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamicTextures {
    #[field(name = "mDynamicTextureNum", member_offset = 0x70)]
    pub texture_num: u32,
    /// `mDynamicTextureSize`: a `TEXTURE_SIZE`.
    #[field(name = "mDynamicTextureSize", member_offset = 0x70)]
    pub texture_size: u32,
    /// `mDynamicTextureFormat`: an `nDraw::FORMAT_TYPE`.
    #[field(name = "mDynamicTextureFormat", member_offset = 0x78)]
    pub texture_format: u32,
    #[field(name = "mDynamicTextureMisc", member_offset = 0x7c)]
    pub texture_misc: u32,
    /// `mpSourceChar`: one per character, in the characters' order.
    #[field(
        name = "mpSourceChar",
        kind = "SRC_CHAR[mCharNum]",
        member_offset = 0x80
    )]
    #[br(count = char_num)]
    pub source_chars: Vec<SourceChar>,
}

/// `rGUIFont::SRC_CHAR`: where a dynamic font's character comes from, and its links in the
/// layout lists. The 16-bit fields of each word are `u16`s, low half first.
#[derive(FieldTable)]
#[field_table(record = "rGUIFont::SRC_CHAR")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SourceChar {
    #[field(bits = "textureIndex:8, u:12, v:12", member_offset = 0)]
    #[br(temp)]
    #[bw(try_calc = place_word(*texture_index, *u, *v))]
    place: u32,
    #[field(skip)]
    #[br(calc = bit_field(place, 0, 8))]
    #[bw(ignore)]
    pub texture_index: u8,
    #[field(skip)]
    #[br(calc = bit_field(place, 8, 12))]
    #[bw(ignore)]
    pub u: u16,
    #[field(skip)]
    #[br(calc = bit_field(place, 20, 12))]
    #[bw(ignore)]
    pub v: u16,
    #[field(name = "index", kind = "u32 : 16", member_offset = 4)]
    pub index: u16,
    #[field(name = "padding", kind = "u32 : 16", member_offset = 4)]
    pub padding: u16,
    #[field(name = "layoutNext", kind = "u32 : 16", member_offset = 8)]
    pub layout_next: u16,
    #[field(name = "requestNext", kind = "u32 : 16", member_offset = 8)]
    pub request_next: u16,
}

impl Font {
    /// Each texture page's resource path as the load names it (`"%s_%02d%s"` over the path,
    /// the page's number and the suffix's text), with rTexture's extension: `mTextureNum` of
    /// them, or none for a dynamic font, which names no page.
    pub fn page_paths(&self) -> Vec<Text> {
        if self.attr & ATTR_DYNAMIC != 0 {
            return Vec::new();
        }
        let suffix = usize::try_from(self.suffix)
            .ok()
            .and_then(|suffix| SUFFIXES.get(suffix))
            .copied()
            .unwrap_or_default();
        (0..self.texture_num)
            .map(|page| {
                let mut path = self.texture_path.as_bytes().to_vec();
                path.extend_from_slice(
                    format!("_{page:02}{suffix}.{}", Texture::EXTENSION).as_bytes(),
                );
                Text::from(path.as_slice())
            })
            .collect()
    }
}

/// The path's bytes as text, refused when a NUL ends it before its length.
fn path_text(bytes: &[u8]) -> Result<Text, Error> {
    if bytes.contains(&0) {
        return Err(Error::Invalid {
            what: "mpTexturePath",
            why: "it holds a NUL before its length",
        });
    }
    Ok(Text::from(bytes))
}

/// A `CHAR`'s or `SRC_CHAR`'s second word: `textureIndex:8 u:12 v:12`.
fn place_word(texture_index: u8, u: u16, v: u16) -> Result<u32, Error> {
    pack_bits(&[
        bits("textureIndex", texture_index.into(), 8),
        bits("u", u.into(), 12),
        bits("v", v.into(), 12),
    ])
}

/// A `CHAR`'s third word: `offset:8 tw:12 th:12`.
fn size_word(offset: u8, tw: u16, th: u16) -> Result<u32, Error> {
    pack_bits(&[
        bits("offset", offset.into(), 8),
        bits("tw", tw.into(), 12),
        bits("th", th.into(), 12),
    ])
}

/// A `CHAR`'s fourth word: `w:12 descentIndex:4 isValid:1 requestLayout:1 invisible:1
/// padding:13`.
fn metrics_word(char: &FontChar) -> Result<u32, Error> {
    pack_bits(&[
        bits("w", char.w.into(), 12),
        bits("descentIndex", char.descent_index.into(), 4),
        bits("isValid", char.is_valid.into(), 1),
        bits("requestLayout", char.request_layout.into(), 1),
        bits("invisible", char.invisible.into(), 1),
        bits("padding", char.padding.into(), 13),
    ])
}

const fn bits(name: &'static str, value: u32, width: u32) -> Bits {
    Bits { name, value, width }
}

/// The dynamic part, refused unless `mAttr` announces it exactly when it is there and it has a
/// source character per character.
#[binrw::writer(writer, endian)]
#[expect(
    clippy::ref_option,
    reason = "binrw's writer takes the field by reference"
)]
fn write_dynamic(dynamic: &Option<DynamicTextures>, attr: u32, chars: usize) -> BinResult<()> {
    let pos = position(writer)?;
    let field = |why: &str| {
        refused(
            pos,
            Error::Field {
                record: "rGUIFont".to_owned(),
                field: "the dynamic part",
                why: why.to_owned(),
            },
        )
    };
    match (dynamic, attr & ATTR_DYNAMIC != 0) {
        (None, false) => Ok(()),
        (Some(dynamic), true) if dynamic.source_chars.len() == chars => {
            dynamic.write_options(writer, endian, ())
        }
        (Some(_), true) => Err(field("has a source character count other than mCharNum")),
        (Some(_), false) => Err(field("is there, but mAttr's ATTR_DYNAMIC bit is clear")),
        (None, true) => Err(field("is missing, but mAttr's ATTR_DYNAMIC bit is set")),
    }
}
