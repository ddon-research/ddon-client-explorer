//! An rTexture's pixels as a standard surface: its `nDraw::FORMAT_TYPE` mapped to the block or
//! pixel format its bytes are, the DDS file of that surface, and an RGBA image of one mip level
//! with the channel transform MT's own `BCX_*` formats need.

use ddon_client::Layout;
use ddon_client::texture::{Header, Image};
use image::RgbaImage;
use image_dds::{ImageFormat, Surface};
use std::borrow::Cow;

/// How a format's decoded channels become an image's colours.
///
/// `nDraw::Texture::init` and `nDraw::Texture::getGPUFormatType` (`nDrawTexture.cpp`) assign
/// decode modes and GPU block formats per `BCX_*` format: `0x5000` / `0x4000` for `GRAYSCALE`
/// (25, PC `BC1_UNORM` / PS4 `kSurfaceFormatBc4`), `0x3000` / `0x2000` for `NM2` (31, PC
/// `BC3_UNORM` / PS4 `kSurfaceFormatBc5`), `0xF000` for `NH` (37, PC `BC3_UNORM` / PS4
/// `kSurfaceFormatBc3`), and `0x16000` for `YCCA`. `YCbCr` follows `MtMatrix::YCbCr2RGB` and
/// `MtMatrix::RGB2YCbCr` (`MtMath.cpp`) and GUI pixel shader `0030_ps_00003cd0`; `Grayscale`
/// and `NormalXy` follow the compiled pixel shaders (`0024_ps_00003084`, `2601_ps_00628d04`,
/// `3087_ps_0074e07c`). The DDS always keeps the stored blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transform {
    /// The decoded colours are the image's.
    None,
    /// `BCX_GRAYSCALE` (`nDraw::Texture::init` decode modes `0x5000` / `0x4000`,
    /// `nDraw::Texture::getGPUFormatType` PC `BC1_UNORM` / PS4 `kSurfaceFormatBc4`,
    /// `nDrawTexture.cpp`; compiled pixel shaders `0024_ps_00003084` and `2601_ps_00628d04`):
    /// the grey level is read from `.y` (green, BC1's six-bit field) and copied to red and blue.
    Grayscale,
    /// `BCX_NM2` (`nDraw::Texture::init` decode modes `0x3000` / `0x2000`,
    /// `nDraw::Texture::getGPUFormatType` PC `BC3_UNORM` / PS4 `kSurfaceFormatBc5`,
    /// `nDrawTexture.cpp`; compiled pixel shader `3087_ps_0074e07c`): a DXT5 normal map storing
    /// `(X, Y)` in `.wy` (alpha, green), unpacked by subtracting `127.0 / 255.0` (IEEE-754
    /// `0xbefefeff`), scaling by `255.0 / 127.5`, and rebuilding Z as
    /// `sqrt(max(1 - x² - y², 0.0001))`. The image shows the normal `(x, y, z)` in red, green
    /// and blue, opaque.
    NormalXy,
    /// `BCX_YCCA` / `BCX_YCCA_SRGB` (`nDraw::Texture::init` decode mode `0x16000`,
    /// `nDrawTexture.cpp`; `MtMatrix::YCbCr2RGB` / `MtMatrix::RGB2YCbCr`, `MtMath.cpp`; GUI pixel
    /// shader `0030_ps_00003cd0`): BC3 stores `(R = Cr, G = Alpha, B = Cb, A = Y)` with chroma
    /// centred on `123` (`123.0 / 255.0`, the 5-bit BC3 neutral chroma `15 / 31`).
    YCbCr,
}

/// A format's storage unit: a 4×4 block of so many bytes, or a pixel of so many bits, each
/// row padded to four bytes (`nDraw::Texture::calcBufferSize` and `calcBitCount`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    Block(usize),
    Pixel(usize),
}

/// An MT format code with the standard format its pixels are and the transform they need.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtFormat {
    /// `nDraw::FORMAT_TYPE`'s value.
    pub code: u8,
    /// Its name, without `FORMAT_`.
    pub name: &'static str,
    /// The standard format its pixels are.
    pub image: ImageFormat,
    /// What one unit of its pixels takes.
    pub(crate) unit: Unit,
    /// How its decoded channels become an image's colours.
    pub transform: Transform,
    /// The Gnm block format the PS4 stores it as, where that is not the PC's
    /// (`nDraw::Texture::getGPUFormatType`'s table, `nDrawTexture.cpp`).
    pub(crate) ps4_block: Option<&'static str>,
}

