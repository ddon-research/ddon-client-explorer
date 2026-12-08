//! rEffectList's particles: the struct each `PARTICLE_TYPE` names, and the parameters its
//! selector places right after it.
//!
//! `EFL_INDEX`'s `ParticleType` names the particle's struct (`uEffect` builds a
//! `cParticleGenerator…` per type, whose `constructParam` takes `mpParticleParam` at
//! `ParticleParamOffset`). The cloth kinds share their line kind's struct. A filter's struct is
//! chosen by its `FilterType` (`cParticleGeneratorFilter::initParticle`'s switch: 0 radial blur,
//! 1 colour correction, 2 god rays, 3 bloom) and a light's by its `LightType`
//! (`LIGHT_TYPE_SPOT` is `EFL_PARTICLE_SPOT_LIGHT`).
//!
//! Three selectors place parameters right after the particle, at its size:
//! - `LensFlareNum` `EFL_PARAM_LENS_FLARE` (`getLensFlareIndex`, after `EFL_PARTICLE_LENS_FLARE`);
//! - a line's `LineType` (`EFL_PARTICLE_LINE::getParam`, the struct's end, which
//!   `cParticleGeneratorLine::update` reads at `mpParticleParam + 0x60`): `LINE_TYPE_FIX` an
//!   `EFL_PARAM_LINE_FIX` and its `LineOfsNum` offsets (`getLineOfs`, the struct's end, as
//!   `cParticleGenerator::calcParticleLineFixOfs` reads them), `LINE_TYPE_FIX_END` an
//!   `EFL_PARAM_LINE_FIX_END`, `LINE_TYPE_CHAIN` an `EFL_PARAM_CHAIN`, `LINE_TYPE_LENGTH` an
//!   `EFL_PARAM_LINE_LENGTH`, `LINE_TYPE_CLOTH` (`ClothType` selecting `EFL_PARAM_CLOTH_CHAIN`,
//!   `EFL_PARAM_CLOTH_CURVE`, `EFL_PARAM_CLOTH_ZIGZAG` or `EFL_PARAM_CLOTH_STRAIGHT`) and
//!   `LINE_TYPE_ZIGZAG` an `EFL_PARAM_LINE_ZIGZAG`;
//! - `FilterType`, which selects the filter's whole struct (above);
//! - `EFL_PARTICLE_MODEL`'s `SubTexScrollNum` `EFL_PARAM_TEX_SCROLL_BASE` structs from
//!   `SubTexScrollParamOffset` (`cParticleGeneratorModel::initParticleModelTexScroll`).

pub mod billboards;
pub mod common;
pub mod lines;
pub mod models;
pub mod polygons;
pub mod screen;

use super::index::{Claim, Kind, Names};
pub use crate::effect_buffer::Range;

impl Kind {
    /// Whether the struct is a particle's: its particle offsets count from its own start.
    pub(super) fn is_particle(self) -> bool {
        matches!(
            self,
            Self::ParticleBillboard
                | Self::ParticlePolyline
                | Self::ParticlePolygon
                | Self::ParticleTexline
                | Self::ParticleLine
                | Self::ParticleModel
                | Self::ParticlePrimModel
                | Self::ParticleLensFlare
                | Self::ParticleMassBillboard
                | Self::ParticleRadialBlurFilter
                | Self::ParticleColorCorrectFilter
                | Self::ParticleGodRaysFilter
                | Self::ParticleBloomFilter
                | Self::ParticleLight
                | Self::ParticleSpotLight
                | Self::ParticleHit
                | Self::ParticlePolygonStrip
                | Self::ParticleCustom
                | Self::ParticleClothPolygon
                | Self::ParticleAdhesion
                | Self::ParticleBillboardStrip
                | Self::ParticleSizeBillboard
                | Self::ParticleLightShaft
                | Self::ParticlePoint
                | Self::ParticleAxisPolygon
                | Self::ParticleForce
                | Self::ParticleNodeBillboard
                | Self::ParticleTrail
        )
    }
}

/// The byte at `at`, zero past the buffer.
fn byte(bytes: &[u8], at: usize) -> u8 {
    bytes.get(at).copied().unwrap_or(0)
}

/// The struct of the particle of type `code` at `at` in `bytes`, `None` for a type with none
/// here.
pub(super) fn particle(code: u8, bytes: &[u8], at: usize) -> Option<Kind> {
    Some(match code {
        0 => Kind::ParticleBillboard,
        1 | 12 => Kind::ParticlePolyline,
        2 => Kind::ParticlePolygon,
        3 | 13 => Kind::ParticleTexline,
        4 | 14 => Kind::ParticleLine,
        5 => Kind::ParticleModel,
        6 => Kind::ParticlePrimModel,
        7 => Kind::ParticleLensFlare,
        8 => Kind::ParticleMassBillboard,
        9 => match byte(bytes, at + 0x40) {
            0 => Kind::ParticleRadialBlurFilter,
            1 => Kind::ParticleColorCorrectFilter,
            2 => Kind::ParticleGodRaysFilter,
            3 => Kind::ParticleBloomFilter,
            _ => return None,
        },
        10 => {
            if byte(bytes, at + 0x45) & 0xf == 1 {
                Kind::ParticleSpotLight
            } else {
                Kind::ParticleLight
            }
        }
        11 => Kind::ParticleHit,
        15 => Kind::ParticlePolygonStrip,
        16 => Kind::ParticleCustom,
        17 => Kind::ParticleClothPolygon,
        18 => Kind::ParticleAdhesion,
        19 => Kind::ParticleBillboardStrip,
        20 => Kind::ParticleSizeBillboard,
        21 => Kind::ParticleLightShaft,
        22 => Kind::ParticlePoint,
        23 => Kind::ParticleAxisPolygon,
        24 => Kind::ParticleForce,
        25 => Kind::ParticleNodeBillboard,
        26 => Kind::ParticleTrail,
        _ => return None,
    })
}

