//! rSoundSubMixer: a sub-mixer reads and writes back with the fader count the writer computes
//! and its padding as zeros, a count past the end, a padding byte that is not zero and a
//! trailing byte are refused, and another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::sound_sub_mixer::{Fader, SoundSubMixer, SubMixer};
use ddon_client::tbl2::types::{Array, F32, List};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn fader(fader_id: u8) -> Fader {
    Fader {
        fader_id,
        send_id: -1,
        vol: F32(-6.5),
        eq_no: -1,
        effect_no: 2,
        abs: 1,
        transition_time: 500,
        curve: -3,
        sustain_time: 0,
        release_time: 65_535,
    }
}

fn mixer(faders: Vec<Fader>) -> SoundSubMixer {
    SoundSubMixer::V1(SubMixer {
        active: 1,
        priority: -2,
        eq_preset: Array([0, -1, 2, 3, 4, 5, 6, 7, i32::MIN]),
        reverb_preset: Array([-1, 0, 1, i32::MAX]),
        faders: List(faders),
    })
}

/// The offset of the fader count: the header, two bytes, their padding and the presets.
const FADER_COUNT: usize = 8 + 2 + 2 + 36 + 16;
/// A fader's width with its padding.
const FADER: usize = 20;

#[rstest]
#[case::no_fader(mixer(vec![]), 0)]
#[case::one_fader(mixer(vec![fader(0)]), 1)]
#[case::many_faders(mixer(vec![fader(3), fader(0), fader(255)]), 3)]
fn a_sub_mixer_round_trips(#[case] model: SoundSubMixer, #[case] faders: u8) {
    let bytes = round_trip(&model);
    assert_eq!(
        word(&bytes, FADER_COUNT),
        u32::from(faders),
        "the fader count"
    );
    assert_eq!(bytes.len(), FADER_COUNT + 4 + FADER * usize::from(faders));
    assert_eq!(&bytes[10..12], &[0, 0], "the padding before the presets");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rSoundSubMixer", at: 0 })]
#[case::a_fader_count_past_the_end(
    |b: Vec<u8>| set_word(b, FADER_COUNT, 1000),
    Error::Truncated { what: "a list's count", at: FADER_COUNT }
)]
#[case::padding_before_the_presets_not_zero(
    |mut b: Vec<u8>| { b[11] = 1; b },
    Error::NonZero { what: "padding", at: 11 }
)]
#[case::padding_in_a_fader_not_zero(
    |mut b: Vec<u8>| { b[FADER_COUNT + 4 + 10] = 1; b },
    Error::NonZero { what: "padding", at: FADER_COUNT + 4 + 10 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: FADER_COUNT + 4 + FADER, count: 1 }
)]
fn a_malformed_sub_mixer_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = mixer(vec![fader(1)]).write(Layout::Pc).expect("writes");
    assert_eq!(
        SoundSubMixer::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&mixer(vec![fader(1)]), 2);
    let model = read.expect("reads");
    assert_eq!(
        model,
        SoundSubMixer::Unknown {
            version: 2,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(2)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_priority("rSoundSubMixer", "mPriority", Some(0xe5))]
#[case::the_presets("rSoundSubMixer", "mReverbPreset", Some(0xd4))]
#[case::a_fader("rSoundSubMixer::Fader", "mReleaseTime", Some(0x14))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = SoundSubMixer::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}