const fn mt(code: u8, name: &'static str, image: ImageFormat, transform: Transform) -> MtFormat {
    let unit = match image {
        ImageFormat::BC1RgbaUnorm | ImageFormat::BC1RgbaUnormSrgb => Unit::Block(8),
        ImageFormat::BC2RgbaUnorm
        | ImageFormat::BC2RgbaUnormSrgb
        | ImageFormat::BC3RgbaUnorm
        | ImageFormat::BC3RgbaUnormSrgb
        | ImageFormat::BC5RgSnorm
        | ImageFormat::BC7RgbaUnorm
        | ImageFormat::BC7RgbaUnormSrgb => Unit::Block(16),
        ImageFormat::Bgra4Unorm => Unit::Pixel(16),
        ImageFormat::R8Unorm => Unit::Pixel(8),
        _ => Unit::Pixel(32),
    };
    MtFormat {
        code,
        name,
        image,
        unit,
        transform,
        ps4_block: None,
    }
}

/// The formats `texture` converts. The names and codes are `nDraw::FORMAT_TYPE`'s
/// (`nDrawTexture.cpp`); the standard formats are named after DXGI's. `nDraw::Texture::init`
/// and `nDraw::Texture::getGPUFormatType` (`nDrawTexture.cpp`) map `BCX_GRAYSCALE` (25, decode
/// modes `0x5000` / `0x4000`) to PC `BC1_UNORM` (PS4 `kSurfaceFormatBc4`), `BCX_NM2` (31,
/// decode modes `0x3000` / `0x2000`) to PC `BC3_UNORM` (PS4 `kSurfaceFormatBc5`), and `BCX_NH`
/// (37, decode mode `0xF000`) to PC `BC3_UNORM` (PS4 `kSurfaceFormatBc3`), matching the block
/// sizes `nDraw::Texture::calcBufferSize` gives (8 and 16 bytes per block). `BCX_NH` keeps its
/// decoded channels: `DDOShaderPackage.mfx` (`FBumpParallax`, `FBumpParallaxOcclusion`,
/// `FPrimitiveParallaxDefault`, `FPrimitiveTessellate`) reads `.xyz` as the normal and `.w` as
/// height, which the PNG keeps as its alpha.
pub(crate) const FORMATS: [MtFormat; 21] = [
    mt(
        7,
        "R8G8B8A8_UNORM",
        ImageFormat::Rgba8Unorm,
        Transform::None,
    ),
    mt(
        9,
        "R8G8B8A8_UNORM_SRGB",
        ImageFormat::Rgba8UnormSrgb,
        Transform::None,
    ),
    mt(
        10,
        "B4G4R4A4_UNORM",
        ImageFormat::Bgra4Unorm,
        Transform::None,
    ),
    mt(14, "R32_FLOAT", ImageFormat::R32Float, Transform::None),
    mt(19, "BC1_UNORM", ImageFormat::BC1RgbaUnorm, Transform::None),
    mt(
        20,
        "BC1_UNORM_SRGB",
        ImageFormat::BC1RgbaUnormSrgb,
        Transform::None,
    ),
    mt(21, "BC2_UNORM", ImageFormat::BC2RgbaUnorm, Transform::None),
    mt(
        22,
        "BC2_UNORM_SRGB",
        ImageFormat::BC2RgbaUnormSrgb,
        Transform::None,
    ),
    mt(23, "BC3_UNORM", ImageFormat::BC3RgbaUnorm, Transform::None),
    mt(
        24,
        "BC3_UNORM_SRGB",
        ImageFormat::BC3RgbaUnormSrgb,
        Transform::None,
    ),
    // The PS4's table gives GRAYSCALE `{0x26, …}` (`kSurfaceFormatBc4`) and NM2 `{0x27, …}`
    // (`kSurfaceFormatBc5`) where the PC reads BC1 and BC3.
    mt(
        25,
        "BCX_GRAYSCALE",
        ImageFormat::BC1RgbaUnorm,
        Transform::Grayscale,
    )
    .on_the_ps4("BC4"),
    mt(27, "BC5_SNORM", ImageFormat::BC5RgSnorm, Transform::None),
    mt(
        31,
        "BCX_NM2",
        ImageFormat::BC3RgbaUnorm,
        Transform::NormalXy,
    )
    .on_the_ps4("BC5"),
    mt(37, "BCX_NH", ImageFormat::BC3RgbaUnorm, Transform::None),
    mt(
        39,
        "B8G8R8A8_UNORM",
        ImageFormat::Bgra8Unorm,
        Transform::None,
    ),
    mt(
        40,
        "B8G8R8A8_UNORM_SRGB",
        ImageFormat::Bgra8UnormSrgb,
        Transform::None,
    ),
    mt(42, "BCX_YCCA", ImageFormat::BC3RgbaUnorm, Transform::YCbCr),
    mt(
        43,
        "BCX_YCCA_SRGB",
        ImageFormat::BC3RgbaUnormSrgb,
        Transform::YCbCr,
    ),
    mt(44, "R8_UNORM", ImageFormat::R8Unorm, Transform::None),
    mt(48, "BC7_UNORM", ImageFormat::BC7RgbaUnorm, Transform::None),
    mt(
        49,
        "BC7_UNORM_SRGB",
        ImageFormat::BC7RgbaUnormSrgb,
        Transform::None,
    ),
];

