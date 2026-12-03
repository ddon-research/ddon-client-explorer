//! An rGUIFont's characters as an AngelCode BMFont descriptor, and back.
//!
//! A character's `id` is its `code`, `x` and `y` its `u` and `v`, `width` and `height` its `tw`
//! and `th`, `xoffset` its `offset`, `xadvance` its `w` and `page` its `textureIndex`. The
//! font's `base` is `mMaxAscent` and its `lineHeight` `mMaxAscent + mMaxDescent`, rounded.
//! `yoffset`, the cell's top below the line's, is inferred: `mMaxAscent - (th - descent)`, the
//! descent the character's `descentIndex` picks, rounded with ties to even.
//!
//! Back, a character keeps its sidecar flags by its code; its `descentIndex` is the sidecar's
//! when that gives its `yoffset`, else the first descent that does, else a new descent
//! appended to the table, up to the sixteen a 4-bit index reaches.

use super::sidecar::{CharFlags, Sidecar};
use super::{FontError, Warning};
use bmfont_rs::{Char, Charset, Chnl, Common, Info, Packing, Padding, Spacing};
use ddon_client::gui_font::{Font, FontChar};
use ddon_client::tbl2::types::F32;
use std::collections::BTreeMap;

/// The most values `mpDescent` may hold: `descentIndex` is four bits.
const DESCENTS: usize = 16;
/// The largest `u`, `v`, `tw`, `th` and `w`: twelve bits each.
const TWELVE_BITS: u16 = 4095;
/// The most texture pages a font may have.
pub(super) const PAGES: usize = 255;

/// What the descriptor's header shows of a font's pages.
pub(super) struct PageSet<'a> {
    /// The PNG file of each page, in page order.
    pub(super) files: &'a [String],
    /// The pages' padded size: the largest page's width and height.
    pub(super) width: u32,
    pub(super) height: u32,
    /// Whether every page holds its coverage in alpha over white.
    pub(super) white: bool,
}

/// A descriptor's face and line: what its `info` and `common` say beside the pages.
pub(super) struct Face<'a> {
    pub(super) name: &'a str,
    pub(super) size: u32,
    pub(super) line_height: u16,
    pub(super) base: u16,
}

/// `font`'s descriptor, its face named `name`.
pub(super) fn descriptor(font: &Font, name: &str, pages: &PageSet<'_>) -> bmfont_rs::Font {
    let face = Face {
        name,
        size: font.font_size,
        line_height: clamped(rounded(font.max_ascent + font.max_descent)),
        base: clamped(rounded(font.max_ascent)),
    };
    let chars = font
        .chars
        .iter()
        .map(|char| Char {
            id: char.code,
            x: char.u,
            y: char.v,
            width: char.tw,
            height: char.th,
            xoffset: i16::from(char.offset),
            yoffset: yoffset(font.max_ascent, char.th, descent(&font.descents, char)),
            xadvance: i16::try_from(char.w).unwrap_or(i16::MAX),
            page: char.texture_index,
            chnl: Chnl::ALL,
        })
        .collect();
    described(&face, pages, chars)
}

/// The descriptor of `chars` on `pages`, its face and line `face`'s.
pub(super) fn described(face: &Face<'_>, pages: &PageSet<'_>, chars: Vec<Char>) -> bmfont_rs::Font {
    let colour = if pages.white {
        Packing::One
    } else {
        Packing::Glyph
    };
    let info = Info {
        face: face.name.to_owned(),
        size: i16::try_from(face.size).unwrap_or(i16::MAX),
        bold: false,
        italic: false,
        charset: Charset::Null,
        unicode: true,
        stretch_h: 100,
        smooth: true,
        aa: 1,
        padding: Padding::default(),
        spacing: Spacing::default(),
        outline: 0,
    };
    let common = Common {
        line_height: face.line_height,
        base: face.base,
        scale_w: u16::try_from(pages.width).unwrap_or(u16::MAX),
        scale_h: u16::try_from(pages.height).unwrap_or(u16::MAX),
        pages: u16::try_from(pages.files.len()).unwrap_or(u16::MAX),
        packed: false,
        alpha_chnl: Packing::Glyph,
        red_chnl: colour,
        green_chnl: colour,
        blue_chnl: colour,
    };
    bmfont_rs::Font::new(info, common, pages.files.to_vec(), chars, Vec::new())
}

/// The characters and descents a descriptor and its sidecar give.
pub(super) struct Characters {
    pub(super) chars: Vec<FontChar>,
    pub(super) descents: Vec<F32>,
    pub(super) warnings: Vec<Warning>,
}

