//! The font filters (`pFontFilter`, `rGUI::createFontFilter`): a stream of little-endian `u32`
//! words holding `fontFilterNum` filter records, followed by zero padding to the next multiple
//! of 16 bytes.
//!
//! Each filter begins with its class's DTI id (`0` skips two words, the id and a padding word),
//! followed by `mId` and the class's properties in `createParamProperty` order:
//!
//! - `cGUIFontFilterBorder` (5 words): `dtiId`, `mId`, `Type`, `Distance`, `Color`.
//! - `cGUIFontFilterGradationOverlay` (4 words): `dtiId`, `mId`, `Texture`.
//! - `cGUIFontFilterShadow` (5 words): `dtiId`, `mId`, `Distance`, `Rotation`, `Color`.
//! - `cGUIFontFilterTextureBlend` (5 words): `dtiId`, `mId`, `Type`, `Texture`.

use crate::Error;
use crate::core::model;

/// `cGUIFontFilterBorder`'s DTI id.
pub const BORDER: u32 = 0x6df3_ab1e;
/// `cGUIFontFilterGradationOverlay`'s DTI id.
pub const GRADATION_OVERLAY: u32 = 0x7721_4222;
/// `cGUIFontFilterShadow`'s DTI id.
pub const SHADOW: u32 = 0x5f70_4244;
/// `cGUIFontFilterTextureBlend`'s DTI id.
pub const TEXTURE_BLEND: u32 = 0x5863_e885;
/// The section's alignment.
const ALIGN: usize = 16;

/// A font filter's texture property: a resource DTI id and a string-pool offset, each
/// `0xffffffff` for none.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureRef {
    /// The texture resource's DTI id, `0xffffffff` for none.
    pub dti_id: u32,
    /// The texture path's offset in the string pool, `0xffffffff` for none.
    pub path_offset: u32,
}

/// `cGUIFontFilterBorder`: an outline around the glyphs.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Border {
    /// `mId`: the filter's id.
    pub id: u32,
    /// `Type` (`TYPE_U32`, 4-bit raw word).
    pub border_type: u32,
    /// `Distance` (`TYPE_S32`, signed 12-bit raw word).
    pub distance: i32,
    /// `Color` (`TYPE_COLOR`, RGBA `MtColor`).
    pub color: u32,
}

/// `cGUIFontFilterGradationOverlay`: a gradient texture overlaid on the glyphs.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GradationOverlay {
    /// `mId`: the filter's id.
    pub id: u32,
    /// `Texture`: the gradient texture.
    pub texture: TextureRef,
}

/// `cGUIFontFilterShadow`: a drop shadow behind the glyphs.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shadow {
    /// `mId`: the filter's id.
    pub id: u32,
    /// `Distance` (`TYPE_U32`, 12-bit raw word).
    pub distance: u32,
    /// `Rotation` (`TYPE_U32`, 10-bit raw word).
    pub rotation: u32,
    /// `Color` (`TYPE_COLOR`, RGBA `MtColor`).
    pub color: u32,
}

/// `cGUIFontFilterTextureBlend`: a texture blended over the glyphs.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureBlend {
    /// `mId`: the filter's id.
    pub id: u32,
    /// `Type` (`TYPE_U32`, 4-bit raw word).
    pub blend_type: u32,
    /// `Texture`: the blended texture.
    pub texture: TextureRef,
}

/// One font filter record in `rGUI::createFontFilter`'s word stream.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontFilter {
    /// `cGUIFontFilterBorder`.
    Border(Border),
    /// `cGUIFontFilterGradationOverlay`.
    GradationOverlay(GradationOverlay),
    /// `cGUIFontFilterShadow`.
    Shadow(Shadow),
    /// `cGUIFontFilterTextureBlend`.
    TextureBlend(TextureBlend),
    /// A zero `dtiId` slot: the zero id and one padding word.
    Empty { padding: u32 },
}

fn next_word(words: &[u32], at: &mut usize) -> Result<u32, Error> {
    let word = *words.get(*at).ok_or(Error::Truncated {
        what: "the font filters",
        at: *at * 4,
    })?;
    *at += 1;
    Ok(word)
}

fn read_texture(words: &[u32], at: &mut usize) -> Result<TextureRef, Error> {
    Ok(TextureRef {
        dti_id: next_word(words, at)?,
        path_offset: next_word(words, at)?,
    })
}