impl MtFormat {
    /// The format with the PS4's own Gnm block format.
    const fn on_the_ps4(self, gnm: &'static str) -> Self {
        Self {
            ps4_block: Some(gnm),
            ..self
        }
    }

    /// The format a header's code names, if `texture` converts it.
    #[must_use]
    pub fn of(code: u8) -> Option<Self> {
        FORMATS.into_iter().find(|format| format.code == code)
    }

    /// The format a header names, if `texture` converts it in `layout`.
    pub fn of_header(header: &Header, layout: Layout) -> Result<Self, ConvertError> {
        let format = Self::of(header.format).ok_or(ConvertError::Format(header.format))?;
        if let (Layout::Ps4, Some(gnm)) = (layout, format.ps4_block) {
            return Err(ConvertError::Ps4Block {
                name: format.name,
                gnm,
            });
        }
        Ok(format)
    }

    /// `surface`'s subresources as the file stores them: its data (DDS's order, each array
    /// layer's mip levels in turn, no row padding) cut into its levels, each row padded to the
    /// format's pitch.
    pub(crate) fn stored<T: AsRef<[u8]>>(
        self,
        surface: &Surface<T>,
    ) -> Result<Vec<Vec<u8>>, ConvertError> {
        let data = surface.data.as_ref();
        let levels = (0..surface.mipmaps)
            .map(|level| self.level(surface, level))
            .collect::<Result<Vec<_>, _>>()?;
        let layer: usize = levels.iter().map(Level::unpadded_size).sum();
        let expected = layer.saturating_mul(usize::try_from(surface.layers).unwrap_or(usize::MAX));
        let mismatch = ConvertError::DdsData {
            found: data.len(),
            expected,
        };
        if data.len() != expected {
            return Err(mismatch);
        }
        let mut rest = data;
        let mut subresources = Vec::new();
        for _ in 0..surface.layers {
            for level in &levels {
                let (rows, tail) = rest
                    .split_at_checked(level.unpadded_size())
                    .ok_or_else(|| mismatch.clone())?;
                subresources.push(level.padded(rows));
                rest = tail;
            }
        }
        Ok(subresources)
    }

    /// How mip `level` of one array layer is stored (`calcBufferSize`, times the depth).
    pub(crate) fn level<T>(self, surface: &Surface<T>, level: u32) -> Result<Level, ConvertError> {
        self.level_dims(surface.width, surface.height, surface.depth, level)
    }

    /// How mip `level` of one array layer with base extent `(width, height, depth)` is stored.
    pub(crate) fn level_dims(
        self,
        width: u32,
        height: u32,
        depth: u32,
        level: u32,
    ) -> Result<Level, ConvertError> {
        let dimension = |value| usize::try_from(image_dds::mip_dimension(value, level));
        let (Ok(width), Ok(height), Ok(depth)) =
            (dimension(width), dimension(height), dimension(depth))
        else {
            return Err(ConvertError::Empty);
        };
        Ok(match self.unit {
            Unit::Block(bytes) => {
                let row = width.div_ceil(4) * bytes;
                Level {
                    row,
                    pitch: row,
                    rows: height.div_ceil(4) * depth,
                }
            }
            Unit::Pixel(bits) => {
                // `calcBufferSize`'s pitch: `((w * calcBitCount(fmt) / 8) + 3) / 4 * 4`.
                let row = width * bits / 8;
                Level {
                    row,
                    pitch: row.div_ceil(4) * 4,
                    rows: height * depth,
                }
            }
        })
    }
}

