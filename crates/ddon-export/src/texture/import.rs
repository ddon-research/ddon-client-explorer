//! A texture built again from a DDS file or from PNG images: the pixels from the picture, every
//! other header field and a cube map's SH factors from the texture it replaces.
//!
//! A DDS's levels are the stored blocks, so they go back as they are and the DDS sets the
//! width, height, depth and level count. A PNG is one decoded image per array layer at the
//! texture's own size: its pixels go back through the inverse of the channel transform the PNG
//! was written with, the texture's mip levels are generated from it, and each level is encoded
//! to the texture's format.

use super::format::{ConvertError, Coverage, Extent, MtFormat, codec, unview};
use ddon_client::Layout;
use ddon_client::texture::{Header, Image};
use fast_image_resize::images::{Image as FirImage, ImageRef as FirImageRef};
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use image::RgbaImage;
use image_dds::ddsfile::{Caps2, Dds, MiscFlag};
use image_dds::{ImageFormat, Surface};

/// `like` with its pixels, size and level count from the DDS file `dds`.
pub(crate) fn from_dds(dds: &[u8], like: &Image, layout: Layout) -> Result<Image, ConvertError> {
    let format = MtFormat::of_header(&like.header, layout)?;
    let dds = Dds::read(dds).map_err(codec)?;
    let surface = Surface::from_dds(&dds).map_err(codec)?;
    if surface.image_format != format.image {
        return Err(ConvertError::DdsFormat {
            found: surface.image_format,
            expected: format.image,
            name: format.name,
        });
    }
    match (is_cube(&dds), like.header.is_cube()) {
        (true, false) => return Err(ConvertError::Cube),
        (false, true) => return Err(ConvertError::NotCube),
        _ => {}
    }
    if surface.layers != u32::from(like.header.array_count) {
        return Err(ConvertError::Layers {
            found: usize::try_from(surface.layers).unwrap_or(usize::MAX),
            what: "DDS layers",
            expected: like.header.array_count,
        });
    }
    let header = Header {
        width: narrow(surface.width, "width")?,
        height: narrow(surface.height, "height")?,
        depth: narrow(surface.depth, "depth")?,
        level_count: narrow(surface.mipmaps, "level count")?,
        ..like.header
    };
    Ok(Image {
        header,
        sh_factor: like.sh_factor,
        subresources: format.stored(&surface)?,
    })
}

/// `like` with its pixels encoded from `images`, one decoded PNG per array layer at `like`'s
/// size, with its coverage where `coverage` puts it.
pub(crate) fn from_png(
    images: &[RgbaImage],
    like: &Image,
    layout: Layout,
    coverage: Coverage,
) -> Result<Image, ConvertError> {
    let header = like.header;
    let format = MtFormat::of_header(&header, layout)?;
    let encoder = Encoder::of(format)?;
    coverage.check(format)?;
    if header.depth != 1 {
        return Err(ConvertError::Volume(header.depth));
    }
    if images.len() != usize::from(header.array_count) {
        return Err(ConvertError::Layers {
            found: images.len(),
            what: "PNG images",
            expected: header.array_count,
        });
    }
    let expected = Extent {
        width: u32::from(header.width),
        height: u32::from(header.height),
    };
    if expected.width == 0 || expected.height == 0 || header.level_count == 0 {
        return Err(ConvertError::Empty);
    }
    let levels = u32::from(header.level_count);
    let mut encoded = Vec::new();
    let mut resizer = Resizer::new();
    let resize_options = ResizeOptions::new()
        .resize_alg(ResizeAlg::Convolution(FilterType::Bilinear))
        .use_alpha(false);
    for (layer, image) in images.iter().enumerate() {
        let mut base = image.clone();
        let found = Extent {
            width: base.width(),
            height: base.height(),
        };
        if found != expected {
            return Err(ConvertError::PngSize {
                layer,
                found,
                expected,
            });
        }
        for pixel in base.pixels_mut() {
            pixel.0 = unview(format.transform, coverage, pixel.0);
        }
        encoded.extend(encoder.encode(&base)?);
        let mut prev = base;
        for level in 1..levels {
            let width = image_dds::mip_dimension(expected.width, level);
            let height = image_dds::mip_dimension(expected.height, level);
            let buf_len = width
                .checked_mul(height)
                .and_then(|n| n.checked_mul(4))
                .and_then(|n| usize::try_from(n).ok())
                .ok_or(ConvertError::RgbaLength { width, height })?;
            let src_view =
                FirImageRef::new(prev.width(), prev.height(), prev.as_raw(), PixelType::U8x4)
                    .map_err(codec)?;
            let mut dst_buf = vec![0u8; buf_len];
            let mut dst_view =
                FirImage::from_slice_u8(width, height, &mut dst_buf, PixelType::U8x4)
                    .map_err(codec)?;
            resizer
                .resize(&src_view, &mut dst_view, &resize_options)
                .map_err(codec)?;
            let rgba = RgbaImage::from_raw(width, height, dst_buf)
                .ok_or(ConvertError::RgbaLength { width, height })?;
            encoded.extend(encoder.encode(&rgba)?);
            prev = rgba;
        }
    }
    let surface = Surface {
        width: expected.width,
        height: expected.height,
        depth: 1,
        layers: u32::from(header.array_count),
        mipmaps: levels,
        image_format: format.image,
        data: encoded,
    };
    Ok(Image {
        header,
        sh_factor: like.sh_factor,
        subresources: format.stored(&surface)?,
    })
}

