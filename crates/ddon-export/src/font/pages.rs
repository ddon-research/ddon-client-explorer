//! A font's texture pages as PNG images and back.
//!
//! Out, each page's mip 0 is shown with its coverage in alpha over white where its format
//! holds the coverage in luma (`BCX_YCCA`), in its colours otherwise, and padded to the
//! largest page's size, since a descriptor has one page size. The sidecar records each page's
//! own size and its pixels' hash.
//!
//! Back, each PNG is cut to its page's recorded size and goes through `texture`'s PNG import
//! with the recorded hash: an unchanged page keeps its texture's bytes, a changed one is
//! encoded to its texture's format. A page past the recorded ones is encoded to the first
//! page's format at its PNG's size.
//!
//! A coverage page, one value from 0 to 15 per texel, is a white image with the coverage in
//! alpha at 17 steps per level, and comes back exactly from an alpha that is a multiple of 17.

use super::FontError;
use super::sidecar::{CoverageName, PageRecord};
use crate::texture::{self, Coverage, Fidelity, Picture, PixelHash, Pngs, image_of};
use crate::texture::{MtFormat, Pixels, Transform, codec};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::texture::{Image, Texture};
use image::{Rgba, RgbaImage};

/// One page shown as an image.
pub(super) struct Shown {
    pub(super) image: RgbaImage,
    pub(super) coverage: Coverage,
}

/// Mip 0 of `page`, with its coverage in alpha where its format holds it in luma.
pub(super) fn shown(page: &Texture, file: &str, layout: Layout) -> Result<Shown, FontError> {
    let error = |error| FontError::page(file, error);
    let image = image_of(page).map_err(error)?;
    let format = MtFormat::of_header(&image.header, layout).map_err(error)?;
    let coverage = coverage_of(format);
    let mut images = Pixels::of(image, layout)
        .and_then(|pixels| pixels.images_as(0, coverage))
        .map_err(error)?;
    if images.len() != 1 {
        return Err(FontError::Layers {
            file: file.to_owned(),
            layers: images.len(),
        });
    }
    let image = images.remove(0);
    Ok(Shown { image, coverage })
}

/// Where a page in `format` shows its coverage.
fn coverage_of(format: MtFormat) -> Coverage {
    if format.transform == Transform::YCoCg {
        Coverage::Alpha
    } else {
        Coverage::Colour
    }
}

/// `shown` padded to `width` by `height` with clear pixels, as a PNG file.
pub(super) fn padded_png(shown: &Shown, width: u32, height: u32) -> Result<Vec<u8>, String> {
    let clear = match shown.coverage {
        Coverage::Alpha => Rgba([u8::MAX, u8::MAX, u8::MAX, 0]),
        Coverage::Colour => Rgba([0, 0, 0, 0]),
    };
    if shown.image.dimensions() == (width, height) {
        return texture::encode_png(&shown.image);
    }
    let mut padded = RgbaImage::from_pixel(width, height, clear);
    image::imageops::replace(&mut padded, &shown.image, 0, 0);
    texture::encode_png(&padded)
}

/// The step from one coverage level to the next in a PNG's alpha: 255 / 15.
const LEVEL: u8 = 17;

/// A coverage page, `side` by `side` values from 0 to 15, as a white image with the coverage
/// in alpha, `value * 17`.
pub(super) fn coverage_image(values: &[u8], side: u32) -> Result<RgbaImage, String> {
    let mut pixels = vec![u8::MAX; values.len() * 4];
    for (pixel, value) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(values) {
        pixel[3] = value.saturating_mul(LEVEL);
    }
    RgbaImage::from_raw(side, side, pixels)
        .ok_or_else(|| format!("{} coverage values for {side} by {side}", values.len()))
}

/// A coverage page's values from its image's alpha, `alpha / 17`, refused at the first pixel
/// whose alpha is not a multiple of 17.
pub(super) fn coverage_values(image: &RgbaImage, file: &str) -> Result<Vec<u8>, FontError> {
    let pixels = image.as_raw().as_chunks::<4>().0;
    match pixels.iter().position(|pixel| pixel[3] % LEVEL != 0) {
        None => Ok(pixels.iter().map(|pixel| pixel[3] / LEVEL).collect()),
        Some(at) => {
            let width = usize::try_from(image.width()).unwrap_or(1).max(1);
            let coordinate = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
            Err(FontError::Level {
                file: file.to_owned(),
                x: coordinate(at % width),
                y: coordinate(at / width),
                alpha: pixels.get(at).map_or(0, |pixel| pixel[3]),
            })
        }
    }
}

/// A page's PNG file decoded, refused when it is not `side` by `side`.
pub(super) fn decoded(png: &[u8], file: &str, side: u32) -> Result<RgbaImage, FontError> {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|error| FontError::page(file, codec(error)))?
        .to_rgba8();
    let (width, height) = image.dimensions();
    if (width, height) != (side, side) {
        return Err(FontError::PngSize {
            file: file.to_owned(),
            found: texture::Extent { width, height },
            expected: texture::Extent {
                width: side,
                height: side,
            },
        });
    }
    Ok(image)
}