/// The characters of `descriptor`, sorted by code, with their flags from `sidecar`.
pub(super) fn characters(
    descriptor: &bmfont_rs::Font,
    sidecar: &Sidecar,
) -> Result<Characters, FontError> {
    let max_ascent = f32::from_bits(sidecar.max_ascent_bits);
    let flags: BTreeMap<u32, &CharFlags> = sidecar
        .chars
        .iter()
        .map(|flags| (flags.code, flags))
        .collect();
    let mut descents: Vec<F32> = sidecar
        .descent_bits
        .iter()
        .map(|bits| F32(f32::from_bits(*bits)))
        .collect();
    let mut warnings = Vec::new();
    if !descriptor.kernings.is_empty() {
        warnings.push(Warning::KerningDropped(descriptor.kernings.len()));
    }
    let mut sorted: Vec<&Char> = descriptor.chars.iter().collect();
    sorted.sort_by_key(|char| char.id);
    if let Some(pair) = sorted.windows(2).find(|pair| pair[0].id == pair[1].id) {
        return Err(FontError::DuplicateCode(pair[0].id));
    }
    let mut chars = Vec::with_capacity(sorted.len());
    for char in sorted {
        let code = char.id;
        let offset = if char.xoffset < 0 {
            warnings.push(Warning::NegativeXoffset {
                code,
                xoffset: char.xoffset,
            });
            0
        } else {
            u8::try_from(char.xoffset).map_err(|_| past(code, "xoffset", char.xoffset, 255))?
        };
        let th = twelve_bits(code, "height", char.height)?;
        let kept = flags.get(&code).copied();
        let before = descents.len();
        let descent_index = descent_index(&mut descents, max_ascent, th, char.yoffset, kept, code)?;
        if let Some(appended) = descents.get(before) {
            warnings.push(Warning::DescentAppended {
                code,
                descent: appended.0.to_bits(),
            });
        }
        chars.push(FontChar {
            code,
            texture_index: char.page,
            u: twelve_bits(code, "x", char.x)?,
            v: twelve_bits(code, "y", char.y)?,
            offset,
            tw: twelve_bits(code, "width", char.width)?,
            th,
            w: u16::try_from(char.xadvance)
                .ok()
                .filter(|w| *w <= TWELVE_BITS)
                .ok_or_else(|| past(code, "xadvance", char.xadvance, TWELVE_BITS))?,
            descent_index,
            is_valid: kept.is_some_and(|flags| flags.is_valid),
            request_layout: kept.is_some_and(|flags| flags.request_layout),
            invisible: kept.is_some_and(|flags| flags.invisible),
            padding: kept.map_or(0, |flags| flags.pad),
        });
    }
    Ok(Characters {
        chars,
        descents,
        warnings,
    })
}

/// The character's `descentIndex`: the sidecar's when it gives `yoffset`, else the first
/// descent that does, else a new descent appended (inferred from `yoffset`'s rule), refused
/// past the sixteenth.
fn descent_index(
    descents: &mut Vec<F32>,
    max_ascent: f32,
    th: u16,
    wanted: i16,
    kept: Option<&CharFlags>,
    code: u32,
) -> Result<u8, FontError> {
    let gives = |descent: f32| yoffset(max_ascent, th, descent) == wanted;
    if let Some(flags) = kept {
        let value = descents
            .get(usize::from(flags.descent_index))
            .map_or(0.0, |descent| descent.0);
        if gives(value) {
            return Ok(flags.descent_index);
        }
    }
    if let Some(index) = descents.iter().position(|descent| gives(descent.0)) {
        return u8::try_from(index).map_err(|_| FontError::Descents { code });
    }
    if descents.len() >= DESCENTS {
        return Err(FontError::Descents { code });
    }
    // inferred: the descent `yoffset`'s rule gives back: th - maxAscent + yoffset.
    descents.push(F32(f32::from(th) - max_ascent + f32::from(wanted)));
    u8::try_from(descents.len() - 1).map_err(|_| FontError::Descents { code })
}

/// The descent `char`'s `descentIndex` picks; none (zero) past the table.
fn descent(descents: &[F32], char: &FontChar) -> f32 {
    descents
        .get(usize::from(char.descent_index))
        .map_or(0.0, |descent| descent.0)
}

/// `yoffset`'s inferred rule: `maxAscent - (th - descent)`, rounded with ties to even.
fn yoffset(max_ascent: f32, th: u16, descent: f32) -> i16 {
    let value = rounded(max_ascent - (f32::from(th) - descent));
    i16::try_from(value).unwrap_or(if value < 0 { i16::MIN } else { i16::MAX })
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the value is rounded and clamped to i32's range first; a NaN becomes 0"
)]
fn rounded(value: f32) -> i32 {
    // i32's bounds as f32 are exact powers of two.
    value
        .round_ties_even()
        .clamp(-2_147_483_648.0, 2_147_483_520.0) as i32
}

fn clamped(value: i32) -> u16 {
    u16::try_from(value.max(0)).unwrap_or(u16::MAX)
}

fn twelve_bits(code: u32, field: &'static str, value: u16) -> Result<u16, FontError> {
    if value <= TWELVE_BITS {
        Ok(value)
    } else {
        Err(past(code, field, value, TWELVE_BITS))
    }
}

fn past(code: u32, field: &'static str, value: impl Into<i64>, max: u16) -> FontError {
    FontError::Range {
        code,
        field,
        value: value.into(),
        max,
    }
}
