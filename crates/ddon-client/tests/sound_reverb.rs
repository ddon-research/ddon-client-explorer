//! rSoundReverb: a file reads and writes back with no, one and many reverbs, 64 bytes a
//! reverb after the twelve of the header; a count past the end, another `OneSize`, a byte no
//! field holds that is not zero and a trailing byte are refused; another version is kept as
//! bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::sound_reverb::{ReverbData, Reverbs, SoundReverb};
use ddon_client::tbl2::types::F32;
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn reverb(id: u32) -> ReverbData {
    ReverbData {
        id,
        output_level: F32(-6.5),
        room: -10_000,
        room_hf: -300,
        decay_time: F32(1.5),
        decay_hf_ratio: F32(1.2),
        reflections: -900,
        reflections_delay: F32(0.2),
        reverb: -500,
        reverb_delay: F32(0.02),
        diffusion: F32(100.0),
        density: F32(100.0),
        hf_reference: F32(12_000.0),
        early_reflection_scaler: F32(100.0),
        lf_reference: F32(20_000.0),
        room_lf: F32(-400.0),
    }
}

fn file(reverbs: Vec<ReverbData>) -> SoundReverb {
    SoundReverb::V1(Reverbs { reverbs })
}

fn half(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

#[rstest]
#[case::empty(vec![])]
#[case::one(vec![reverb(200)])]
#[case::many(vec![reverb(0), reverb(200), reverb(u32::MAX)])]
fn a_reverb_file_round_trips_64_bytes_a_reverb(#[case] reverbs: Vec<ReverbData>) {
    let count = reverbs.len();
    let model = file(reverbs);
    let bytes = round_trip(&model);
    assert_eq!(bytes.len(), 12 + 64 * count);
    assert_eq!(&bytes[..6], b"REVR\x01\0", "the magic and the version");
    assert_eq!(usize::from(half(&bytes, 6)), count, "ArrayNum");
    assert_eq!(half(&bytes, 8), 56, "OneSize");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn a_reverb_is_its_id_its_level_then_its_parameters() {
    let bytes = file(vec![reverb(200)]).write(Layout::Pc).expect("writes");
    assert_eq!(word(&bytes, 12), 200, "mId");
    assert_eq!(word(&bytes, 16), (-6.5_f32).to_bits(), "mOutputLevel");
    assert_eq!(word(&bytes, 20), (-10_000_i32).cast_unsigned(), "mRoom");
    assert_eq!(word(&bytes, 72), (-400.0_f32).to_bits(), "mRoomLF");
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rSoundReverb", at: 0 })]
#[case::a_count_past_the_end(
    |b: Vec<u8>| set_word(b, 4, 1 | 2 << 16),
    Error::Truncated { what: "rSoundReverb", at: 0 }
)]
#[case::another_one_size(
    |mut b: Vec<u8>| { b[8] = 64; b },
    Error::Unexpected { what: "OneSize", at: 8, found: 64, expected: 56 }
)]
#[case::a_byte_after_the_version_that_is_not_zero(
    |mut b: Vec<u8>| { b[5] = 1; b },
    Error::NonZero { what: "padding", at: 5 }
)]
#[case::a_byte_after_one_size_that_is_not_zero(
    |mut b: Vec<u8>| { b[11] = 1; b },
    Error::NonZero { what: "padding", at: 11 }
)]
#[case::a_trailing_byte(|mut b: Vec<u8>| { b.push(0); b }, Error::Trailing { at: 76, count: 1 })]
fn a_malformed_reverb_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = file(vec![reverb(200)]).write(Layout::Pc).expect("writes");
    assert_eq!(SoundReverb::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn a_count_the_header_cannot_hold_is_refused() {
    let model = file(vec![reverb(1); usize::from(u16::MAX) + 1]);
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
        SoundReverb::Unknown {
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
#[case::the_count("rSoundReverb", "ArrayNum", Some(6), None)]
#[case::the_size("rSoundReverb", "OneSize", Some(8), None)]
#[case::the_reverbs("rSoundReverb", "mReverb", Some(12), Some(0x80))]
#[case::the_id("rSoundReverb::cSoundReverbData", "mId", Some(0), Some(0x8))]
#[case::the_level("rSoundReverb::cSoundReverbData", "mOutputLevel", Some(4), Some(0x44))]
#[case::the_last(
    "rSoundReverb::cSoundReverbData",
    "mReverbData.mRoomLF",
    Some(60),
    Some(0x40)
)]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] offset: Option<usize>,
    #[case] member_offset: Option<usize>,
) {
    let rows = SoundReverb::field_table(Layout::Pc);
    let row = row(&rows, record, name);
    assert_eq!((row.offset, row.member_offset), (offset, member_offset));
}