/// The record of a page shown as `shown`.
pub(super) fn record(texture: &str, shown: &Shown) -> PageRecord {
    PageRecord {
        texture: texture.to_owned(),
        width: shown.image.width(),
        height: shown.image.height(),
        coverage: CoverageName::from(shown.coverage),
        pixels_sha256: PixelHash::of(&shown.image),
    }
}

/// A page written back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedPage {
    /// The texture's file name, as the font names it.
    pub file: String,
    /// The texture file.
    pub bytes: Vec<u8>,
    /// How its pixels relate to its PNG's.
    pub fidelity: Fidelity,
}

/// A page's inputs for [`page`].
pub(super) struct PageInput<'a> {
    /// The texture's file name.
    pub(super) file: &'a str,
    pub(super) png: &'a [u8],
    /// The page as the export recorded it; `None` for a new page.
    pub(super) recorded: Option<&'a PageRecord>,
    /// The page's texture file as it was; `None` for a new page.
    pub(super) original: Option<&'a [u8]>,
    /// The first page's texture, whose format a new page takes.
    pub(super) first: Option<&'a Texture>,
}

/// One page from its PNG.
pub(super) fn page(input: &PageInput<'_>, layout: Layout) -> Result<ImportedPage, FontError> {
    let file = input.file;
    let error = |error| FontError::page(file, error);
    let decoded = image::load_from_memory_with_format(input.png, image::ImageFormat::Png)
        .map_err(|error| FontError::page(file, codec(error)))?
        .to_rgba8();
    let original = input
        .original
        .map(|bytes| Texture::read(bytes, layout))
        .transpose()
        .map_err(|error| FontError::File(format!("{file}: {error}")))?;
    let (like, cut, coverage) = match (input.recorded, &original) {
        (Some(recorded), Some(original)) => {
            let cut = cut(&decoded, recorded, file)?;
            (original.clone(), cut, Coverage::from(recorded.coverage))
        }
        (Some(_), None) => return Err(FontError::MissingTexture(file.to_owned())),
        (None, _) => {
            let first = input
                .first
                .ok_or_else(|| FontError::MissingTexture(file.to_owned()))?;
            let like = sized_like(first, decoded.width(), decoded.height(), file)?;
            let format = MtFormat::of_header(&image_of(&like).map_err(error)?.header, layout)
                .map_err(error)?;
            (like, None, coverage_of(format))
        }
    };
    let png = match &cut {
        Some(cut) => texture::encode_png(cut).map_err(|why| FontError::page(file, codec(why)))?,
        None => input.png.to_vec(),
    };
    let recorded = [input.recorded.map(|record| record.pixels_sha256.clone())];
    let picture = Picture::Png(Pngs {
        files: std::slice::from_ref(&png),
        recorded: &recorded,
        coverage,
    });
    let imported = texture::import(picture, &like, layout).map_err(error)?;
    let bytes = match (imported.fidelity, input.original) {
        (Fidelity::Unchanged, Some(original)) => original.to_vec(),
        _ => imported
            .texture
            .write(layout)
            .map_err(|error| FontError::File(format!("{file}: {error}")))?,
    };
    Ok(ImportedPage {
        file: file.to_owned(),
        bytes,
        fidelity: imported.fidelity,
    })
}

/// `decoded` cut to the recorded page's size, or `None` when it is that size already.
fn cut(
    decoded: &RgbaImage,
    recorded: &PageRecord,
    file: &str,
) -> Result<Option<RgbaImage>, FontError> {
    let (width, height) = decoded.dimensions();
    if (width, height) == (recorded.width, recorded.height) {
        return Ok(None);
    }
    if width < recorded.width || height < recorded.height {
        return Err(FontError::PngSize {
            file: file.to_owned(),
            found: texture::Extent { width, height },
            expected: texture::Extent {
                width: recorded.width,
                height: recorded.height,
            },
        });
    }
    Ok(Some(
        image::imageops::crop_imm(decoded, 0, 0, recorded.width, recorded.height).to_image(),
    ))
}

/// `first` at `width` by `height`, with no more mip levels than that size has.
fn sized_like(first: &Texture, width: u32, height: u32, file: &str) -> Result<Texture, FontError> {
    let image = image_of(first).map_err(|error| FontError::page(file, error))?;
    let size = |value: u32| {
        u16::try_from(value).map_err(|_| FontError::PngSize {
            file: file.to_owned(),
            found: texture::Extent { width, height },
            expected: texture::Extent {
                width: u32::from(image.header.width),
                height: u32::from(image.header.height),
            },
        })
    };
    let mut header = image.header;
    header.width = size(width)?;
    header.height = size(height)?;
    let chain = u8::try_from(32 - width.max(height).max(1).leading_zeros()).unwrap_or(u8::MAX);
    header.level_count = header.level_count.clamp(1, chain);
    let image = Image {
        header,
        sh_factor: image.sh_factor,
        subresources: Vec::new(),
    };
    Ok(match first {
        Texture::Va09d(_) => Texture::Va09d(image),
        _ => Texture::V209d(image),
    })
}
