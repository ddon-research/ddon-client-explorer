//! rGrassWind: a wind reads and writes back with the counts and name lengths the writer
//! computes, the header's `dummy` comes back as read, a count or a length past the end, a
//! name without its NUL and a trailing byte are refused, and another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::grass_wind::{CountedName, GrassWind, ParamSet, Wind};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn set(name: &str, keys: &[u32]) -> ParamSet {
    ParamSet {
        name: CountedName(Text::from(name)),
        max: F32(630.0),
        min: F32(-0.0),
        keys: List(keys.to_vec()),
    }
}

fn wind(dummy: u16, param_sets: Vec<ParamSet>) -> GrassWind {
    GrassWind::V3396(Wind {
        dummy,
        dti: 0x0b5f_e029,
        max_frame: 50,
        priority: 60,
        looped: 1,
        auto_death: 0,
        param_sets: List(param_sets),
    })
}

/// The offset of the set count: the header, three words and two flags.
const SET_COUNT: usize = 8 + 12 + 2;

#[rstest]
#[case::no_set(wind(0, vec![]), 0)]
#[case::one_set(wind(0, vec![set("mAmplification", &[0x7eb4, 0x0011_fffe])]), 1)]
#[case::many_sets(
    wind(0, vec![set("mFrequency", &[1]), set("", &[]), set("mElapsedPhase", &[2, 3, 4])]),
    3
)]
#[case::a_dummy_kept(wind(0xcdcd, vec![set("m", &[])]), 1)]
fn a_grass_wind_round_trips(#[case] model: GrassWind, #[case] sets: u32) {
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, SET_COUNT), sets, "the set count");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn the_writer_counts_a_name_and_its_keys() {
    let bytes = wind(0xcdcd, vec![set("mAmp", &[7, 8, 9])])
        .write(Layout::Pc)
        .expect("writes");
    let name = SET_COUNT + 4;
    assert_eq!(&bytes[4..8], &[0x44, 0x0d, 0xcd, 0xcd], "version and dummy");
    assert_eq!(word(&bytes, name), 4, "the name's length");
    assert_eq!(&bytes[name + 4..name + 9], b"mAmp\0");
    assert_eq!(word(&bytes, name + 9 + 8), 3, "the key count");
    assert_eq!(bytes.len(), name + 9 + 8 + 4 + 12);
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rGrassWind", at: 0 })]
#[case::a_set_count_past_the_end(
    |b: Vec<u8>| set_word(b, SET_COUNT, 1000),
    Error::Truncated { what: "a list's count", at: SET_COUNT }
)]
#[case::a_name_length_past_the_end(
    |b: Vec<u8>| set_word(b, SET_COUNT + 4, 1000),
    Error::Truncated { what: "a name's length", at: SET_COUNT + 4 }
)]
#[case::a_name_without_its_nul(
    |mut b: Vec<u8>| { b[SET_COUNT + 9] = b'x'; b },
    Error::NonZero { what: "a name's terminator", at: SET_COUNT + 9 }
)]
#[case::a_key_count_past_the_end(
    |b: Vec<u8>| set_word(b, SET_COUNT + 18, 1000),
    Error::Truncated { what: "a list's count", at: SET_COUNT + 18 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: SET_COUNT + 26, count: 1 }
)]
fn a_malformed_grass_wind_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = wind(0, vec![set("m", &[5])])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(GrassWind::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&wind(0, vec![]), 3397);
    let model = read.expect("reads");
    assert_eq!(
        model,
        GrassWind::Unknown {
            version: 3397,
            bytes: Rest(bytes[6..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(3397)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_dummy("rGrassWind", "dummy", None)]
#[case::the_class_id("rGrassWind", "mDTI", Some(0x94))]
#[case::a_set_name("rGrassWind::cParamSet", "mName", Some(0x8))]
#[case::a_set_keys("rGrassWind::cParamSet", "mpParams", Some(0x20))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = GrassWind::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}