/// How a format's pixels are encoded from RGBA.
#[derive(Debug, Clone, Copy)]
enum Encoder {
    /// A BC block format, through texpresso's cluster fit.
    Block(texpresso::Format),
    /// An uncompressed format: each pixel's bytes from its RGBA.
    Pixel(fn([u8; 4], &mut Vec<u8>)),
}

impl Encoder {
    /// The encoder of `format`'s pixels, or the refusal of a format with none. The pixel
    /// layouts are DXGI's (`DXGI_FORMAT`): B4G4R4A4 is a little-endian `u16` of alpha, red,
    /// green and blue from the high nibble down, R32_FLOAT the red channel as a unit `f32`.
    fn of(format: MtFormat) -> Result<Self, ConvertError> {
        use ImageFormat as F;
        Ok(match format.image {
            F::BC1RgbaUnorm | F::BC1RgbaUnormSrgb => Self::Block(texpresso::Format::Bc1),
            F::BC2RgbaUnorm | F::BC2RgbaUnormSrgb => Self::Block(texpresso::Format::Bc2),
            F::BC3RgbaUnorm | F::BC3RgbaUnormSrgb => Self::Block(texpresso::Format::Bc3),
            F::Rgba8Unorm | F::Rgba8UnormSrgb => Self::Pixel(|rgba, out| out.extend(rgba)),
            F::Bgra8Unorm | F::Bgra8UnormSrgb => {
                Self::Pixel(|[red, green, blue, alpha], out| out.extend([blue, green, red, alpha]))
            }
            F::Bgra4Unorm => Self::Pixel(|[red, green, blue, alpha], out| {
                let nibble = |value: u8| (u16::from(value) * 15 + 127) / 255;
                let word = nibble(alpha) << 12 | nibble(red) << 8 | nibble(green) << 4;
                out.extend((word | nibble(blue)).to_le_bytes());
            }),
            F::R8Unorm => Self::Pixel(|[red, ..], out| out.push(red)),
            F::R32Float => {
                Self::Pixel(|[red, ..], out| out.extend((f32::from(red) / 255.0).to_le_bytes()))
            }
            _ => return Err(ConvertError::NoEncoder(format.name)),
        })
    }

    /// One mip level in the format.
    fn encode(self, image: &RgbaImage) -> Result<Vec<u8>, ConvertError> {
        let (Ok(width), Ok(height)) = (
            usize::try_from(image.width()),
            usize::try_from(image.height()),
        ) else {
            return Err(ConvertError::Empty);
        };
        Ok(match self {
            Self::Block(block) => {
                let mut blocks = vec![0; block.compressed_size(width, height)];
                let params = texpresso::Params::default();
                block.compress(image.as_raw(), width, height, params, &mut blocks);
                blocks
            }
            Self::Pixel(pixel) => {
                let mut bytes = Vec::new();
                for rgba in image.pixels() {
                    pixel(rgba.0, &mut bytes);
                }
                bytes
            }
        })
    }
}

/// Whether the DDS holds a cube map, in its DX10 header or its legacy caps.
fn is_cube(dds: &Dds) -> bool {
    dds.header10
        .as_ref()
        .is_some_and(|header| header.misc_flag.contains(MiscFlag::TEXTURECUBE))
        || dds.header.caps2.contains(Caps2::CUBEMAP)
}

/// A DDS dimension in the header field's width.
fn narrow<T: TryFrom<u32>>(value: u32, what: &str) -> Result<T, ConvertError> {
    T::try_from(value)
        .map_err(|_| ConvertError::Codec(format!("the DDS's {what} {value} is past the header's")))
}
