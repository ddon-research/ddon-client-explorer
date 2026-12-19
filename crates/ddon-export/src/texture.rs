//! An rTexture's pixels: as a DDS file, every level as stored ([`to_dds`]); as RGBA images, one
//! per array layer of a mip level, through the channel transform MT's own formats need
//! ([`Pixels::images_as`]) or as PNG files ([`to_png`]); and a texture with its pixels from a
//! DDS file or PNG images ([`import`]), each labelled with how close it is ([`Fidelity`]).
//!
//! [`decode_png`] is the codec a renderer that takes encoded images decodes a PNG with.

mod format;
mod gpu;
mod import;

pub use format::{ConvertError, Coverage, Extent, MtFormat, Pixels, Transform, codec};
pub use gpu::{CompressedFormat, GpuTexture, decode_bc_to_rgba8};

use ddon_client::Layout;
use ddon_client::texture::{Image, Texture};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// What [`import`] reads a texture's pixels from.
#[derive(Debug, Clone, Copy)]
pub enum Picture<'a> {
    /// A DDS file, its levels the blocks as stored.
    Dds(&'a [u8]),
    /// One PNG file per array layer, as [`to_png`] writes them.
    Png(Pngs<'a>),
}

/// The PNG files of a texture's array layers.
#[derive(Debug, Clone, Copy)]
pub struct Pngs<'a> {
    /// One PNG file per array layer, in layer order.
    pub files: &'a [Vec<u8>],
    /// The pixel hash recorded beside each file, in the same order; a file with none, or a
    /// list shorter than the files, is encoded.
    pub recorded: &'a [Option<PixelHash>],
    /// Where the files hold a font page's coverage.
    pub coverage: Coverage,
}

/// How the pixels of an imported texture relate to its picture's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fidelity {
    /// The picture's blocks, byte for byte.
    Stored,
    /// The `like` texture's own bytes: every PNG decodes to its recorded hash and to the
    /// pixels the texture shows.
    Unchanged,
    /// Encoded from the picture's colours: close to them, not byte for byte.
    Encoded,
    /// Encoded from the picture's colours through the inverse of a channel transform that is
    /// inferred, not cited: close to them, not byte for byte.
    Inferred,
}

impl std::fmt::Display for Fidelity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Stored => "stored: the DDS's blocks byte for byte",
            Self::Unchanged => {
                "unchanged: every PNG has its recorded pixels, so the texture's bytes are kept"
            }
            Self::Encoded => "encoded: lossy, not byte for byte",
            Self::Inferred => {
                "encoded through an inferred channel transform's inverse: lossy, not byte for byte"
            }
        })
    }
}

/// A texture [`import`] built.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    /// The texture.
    pub texture: Texture,
    /// Its format's name, without `FORMAT_`.
    pub format: &'static str,
    /// How its pixels relate to the picture's.
    pub fidelity: Fidelity,
}

/// A decoded image's hash, in lowercase hex: SHA-256 over the image's width and height (`u32`,
/// little-endian) and its RGBA bytes, row after row, so it names the decoded pixels whatever
/// the PNG's compression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PixelHash(pub String);

impl PixelHash {
    /// The hash of `image`'s pixels.
    #[must_use]
    pub fn of(image: &RgbaImage) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(image.width().to_le_bytes());
        hasher.update(image.height().to_le_bytes());
        hasher.update(image.as_raw());
        Self(base16ct::lower::encode_string(&hasher.finalize()))
    }
}

/// Sidecar JSON recorded beside an exported PNG (`{"pixels_sha256": "<64 hex digits>"}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PngPixelSidecar {
    /// Decoded pixel hash matching [`PixelHash::of`].
    pub pixels_sha256: PixelHash,
}

impl PngPixelSidecar {
    /// Encodes the pixel-hash sidecar JSON for `image`.
    ///
    /// # Errors
    ///
    /// [`ConvertError::Codec`] if JSON serialization fails.
    pub fn encode(image: &RgbaImage) -> Result<Vec<u8>, ConvertError> {
        serde_json::to_vec(&Self {
            pixels_sha256: PixelHash::of(image),
        })
        .map_err(|error| ConvertError::Codec(error.to_string()))
    }

    /// Decodes a pixel-hash sidecar JSON payload into its [`PixelHash`].
    ///
    /// # Errors
    ///
    /// [`ConvertError::Codec`] if JSON parsing fails or unknown fields are present.
    pub fn decode(json: &[u8]) -> Result<PixelHash, ConvertError> {
        serde_json::from_slice::<Self>(json)
            .map(|sidecar| sidecar.pixels_sha256)
            .map_err(|error| ConvertError::Codec(error.to_string()))
    }
}