/// `EFL_PARTICLE_LENS_FLARE`'s `LensFlareNum`, the low byte of its word at 0x40.
const LENS_FLARE_NUM: usize = 0x40;

/// A line's `LineType` and `LineOfsNum` word: at 0x50 in `EFL_PARTICLE_LINE`, at 0x170 in
/// `EFL_PARTICLE_POLYLINE` and `EFL_PARTICLE_TEXLINE`.
fn line_word(kind: Kind) -> Option<usize> {
    match kind {
        Kind::ParticleLine => Some(0x50),
        Kind::ParticlePolyline | Kind::ParticleTexline => Some(0x170),
        _ => None,
    }
}

/// A line's `ClothType` selector (`EFL_PARTICLE_LINE::word_50`, `EFL_PARTICLE_TEXLINE::word_170`,
/// `EFL_PARTICLE_POLYLINE::word_174`).
fn cloth_type(kind: Kind, bytes: &[u8], at: usize) -> Option<Kind> {
    let code = match kind {
        Kind::ParticleLine => byte(bytes, at + 0x53) >> 4,
        Kind::ParticleTexline => byte(bytes, at + 0x173) >> 4,
        Kind::ParticlePolyline => byte(bytes, at + 0x175) & 0xf,
        _ => return None,
    };
    Some(match code {
        0 => Kind::ClothChain,
        1 => Kind::ClothCurve,
        2 => Kind::ClothZigzag,
        3 => Kind::ClothStraight,
        _ => return None,
    })
}

/// `EFL_PARTICLE_MODEL`'s `SubTexScrollParamOffset` (0x136, `u16`) and `SubTexScrollNum` (low 4 bits
/// at 0x13b).
const MODEL_SUB_TEX_SCROLL_OFFSET: usize = 0x136;
const MODEL_SUB_TEX_SCROLL_NUM: usize = 0x13b;

/// The places the selectors of the particle `kind` at `at` name right after it, each with the
/// particle as its origin.
pub(super) fn tails(kind: Kind, at: usize, bytes: &[u8]) -> Vec<Claim> {
    let end = at + kind.width();
    let claim = |place: usize, what, tail: Kind| Claim {
        at: place as u64,
        what,
        names: Names::Record(tail),
        origin: at as u64,
    };
    if kind == Kind::ParticleModel {
        let offset = u16::from_le_bytes([
            byte(bytes, at + MODEL_SUB_TEX_SCROLL_OFFSET),
            byte(bytes, at + MODEL_SUB_TEX_SCROLL_OFFSET + 1),
        ]);
        if offset == 0 {
            return Vec::new();
        }
        let start = at + usize::from(offset);
        let width = Kind::TexScrollBase.width();
        let count = usize::from(byte(bytes, at + MODEL_SUB_TEX_SCROLL_NUM) & 0xf);
        return (0..count)
            .map(|n| {
                claim(
                    start + width * n,
                    "SubTexScrollParamOffset",
                    Kind::TexScrollBase,
                )
            })
            .collect();
    }
    if kind == Kind::ParticleLensFlare {
        let width = Kind::LensFlareParam.width();
        return (0..usize::from(byte(bytes, at + LENS_FLARE_NUM)))
            .map(|n| claim(end + width * n, "LensFlareNum", Kind::LensFlareParam))
            .collect();
    }
    let Some(word) = line_word(kind) else {
        return Vec::new();
    };
    let (what, tail) = match byte(bytes, at + word) {
        1 => ("LineType", Kind::LineFix),
        2 => ("LineType", Kind::LineFixEnd),
        3 => ("LineType", Kind::Chain),
        4 => ("LineType", Kind::LineLength),
        5 => {
            let Some(cloth) = cloth_type(kind, bytes, at) else {
                return Vec::new();
            };
            ("ClothType", cloth)
        }
        6 => ("LineType", Kind::LineZigzag),
        _ => return Vec::new(),
    };
    let mut claims = vec![claim(end, what, tail)];
    if tail == Kind::LineFix {
        let offsets = end + tail.width();
        let width = Kind::LineOfs.width();
        claims.extend(
            (0..usize::from(byte(bytes, at + word + 1)))
                .map(|n| claim(offsets + width * n, "LineOfsNum", Kind::LineOfs)),
        );
    }
    claims
}
