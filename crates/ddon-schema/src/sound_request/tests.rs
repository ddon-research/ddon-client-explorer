use super::{
    ELEMENT_HEAD, ELEMENT_TAIL, MAGIC, RequestElement, SoundRequest, Speaker, SpeakerSet,
    element_members,
};
use crate::core::{FieldTable, Resource};
use crate::record::{Record, size};
use crate::stream::Reader;
use crate::{Error, Layout, Text};
use rstest::rstest;

/// An element naming bank `bank` (-1 for none).
fn element(bank: i32) -> RequestElement {
    let mut head: Vec<u8> = (0..100).cycle().take(ELEMENT_HEAD).collect();
    head[0x54..0x58].copy_from_slice(&bank.to_le_bytes());
    let (head_members, tail_members) = element_members();
    assert_eq!(size(&head_members), Ok(ELEMENT_HEAD));
    assert_eq!(size(&tail_members), Ok(ELEMENT_TAIL));
    let record =
        |bytes: &[u8], members| Record::read(&mut Reader::new(bytes), members).expect("reads");
    RequestElement {
        head: record(&head, &head_members),
        bank: 0,
        package: 0,
        tail: record(&[0x11; ELEMENT_TAIL], &tail_members),
        speaker_set: 0,
    }
}

fn request(banks: &[i32], paths: &[&str], sets: usize, speakers: usize) -> SoundRequest {
    SoundRequest {
        padding: 0,
        elements: banks.iter().copied().map(element).collect(),
        bank_paths: paths.iter().copied().map(Text::from).collect(),
        speaker_sets: vec![
            SpeakerSet {
                coordinate: 1,
                speaker_num: 2,
                speaker: -1,
            };
            sets
        ],
        speakers: vec![
            Speaker {
                position: [1.0, 2.0, 3.0],
                orientation: [0.0, -1.0, 0.5],
                directional_curve: -1,
            };
            speakers
        ],
    }
}

#[rstest]
#[case::empty(request(&[], &[], 0, 0))]
#[case::an_element_without_a_bank(request(&[-1], &[], 0, 0))]
#[case::one_bank(request(&[0], &["sound\\se\\a"], 0, 0))]
#[case::many_with_speakers(request(&[1, -1, 0, 1], &["sound\\a", "sound\\bb"], 2, 3))]
fn a_request_round_trips_and_crosses_layouts(#[case] request: SoundRequest) {
    for layout in Layout::ALL {
        let bytes = request.write(layout).expect("writes");
        let read = SoundRequest::read(&bytes, layout).expect("reads");
        assert_eq!(read, request, "{layout}");
        assert_eq!(read.write(layout), Ok(bytes), "{layout}");
    }
    let pc = request.write(Layout::Pc).expect("writes");
    let ps4 = SoundRequest::read(&pc, Layout::Pc)
        .and_then(|read| read.write(Layout::Ps4))
        .expect("crosses to the PS4");
    let back = SoundRequest::read(&ps4, Layout::Ps4).and_then(|read| read.write(Layout::Pc));
    assert_eq!(back, Ok(pc));
}

#[rstest]
#[case::pc(Layout::Pc, 0x34, 0x84, 12, 28)]
#[case::ps4(Layout::Ps4, 0x48, 0x90, 16, 32)]
fn the_blocks_take_the_layout_width(
    #[case] layout: Layout,
    #[case] header: usize,
    #[case] element: usize,
    #[case] set: usize,
    #[case] speaker: usize,
) {
    let bytes = request(&[0], &["ab"], 1, 1).write(layout).expect("writes");
    let word = layout.pointer_width();
    let table = header + element;
    let paths = table + word;
    let sets = (paths + 3).next_multiple_of(16);
    assert_eq!(bytes.len(), sets + set + speaker);
    let at =
        |offset: usize| u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("four"));
    assert_eq!(at(0), MAGIC);
    assert_eq!(at(0x20), u32::try_from(table).expect("small"));
    assert_eq!(at(0x20 + word), u32::try_from(sets).expect("small"));
    assert_eq!(at(table), u32::try_from(paths).expect("small"));
    assert_eq!(&bytes[paths..paths + 3], b"ab\0");
}

