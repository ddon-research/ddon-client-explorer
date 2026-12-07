//! rSoundSourceOggVorbis: the transform both ways, a generated file read, written back and its
//! pages checked, and a page that fails refused at its offset.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::{FieldTable, Resource};
use ddon_client::sound_source_ogg::{CAPTURE_PATTERN, OggVorbis, decode, encode};
use ddon_client::{Error, Layout};
use rstest::rstest;

const KEY: [u8; 4] = *b"shYF";
/// A length past the generated file's, which keeps it whole.
const WHOLE: usize = usize::MAX;

#[rstest]
#[case::empty(&[], &[])]
#[case::one_byte(&[0x12], &[0x52])]
#[case::not_a_multiple_of_four(&[0x12, 0x34, 0x56, 0x78, 0x9a], &[0x52, 0x2b, 0x3c, 0xc1, 0xda])]
#[case::each_nibble_value(
    &[0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff],
    &[0x73, 0x79, 0x7b, 0x75, 0x37, 0x3d, 0x3f, 0x31, 0xfb, 0xf1, 0xf3, 0xfd, 0xbf, 0xb5, 0xb7, 0xb9]
)]
#[case::swapped_halves(&[0x0f, 0xf0, 0x1e, 0xe1], &[0x83, 0x67, 0xb8, 0x58])]
fn the_transform_goes_both_ways(#[case] stream: &[u8], #[case] body: &[u8]) {
    assert_eq!(encode(KEY, stream), body);
    assert_eq!(decode(KEY, body), stream);
}

/// One Ogg page: the header with its CRC-32, the segment table and the segments.
fn page(sequence: u32, header_type: u8, segments: &[&[u8]]) -> Vec<u8> {
    let mut page = CAPTURE_PATTERN.to_vec();
    page.extend([0, header_type]);
    page.extend(u64::from(sequence).to_le_bytes());
    page.extend(7u32.to_le_bytes());
    page.extend(sequence.to_le_bytes());
    page.extend([0; 4]);
    page.push(u8::try_from(segments.len()).expect("a short table"));
    page.extend(
        segments
            .iter()
            .map(|segment| u8::try_from(segment.len()).expect("a short segment")),
    );
    for segment in segments {
        page.extend(*segment);
    }
    let crc = crc::Crc::<u32>::new(&crc::Algorithm {
        width: 32,
        poly: 0x04c1_1db7,
        init: 0,
        refin: false,
        refout: false,
        xorout: 0,
        check: 0x89a1_897f,
        residue: 0,
    })
    .checksum(&page);
    page[22..26].copy_from_slice(&crc.to_le_bytes());
    page
}

/// A two-page stream as the client stores it: the key, then the rest encoded.
fn file() -> Vec<u8> {
    let ogg = [
        page(0, 2, &[b"\x01vorbis", b"head"]),
        page(1, 4, &[&[0x5a; 200], b"tail"]),
    ]
    .concat();
    [&KEY[..], &encode(KEY, &ogg[4..])].concat()
}

#[test]
fn a_generated_file_reads_writes_back_and_its_pages_check() {
    let bytes = file();
    for layout in Layout::ALL {
        let stream = OggVorbis::read(&bytes, layout).expect("reads");
        assert_eq!(stream.key, KEY);
        assert_eq!(&stream.ogg()[..4], b"OggS");
        assert_eq!(&stream.ogg()[26..29], &[2, 7, 4]);
        assert_eq!(stream.checked_pages(), Ok(2));
        assert_eq!(stream.write(layout), Ok(bytes.clone()), "{layout}");
        let json = serde_json::to_string(&stream).expect("serializes");
        let back: OggVorbis = serde_json::from_str(&json).expect("and back");
        assert_eq!(back, stream);
    }
    let names: Vec<_> = OggVorbis::field_table(Layout::Pc)
        .into_iter()
        .map(|row| row.name)
        .collect();
    assert_eq!(names, ["key", "body"]);
}

#[rstest]
#[case::whole(WHOLE, None, Ok(2))]
#[case::only_the_key(4, None, Err(Error::Truncated { what: "a page's header", at: 0 }))]
#[case::a_flipped_segment_byte(
    WHOLE,
    Some(100),
    Err(Error::Unexpected { what: "a page's CRC-32", at: 62, found: 0, expected: 0 })
)]
#[case::a_flipped_header_byte(
    WHOLE,
    Some(10),
    Err(Error::Unexpected { what: "a page's CRC-32", at: 22, found: 0, expected: 0 })
)]
#[case::a_flipped_capture_pattern(
    WHOLE,
    Some(40),
    Err(Error::Unexpected { what: "a page's capture pattern", at: 40, found: 0, expected: 0 })
)]
#[case::a_cut_header(50, None, Err(Error::Truncated { what: "a page's header", at: 40 }))]
#[case::a_cut_segment_table(68, None, Err(Error::Truncated { what: "a page's segment table", at: 40 }))]
#[case::cut_segments(120, None, Err(Error::Truncated { what: "a page's segments", at: 40 }))]
fn a_page_that_fails_is_refused_at_its_offset(
    #[case] length: usize,
    #[case] flipped: Option<usize>,
    #[case] expected: Result<usize, Error>,
) {
    let mut bytes = file();
    bytes.truncate(length);
    if let Some(at) = flipped {
        bytes[at] ^= 0x40;
    }
    let stream = OggVorbis::read(&bytes, Layout::Pc).expect("any body reads");
    assert_eq!(stream.write(Layout::Pc), Ok(bytes));
    let checked = stream.checked_pages().map_err(|error| match error {
        Error::Unexpected { what, at, .. } => Error::Unexpected {
            what,
            at,
            found: 0,
            expected: 0,
        },
        other => other,
    });
    assert_eq!(checked, expected);
}

#[rstest]
#[case::empty(&[])]
#[case::a_short_key(b"shY")]
fn a_file_without_its_key_is_refused(#[case] bytes: &[u8]) {
    assert!(OggVorbis::read(bytes, Layout::Pc).is_err());
}

#[rstest]
#[case::zero([0; 4], 0)]
#[case::little_endian([0x78, 0x56, 0x34, 0x12], 0x1234_5678)]
#[case::all_ones([0xff; 4], u32::MAX)]
fn a_key_is_its_little_endian_word_in_a_document(#[case] key: [u8; 4], #[case] word: u32) {
    let stream = OggVorbis {
        key,
        stream: vec![],
    };
    let document = serde_json::to_value(&stream).expect("serializes");
    assert_eq!(document["key"], serde_json::json!(word));
    assert_eq!(
        serde_json::from_value::<OggVorbis>(document).expect("and back"),
        stream
    );
}