/// `count` font filters read from the section `bytes`, followed by zero padding to the next
/// multiple of 16 bytes.
pub(crate) fn read(bytes: &[u8], count: u32) -> Result<Vec<FontFilter>, Error> {
    let (chunks, rest) = bytes.as_chunks::<4>();
    if !rest.is_empty() {
        return Err(Error::Truncated {
            what: "the font filters' words",
            at: bytes.len() - rest.len(),
        });
    }
    let words: Vec<u32> = chunks
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect();
    let mut at = 0usize;
    let mut filters = Vec::new();
    for _ in 0..count {
        let dti_id = next_word(&words, &mut at)?;
        let filter = match dti_id {
            0 => FontFilter::Empty {
                padding: next_word(&words, &mut at)?,
            },
            BORDER => FontFilter::Border(Border {
                id: next_word(&words, &mut at)?,
                border_type: next_word(&words, &mut at)?,
                distance: next_word(&words, &mut at)?.cast_signed(),
                color: next_word(&words, &mut at)?,
            }),
            GRADATION_OVERLAY => FontFilter::GradationOverlay(GradationOverlay {
                id: next_word(&words, &mut at)?,
                texture: read_texture(&words, &mut at)?,
            }),
            SHADOW => FontFilter::Shadow(Shadow {
                id: next_word(&words, &mut at)?,
                distance: next_word(&words, &mut at)?,
                rotation: next_word(&words, &mut at)?,
                color: next_word(&words, &mut at)?,
            }),
            TEXTURE_BLEND => FontFilter::TextureBlend(TextureBlend {
                id: next_word(&words, &mut at)?,
                blend_type: next_word(&words, &mut at)?,
                texture: read_texture(&words, &mut at)?,
            }),
            other => {
                return Err(Error::Field {
                    record: "the font filters".to_owned(),
                    field: "dtiId",
                    why: format!("unknown font filter class 0x{other:08x}"),
                });
            }
        };
        filters.push(filter);
    }
    let end = at * 4;
    let aligned = end.next_multiple_of(ALIGN);
    if bytes.len() != aligned {
        return Err(Error::Field {
            record: "the font filters".to_owned(),
            field: "length",
            why: format!(
                "ends at 0x{end:x}, padded to 0x{aligned:x}, but the section has 0x{:x} bytes",
                bytes.len()
            ),
        });
    }
    if let Some(offset) = bytes
        .get(end..aligned)
        .and_then(|pad| pad.iter().position(|byte| *byte != 0))
    {
        return Err(Error::NonZero {
            what: "the font filters' padding",
            at: end + offset,
        });
    }
    Ok(filters)
}

/// The section bytes for `filters`, zero-padded to the next multiple of 16 bytes.
pub(crate) fn lay_out(filters: &[FontFilter]) -> Vec<u8> {
    let mut words = Vec::new();
    for filter in filters {
        match *filter {
            FontFilter::Border(border) => words.extend_from_slice(&[
                BORDER,
                border.id,
                border.border_type,
                border.distance.cast_unsigned(),
                border.color,
            ]),
            FontFilter::GradationOverlay(overlay) => words.extend_from_slice(&[
                GRADATION_OVERLAY,
                overlay.id,
                overlay.texture.dti_id,
                overlay.texture.path_offset,
            ]),
            FontFilter::Shadow(shadow) => words.extend_from_slice(&[
                SHADOW,
                shadow.id,
                shadow.distance,
                shadow.rotation,
                shadow.color,
            ]),
            FontFilter::TextureBlend(blend) => words.extend_from_slice(&[
                TEXTURE_BLEND,
                blend.id,
                blend.blend_type,
                blend.texture.dti_id,
                blend.texture.path_offset,
            ]),
            FontFilter::Empty { padding } => words.extend_from_slice(&[0, padding]),
        }
    }
    let mut bytes: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
    bytes.resize(bytes.len().next_multiple_of(ALIGN), 0);
    bytes
}

/// The string-pool offsets named by `filters`' texture properties.
pub(crate) fn texture_path_offsets(
    filters: &[FontFilter],
) -> impl Iterator<Item = (&'static str, u32)> {
    filters.iter().filter_map(|filter| match filter {
        FontFilter::GradationOverlay(overlay) => Some(("FONT_FILTER", overlay.texture.path_offset)),
        FontFilter::TextureBlend(blend) => Some(("FONT_FILTER", blend.texture.path_offset)),
        FontFilter::Border(_) | FontFilter::Shadow(_) | FontFilter::Empty { .. } => None,
    })
}