fn set_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// `request(&[0], &["ab"], 0, 0)` at the PC width: the table at 0xb8, the path at 0xbc, the
/// padding from 0xbf to 0xc0.
#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "Magic", at: 0 })]
#[case::another_version(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 4, 2); bytes },
    Error::Unexpected { what: "Version", at: 4, found: 2, expected: 3 }
)]
#[case::a_directional_curve(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 0x14, 1); bytes },
    Error::NonZero { what: "numDirectionalCurve", at: 0x14 }
)]
#[case::a_path_offset_off_by_one(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 0xb8, 0xbd); bytes },
    Error::Unexpected { what: "a bank's path offset", at: 0xb8, found: 0xbd, expected: 0xbc }
)]
#[case::a_padding_byte(
    |mut bytes: Vec<u8>| { bytes[0xbf] = 1; bytes },
    Error::NonZero { what: "the padding before the speaker sets", at: 0xbf }
)]
#[case::a_speaker_offset_elsewhere(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 0x28, 0); bytes },
    Error::Unexpected { what: "a ReadHeader offset", at: 0x28, found: 0, expected: 0xc0 }
)]
#[case::a_negative_bank_index(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 0x34 + 0x54, u32::MAX - 1); bytes },
    Error::Invalid { what: "mBankFileNameTableIndex", why: "it is negative and not -1" }
)]
#[case::a_trailing_byte(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Error::Trailing { at: 0xc0, count: 1 }
)]
fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = request(&[0], &["ab"], 0, 0)
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(SoundRequest::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::a_path_no_element_names(
    request(&[-1], &["a"], 0, 0),
    Error::Invalid { what: "the bank paths", why: "there is not one per index up to the largest an element names" }
)]
#[case::a_short_head(
    SoundRequest { elements: vec![RequestElement { head: Record::default(), ..element(-1) }], ..request(&[], &[], 0, 0) },
    Error::Invalid { what: "an element's head", why: "it holds no s32 mBankFileNameTableIndex" }
)]
#[case::a_short_tail(
    SoundRequest { elements: vec![RequestElement { tail: Record::default(), ..element(-1) }], ..request(&[], &[], 0, 0) },
    Error::Invalid { what: "a record", why: "it does not hold one value per member of its type" }
)]
#[case::a_pointer_past_32_bits(
    SoundRequest { elements: vec![RequestElement { bank: 1 << 32, ..element(-1) }], ..request(&[], &[], 0, 0) },
    Error::Overflow { what: "Element::mpBank" }
)]
fn a_model_the_pc_layout_cannot_hold_is_refused(
    #[case] request: SoundRequest,
    #[case] expected: Error,
) {
    assert_eq!(request.write(Layout::Pc), Err(expected));
}

#[test]
fn a_request_exports_to_json_and_back_with_its_field_table() {
    let request = request(&[0], &["ab"], 1, 1);
    let json = serde_json::to_string(&request).expect("serializes");
    assert_eq!(
        serde_json::from_str::<SoundRequest>(&json).expect("and back"),
        request
    );
    assert_eq!(request.elements[0].bank_index(), Some(0));
    for (layout, at) in [(Layout::Pc, 0x60), (Layout::Ps4, 0x68)] {
        let table = SoundRequest::field_table(layout);
        let lfe = table
            .iter()
            .find(|row| row.name == "mLFESend")
            .expect("a row");
        assert_eq!(lfe.offset, Some(at), "{layout}");
    }
}

#[rstest]
#[case::pc(Layout::Pc)]
#[case::ps4(Layout::Ps4)]
fn the_element_rows_follow_the_file_order(#[case] layout: Layout) {
    let table = SoundRequest::field_table(layout);
    let offsets: Vec<usize> = table
        .iter()
        .filter(|row| row.record == "Element")
        .filter_map(|row| row.offset)
        .collect();
    assert!(offsets.is_sorted(), "{layout}: {offsets:x?}");
    let names: Vec<&str> = table.iter().map(|row| row.name).collect();
    let at = |name| names.iter().position(|n| *n == name).expect("a row");
    assert_eq!(at("mpPackage"), at("mpBank") + 1);
    assert_eq!(at("mLFESend"), at("mpPackage") + 1);
}
