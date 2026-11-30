use super::{
    CurveElement, DirectionalCurve, ELEMENT_HEAD, MAGIC, SoundStreamRequest, StreamElement,
    StreamInfo,
};
use crate::core::Resource;
use crate::sound_request::{Speaker, SpeakerSet};
use crate::{Error, Layout, Text};
use rstest::rstest;

/// An element naming stream `source` (-1 for none).
fn element(source: i32) -> StreamElement {
    let mut head: Vec<u8> = (0..100).cycle().take(ELEMENT_HEAD).collect();
    head[0x5c..0x60].copy_from_slice(&source.to_le_bytes());
    StreamElement {
        head,
        speaker_set: 0,
        source: 0,
    }
}

fn stream(path: &str) -> StreamInfo {
    StreamInfo {
        path: Some(Text::from(path)),
        stream_length: 0xa78c,
        sample_num: 0x2_cef8,
        channel_num: 1,
        sample_rate: 48_000,
        loop_start: -1,
        loop_end: -1,
        dti_id: 0x255d_51cd,
        format: 3,
    }
}

/// A request of `paths.len()` streams, an element per stream and `speakers` of each speaker
/// block.
fn request(paths: &[&str], speakers: usize) -> SoundStreamRequest {
    let sources = 0..i32::try_from(paths.len()).expect("few streams");
    SoundStreamRequest {
        streams: paths.iter().copied().map(stream).collect(),
        elements: sources.map(element).collect(),
        speaker_sets: vec![
            SpeakerSet {
                coordinate: 1,
                speaker_num: 2,
                speaker: 0,
            };
            speakers
        ],
        speakers: vec![
            Speaker {
                position: [1.0, 2.0, 3.0],
                orientation: [0.0, -1.0, 0.5],
                directional_curve: -1,
            };
            speakers
        ],
        curves: vec![
            DirectionalCurve {
                element_num: 1,
                zero_radian_value: 1.0,
                pi_radian_value: 0.25,
                element: 0,
            };
            speakers
        ],
        curve_elements: vec![
            CurveElement {
                angle: 0.5,
                value: -2.0,
            };
            speakers
        ],
    }
}

/// Two streams, the first saved without its path (offset 0, no string).
fn without_path() -> SoundStreamRequest {
    let mut request = request(&["a", "b"], 0);
    request.streams[0].path = None;
    request
}

#[rstest]
#[case::empty(request(&[], 0))]
#[case::one_stream(request(&["sound\\stream\\a"], 0))]
#[case::a_stream_without_its_path(without_path())]
#[case::many_with_speakers(request(&["sound\\a", "sound\\bb", "c"], 2))]
fn a_request_round_trips_and_crosses_layouts(#[case] request: SoundStreamRequest) {
    for layout in Layout::ALL {
        let bytes = request.write(layout).expect("writes");
        let read = SoundStreamRequest::read(&bytes, layout).expect("reads");
        assert_eq!(read, request, "{layout}");
        assert_eq!(read.write(layout), Ok(bytes), "{layout}");
    }
    let pc = request.write(Layout::Pc).expect("writes");
    let ps4 = SoundStreamRequest::read(&pc, Layout::Pc)
        .and_then(|read| read.write(Layout::Ps4))
        .expect("crosses to the PS4");
    let back = SoundStreamRequest::read(&ps4, Layout::Ps4).and_then(|read| read.write(Layout::Pc));
    assert_eq!(back, Ok(pc));
}