/// One subresource's storage: `rows` rows of `row` bytes of pixels, each `pitch` bytes apart
/// (an uncompressed format's rows padded to four bytes, which a DDS row is not).
pub(crate) struct Level {
    row: usize,
    pitch: usize,
    rows: usize,
}

impl Level {
    /// The bytes the subresource takes in the file.
    fn stored(&self) -> usize {
        self.pitch * self.rows
    }

    /// The bytes the subresource's rows take without their padding.
    pub(crate) fn unpadded_size(&self) -> usize {
        self.row * self.rows
    }

    /// The subresource's rows without their padding; `stored` holds [`Level::stored`] bytes.
    fn unpadded<'a>(&self, stored: &'a [u8]) -> impl Iterator<Item = &'a [u8]> {
        let row = self.row;
        stored
            .chunks(self.pitch.max(1))
            .map(move |chunk| chunk.get(..row).unwrap_or(chunk))
    }

    /// The subresource as stored: each row of `unpadded` ([`Level::unpadded_size`] bytes)
    /// followed by zeros up to the pitch.
    pub(crate) fn padded(&self, unpadded: &[u8]) -> Vec<u8> {
        if self.row == self.pitch {
            return unpadded.to_vec();
        }
        let mut stored = Vec::with_capacity(self.stored());
        for row in unpadded.chunks(self.row.max(1)) {
            stored.extend_from_slice(row);
            stored.resize(stored.len() + self.pitch - row.len(), 0);
        }
        stored
    }
}

/// Why a texture does not convert; each variant is the message it displays.
#[expect(
    missing_docs,
    reason = "each variant and field is named by its message"
)]
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConvertError {
    #[error("format {0} is not one `texture` converts")]
    Format(u8),
    #[error("the texture has no pixels (a zero width, height, depth, layer or level count)")]
    Empty,
    #[error("subresource {index} holds {found} bytes, not the {expected} its format's size takes")]
    Size {
        index: usize,
        found: usize,
        expected: usize,
    },
    #[error(
        "{name} on the PS4: `nDraw::Texture::getGPUFormatType` stores it as Gnm's {gnm}, not \
         the PC's block, and no PS4 file has shown which channels hold it"
    )]
    Ps4Block {
        name: &'static str,
        gnm: &'static str,
    },
    #[error("mip {mip} is past the texture's {levels} levels")]
    Mip { mip: u32, levels: u32 },
    #[error("version 0x{0:x} has no layout here: its file is kept as bytes")]
    Version(u16),
    #[error("the DDS's format is {found:?}, not the {expected:?} {name} is stored as")]
    DdsFormat {
        found: ImageFormat,
        expected: ImageFormat,
        name: &'static str,
    },
    #[error("{found} {what} for the texture's {expected} layers")]
    Layers {
        found: usize,
        what: &'static str,
        expected: u8,
    },
    #[error("the DDS is a cube map and the texture is not")]
    Cube,
    #[error("the texture is a cube map and the DDS is not")]
    NotCube,
    #[error("the DDS holds {found} bytes of pixels, its levels take {expected}")]
    DdsData { found: usize, expected: usize },
    #[error("layer {layer}'s PNG is {found}, not the texture's {expected}")]
    PngSize {
        layer: usize,
        found: Extent,
        expected: Extent,
    },
    #[error("a volume texture (depth {0}) has no PNG route: import it from a DDS")]
    Volume(u16),
    #[error("{0} has no encoder here: import it from a DDS")]
    NoEncoder(&'static str),
    #[error("{0} is not a BCX_YCCA format: --coverage alpha takes BCX_YCCA or BCX_YCCA_SRGB")]
    Coverage(&'static str),
    #[error("{0}")]
    Codec(String),
    #[error("RGBA buffer length does not match {width}×{height}")]
    RgbaLength { width: u32, height: u32 },
}

/// An image's width and height in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extent {
    /// The width.
    pub width: u32,
    /// The height.
    pub height: u32,
}

impl std::fmt::Display for Extent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}×{}", self.width, self.height)
    }
}

