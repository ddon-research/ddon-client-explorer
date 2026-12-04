//! rSoundHitInfo: hit sounds read and write back with the record count the writer computes,
//! a count past the end and a trailing byte are refused, and another version is kept as
//! bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::sound_hit_info::{HitInfo, HitInfos, SoundHitInfo};
use ddon_client::tbl2::types::List;
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn hit(body: i32) -> HitInfo {
    HitInfo {
        body,
        bone: -1,
        iron: 2,
        stone: 3,
        wood: 4,
        water: 5,
        smoke: 6,
        aalche: 7,
        ice: 8,
        week1: 9,
        week2: 10,
        etc00: i32::MIN,
        etc01: -1,
        etc02: -1,
        etc03: -1,
        etc04: -1,
        etc05: -1,
        etc06: i32::MAX,
    }
}

fn hits(bodies: &[i32]) -> SoundHitInfo {
    SoundHitInfo::V5(HitInfos {
        hits: List(bodies.iter().copied().map(hit).collect()),
    })
}

/// The offset of the record count, after the magic and the version.
const COUNT: usize = 8;
/// A record's width.
const RECORD: usize = 72;

#[rstest]
#[case::no_record(&[], 0)]
#[case::one_record(&[999], 1)]
#[case::many_records(&[999, -1, 0], 3)]
fn hit_sounds_round_trip(#[case] bodies: &[i32], #[case] count: u8) {
    let model = hits(bodies);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, COUNT), u32::from(count), "the record count");
    assert_eq!(bytes.len(), 12 + RECORD * usize::from(count));
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rSoundHitInfo", at: 0 })]
#[case::a_count_past_the_end(
    |b: Vec<u8>| set_word(b, COUNT, 1000),
    Error::Truncated { what: "a list's count", at: COUNT }
)]
#[case::a_record_cut_short(
    |mut b: Vec<u8>| { b.pop(); b },
    Error::Truncated { what: "rSoundHitInfo", at: 0 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 12 + RECORD, count: 1 }
)]
fn malformed_hit_sounds_are_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = hits(&[1]).write(Layout::Pc).expect("writes");
    assert_eq!(SoundHitInfo::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&hits(&[1]), 6);
    let model = read.expect("reads");
    assert_eq!(
        model,
        SoundHitInfo::Unknown {
            version: 6,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(6)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_count("rSoundHitInfo", "mArrayDataNum", Some(0x78), Some(8))]
#[case::a_records_first_member("rSoundHitInfo::cSoundHitInfo", "mBody", Some(0x8), Some(0))]
#[case::a_records_last_member("rSoundHitInfo::cSoundHitInfo", "mEtc06", Some(0x4c), Some(68))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
    #[case] offset: Option<usize>,
) {
    let rows = SoundHitInfo::field_table(Layout::Pc);
    let found = row(&rows, record, name);
    assert_eq!((found.member_offset, found.offset), (member_offset, offset));
}