/// `like` with its pixels from `picture`: a DDS's levels as they are, with its size and level
/// count; PNG images encoded to `like`'s format, size and levels, or `like` itself when they
/// are unchanged. Every other header field, the SH factors and the version are `like`'s.
///
/// # Errors
///
/// [`ConvertError`] where the picture does not fit `like` or does not decode.
pub fn import(
    picture: Picture<'_>,
    like: &Texture,
    layout: Layout,
) -> Result<Imported, ConvertError> {
    let like_image = image_of(like)?;
    let format = MtFormat::of_header(&like_image.header, layout)?;
    let (image, fidelity) = match picture {
        Picture::Dds(dds) => (import::from_dds(dds, like_image, layout)?, Fidelity::Stored),
        Picture::Png(pngs) => {
            pngs.coverage.check(format)?;
            let images = pngs
                .files
                .iter()
                .map(|png| decode_png(png))
                .collect::<Result<Vec<_>, _>>()?;
            if unchanged(&images, pngs, like_image, layout) {
                return Ok(Imported {
                    texture: like.clone(),
                    format: format.name,
                    fidelity: Fidelity::Unchanged,
                });
            }
            let image = import::from_png(&images, like_image, layout, pngs.coverage)?;
            (image, Fidelity::Encoded)
        }
    };
    let texture = if matches!(like, Texture::Va09d(_)) {
        Texture::Va09d(image)
    } else {
        Texture::V209d(image)
    };
    Ok(Imported {
        texture,
        format: format.name,
        fidelity,
    })
}

/// Whether every image has a recorded hash, decodes to it, and shows what `like`'s mip 0
/// shows with the same coverage.
fn unchanged(images: &[RgbaImage], pngs: Pngs<'_>, like: &Image, layout: Layout) -> bool {
    let Ok((_, shown)) = Pixels::decode_mip(like, layout, 0, pngs.coverage) else {
        return false;
    };
    images.len() == shown.len()
        && pngs.recorded.len() == images.len()
        && images
            .iter()
            .zip(&shown)
            .zip(pngs.recorded)
            .all(|((image, shown), recorded)| {
                let hash = PixelHash::of(image);
                recorded.as_ref() == Some(&hash) && PixelHash::of(shown) == hash
            })
}

/// The texture's pixels as a DDS file, every level as stored.
///
/// # Errors
///
/// [`ConvertError`] where the texture's format or sizes do not convert.
pub fn to_dds(texture: &Texture, layout: Layout) -> Result<Vec<u8>, ConvertError> {
    Pixels::of(image_of(texture)?, layout)?.dds()
}

/// Mip `mip` of each array layer as a PNG file, through its format's channel transform, with
/// its coverage where `coverage` puts it.
///
/// # Errors
///
/// [`ConvertError`] where the texture does not decode or the mip is past its levels.
pub fn to_png(
    texture: &Texture,
    layout: Layout,
    mip: u32,
    coverage: Coverage,
) -> Result<Vec<Vec<u8>>, ConvertError> {
    Pixels::decode_mip(image_of(texture)?, layout, mip, coverage)?
        .1
        .iter()
        .map(encode_png)
        .collect()
}

/// A PNG file's pixels.
///
/// # Errors
///
/// [`ConvertError::Codec`] where the file does not decode.
pub fn decode_png(png: &[u8]) -> Result<RgbaImage, ConvertError> {
    image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map(|image| image.to_rgba8())
        .map_err(codec)
}

/// The image of a version with a layout.
///
/// # Errors
///
/// [`ConvertError::Version`] for a version kept as bytes.
pub const fn image_of(texture: &Texture) -> Result<&Image, ConvertError> {
    match texture {
        Texture::V209d(image) | Texture::Va09d(image) => Ok(image),
        Texture::Unknown { version, .. } => Err(ConvertError::Version(*version)),
    }
}

/// `image` as a PNG file.
///
/// # Errors
///
/// [`ConvertError::Codec`] if PNG encoding fails.
pub fn encode_png(image: &RgbaImage) -> Result<Vec<u8>, ConvertError> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Png)
        .map_err(|error| ConvertError::Codec(error.to_string()))?;
    let mut out = bytes.into_inner();
    out.shrink_to_fit();
    Ok(out)
}

/// Extracts `texture` into a [`GpuTexture`] for direct GPU upload, choosing the first mip level
/// fitting `max_side` when given.
///
/// # Errors
///
/// [`ConvertError`] where the texture does not read or decode.
pub fn gpu_texture(
    texture: &Texture,
    layout: Layout,
    max_side: Option<u32>,
) -> Result<GpuTexture, ConvertError> {
    gpu::extract_gpu_texture(image_of(texture)?, layout, max_side)
}

/// Raw interleaved 8-bit RGBA pixels of `width` by `height` encoded as a PNG file.
///
/// # Errors
///
/// [`ConvertError::RgbaLength`] if the pixel buffer length does not match `width × height × 4`,
/// or [`ConvertError::Codec`] if PNG encoding fails.
pub fn encode_rgba_png(width: u32, height: u32, rgba: Vec<u8>) -> Result<Vec<u8>, ConvertError> {
    let image = RgbaImage::from_raw(width, height, rgba)
        .ok_or(ConvertError::RgbaLength { width, height })?;
    encode_png(&image)
}
