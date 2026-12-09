//! GPU-ready block-compressed passthrough and BCn RGBA8 fallback decoding.

use super::format::{
    Coverage, ImageSpec, MtFormat, Pixels, Transform, codec, max_mipmap_count, unpadded_2d_slice,
};
use crate::texture::ConvertError;
use ddon_client::Layout;
use ddon_client::texture::Image;
use image_dds::{ImageFormat, Surface};

/// Block-compressed format carried through to GPU upload without PNG encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BcFormat {
    /// 4x4 BC1 blocks (DXT1).
    Bc1,
    /// 4x4 BC2 blocks (DXT3).
    Bc2,
    /// 4x4 BC3 blocks (DXT5).
    Bc3,
    /// 4x4 BC4 single-channel blocks.
    Bc4,
    /// 4x4 BC5 unsigned two-channel blocks.
    Bc5Unorm,
    /// 4x4 BC5 signed two-channel blocks.
    Bc5Snorm,
    /// 4x4 BC7 blocks.
    Bc7,
}

/// Raw GPU-ready texture data extracted from an `rTexture`: native BCn mip levels when no
/// CPU channel transform is needed, or decoded RGBA8 pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpuTexture {
    /// Native block-compressed mip chain (`4x4` texel blocks per mip level, layer 0).
    Compressed {
        /// Width of mip 0 in `mips` (texels).
        width: u32,
        /// Height of mip 0 in `mips` (texels).
        height: u32,
        /// Block compression format.
        format: BcFormat,
        /// Whether the `rTexture` header specifies sRGB color encoding.
        srgb: bool,
        /// Tightly packed mip levels starting from the selected top mip down to the smallest.
        mips: Vec<Vec<u8>>,
    },
    /// Software-decoded RGBA8 pixels (used for uncompressed textures and MT channel transforms).
    Rgba8 {
        /// Width in texels.
        width: u32,
        /// Height in texels.
        height: u32,
        /// Whether the `rTexture` header specifies sRGB color encoding.
        srgb: bool,
        /// Tightly packed RGBA8 pixel bytes.
        pixels: Vec<u8>,
    },
}

const fn direct_bc(format: MtFormat) -> Option<(BcFormat, bool)> {
    if !matches!(format.transform, Transform::None) {
        return None;
    }
    match format.image {
        ImageFormat::BC1RgbaUnorm => Some((BcFormat::Bc1, false)),
        ImageFormat::BC1RgbaUnormSrgb => Some((BcFormat::Bc1, true)),
        ImageFormat::BC2RgbaUnorm => Some((BcFormat::Bc2, false)),
        ImageFormat::BC2RgbaUnormSrgb => Some((BcFormat::Bc2, true)),
        ImageFormat::BC3RgbaUnorm => Some((BcFormat::Bc3, false)),
        ImageFormat::BC3RgbaUnormSrgb => Some((BcFormat::Bc3, true)),
        ImageFormat::BC7RgbaUnorm => Some((BcFormat::Bc7, false)),
        ImageFormat::BC7RgbaUnormSrgb => Some((BcFormat::Bc7, true)),
        _ => None,
    }
}

const fn is_srgb_format(format: ImageFormat) -> bool {
    matches!(
        format,
        ImageFormat::Rgba8UnormSrgb
            | ImageFormat::BC1RgbaUnormSrgb
            | ImageFormat::BC2RgbaUnormSrgb
            | ImageFormat::BC3RgbaUnormSrgb
            | ImageFormat::Bgra8UnormSrgb
            | ImageFormat::BC7RgbaUnormSrgb
    )
}