/// A texture's pixels as one surface, every subresource checked against its format's size.
pub struct Pixels {
    /// The texture's format.
    pub format: MtFormat,
    surface: Surface<Vec<u8>>,
}

/// Validated dimensions, format and total unpadded byte count of an [`Image`].
pub(super) struct ImageSpec {
    pub(super) format: MtFormat,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) depth: u32,
    layers: u32,
    pub(super) mipmaps: u32,
    total_unpadded: usize,
}

impl ImageSpec {
    pub(super) fn of(texture: &Image, layout: Layout) -> Result<Self, ConvertError> {
        let header = &texture.header;
        let format = MtFormat::of_header(header, layout)?;
        let width = u32::from(header.width);
        let height = u32::from(header.height);
        let depth = u32::from(header.depth);
        let layers = u32::from(header.array_count);
        let mipmaps = u32::from(header.level_count);
        if [width, height, depth, layers, mipmaps].contains(&0) {
            return Err(ConvertError::Empty);
        }
        let levels = usize::from(header.level_count);
        let mut total_unpadded = 0usize;
        for (index, subresource) in texture.subresources.iter().enumerate() {
            let level = u32::try_from(index % levels).unwrap_or(u32::MAX);
            let level = format.level_dims(width, height, depth, level)?;
            if subresource.len() != level.stored() {
                return Err(ConvertError::Size {
                    index,
                    found: subresource.len(),
                    expected: level.stored(),
                });
            }
            total_unpadded = total_unpadded.saturating_add(level.unpadded_size());
        }
        Ok(Self {
            format,
            width,
            height,
            depth,
            layers,
            mipmaps,
            total_unpadded,
        })
    }
}

/// The maximum mipmap count an extent `(width, height, depth)` allows.
pub(super) const fn max_mipmap_count(width: u32, height: u32, depth: u32) -> u32 {
    let max_dim = if width >= height && width >= depth {
        width
    } else if height >= depth {
        height
    } else {
        depth
    };
    u32::BITS - max_dim.leading_zeros()
}

/// Unpads the first 2D depth slice of `subresource`, borrowing when unpadded and 2D.
pub(super) fn unpadded_2d_slice<'a>(
    level: &Level,
    depth: usize,
    subresource: &'a [u8],
) -> Cow<'a, [u8]> {
    if level.row == level.pitch && depth == 1 {
        return Cow::Borrowed(subresource);
    }
    let rows_2d = level.rows / depth.max(1);
    let mut out = Vec::with_capacity(level.row * rows_2d);
    for row in level.unpadded(subresource).take(rows_2d) {
        out.extend_from_slice(row);
    }
    Cow::Owned(out)
}

/// Decodes one 2D layer-mip slice directly into an [`RgbaImage`] and applies `coverage`.
fn decode_slice(
    width: u32,
    height: u32,
    format: MtFormat,
    coverage: Coverage,
    slice: &[u8],
) -> Result<RgbaImage, ConvertError> {
    let decoded = Surface {
        width,
        height,
        depth: 1,
        layers: 1,
        mipmaps: 1,
        image_format: format.image,
        data: slice,
    }
    .decode_rgba8()
    .map_err(codec)?;
    let mut image = RgbaImage::from_raw(width, height, decoded.data)
        .ok_or_else(|| ConvertError::Codec("decoded image size mismatch".to_owned()))?;
    if !matches!(
        (format.transform, coverage),
        (Transform::None, Coverage::Colour)
    ) {
        for pixel in image.pixels_mut() {
            pixel.0 = view(format.transform, coverage, pixel.0);
        }
    }
    Ok(image)
}

impl Pixels {
    /// The texture's pixels, read from a file in `layout`, with each uncompressed row's padding
    /// taken out.
    pub fn of(texture: &Image, layout: Layout) -> Result<Self, ConvertError> {
        let spec = ImageSpec::of(texture, layout)?;
        let levels = usize::from(texture.header.level_count);
        let mut data = Vec::with_capacity(spec.total_unpadded);
        for (index, subresource) in texture.subresources.iter().enumerate() {
            let level = u32::try_from(index % levels).unwrap_or(u32::MAX);
            let level = spec
                .format
                .level_dims(spec.width, spec.height, spec.depth, level)?;
            if level.row == level.pitch {
                data.extend_from_slice(subresource);
            } else {
                for row in level.unpadded(subresource) {
                    data.extend_from_slice(row);
                }
            }
        }
        let surface = Surface {
            width: spec.width,
            height: spec.height,
            depth: spec.depth,
            layers: spec.layers,
            mipmaps: spec.mipmaps,
            image_format: spec.format.image,
            data,
        };
        Ok(Self {
            format: spec.format,
            surface,
        })
    }

