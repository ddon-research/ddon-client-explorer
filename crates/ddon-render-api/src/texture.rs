//! Block-compressed texture formats and material sampler slot identifiers shared between
//! format exporters and GPU renderers.

use std::fmt;
use std::str::FromStr;

/// Block-compressed texture format supported for direct GPU upload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CompressedFormat {
    /// 4x4 BC1 blocks (8 bytes/block), linear.
    Bc1Unorm,
    /// 4x4 BC1 blocks (8 bytes/block), sRGB.
    Bc1UnormSrgb,
    /// 4x4 BC2 blocks (16 bytes/block), linear.
    Bc2Unorm,
    /// 4x4 BC2 blocks (16 bytes/block), sRGB.
    Bc2UnormSrgb,
    /// 4x4 BC3 blocks (16 bytes/block), linear.
    Bc3Unorm,
    /// 4x4 BC3 blocks (16 bytes/block), sRGB.
    Bc3UnormSrgb,
    /// 4x4 BC4 single-channel blocks (8 bytes/block), linear unsigned normalized.
    Bc4Unorm,
    /// 4x4 BC5 two-channel blocks (16 bytes/block), linear unsigned normalized.
    Bc5Unorm,
    /// 4x4 BC5 two-channel blocks (16 bytes/block), linear signed normalized.
    Bc5Snorm,
    /// 4x4 BC7 blocks (16 bytes/block), linear.
    Bc7Unorm,
    /// 4x4 BC7 blocks (16 bytes/block), sRGB.
    Bc7UnormSrgb,
}

impl CompressedFormat {
    /// Bytes per 4x4 texel block.
    #[must_use]
    pub const fn block_bytes(self) -> u32 {
        match self {
            Self::Bc1Unorm | Self::Bc1UnormSrgb | Self::Bc4Unorm => 8,
            Self::Bc2Unorm
            | Self::Bc2UnormSrgb
            | Self::Bc3Unorm
            | Self::Bc3UnormSrgb
            | Self::Bc5Unorm
            | Self::Bc5Snorm
            | Self::Bc7Unorm
            | Self::Bc7UnormSrgb => 16,
        }
    }

    /// Returns the sRGB or linear variant of `self` when the format has one (`BC4`/`BC5` remain
    /// linear).
    #[must_use]
    pub const fn with_srgb(self, srgb: bool) -> Self {
        match (self, srgb) {
            (Self::Bc1Unorm | Self::Bc1UnormSrgb, true) => Self::Bc1UnormSrgb,
            (Self::Bc1Unorm | Self::Bc1UnormSrgb, false) => Self::Bc1Unorm,
            (Self::Bc2Unorm | Self::Bc2UnormSrgb, true) => Self::Bc2UnormSrgb,
            (Self::Bc2Unorm | Self::Bc2UnormSrgb, false) => Self::Bc2Unorm,
            (Self::Bc3Unorm | Self::Bc3UnormSrgb, true) => Self::Bc3UnormSrgb,
            (Self::Bc3Unorm | Self::Bc3UnormSrgb, false) => Self::Bc3Unorm,
            (Self::Bc7Unorm | Self::Bc7UnormSrgb, true) => Self::Bc7UnormSrgb,
            (Self::Bc7Unorm | Self::Bc7UnormSrgb, false) => Self::Bc7Unorm,
            (other, _) => other,
        }
    }
}

/// Error returned when parsing an unrecognized [`MaterialTextureSlot`] name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ParseMaterialTextureSlotError(pub String);

impl fmt::Display for ParseMaterialTextureSlotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown material texture slot '{}'", self.0)
    }
}

impl std::error::Error for ParseMaterialTextureSlotError {}

/// Standard and extended shader material texture sampler slot names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MaterialTextureSlot {
    /// Primary albedo map (`tAlbedoMap`).
    AlbedoMap,
    /// Primary normal map (`tNormalMap`).
    NormalMap,
    /// Primary specular map (`tSpecularMap`).
    SpecularMap,
    /// Primary emission map (`tEmissionMap`).
    EmissionMap,
    /// Secondary albedo map (`tAlbedoMap2`).
    AlbedoMap2,
    /// Secondary normal map (`tNormalMap2`).
    NormalMap2,
    /// Extended DD material albedo map (`tDDMaterialAlbedoMapEx`).
    DdMaterialAlbedoMapEx,
    /// Extended DD material normal map (`tDDMaterialNormalMapEx`).
    DdMaterialNormalMapEx,
    /// Albedo blend mask (`tAlbedoBlendMap`).
    AlbedoBlendMap,
    /// Lightmap texture (`tLightMap`).
    LightMap,
    /// Detail normal map (`tDetailNormalMap`).
    DetailNormalMap,
    /// Water surface normal map (`tWaterNormalMap`).
    WaterNormalMap,
    /// Surface reflection map (`tReflectMap`).
    ReflectMap,
    /// Environment cube/sphere map (`tEnvMap`).
    EnvMap,
}

impl MaterialTextureSlot {
    /// Extended slots exposed beyond the four primary PBR/Phong slots, in canonical order.
    pub const EXTENDED: [Self; 10] = [
        Self::AlbedoMap2,
        Self::NormalMap2,
        Self::DdMaterialAlbedoMapEx,
        Self::DdMaterialNormalMapEx,
        Self::AlbedoBlendMap,
        Self::LightMap,
        Self::DetailNormalMap,
        Self::WaterNormalMap,
        Self::ReflectMap,
        Self::EnvMap,
    ];

    /// Returns the shader sampler slot name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AlbedoMap => "tAlbedoMap",
            Self::NormalMap => "tNormalMap",
            Self::SpecularMap => "tSpecularMap",
            Self::EmissionMap => "tEmissionMap",
            Self::AlbedoMap2 => "tAlbedoMap2",
            Self::NormalMap2 => "tNormalMap2",
            Self::DdMaterialAlbedoMapEx => "tDDMaterialAlbedoMapEx",
            Self::DdMaterialNormalMapEx => "tDDMaterialNormalMapEx",
            Self::AlbedoBlendMap => "tAlbedoBlendMap",
            Self::LightMap => "tLightMap",
            Self::DetailNormalMap => "tDetailNormalMap",
            Self::WaterNormalMap => "tWaterNormalMap",
            Self::ReflectMap => "tReflectMap",
            Self::EnvMap => "tEnvMap",
        }
    }

    /// Parses a shader sampler slot name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "tAlbedoMap" => Some(Self::AlbedoMap),
            "tNormalMap" => Some(Self::NormalMap),
            "tSpecularMap" => Some(Self::SpecularMap),
            "tEmissionMap" => Some(Self::EmissionMap),
            "tAlbedoMap2" => Some(Self::AlbedoMap2),
            "tNormalMap2" => Some(Self::NormalMap2),
            "tDDMaterialAlbedoMapEx" => Some(Self::DdMaterialAlbedoMapEx),
            "tDDMaterialNormalMapEx" => Some(Self::DdMaterialNormalMapEx),
            "tAlbedoBlendMap" => Some(Self::AlbedoBlendMap),
            "tLightMap" => Some(Self::LightMap),
            "tDetailNormalMap" => Some(Self::DetailNormalMap),
            "tWaterNormalMap" => Some(Self::WaterNormalMap),
            "tReflectMap" => Some(Self::ReflectMap),
            "tEnvMap" => Some(Self::EnvMap),
            _ => None,
        }
    }
}

impl fmt::Display for MaterialTextureSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for MaterialTextureSlot {
    type Err = ParseMaterialTextureSlotError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| ParseMaterialTextureSlotError(s.to_owned()))
    }
}
