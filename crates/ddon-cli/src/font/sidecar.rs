//! `<name>.ddon.json`: what an rGUIFont holds that a BMFont descriptor has no place for, kept
//! beside the descriptor so that `font import` writes the font back byte for byte.
//!
//! It holds the header's words, the exact bits of `mMaxAscent`, `mMaxDescent` and each
//! `mpDescent` value (BMFont's `base` and `lineHeight` are integers), the texture path and
//! page count, each character's flags by its code, each page's texture file, size, coverage
//! and decoded pixels' hash, and the dynamic part of a font that has one.
//!
//! An rBrowserFont's sidecar names its class, and holds its version, its files with each
//! coverage page's hash, and each code whose glyph has no `id`, with its slot.

use crate::texture::{Coverage, PixelHash};
use ddon_client::Text;
use ddon_client::gui_font::{DynamicTextures, FontChar};
use serde::{Deserialize, Serialize};

/// The sidecar of one font.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Sidecar {
    /// `mVersion`.
    pub(super) version: u32,
    /// `mAttr`.
    pub(super) attr: u32,
    /// `mSuffix`.
    pub(super) suffix: u32,
    /// `mFontType`.
    #[serde(rename = "type")]
    pub(super) font_type: u32,
    /// `mFontSize`.
    pub(super) size: u32,
    /// `mMaxAscent`'s bits.
    pub(super) max_ascent_bits: u32,
    /// `mMaxDescent`'s bits.
    pub(super) max_descent_bits: u32,
    /// Each `mpDescent` value's bits, in the table's order.
    pub(super) descent_bits: Vec<u32>,
    /// `mpTexturePath`.
    pub(super) texture_path: Text,
    /// `mTextureNum`.
    pub(super) texture_num: u32,
    /// Each character's flags, in the font's order.
    pub(super) chars: Vec<CharFlags>,
    /// Each texture page, in page order.
    pub(super) pages: Vec<PageRecord>,
    /// The descriptor's values that are inferred rather than read, with their rule.
    #[serde(default)]
    pub(super) inferred: Inferred,
    /// The dynamic part, for a font with `ATTR_DYNAMIC`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) dynamic: Option<DynamicTextures>,
}

/// A character's `CHAR` fields a descriptor has no place for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CharFlags {
    pub(super) code: u32,
    #[serde(rename = "descentIndex")]
    pub(super) descent_index: u8,
    #[serde(rename = "isValid")]
    pub(super) is_valid: bool,
    #[serde(rename = "requestLayout")]
    pub(super) request_layout: bool,
    pub(super) invisible: bool,
    /// `padding`, the metrics word's top 13 bits.
    pub(super) pad: u16,
}

impl CharFlags {
    pub(super) const fn of(char: &FontChar) -> Self {
        Self {
            code: char.code,
            descent_index: char.descent_index,
            is_valid: char.is_valid,
            request_layout: char.request_layout,
            invisible: char.invisible,
            pad: char.padding,
        }
    }
}

/// One texture page as the export wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PageRecord {
    /// The texture's file name, as the font names it.
    pub(super) texture: String,
    /// The page's own size; its PNG is padded to the largest page's.
    pub(super) width: u32,
    pub(super) height: u32,
    /// Where the PNG holds the page's coverage.
    pub(super) coverage: CoverageName,
    /// The hash of the page's decoded pixels at its own size.
    pub(super) pixels_sha256: PixelHash,
}

/// [`Coverage`] as the sidecar names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum CoverageName {
    Colour,
    Alpha,
}

impl From<Coverage> for CoverageName {
    fn from(coverage: Coverage) -> Self {
        match coverage {
            Coverage::Colour => Self::Colour,
            Coverage::Alpha => Self::Alpha,
        }
    }
}

impl From<CoverageName> for Coverage {
    fn from(name: CoverageName) -> Self {
        match name {
            CoverageName::Colour => Self::Colour,
            CoverageName::Alpha => Self::Alpha,
        }
    }
}

/// The descriptor's inferred values and their rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Inferred {
    /// `yoffset`'s rule: no source states where a glyph's cell sits from the line's top.
    pub(super) yoffset: String,
}

impl Default for Inferred {
    fn default() -> Self {
        Self {
            yoffset: "inferred: round(maxAscent - (th - descent[descentIndex])), ties to even"
                .to_owned(),
        }
    }
}

/// What every sidecar holds: its class, which an rGUIFont's has none of.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(super) struct Class {
    #[serde(default)]
    pub(super) class: Option<String>,
}

/// The sidecar of an rBrowserFont: the files of the font, each page's hash, and the codes whose
/// glyph has no `id` in the descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BrowserSidecar {
    /// `rBrowserFont`.
    pub(super) class: String,
    /// `DATA_VERSION`.
    pub(super) version: u32,
    /// Each file of the font, in the descriptor's page order.
    pub(super) files: Vec<BrowserFileRecord>,
    /// Each code whose glyph has no `id`, in slot order: one that decodes to no character, or
    /// to a character an earlier slot's code decodes to.
    pub(super) codes: Vec<UnnamedCode>,
    /// The descriptor's values that are inferred rather than read, with their rule.
    pub(super) inferred: BrowserInferred,
}

/// One file of a browser font.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BrowserFileRecord {
    /// Its place in the font: 0 for `fontjpn00`, 1 for `fontjpn01`.
    pub(super) index: u32,
    /// Its file name without `.bft`.
    pub(super) name: String,
    /// The SHA-256 of each coverage page's values, one byte per texel, in page order.
    pub(super) coverage_sha256: Vec<String>,
}

/// A code whose glyph has no `id`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UnnamedCode {
    /// The Shift-JIS code.
    pub(super) code: u16,
    /// Its slot.
    pub(super) slot: u32,
    /// The character it decodes to, which an earlier slot's code has as its `id`; none when it
    /// decodes to no character.
    pub(super) character: Option<char>,
}

/// The browser font descriptor's inferred values and their rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct BrowserInferred {
    /// `xadvance`: no source states how far the browser moves after a glyph.
    pub(super) xadvance: String,
    /// `lineHeight` and `base`.
    pub(super) line: String,
}

impl Default for BrowserInferred {
    fn default() -> Self {
        Self {
            xadvance: "inferred: the glyph's width, 30".to_owned(),
            line: "inferred: lineHeight and base the glyph's height, 30".to_owned(),
        }
    }
}