    /// Mip `mip` of each array layer decoded directly from `texture`, without packing or
    /// decoding the remaining levels.
    pub fn decode_mip(
        texture: &Image,
        layout: Layout,
        mip: u32,
        coverage: Coverage,
    ) -> Result<(MtFormat, Vec<RgbaImage>), ConvertError> {
        let spec = ImageSpec::of(texture, layout)?;
        coverage.check(spec.format)?;
        if mip >= spec.mipmaps {
            return Err(ConvertError::Mip {
                mip,
                levels: spec.mipmaps,
            });
        }
        let max_mipmaps = max_mipmap_count(spec.width, spec.height, spec.depth);
        if spec.mipmaps > max_mipmaps {
            return Err(ConvertError::Codec(format!(
                "texture has {} mipmaps, past the {max_mipmaps} its extent allows",
                spec.mipmaps
            )));
        }
        let levels = usize::try_from(spec.mipmaps).unwrap_or(usize::MAX);
        let mip_index = usize::try_from(mip).unwrap_or(usize::MAX);
        let level = spec
            .format
            .level_dims(spec.width, spec.height, spec.depth, mip)?;
        let mip_w = image_dds::mip_dimension(spec.width, mip);
        let mip_h = image_dds::mip_dimension(spec.height, mip);
        let depth = usize::try_from(image_dds::mip_dimension(spec.depth, mip)).unwrap_or(1);
        let mut images = Vec::with_capacity(usize::try_from(spec.layers).unwrap_or(0));
        for layer in 0..spec.layers {
            let index = usize::try_from(layer)
                .ok()
                .and_then(|l| l.checked_mul(levels))
                .and_then(|base| base.checked_add(mip_index))
                .ok_or_else(|| ConvertError::Codec(format!("layer {layer} did not decode")))?;
            let subresource = texture
                .subresources
                .get(index)
                .ok_or_else(|| ConvertError::Codec(format!("layer {layer} did not decode")))?;
            let slice = unpadded_2d_slice(&level, depth, subresource);
            images.push(decode_slice(mip_w, mip_h, spec.format, coverage, &slice)?);
        }
        Ok((spec.format, images))
    }

    /// The DDS file: a DXGI header (DX10 extension) and every subresource as stored, which is
    /// DDS's order too (each array layer's mip levels in turn).
    pub fn dds(&self) -> Result<Vec<u8>, ConvertError> {
        let dds = self.surface.to_dds().map_err(codec)?;
        let mut bytes = Vec::new();
        dds.write(&mut bytes).map_err(codec)?;
        Ok(bytes)
    }

    /// Mip `mip` of each array layer, decoded and transformed.
    pub fn images(&self, mip: u32) -> Result<Vec<RgbaImage>, ConvertError> {
        self.images_as(mip, Coverage::Colour)
    }

    /// Mip `mip` of each array layer, decoded and shown with its coverage where `coverage`
    /// puts it.
    pub fn images_as(&self, mip: u32, coverage: Coverage) -> Result<Vec<RgbaImage>, ConvertError> {
        coverage.check(self.format)?;
        if mip >= self.surface.mipmaps {
            return Err(ConvertError::Mip {
                mip,
                levels: self.surface.mipmaps,
            });
        }
        let max_mipmaps =
            max_mipmap_count(self.surface.width, self.surface.height, self.surface.depth);
        if self.surface.mipmaps > max_mipmaps {
            return Err(ConvertError::Codec(format!(
                "texture has {} mipmaps, past the {max_mipmaps} its extent allows",
                self.surface.mipmaps
            )));
        }
        let mip_w = image_dds::mip_dimension(self.surface.width, mip);
        let mip_h = image_dds::mip_dimension(self.surface.height, mip);
        (0..self.surface.layers)
            .map(|layer| {
                let slice = self
                    .surface
                    .get(layer, 0, mip)
                    .ok_or_else(|| ConvertError::Codec(format!("layer {layer} did not decode")))?;
                decode_slice(mip_w, mip_h, self.format, coverage, slice)
            })
            .collect()
    }
}

