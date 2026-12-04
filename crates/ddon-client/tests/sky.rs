//! rSky and rStarCatalog: version 6's sky and version 0's star table read and write back, the
//! star count computed by the writer, a cut file, a count past the end and a trailing byte are
//! refused, and another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::Text;
use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::sky::{Sky, SkyParams, StarCatalog, StarData, Stars, Vector3};
use ddon_client::tbl2::types::{Array, F32, List};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// One star's bytes in the file.
const STAR: usize = 16;

fn vector(x: f32) -> Vector3 {
    Array([F32(x), F32(-x), F32(0.5), F32(0.0)])
}

fn sky(sun: &str, moon: &str) -> Sky {
    Sky::V6(Box::new(SkyParams {
        sun_color: vector(14.0),
        rayleigh_scattering_base: F32(0.000_93),
        ramda: vector(700.0),
        starry_ambient_color: vector(0.0),
        obliquity: F32(23.4),
        spin_direction: 0,
        ecliptic_longitude: 90,
        latitude: F32(47.0),
        sun_multiplier: F32(1.0),
        earth_radius: F32(6367.0),
        atmosphere_height: F32(100.0),
        atmosphere_average_density_height: F32(25.0),
        aerosol_height: F32(10.0),
        aerosol_average_density_height: F32(2.5),
        secondary_scattering: F32(-0.0),
        sun_body_size: F32(0.1),
        sun_radius: F32(1_392_000.0),
        sun_distance: F32(149_597_872.0),
        sun_texture: Text::from(sun),
        starry_sky_color: Array([vector(0.06), vector(0.2), vector(0.3), vector(f32::MIN)]),
        starry_sky_color_t1: F32(0.866),
        starry_sky_color_t2: F32(0.5),
        moon_age: F32(5.1),
        moon_fluctuation_amplitude: F32(5.1454),
        moon_fluctuation_phase: F32(0.0),
        moon_color: vector(1.0),
        moon_multiplier: F32(1.0),
        moon_body_size: F32(0.1),
        moon_radius: F32(1737.15),
        moon_distance: F32(384_400.0),
        earth_shine: F32(f32::MAX),
        moon_texture: Text::from(moon),
    }))
}

/// The scalar members' bytes: the vectors, then the floats and words, then the colours and
/// the moon's.
const SKY_FIXED: usize = 8 + 3 * 16 + 4 + 14 * 4 + 4 * 16 + 5 * 4 + 16 + 5 * 4;

#[rstest]
#[case::no_textures("", "")]
#[case::both_textures(r"scr\sky\sun", r"scr\sky\moon_BM")]
fn a_sky_round_trips(#[case] sun: &str, #[case] moon: &str) {
    let model = sky(sun, moon);
    let bytes = round_trip(&model);
    assert_eq!(bytes.len(), SKY_FIXED + sun.len() + moon.len() + 2);
    assert_eq!(&bytes[..4], b"SKY ");
    assert_eq!(word(&bytes, 4), 6, "the version");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
    assert_eq!(
        model.params().map(|params| params.sun_texture.as_bytes()),
        Some(sun.as_bytes())
    );
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rSky", at: 0 })]
#[case::a_cut_moon_texture(
    |mut b: Vec<u8>| { b.truncate(b.len() - 1); b },
    Error::Truncated { what: "rSky", at: 0 }
)]
#[case::a_cut_vector(
    |mut b: Vec<u8>| { b.truncate(20); b },
    Error::Truncated { what: "rSky", at: 0 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 264, count: 1 }
)]
fn a_malformed_sky_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = sky(r"scr\sky\sun", r"scr\sky\moon_BM")
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(Sky::read(&spoil(bytes), Layout::Pc), Err(expected));
}

fn catalog(count: u16) -> StarCatalog {
    StarCatalog::V0(Stars {
        stars: List(
            (0..count)
                .map(|n| StarData {
                    right_ascension: F32(f32::from(n) * 0.25),
                    declination: F32(-1.5),
                    temperature: F32(5_778.0),
                    intensity: F32(f32::MIN_POSITIVE),
                })
                .collect(),
        ),
    })
}

#[rstest]
#[case::empty(0)]
#[case::one(1)]
#[case::many(5)]
fn a_star_catalog_round_trips(#[case] count: u16) {
    let model = catalog(count);
    let bytes = round_trip(&model);
    assert_eq!(&bytes[..4], b"STAR");
    assert_eq!(word(&bytes, 8), u32::from(count), "mStarNum");
    assert_eq!(bytes.len(), 12 + STAR * usize::from(count));
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rStarCatalog", at: 0 })]
#[case::a_count_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 1000),
    Error::Truncated { what: "a list's count", at: 8 }
)]
#[case::a_cut_star(
    |mut b: Vec<u8>| { b.truncate(b.len() - 1); b },
    Error::Truncated { what: "rStarCatalog", at: 0 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 44, count: 1 }
)]
fn a_malformed_star_catalog_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = catalog(2).write(Layout::Pc).expect("writes");
    assert_eq!(StarCatalog::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn another_sky_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&sky("a", "b"), 5);
    let model = read.expect("reads");
    assert_eq!(
        model,
        Sky::Unknown {
            version: 5,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(5)
    );
    assert_eq!(model.params(), None);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn another_star_catalog_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&catalog(1), 1);
    let model = read.expect("reads");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(1)
    );
    assert_eq!(model.stars(), None);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_sun_colour("rSky", "mSunColor", Some(0x70))]
#[case::the_sun_texture("rSky", "mpSunTexture", Some(0xd0))]
#[case::the_earth_shine("rSky", "mEarthShine", Some(0x170))]
fn the_sky_s_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = Sky::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}

#[rstest]
#[case::the_star_count("rStarCatalog::Header", "mStarNum", None)]
#[case::the_intensity("rStarCatalog::StarData", "mIntensity", Some(0xc))]
fn the_star_catalog_s_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = StarCatalog::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}
