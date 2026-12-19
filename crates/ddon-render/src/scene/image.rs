//! Image payloads (uncompressed RGBA8 and block-compressed mip chains) stored in a [`Scene`](super::Scene).

use super::SceneError;
pub use ddon_render_api::CompressedFormat;
use std::fmt;
use std::sync::Arc;

/// Software RGBA8 decoder fallback invoked when a device lacks `TEXTURE_COMPRESSION_BC`.
pub type FallbackDecoder = Arc<dyn Fn() -> Result<Image, SceneError> + Send + Sync>;

/// Block-compressed texture mip chain (`4x4` texel blocks per mip level).
#[derive(Clone)]
pub struct CompressedImage {
    pub width: u32,
    pub height: u32,
    pub format: CompressedFormat,
    /// Tightly packed mip levels `0..mip_count` (at least level 0).
    pub mips: Vec<Vec<u8>>,
    /// Lazy RGBA8 software fallback invoked only when the device lacks `TEXTURE_COMPRESSION_BC`.
    pub fallback: Option<FallbackDecoder>,
}

impl fmt::Debug for CompressedImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompressedImage")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("format", &self.format)
            .field("mip_count", &self.mips.len())
            .field("has_fallback", &self.fallback.is_some())
            .finish()
    }
}

impl PartialEq for CompressedImage {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.format == other.format
            && self.mips == other.mips
    }
}

/// Callback decoding an image by optional URI or embedded buffer bytes.
pub type ImageDecoder<'a> =
    dyn Fn(Option<&str>, Option<&[u8]>) -> Result<DecodedImage, SceneError> + 'a;

/// Decoded image payload returned to [`Scene::read_decoded`](super::Scene::read_decoded).
pub enum DecodedImage {
    /// Uncompressed RGBA8 pixels.
    Rgba8(Image),
    /// Native block-compressed mip chain.
    Compressed(CompressedImage),
}

/// An image stored in a [`Scene`](super::Scene): either uncompressed RGBA8 pixels or a native
/// block-compressed mip chain.
#[derive(Clone, Debug, PartialEq)]
pub enum SceneImage {
    /// Uncompressed 8-bit sRGB or linear RGBA pixels.
    Rgba(Image),
    /// Native block-compressed mip chain (`4x4` texel blocks per mip level).
    Compressed(CompressedImage),
}

impl SceneImage {
    /// Width of the image in pixels (mip 0 for compressed images).
    #[must_use]
    pub const fn width(&self) -> u32 {
        match self {
            Self::Rgba(image) => image.width,
            Self::Compressed(image) => image.width,
        }
    }

    /// Height of the image in pixels (mip 0 for compressed images).
    #[must_use]
    pub const fn height(&self) -> u32 {
        match self {
            Self::Rgba(image) => image.height,
            Self::Compressed(image) => image.height,
        }
    }

    /// Returns the uncompressed RGBA8 image when this variant is [`Self::Rgba`].
    #[must_use]
    pub const fn as_rgba(&self) -> Option<&Image> {
        match self {
            Self::Rgba(image) => Some(image),
            Self::Compressed(_) => None,
        }
    }

    /// Returns a mutable reference to the uncompressed RGBA8 image when this variant is
    /// [`Self::Rgba`].
    pub const fn as_rgba_mut(&mut self) -> Option<&mut Image> {
        match self {
            Self::Rgba(image) => Some(image),
            Self::Compressed(_) => None,
        }
    }

    /// Returns the block-compressed image when this variant is [`Self::Compressed`].
    #[must_use]
    pub const fn as_compressed(&self) -> Option<&CompressedImage> {
        match self {
            Self::Rgba(_) => None,
            Self::Compressed(image) => Some(image),
        }
    }

    /// Whether this image holds a native block-compressed mip chain.
    #[must_use]
    pub const fn is_compressed(&self) -> bool {
        matches!(self, Self::Compressed(_))
    }
}

/// An image of 8-bit sRGB red, green, blue and alpha, row by row from the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Image {
    /// The pixel at column `x` and row `y`, or `None` outside the image.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let at = usize::try_from((u64::from(y) * u64::from(self.width) + u64::from(x)) * 4).ok()?;
        let pixel = self.pixels.get(at..at + 4)?;
        <[u8; 4]>::try_from(pixel).ok()
    }

    /// The image halved along each side (at least one pixel), each pixel the mean of the
    /// four it covers; `None` for one of no pixels or whose pixels do not fill it.
    pub fn downsample(&self) -> Option<Self> {
        let expected = usize::try_from(
            u64::from(self.width)
                .checked_mul(u64::from(self.height))?
                .checked_mul(4)?,
        )
        .ok()?;
        if self.width == 0 || self.height == 0 || self.pixels.len() != expected {
            return None;
        }
        let mut pixels = Vec::new();
        let (width, height) = downsample_rgba(&self.pixels, self.width, self.height, &mut pixels);
        Some(Self {
            width,
            height,
            pixels,
        })
    }
}

/// Writes `src` (`src_width` by `src_height` RGBA8) halved along each side into `dst`,
/// returning the downsampled `(width, height)`.
pub(crate) fn downsample_rgba(
    src: &[u8],
    src_width: u32,
    src_height: u32,
    dst: &mut Vec<u8>,
) -> (u32, u32) {
    let width = (src_width / 2).max(1);
    let height = (src_height / 2).max(1);
    let len = usize::try_from(width * height * 4).unwrap_or(0);
    dst.clear();
    dst.resize(len, 0);
    if src_width == 1 && src_height == 1 {
        if let (Some(dst_px), Some(src_px)) = (dst.get_mut(..4), src.get(..4)) {
            dst_px.copy_from_slice(src_px);
        }
        return (width, height);
    }
    let crop_w = f64::from(if src_width >= 2 { width * 2 } else { 1 });
    let crop_h = f64::from(if src_height >= 2 { height * 2 } else { 1 });
    let options = fast_image_resize::ResizeOptions::new()
        .resize_alg(fast_image_resize::ResizeAlg::Convolution(
            fast_image_resize::FilterType::Box,
        ))
        .crop(0.0, 0.0, crop_w, crop_h)
        .use_alpha(false);
    let Ok(src_view) = fast_image_resize::images::ImageRef::new(
        src_width,
        src_height,
        src,
        fast_image_resize::PixelType::U8x4,
    ) else {
        return (width, height);
    };
    let Ok(mut dst_view) = fast_image_resize::images::Image::from_slice_u8(
        width,
        height,
        dst,
        fast_image_resize::PixelType::U8x4,
    ) else {
        return (width, height);
    };
    let mut resizer = fast_image_resize::Resizer::new();
    let _ = resizer.resize(&src_view, &mut dst_view, &options);
    (width, height)
}