/// A codec's error as a [`ConvertError::Codec`].
pub fn codec(error: impl std::fmt::Display) -> ConvertError {
    ConvertError::Codec(error.to_string())
}

/// One pixel through `transform`.
pub(crate) fn transform(transform: Transform, rgba: [u8; 4]) -> [u8; 4] {
    let [red, green, blue, alpha] = rgba;
    match transform {
        Transform::None => rgba,
        Transform::Grayscale => [green, green, green, alpha],
        Transform::NormalXy => {
            let (along_x, along_y) = (unit(alpha), unit(green));
            let z_sq = 1.0 - along_x * along_x - along_y * along_y;
            let along_z = if z_sq < 0.0001 { 0.01 } else { z_sq.sqrt() };
            [alpha, green, byte(along_z), u8::MAX]
        }
        Transform::YCbCr => {
            let y = f32::from(alpha);
            let cr = f32::from(red) - 123.0;
            let cb = f32::from(blue) - 123.0;
            [
                clamp(y + 1.402 * cr),
                clamp(y - 0.34414 * cb - 0.71414 * cr),
                clamp(y + 1.772 * cb),
                green,
            ]
        }
    }
}

/// One image pixel back to the channels `transform` reads: the inverse of what [`transform`]
/// applies. GRAYSCALE keeps only green, so its grey goes into red, green and blue.
pub(crate) fn untransform(transform: Transform, rgba: [u8; 4]) -> [u8; 4] {
    let [red, green, blue, alpha] = rgba;
    match transform {
        Transform::None => rgba,
        Transform::Grayscale => [green, green, green, alpha],
        Transform::NormalXy => [u8::MAX, green, u8::MAX, red],
        Transform::YCbCr => {
            let (r, g, b) = (f32::from(red), f32::from(green), f32::from(blue));
            let y = 0.29891 * r + 0.58661 * g + 0.11448 * b;
            let cb = -0.16874 * r - 0.33126 * g + 0.5 * b + 123.0;
            let cr = 0.5 * r - 0.41869 * g - 0.08131 * b + 123.0;
            [clamp(cr), alpha, clamp(cb), clamp(y)]
        }
    }
}

/// Where an image holds a coverage format's coverage (a font page's glyphs).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Coverage {
    /// In the colours the format's transform gives.
    #[default]
    Colour,
    /// In alpha over white, the bitmap-font convention: white with the stored alpha (`G`) as
    /// alpha, and neutral chroma (`123`) with full luma (`255`) back (`BCX_YCCA` formats only).
    Alpha,
}

impl Coverage {
    /// The refusal of [`Coverage::Alpha`] for a format that is not `BCX_YCCA`.
    pub(crate) fn check(self, format: MtFormat) -> Result<(), ConvertError> {
        match (self, format.transform) {
            (Self::Alpha, Transform::YCbCr) | (Self::Colour, _) => Ok(()),
            (Self::Alpha, _) => Err(ConvertError::Coverage(format.name)),
        }
    }
}

/// One decoded pixel as an image shows it: through `transform`, or, with the coverage in
/// alpha, white with the stored alpha (`rgba[1]`) as alpha.
pub(crate) fn view(transform: Transform, coverage: Coverage, rgba: [u8; 4]) -> [u8; 4] {
    match coverage {
        Coverage::Colour => self::transform(transform, rgba),
        Coverage::Alpha => [u8::MAX, u8::MAX, u8::MAX, rgba[1]],
    }
}

/// One image pixel back to the channels the format stores: [`view`]'s inverse. With the
/// coverage in alpha, chroma is neutral (`123`), green holds the alpha, and luma is `255`.
pub(crate) fn unview(transform: Transform, coverage: Coverage, rgba: [u8; 4]) -> [u8; 4] {
    match coverage {
        Coverage::Colour => untransform(transform, rgba),
        Coverage::Alpha => [123, rgba[3], 123, u8::MAX],
    }
}

/// A byte as a signed unit value centred on `127` (`-127.0 / 255.0` bias, `127` → 0 and `255` → `128 / 127.5`).
fn unit(value: u8) -> f32 {
    (f32::from(value) - 127.0) / 127.5
}

/// A unit value back as a byte centred on `127`.
fn byte(value: f32) -> u8 {
    clamp(value * 127.5 + 127.0)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is rounded and clamped to 0..=255 first"
)]
fn clamp(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}