#[rstest]
#[case::pc(Layout::Pc, 0x38, 0x24, 0x8c, 12 + 28 + 16 + 8)]
#[case::ps4(Layout::Ps4, 0x50, 0x28, 0x98, 16 + 32 + 0x18 + 8)]
fn the_blocks_take_the_layout_width(
    #[case] layout: Layout,
    #[case] header: usize,
    #[case] info: usize,
    #[case] element: usize,
    #[case] speaker_blocks: usize,
) {
    let bytes = request(&["ab"], 1).write(layout).expect("writes");
    let word = layout.pointer_width();
    let elements = header + info;
    let sets = (elements + element).next_multiple_of(16);
    let paths = sets + speaker_blocks;
    assert_eq!(bytes.len(), paths + 3);
    let at =
        |offset: usize| u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("four"));
    assert_eq!(at(0), MAGIC);
    assert_eq!(at(0x20), u32::try_from(header).expect("small"));
    assert_eq!(at(0x20 + word), u32::try_from(elements).expect("small"));
    assert_eq!(at(0x20 + 2 * word), u32::try_from(sets).expect("small"));
    assert_eq!(at(header), u32::try_from(paths).expect("small"));
    assert_eq!(&bytes[paths..], b"ab\0");
}

fn set_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// `request(&["ab"], 0)` at the PC width: the stream info at 0x38, the element at 0x5c, the
/// padding from 0xe8 to 0xf0, the path at 0xf0.
#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "Magic", at: 0 })]
#[case::another_magic(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 0, 0); bytes },
    Error::Unexpected { what: "Magic", at: 0, found: 0, expected: 0x5251_5453 }
)]
#[case::another_version(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 4, 3); bytes },
    Error::Unexpected { what: "Version", at: 4, found: 3, expected: 2 }
)]
#[case::a_path_offset_off_by_one(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 0x38, 0xf1); bytes },
    Error::Unexpected { what: "StreamInfo::mPathOffset", at: 0x38, found: 0xf1, expected: 0xf0 }
)]
#[case::a_padding_byte(
    |mut bytes: Vec<u8>| { bytes[0xe9] = 1; bytes },
    Error::NonZero { what: "the padding before the speaker sets", at: 0xe9 }
)]
#[case::an_element_offset_elsewhere(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 0x24, 0); bytes },
    Error::Unexpected { what: "a ReadHeader offset", at: 0x24, found: 0, expected: 0x5c }
)]
#[case::a_trailing_byte(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Error::Trailing { at: 0xf3, count: 1 }
)]
fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = request(&["ab"], 0).write(Layout::Pc).expect("writes");
    assert_eq!(
        SoundStreamRequest::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[test]
fn a_ps4_padding_byte_is_refused() {
    let mut bytes = request(&["ab"], 1).write(Layout::Ps4).expect("writes");
    // The element's four bytes before its pointers, after the header and the stream info.
    let at = 0x50 + 0x28 + ELEMENT_HEAD;
    bytes[at] = 1;
    assert_eq!(
        SoundStreamRequest::read(&bytes, Layout::Ps4),
        Err(Error::NonZero {
            what: "the padding before Element::mpSpeakerSet",
            at,
        })
    );
}

#[rstest]
#[case::a_short_head(
    SoundStreamRequest { elements: vec![StreamElement { head: vec![], ..element(-1) }], ..request(&[], 0) },
    Error::Invalid { what: "an element's head", why: "it is not Element's 0x84 bytes before mpSpeakerSet" }
)]
#[case::a_pointer_past_32_bits(
    SoundStreamRequest { elements: vec![StreamElement { source: 1 << 32, ..element(-1) }], ..request(&[], 0) },
    Error::Overflow { what: "Element::mpSource" }
)]
fn a_model_the_pc_layout_cannot_hold_is_refused(
    #[case] request: SoundStreamRequest,
    #[case] expected: Error,
) {
    assert_eq!(request.write(Layout::Pc), Err(expected));
}

#[test]
fn a_request_exports_to_json_and_back() {
    let request = request(&["ab"], 1);
    let json = serde_json::to_string(&request).expect("serializes");
    assert_eq!(
        serde_json::from_str::<SoundStreamRequest>(&json).expect("and back"),
        request
    );
    assert_eq!(request.elements[0].source_index(), Some(0));
    assert_eq!(
        StreamElement {
            head: vec![],
            ..element(0)
        }
        .source_index(),
        None
    );
}