/// Extracts `image` into a [`GpuTexture`] for direct GPU upload, choosing the first mip level
/// whose dimensions fit within `max_side` when given.
///
/// Native RGBA BCn formats without MT channel transforms (`BC1`, `BC2`, `BC3`, `BC7`) pass
/// through their stored mip blocks without CPU decompression; all other formats decode their
/// selected mip level to RGBA8.
///
/// # Errors
///
/// [`ConvertError`] when the texture header, dimensions, or mip payloads are invalid.
pub(crate) fn extract_gpu_texture(
    image: &Image,
    layout: Layout,
    max_side: Option<u32>,
) -> Result<GpuTexture, ConvertError> {
    let spec = ImageSpec::of(image, layout)?;
    let max_mipmaps = max_mipmap_count(spec.width, spec.height, spec.depth);
    if spec.mipmaps > max_mipmaps {
        return Err(ConvertError::Codec(format!(
            "texture has {} mipmaps, past the {max_mipmaps} its extent allows",
            spec.mipmaps
        )));
    }
    if let Some((bc, srgb)) = direct_bc(spec.format) {
        let mut start_mip = 0u32;
        if let Some(limit) = max_side {
            let limit = limit.max(4);
            for mip in 0..spec.mipmaps {
                let w = image_dds::mip_dimension(spec.width, mip);
                let h = image_dds::mip_dimension(spec.height, mip);
                if w <= limit && h <= limit && w.is_multiple_of(4) && h.is_multiple_of(4) {
                    start_mip = mip;
                    break;
                }
            }
        }
        let top_w = image_dds::mip_dimension(spec.width, start_mip);
        let top_h = image_dds::mip_dimension(spec.height, start_mip);
        let single_oversized =
            spec.mipmaps == 1 && max_side.is_some_and(|s| top_w > s || top_h > s);
        if !single_oversized && top_w.is_multiple_of(4) && top_h.is_multiple_of(4) {
            let mut mips =
                Vec::with_capacity(usize::try_from(spec.mipmaps - start_mip).unwrap_or(0));
            for mip in start_mip..spec.mipmaps {
                let level = spec
                    .format
                    .level_dims(spec.width, spec.height, spec.depth, mip)?;
                let depth = usize::try_from(image_dds::mip_dimension(spec.depth, mip)).unwrap_or(1);
                let subresource = image
                    .subresources
                    .get(usize::try_from(mip).unwrap_or(usize::MAX))
                    .ok_or_else(|| ConvertError::Codec(format!("mip {mip} missing")))?;
                let slice = unpadded_2d_slice(&level, depth, subresource);
                mips.push(slice.into_owned());
            }
            return Ok(GpuTexture::Compressed {
                width: top_w,
                height: top_h,
                format: bc,
                srgb,
                mips,
            });
        }
    }
    let mut start_mip = 0u32;
    if let Some(limit) = max_side {
        let limit = limit.max(1);
        for mip in 0..spec.mipmaps {
            let w = image_dds::mip_dimension(spec.width, mip);
            let h = image_dds::mip_dimension(spec.height, mip);
            if w <= limit && h <= limit {
                start_mip = mip;
                break;
            }
        }
    }
    let (_, decoded) = Pixels::decode_mip(image, layout, start_mip, Coverage::Colour)?;
    let rgba = decoded
        .into_iter()
        .next()
        .ok_or_else(|| ConvertError::Codec("the texture has no image".to_owned()))?;
    Ok(GpuTexture::Rgba8 {
        width: rgba.width(),
        height: rgba.height(),
        srgb: is_srgb_format(spec.format.image),
        pixels: rgba.into_raw(),
    })
}

/// Decodes a single `mip0` level of `width` by `height` in `format` into RGBA8 bytes.
///
/// # Errors
///
/// [`ConvertError::Codec`] when `mip0` fails block decompression.
pub fn decode_bc_to_rgba8(
    width: u32,
    height: u32,
    format: BcFormat,
    mip0: &[u8],
) -> Result<Vec<u8>, ConvertError> {
    let image_format = match format {
        BcFormat::Bc1 => ImageFormat::BC1RgbaUnorm,
        BcFormat::Bc2 => ImageFormat::BC2RgbaUnorm,
        BcFormat::Bc3 => ImageFormat::BC3RgbaUnorm,
        BcFormat::Bc4 => ImageFormat::BC4RUnorm,
        BcFormat::Bc5Unorm => ImageFormat::BC5RgUnorm,
        BcFormat::Bc5Snorm => ImageFormat::BC5RgSnorm,
        BcFormat::Bc7 => ImageFormat::BC7RgbaUnorm,
    };
    let decoded = Surface {
        width,
        height,
        depth: 1,
        layers: 1,
        mipmaps: 1,
        image_format,
        data: mip0,
    }
    .decode_rgba8()
    .map_err(codec)?;
    Ok(decoded.data)
}
