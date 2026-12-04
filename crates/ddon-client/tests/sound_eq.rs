//! rSoundEQ: a file reads and writes back with no, one and many equalizers, 68 bytes an
//! equalizer after the twelve of the header; a count past the end, another `OneSize`, a byte
//! no field holds that is not zero and a trailing byte are refused; another version is kept as
//! bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::sound_eq::{EqData, Equalizers, SoundEq};
use ddon_client::tbl2::types::F32;
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn equalizer(id: u32) -> EqData {
    EqData {
        id,
        category: 8,
        enable: 1,
        low_type: 0,
        high_type: 4,
        low_freq: F32(100.0),
        low_gain: F32(-3.5),
        low_q: F32(0.707),
        mid_low_freq: F32(400.0),
        mid_low_gain: F32(0.0),
        mid_low_q: F32(0.707),
        mid_high_freq: F32(1000.0),
        mid_high_gain: F32(-0.0),
        mid_high_q: F32(0.707),
        high_freq: F32(8500.0),
        high_gain: F32(2.0),
        high_q: F32(1.0),
    }
}

fn file(equalizers: Vec<EqData>) -> SoundEq {
    SoundEq::V1(Equalizers { equalizers })
}

fn half(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

#[rstest]
#[case::empty(vec![])]
#[case::one(vec![equalizer(2)])]
#[case::many(vec![equalizer(0), equalizer(2), equalizer(u32::MAX)])]
fn an_equalizer_file_round_trips_68_bytes_an_equalizer(#[case] equalizers: Vec<EqData>) {
    let count = equalizers.len();
    let model = file(equalizers);
    let bytes = round_trip(&model);
    assert_eq!(bytes.len(), 12 + 68 * count);
    assert_eq!(&bytes[..6], b"EQUR\x01\0", "the magic and the version");
    assert_eq!(usize::from(half(&bytes, 6)), count, "ArrayNum");
    assert_eq!(half(&bytes, 8), 60, "OneSize");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn an_equalizer_is_its_id_its_category_then_its_parameters() {
    let bytes = file(vec![equalizer(2)]).write(Layout::Pc).expect("writes");
    assert_eq!(word(&bytes, 12), 2, "mId");
    assert_eq!(word(&bytes, 16), 8, "mCategory");
    assert_eq!(word(&bytes, 28), 4, "mHighType");
    assert_eq!(word(&bytes, 32), 100.0_f32.to_bits(), "mLowFreq");
    assert_eq!(word(&bytes, 76), 1.0_f32.to_bits(), "mHighQ");
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rSoundEQ", at: 0 })]
#[case::a_count_past_the_end(
    |b: Vec<u8>| set_word(b, 4, 1 | 2 << 16),
    Error::Truncated { what: "rSoundEQ", at: 0 }
)]
#[case::another_one_size(
    |mut b: Vec<u8>| { b[8] = 68; b },
    Error::Unexpected { what: "OneSize", at: 8, found: 68, expected: 60 }
)]
#[case::a_byte_after_the_version_that_is_not_zero(
    |mut b: Vec<u8>| { b[5] = 1; b },
    Error::NonZero { what: "padding", at: 5 }
)]
#[case::a_byte_after_one_size_that_is_not_zero(
    |mut b: Vec<u8>| { b[10] = 1; b },
    Error::NonZero { what: "padding", at: 10 }
)]
#[case::a_trailing_byte(|mut b: Vec<u8>| { b.push(0); b }, Error::Trailing { at: 80, count: 1 })]
fn a_malformed_equalizer_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = file(vec![equalizer(2)]).write(Layout::Pc).expect("writes");
    assert_eq!(SoundEq::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn a_count_the_header_cannot_hold_is_refused() {
    let model = file(vec![equalizer(1); usize::from(u16::MAX) + 1]);
    assert_eq!(
        model.write(Layout::Pc),
        Err(Error::Overflow { what: "ArrayNum" })
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&file(vec![]), 2);
    let model = read.expect("reads");
    assert_eq!(
        model,
        SoundEq::Unknown {
            version: 2,
            bytes: Rest(bytes[5..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(2)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_count("rSoundEQ", "ArrayNum", Some(6), None)]
#[case::the_equalizers("rSoundEQ", "mSoundEQ", Some(12), Some(0x80))]
#[case::the_category("rSoundEQ::cEQData", "mCategory", Some(4), Some(0xc))]
#[case::the_last("rSoundEQ::cEQData", "mEQData.mHighQ", Some(64), Some(0x48))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] offset: Option<usize>,
    #[case] member_offset: Option<usize>,
) {
    let rows = SoundEq::field_table(Layout::Pc);
    let row = row(&rows, record, name);
    assert_eq!((row.offset, row.member_offset), (offset, member_offset));
}
