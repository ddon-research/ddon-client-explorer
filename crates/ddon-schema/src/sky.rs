//! rSky (`.sky`), a stage's sky: the sun's and the moon's colours, sizes, distances and
//! textures, the atmosphere's scattering and heights, and the starry sky's colours; and
//! rStarCatalog (`.stc`), the stars the sky draws, each a position on the celestial sphere,
//! a temperature and an intensity.
//!
//! `rSky::load` (`rSky.cpp`) reads, through an `MtDataReader`: the magic `SKY ` and the version
//! (`DATA_VERSION`, 6; another is refused), then each member in turn: an `MtVector3` as its
//! 16 bytes in memory (`x`, `y`, `z` and the fourth float), an `f32` or `u32` by `readF32` or
//! `readU32`, and each texture's path to its NUL (`readString` into a 1024-byte buffer).
//! `rSky::save` writes the same values in the same order, each path from the texture's `mPath`
//! or empty for none.
//!
//! `rStarCatalog::load` (`rSky.cpp`) reads `rStarCatalog::Header` (the magic `STAR`, `mVersion`
//! 0 and `mStarNum`, `u32` each) and `mStarNum` `rStarCatalog::StarData` records of four
//! `f32`s; `rStarCatalog::save` writes the header and the records.
//!
//! The writers compute the star count from the records they hold. No value is a pointer, so
//! the PC and PS4 layouts are the same bytes.

use crate::Text;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, resource};
use crate::tbl2::types::{Array, F32, List};
use binrw::binrw;

/// `MtVector3` as memory holds it and the loads read it: `x`, `y`, `z` and a fourth float.
pub type Vector3 = Array<F32, 4>;

/// A sky file: the magic, then the version that selects its layout.
#[resource(
    class = "rSky",
    ext = "sky",
    magic = 0x2059_4b53_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "rSky")]
pub enum Sky {
    /// `DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 6u32)]
    V6(Box<SkyParams>),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl Sky {
    /// The sky's members, for a file of the version with a layout.
    pub fn params(&self) -> Option<&SkyParams> {
        match self {
            Self::V6(params) => Some(params.as_ref()),
            Self::Unknown { .. } => None,
        }
    }
}

/// Version 6's members, in the load's order.
#[derive(FieldTable)]
#[field_table(record = "rSky")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct SkyParams {
    #[field(name = "mSunColor", kind = "MtVector3", member_offset = 0x70)]
    pub sun_color: Vector3,
    #[field(name = "mRayleighScatteringBase", member_offset = 0xa0)]
    pub rayleigh_scattering_base: F32,
    #[field(name = "mRamda", kind = "MtVector3", member_offset = 0x90)]
    pub ramda: Vector3,
    #[field(name = "mStarryAmbientColor", kind = "MtVector3", member_offset = 0x80)]
    pub starry_ambient_color: Vector3,
    #[field(name = "mObliquity", member_offset = 0xa4)]
    pub obliquity: F32,
    #[field(name = "mSpinDirection", member_offset = 0xa8)]
    pub spin_direction: u32,
    #[field(name = "mEclipticLongitude", member_offset = 0xac)]
    pub ecliptic_longitude: u32,
    #[field(name = "mLatitude", member_offset = 0xb0)]
    pub latitude: F32,
    #[field(name = "mSunMultiplier", member_offset = 0xb4)]
    pub sun_multiplier: F32,
    #[field(name = "mEarthRadius", member_offset = 0xb8)]
    pub earth_radius: F32,
    #[field(name = "mAtmosphereHeight", member_offset = 0xbc)]
    pub atmosphere_height: F32,
    #[field(name = "mAtmosphereAverageDensityHeight", member_offset = 0xc0)]
    pub atmosphere_average_density_height: F32,
    #[field(name = "mAerosolHeight", member_offset = 0xc4)]
    pub aerosol_height: F32,
    #[field(name = "mAerosolAverageDensityHeight", member_offset = 0xc8)]
    pub aerosol_average_density_height: F32,
    #[field(name = "mSecondaryScattering", member_offset = 0xcc)]
    pub secondary_scattering: F32,
    #[field(name = "mSunBodySize", member_offset = 0xd8)]
    pub sun_body_size: F32,
    #[field(name = "mSunRadius", member_offset = 0xdc)]
    pub sun_radius: F32,
    #[field(name = "mSunDistance", member_offset = 0xe0)]
    pub sun_distance: F32,
    /// `mpSunTexture`: the rTexture's path, empty for none.
    #[field(name = "mpSunTexture", member_offset = 0xd0)]
    pub sun_texture: Text,
    #[field(name = "mStarrySkyColor", kind = "MtVector3[4]", member_offset = 0xf0)]
    pub starry_sky_color: Array<Vector3, 4>,
    #[field(name = "mStarrySkyColorT1", member_offset = 0x130)]
    pub starry_sky_color_t1: F32,
    #[field(name = "mStarrySkyColorT2", member_offset = 0x134)]
    pub starry_sky_color_t2: F32,
    #[field(name = "mMoonAge", member_offset = 0x138)]
    pub moon_age: F32,
    #[field(name = "mMoonFluctuationAmplitude", member_offset = 0x13c)]
    pub moon_fluctuation_amplitude: F32,
    #[field(name = "mMoonFluctuationPhase", member_offset = 0x140)]
    pub moon_fluctuation_phase: F32,
    #[field(name = "mMoonColor", kind = "MtVector3", member_offset = 0x160)]
    pub moon_color: Vector3,
    #[field(name = "mMoonMultiplier", member_offset = 0x150)]
    pub moon_multiplier: F32,
    #[field(name = "mMoonBodySize", member_offset = 0x144)]
    pub moon_body_size: F32,
    #[field(name = "mMoonRadius", member_offset = 0x148)]
    pub moon_radius: F32,
    #[field(name = "mMoonDistance", member_offset = 0x14c)]
    pub moon_distance: F32,
    #[field(name = "mEarthShine", member_offset = 0x170)]
    pub earth_shine: F32,
    /// `mpMoonTexture`: the rTexture's path, empty for none.
    #[field(name = "mpMoonTexture", member_offset = 0x158)]
    pub moon_texture: Text,
}

/// A star catalog file: the magic, then the version that selects its layout.
#[resource(
    class = "rStarCatalog",
    ext = "stc",
    magic = 0x5241_5453_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(
    record = "rStarCatalog::Header",
    magic = "mMagic",
    version = "mVersion"
)]
pub enum StarCatalog {
    /// `rStarCatalog::mVersion`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 0u32)]
    V0(Stars),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl StarCatalog {
    /// The stars, for a file of the version with a layout.
    pub const fn stars(&self) -> Option<&Stars> {
        match self {
            Self::V0(stars) => Some(stars),
            Self::Unknown { .. } => None,
        }
    }
}

/// Version 0's members: `mStarNum` and the stars.
#[derive(FieldTable)]
#[field_table(record = "rStarCatalog::Header")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Stars {
    #[field(name = "mStarNum", kind = "StarData[mStarNum]", elements)]
    pub stars: List<StarData>,
}

/// `rStarCatalog::StarData`: one star.
#[derive(FieldTable)]
#[field_table(record = "rStarCatalog::StarData")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StarData {
    #[field(name = "mRightAscension", member_offset = 0)]
    pub right_ascension: F32,
    #[field(name = "mDeclination", member_offset = 4)]
    pub declination: F32,
    #[field(name = "mTemperature", member_offset = 8)]
    pub temperature: F32,
    #[field(name = "mIntensity", member_offset = 0xc)]
    pub intensity: F32,
}
