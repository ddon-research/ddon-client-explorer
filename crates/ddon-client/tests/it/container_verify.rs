//! One archive's check over files built byte by byte: the round trip, the inflation and the
//! recompression measure.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::container::{
    ArcKind, Cipher, ContainerError, DATA_ALIGNMENT, EntryCheck, RecompressScratch, Recompression,
    RoundTrip, check, check_container, check_entry_with, deflate,
};
use flate2::Compression;
use flate2::write::ZlibEncoder;
use rstest::rstest;
use std::io::Write;

/// A plain `ARC\0` file of one entry, `stored` at the data alignment, `orgsize` in its record.
fn plain_arc(stored: &[u8], orgsize: u32) -> Vec<u8> {
    let mut bytes = b"ARC\0\x07\x00\x01\x00".to_vec();
    let mut path = [0; 64];
    path[..4].copy_from_slice(b"a\\b1");
    bytes.extend_from_slice(&path);
    bytes.extend_from_slice(&0x4046_f1e1_u32.to_le_bytes());
    bytes.extend_from_slice(&u32::try_from(stored.len()).expect("small").to_le_bytes());
    bytes.extend_from_slice(&(orgsize | 2 << 29).to_le_bytes());
    bytes.extend_from_slice(&u32::try_from(DATA_ALIGNMENT).expect("small").to_le_bytes());
    bytes.resize(DATA_ALIGNMENT, 0);
    bytes.extend_from_slice(stored);
    bytes
}

fn padded(mut stream: Vec<u8>) -> Vec<u8> {
    stream.resize(stream.len().next_multiple_of(8), 0);
    stream
}

const CONTENT: &[u8] = b"the quick brown fox jumps over the lazy dog, the quick brown fox";

/// `CONTENT` deflated by miniz_oxide at level 1, a stream zlib's level 6 does not write.
fn other_compressor() -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::new(1));
    encoder.write_all(CONTENT).expect("in memory");
    padded(encoder.finish().expect("in memory"))
}

fn cipher() -> Cipher {
    Cipher::pc().expect("the PC key suits Blowfish")
}

fn orgsize() -> u32 {
    u32::try_from(CONTENT.len()).expect("small")
}

#[rstest]
#[case::level_6(padded(deflate(CONTENT)), Vec::new())]
#[case::other_compressor(other_compressor(), vec!["a\\b1".to_owned()])]
fn the_recompression_names_the_entries_it_does_not_reproduce(
    #[case] stored: Vec<u8>,
    #[case] not_reproduced: Vec<String>,
) {
    let bytes = plain_arc(&stored, orgsize());
    let measured = check(&bytes, &cipher(), Recompression::Measure);
    assert_eq!(measured.kind, Some(ArcKind::Plain));
    assert_eq!(measured.round_trip, RoundTrip::Identical);
    assert_eq!((measured.entries, measured.inflated), (1, 1));
    assert_eq!(measured.not_reproduced, Some(not_reproduced));
    let skipped = check(&bytes, &cipher(), Recompression::Skip);
    assert_eq!(skipped.not_reproduced, None);
}

#[test]
fn an_entry_that_does_not_inflate_is_named_and_the_archive_still_round_trips() {
    let bytes = plain_arc(&padded(deflate(CONTENT)), orgsize() + 1);
    let checked = check(&bytes, &cipher(), Recompression::Measure);
    assert_eq!(checked.round_trip, RoundTrip::Identical);
    assert_eq!((checked.entries, checked.inflated), (1, 0));
    assert_eq!(checked.failures.len(), 1);
    assert_eq!(checked.failures[0].path, "a\\b1");
    assert!(matches!(
        checked.failures[0].error,
        ContainerError::OrgSize { .. }
    ));
}

#[rstest]
#[case::empty(Vec::new(), None)]
#[case::unknown_magic(b"ARCX\x07\x00\x00\x00".to_vec(), None)]
#[case::records_missing(b"ARCC\x07\x00\x01\x00".to_vec(), Some(ArcKind::Ciphered))]
#[case::records_missing_in_another_version(b"ARCC\x08\x00\x01\x00".to_vec(), Some(ArcKind::Ciphered))]
#[case::ids_missing(b"ARCS\x07\x00\x01\x00".to_vec(), Some(ArcKind::Ids))]
fn a_file_that_does_not_read_is_refused_with_its_kind_when_the_header_reads(
    #[case] bytes: Vec<u8>,
    #[case] kind: Option<ArcKind>,
) {
    let checked = check(&bytes, &cipher(), Recompression::Skip);
    assert_eq!(checked.kind, kind);
    assert_eq!(checked.version, kind.map(|_| u16::from(bytes[4])));
    assert!(matches!(checked.round_trip, RoundTrip::Refused(_)));
    assert_eq!(checked.entries, 0);
}

#[rstest]
#[case::empty(b"ARCS\x07\x00\x00\x00".to_vec())]
#[case::one(b"ARCS\x07\x00\x01\x00\x01\x02\x03\x04\x05\x06\x07\x08".to_vec())]
fn an_id_list_round_trips_with_no_entries(#[case] bytes: Vec<u8>) {
    let checked = check(&bytes, &cipher(), Recompression::Measure);
    assert_eq!(checked.kind, Some(ArcKind::Ids));
    assert_eq!(checked.round_trip, RoundTrip::Identical);
    assert_eq!(checked.entries, 0);
    assert_eq!(checked.not_reproduced, Some(Vec::new()));
}

#[test]
fn check_container_and_entry_with_reused_scratch_match_whole_check() {
    let bytes = plain_arc(&padded(deflate(CONTENT)), orgsize());
    let whole = check(&bytes, &cipher(), Recompression::Measure);
    let container = check_container(&bytes, &cipher());
    assert_eq!(container.kind, whole.kind);
    assert_eq!(container.version, whole.version);
    assert_eq!(container.round_trip, whole.round_trip);
    let resources = container.resources.expect("plain ARC has resources");
    let mut scratch = RecompressScratch::new();
    for entry in &resources.entries {
        assert!(matches!(
            check_entry_with(entry, Recompression::Measure, &mut scratch),
            EntryCheck::Inflated {
                reproduced: Some(true),
                ..
            }
        ));
    }
    let other = plain_arc(&other_compressor(), orgsize());
    let other_resources = check_container(&other, &cipher())
        .resources
        .expect("plain ARC has resources");
    assert!(matches!(
        check_entry_with(
            &other_resources.entries[0],
            Recompression::Measure,
            &mut scratch
        ),
        EntryCheck::Inflated {
            reproduced: Some(false),
            ..
        }
    ));
}
