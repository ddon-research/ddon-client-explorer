//! The sound classes: rSoundSourceMSADPCM, rSoundBank, rSoundRequest and rSoundStreamRequest
//! read, write back in both layouts, cross between them, refuse what their writes would not
//! give back, and keep another version as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_schema::core::{FieldTable, Resource, Rest, SignedWord, VersionStatus, Word};
use ddon_schema::sound_bank::{self, Bank, Bus, Element, Program, SoundBank};
use ddon_schema::sound_request::{
    self, Request, RequestElement, SoundRequest, Speaker, SpeakerSet,
};
use ddon_schema::stream_request::{
    CurveElement, DirectionalCurve, SoundStreamRequest, StreamElement, StreamFormat, StreamInfo,
    StreamRequest,
};
use ddon_schema::wave::{Chunk, Wave};
use ddon_schema::{Error, FieldRow, Layout, Text};
use rstest::rstest;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt::Debug;

/// The model written in each layout reads back as itself and writes the same bytes again; its
/// PC file crosses to the PS4 layout and back; it reads back through JSON. The PC bytes.
fn round_trip<T>(model: &T) -> Vec<u8>
where
    T: Resource + PartialEq + Debug + Serialize + DeserializeOwned,
{
    for layout in Layout::ALL {
        let bytes = model.write(layout).expect("writes");
        let read = T::read(&bytes, layout).expect("reads");
        assert_eq!(&read, model, "{layout}");
        assert_eq!(read.write(layout), Ok(bytes), "{layout}");
    }
    let pc = model.write(Layout::Pc).expect("writes");
    let ps4 = T::read(&pc, Layout::Pc)
        .and_then(|read| read.write(Layout::Ps4))
        .expect("crosses to the PS4");
    let back = T::read(&ps4, Layout::Ps4).and_then(|read| read.write(Layout::Pc));
    assert_eq!(back.as_ref(), Ok(&pc));
    let json = serde_json::to_string(model).expect("serializes");
    assert_eq!(&serde_json::from_str::<T>(&json).expect("and back"), model);
    pc
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn set_word(mut bytes: Vec<u8>, at: usize, value: u32) -> Vec<u8> {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    bytes
}

/// The row of `record`'s `name` in `rows`.
fn row<'a>(rows: &'a [FieldRow], record: &str, name: &str) -> &'a FieldRow {
    rows.iter()
        .find(|row| (row.record, row.name) == (record, name))
        .expect("the member's row")
}

// The wave.

fn chunk(id: [u8; 4], length: usize) -> Chunk {
    Chunk {
        id,
        data: (1..=7).cycle().take(length).collect(),
    }
}

/// The client's shape: `fmt `, `data` and `smpl` inside the RIFF size, `tIME` and `ver.` after.
fn client_wave() -> Wave {
    Wave {
        chunks: vec![
            chunk(*b"fmt ", 50),
            chunk(*b"data", 70),
            chunk(*b"smpl", 60),
        ],
        trailer: vec![chunk(*b"tIME", 8), chunk(*b"ver.", 4)],
    }
}

#[rstest]
#[case::no_chunk(Wave { chunks: vec![], trailer: vec![] })]
#[case::one_chunk(Wave { chunks: vec![chunk(*b"data", 2)], trailer: vec![] })]
#[case::an_odd_chunk_and_its_pad(Wave { chunks: vec![chunk(*b"data", 3), chunk(*b"fact", 4)], trailer: vec![] })]
#[case::the_clients_shape(client_wave())]
#[case::an_odd_trailer(Wave { chunks: vec![], trailer: vec![chunk(*b"ver.", 1)] })]
fn a_wave_round_trips_the_same_in_both_layouts(#[case] wave: Wave) {
    let pc = round_trip(&wave);
    assert_eq!(wave.write(Layout::Ps4), Ok(pc));
    assert_eq!(wave.version_status(), VersionStatus::Season2);
}

#[test]
fn the_riff_size_leaves_the_trailer_out() {
    let bytes = client_wave().write(Layout::Pc).expect("writes");
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
    assert_eq!(word(&bytes, 4), 4 + 58 + 78 + 68);
    assert_eq!(bytes.len(), 8 + 208 + 16 + 12);
    let wave = client_wave();
    assert_eq!(wave.chunk(*b"data").map(|chunk| chunk.data.len()), Some(70));
    assert_eq!(wave.chunk(*b"LIST"), None);
}

/// A wave of one odd chunk: the header, the chunk at 12, its pad byte at 23.
fn odd_wave() -> Vec<u8> {
    let wave = Wave {
        chunks: vec![chunk(*b"data", 3)],
        trailer: vec![],
    };
    wave.write(Layout::Pc).expect("writes")
}

#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "rSoundSourceMSADPCM", at: 0 })]
#[case::not_riff(
    |mut bytes: Vec<u8>| { bytes[0] = b'X'; bytes },
    Error::Unexpected { what: "magic", at: 0, found: 0x4646_4958, expected: 0x4646_4952 }
)]
#[case::not_wave(
    |mut bytes: Vec<u8>| { bytes[8] = b'A'; bytes },
    Error::Unexpected { what: "magic", at: 8, found: 0x4556_4141, expected: 0x4556_4157 }
)]
#[case::a_riff_size_past_the_file(
    |bytes: Vec<u8>| set_word(bytes, 4, 100),
    Error::Invalid { what: "the RIFF size", why: "it does not end within the file, after the form type" }
)]
#[case::a_riff_size_before_the_form_type(
    |bytes: Vec<u8>| set_word(bytes, 4, 3),
    Error::Invalid { what: "the RIFF size", why: "it does not end within the file, after the form type" }
)]
#[case::a_riff_size_inside_a_chunk(
    |bytes: Vec<u8>| set_word(bytes, 4, 8),
    Error::Unexpected { what: "a chunk's end", at: 24, found: 24, expected: 16 }
)]
#[case::a_pad_byte_not_zero(
    |mut bytes: Vec<u8>| { bytes[23] = 1; bytes },
    Error::NonZero { what: "padding", at: 23 }
)]
#[case::a_short_trailer(
    |mut bytes: Vec<u8>| { bytes.extend_from_slice(b"ver."); bytes },
    Error::Truncated { what: "rSoundSourceMSADPCM", at: 0 }
)]
fn a_malformed_wave_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    assert_eq!(Wave::read(&spoil(odd_wave()), Layout::Pc), Err(expected));
}

#[test]
fn a_wave_s_field_table_lists_the_header_and_a_chunk() {
    let rows = Wave::field_table(Layout::Pc);
    let rows: Vec<_> = rows
        .iter()
        .map(|row| (row.record, row.name, row.offset))
        .collect();
    assert_eq!(
        rows,
        [
            ("RIFF", "ckID", Some(0)),
            ("RIFF", "ckSize", Some(4)),
            ("RIFF", "formType", Some(8)),
            ("RIFF", "chunks", Some(12)),
            ("RIFF", "trailer", None),
            ("chunk", "ckID", Some(0)),
            ("chunk", "ckSize", Some(4)),
            ("chunk", "ckData", Some(8)),
        ]
    );
}

// The bank.

fn program(first_element: u64) -> Program {
    Program {
        program_number: 0xffff,
        monophonic: true,
        element_num: 0x3ff,
        historical_random: false,
        padding: 0xf,
        first_element: Word(first_element),
        random_amount: 0x00ab_cdef,
        output_bus: 3,
    }
}

fn element(path: &str, seed: u8) -> Element {
    let signed = i8::from_le_bytes([seed]);
    let wide = u16::from(seed) << 8 | 1;
    Element {
        path: Text::from(path),
        dti_id: 0x724d_f879,
        oscillator: seed,
        attribute: seed,
        attribute2: seed,
        alternate_group: seed,
        random_trigger: seed,
        level: seed,
        random_level_low: seed,
        random_level_high: seed,
        pan: signed,
        random_pan_left: signed,
        random_pan_right: signed,
        link_group: seed,
        pitch: -2,
        random_pitch_low: -1,
        random_pitch_high: 1,
        delay_time: wide,
        velocity_low_range: seed,
        velocity_high_range: seed,
        velocity_low_level: seed,
        velocity_high_level: seed,
        velocity_curve: [0.25, -1.5],
        aeg_attack_time: wide,
        aeg_decay_time: wide,
        aeg_sustain_rate: -3,
        aeg_release_time: wide,
        peg_attack_time: wide,
        peg_decay_time: wide,
        peg_sustain_rate: 3,
        peg_release_time: wide,
        aeg_sustain_level: seed,
        aeg_rate_scaling: signed,
        aeg_rate_velocity_sens: signed,
        peg_initial_level: signed,
        peg_attack_level: signed,
        peg_sustain_level: signed,
        peg_release_level: signed,
        peg_rate_scaling: signed,
        peg_rate_velocity_sens: signed,
        peg_range: signed,
        random_value_low: wide,
        random_value_high: wide,
        filter_type: seed,
        filter_q: seed,
        filter_gain: -4,
        filter_freq: wide,
        random_filter_freq_range: wide,
        filter_freq_velocity_sens: signed,
        original_key: seed,
        low_key: seed,
        high_key: seed,
        flanging_time: wide,
    }
}

fn bus() -> Bus {
    Bus {
        level: 0.5,
        bus_no: 1,
        padding: 0,
        pitch: -12,
    }
}

fn bank_of(programs: usize, elements: usize, buses: usize) -> Bank {
    Bank {
        programs: (0..programs).map(|at| program(at as u64)).collect(),
        elements: (0..elements)
            .map(|at| {
                let path = if at == 0 { "" } else { "sound\\se\\wave\\a" };
                element(path, u8::try_from(at).unwrap_or(0).wrapping_mul(37))
            })
            .collect(),
        buses: vec![bus(); buses],
    }
}

fn bank(programs: usize, elements: usize, buses: usize) -> SoundBank {
    SoundBank::V4(bank_of(programs, elements, buses))
}

/// `sizeof(Element) - offsetof(Element, mDTIID)`, and the path's terminator.
const ELEMENT: usize = 0x50;

#[rstest]
#[case::empty(bank(0, 0, 0))]
#[case::one_each(bank(1, 1, 1))]
#[case::many(bank(3, 5, 2))]
fn a_bank_round_trips_and_crosses_layouts(#[case] bank: SoundBank) {
    round_trip(&bank);
    assert_eq!(bank.version_status(), VersionStatus::Season2);
}

#[rstest]
#[case::pc(Layout::Pc, 12)]
#[case::ps4(Layout::Ps4, 0x18)]
fn a_program_takes_the_layout_s_width(#[case] layout: Layout, #[case] program: usize) {
    let bytes = bank(2, 1, 0).write(layout).expect("writes");
    assert_eq!(bytes.len(), 0x14 + 2 * program + 1 + ELEMENT);
    assert_eq!(
        [word(&bytes, 0), word(&bytes, 4), word(&bytes, 8)],
        [0x524b_4253, 4, 2]
    );
    // The bit fields: 0xffff | 1 << 16 | 0x3ff << 17 | 0xf << 28.
    assert_eq!(word(&bytes, 0x14), 0xf7ff_ffff);
    let pointer = layout.pointer_width();
    assert_eq!(
        word(&bytes, 0x14 + program + pointer),
        1,
        "the second's index"
    );
    assert_eq!(word(&bytes, 0x14 + 2 * pointer), 0x03ab_cdef);
}

#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "rSoundBank", at: 0 })]
#[case::a_short_element(
    |mut bytes: Vec<u8>| { bytes.truncate(0x14 + 12 + 1 + 4 + 10); bytes },
    Error::Truncated { what: "rSoundBank", at: 0 }
)]
#[case::a_byte_after_the_buses(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Error::Trailing { at: 0x14 + 12 + 1 + ELEMENT + 8, count: 1 }
)]
#[case::a_path_past_the_buffer(
    |mut bytes: Vec<u8>| { bytes.splice(0x20..0x20, std::iter::repeat_n(b'p', 64)); bytes },
    sound_bank::LONG_PATH
)]
fn a_malformed_bank_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = bank(1, 1, 1).write(Layout::Pc).expect("writes");
    assert_eq!(SoundBank::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn a_ps4_program_s_padding_is_refused() {
    let bytes = bank(1, 0, 0).write(Layout::Ps4).expect("writes");
    let spoiled = set_word(bytes, 0x18, 1);
    assert_eq!(
        SoundBank::read(&spoiled, Layout::Ps4),
        Err(Error::NonZero {
            what: "padding",
            at: 0x18
        })
    );
}

#[rstest]
#[case::an_element_count_past_10_bits(
    |bank: &mut Bank| bank.programs[0].element_num = 0x400,
    Error::Overflow { what: "mElementNum" }
)]
#[case::a_random_amount_past_24_bits(
    |bank: &mut Bank| bank.programs[0].random_amount = 1 << 24,
    Error::Overflow { what: "mRandomAmount" }
)]
#[case::an_element_index_past_32_bits(
    |bank: &mut Bank| bank.programs[0].first_element = Word(1 << 32),
    Error::Overflow { what: "a pointer-width word" }
)]
#[case::a_path_past_the_buffer(
    |bank: &mut Bank| bank.elements[0].path = Text::from("p".repeat(64).as_str()),
    sound_bank::LONG_PATH
)]
fn a_bank_the_pc_layout_cannot_hold_is_refused(
    #[case] spoil: fn(&mut Bank),
    #[case] expected: Error,
) {
    let mut bank = bank_of(1, 1, 0);
    spoil(&mut bank);
    assert_eq!(SoundBank::V4(bank).write(Layout::Pc), Err(expected));
}

#[rstest]
#[case::the_magic(Layout::Pc, "Header", "mMagic", "u32", Some(0))]
#[case::a_count(Layout::Pc, "Header", "mBusNum", "u32", Some(0x10))]
#[case::a_wide_bit_field(Layout::Pc, "Program", "mProgramNumber", "u32 : 16", Some(0))]
#[case::a_one_bit_field(Layout::Pc, "Program", "mMonophonic", "u32 : 1", Some(0))]
#[case::the_pc_pointer(Layout::Pc, "Program", "mpElements", "u32", Some(4))]
#[case::the_ps4_pointer(Layout::Ps4, "Program", "mpElements", "u64", Some(8))]
#[case::the_ps4_second_word(Layout::Ps4, "Program", "mOutputBus", "u32 : 8", Some(0x10))]
#[case::an_ease_curve(Layout::Pc, "Element", "mVelocityCurve", "MtEaseCurve", None)]
#[case::a_bus_member(Layout::Pc, "Bus", "mPitch", "s16", Some(6))]
fn a_bank_s_field_table_types_each_member(
    #[case] layout: Layout,
    #[case] record: &str,
    #[case] name: &str,
    #[case] kind: &str,
    #[case] offset: Option<usize>,
) {
    let rows = SoundBank::field_table(layout);
    let found = row(&rows, record, name);
    assert_eq!((found.kind, found.offset), (kind, offset));
}

// The request.

/// An element naming bank `bank` (-1 for none).
fn request_element(bank: i32) -> RequestElement {
    RequestElement {
        req_no: 7,
        key: 1,
        velocity: 2,
        category: 3,
        command: 4,
        global: 5,
        pad_01: 0,
        id_1: -1,
        id_2: 2,
        id_3: -3,
        priority: 6,
        prio_mode: 7,
        pad_02: 0,
        limit: 8,
        link: -1,
        program_no: 9,
        pan: -10,
        pad_04: 0,
        vol: 1.0,
        effect_send: 0.5,
        pitch_shift: -11,
        delay_timer: 12,
        booking_timer: 13,
        volume_curve_id: -1,
        effect_curve_id: -1,
        directional_curve_id: -1,
        free_area00_07: 14,
        free_area08: 15,
        free_area09: 16,
        free_area10: 17,
        free_area11: 18,
        free_area12: -19,
        free_area13: 20,
        free_area14: -21,
        free_area15: 22,
        bank_file_name_table_index: bank,
        bank: Word(0),
        package: Word(0),
        lfe_send: -0.25,
        lfe_curve_id: -1,
        center_volume: 23,
        eq_no: 24,
        eq_effect_no: 25,
        effect_no: 26,
        pad_03: 0,
        interior_distance: 2.5,
        doppler_scaler: 1.0,
        speaker_set_index: -1,
        speaker_set: Word(0),
    }
}

fn speaker() -> Speaker {
    Speaker {
        position: [1.0, 2.0, 3.0],
        orientation: [0.0, -1.0, 0.5],
        directional_curve: SignedWord(-1),
    }
}

fn request_of(banks: &[i32], paths: &[&str], sets: usize, speakers: usize) -> Request {
    Request {
        padding: 0,
        elements: banks.iter().copied().map(request_element).collect(),
        bank_paths: paths.iter().copied().map(Text::from).collect(),
        speaker_sets: vec![
            SpeakerSet {
                coordinate: 1,
                speaker_num: 2,
                speaker: SignedWord(-1),
            };
            sets
        ],
        speakers: vec![speaker(); speakers],
    }
}

fn request(banks: &[i32], paths: &[&str], sets: usize, speakers: usize) -> SoundRequest {
    SoundRequest::V3(request_of(banks, paths, sets, speakers))
}

#[rstest]
#[case::empty(request(&[], &[], 0, 0))]
#[case::an_element_without_a_bank(request(&[-1], &[], 0, 0))]
#[case::one_bank(request(&[0], &["sound\\se\\a"], 0, 0))]
#[case::many_with_speakers(request(&[1, -1, 0, 1], &["sound\\a", "sound\\bb"], 2, 3))]
fn a_request_round_trips_and_crosses_layouts(#[case] request: SoundRequest) {
    round_trip(&request);
}

#[rstest]
#[case::pc(Layout::Pc, 0x34, 0x84, 12, 28)]
#[case::ps4(Layout::Ps4, 0x48, 0x90, 16, 32)]
fn a_request_s_blocks_take_the_layout_s_width(
    #[case] layout: Layout,
    #[case] header: usize,
    #[case] element: usize,
    #[case] set: usize,
    #[case] speaker: usize,
) {
    let bytes = request(&[0], &["ab"], 1, 1).write(layout).expect("writes");
    let pointer = layout.pointer_width();
    let table = header + element;
    let paths = table + pointer;
    let sets = (paths + 3).next_multiple_of(16);
    assert_eq!(bytes.len(), sets + set + speaker);
    let offset = |at| usize::try_from(word(&bytes, at)).expect("small");
    assert_eq!(word(&bytes, 0), 0x5251_5253);
    assert_eq!(offset(0x20), table);
    assert_eq!(offset(0x20 + pointer), sets);
    assert_eq!(offset(table), paths);
    assert_eq!(&bytes[paths..paths + 3], b"ab\0");
}

/// `request(&[0], &["ab"], 0, 0)` at the PC width: the table at 0xb8, the path at 0xbc, the
/// padding from 0xbf to 0xc0.
#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "rSoundRequest", at: 0 })]
#[case::a_directional_curve(
    |bytes: Vec<u8>| set_word(bytes, 0x14, 1),
    Error::NonZero { what: "padding", at: 0x14 }
)]
#[case::a_path_table_elsewhere(
    |bytes: Vec<u8>| set_word(bytes, 0x20, 0xbc),
    Error::Unexpected { what: "a ReadHeader offset", at: 0x20, found: 0xbc, expected: 0xb8 }
)]
#[case::a_path_offset_off_by_one(
    |bytes: Vec<u8>| set_word(bytes, 0xb8, 0xbd),
    Error::Unexpected { what: "a bank's path offset", at: 0xb8, found: 0xbd, expected: 0xbc }
)]
#[case::a_padding_byte(
    |mut bytes: Vec<u8>| { bytes[0xbf] = 1; bytes },
    Error::NonZero { what: "padding", at: 0xbf }
)]
#[case::a_speaker_offset_elsewhere(
    |bytes: Vec<u8>| set_word(bytes, 0x28, 0),
    Error::Unexpected { what: "a ReadHeader offset", at: 0x28, found: 0, expected: 0xc0 }
)]
#[case::a_curve_element_offset_elsewhere(
    |bytes: Vec<u8>| set_word(bytes, 0x30, 0),
    Error::Unexpected { what: "a ReadHeader offset", at: 0x30, found: 0, expected: 0xc0 }
)]
#[case::a_negative_bank_index(
    |bytes: Vec<u8>| set_word(bytes, 0x34 + 0x54, u32::MAX - 1),
    Error::Invalid { what: "mBankFileNameTableIndex", why: "it is negative and not -1" }
)]
#[case::a_trailing_byte(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Error::Trailing { at: 0xc0, count: 1 }
)]
fn a_malformed_request_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = request(&[0], &["ab"], 0, 0)
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(SoundRequest::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::a_path_no_element_names(request_of(&[-1], &["a"], 0, 0), sound_request::UNNAMED_PATHS)]
#[case::a_path_too_few(request_of(&[1], &["a"], 0, 0), sound_request::UNNAMED_PATHS)]
#[case::a_negative_index(
    request_of(&[-2], &[], 0, 0),
    Error::Invalid { what: "mBankFileNameTableIndex", why: "it is negative and not -1" }
)]
#[case::a_pointer_past_32_bits(
    Request { elements: vec![RequestElement { bank: Word(1 << 32), ..request_element(-1) }], ..request_of(&[], &[], 0, 0) },
    Error::Overflow { what: "a pointer-width word" }
)]
#[case::an_index_past_32_bits(
    Request { speakers: vec![Speaker { directional_curve: SignedWord(1 << 31), ..speaker() }], ..request_of(&[], &[], 0, 0) },
    Error::Overflow { what: "a signed pointer-width word" }
)]
fn a_request_the_pc_layout_cannot_hold_is_refused(
    #[case] request: Request,
    #[case] expected: Error,
) {
    assert_eq!(SoundRequest::V3(request).write(Layout::Pc), Err(expected));
}

#[rstest]
#[case::pc(Layout::Pc, 0x60)]
#[case::ps4(Layout::Ps4, 0x68)]
fn a_request_s_element_rows_follow_the_file_order(#[case] layout: Layout, #[case] lfe: usize) {
    let rows = SoundRequest::field_table(layout);
    let offsets: Vec<usize> = rows
        .iter()
        .filter(|row| row.record == "Element")
        .filter_map(|row| row.offset)
        .collect();
    assert!(offsets.is_sorted(), "{layout}: {offsets:x?}");
    assert_eq!(row(&rows, "Element", "mLFESend").offset, Some(lfe));
    assert_eq!(
        row(&rows, "ReadHeader", "DirectionalCurveElementOffset").offset,
        Some(0x20 + 4 * layout.pointer_width())
    );
    assert_eq!(row(&rows, "Speaker", "mPosition").kind, "MtFloat3");
}

// The stream request.

/// An element naming stream `source` (-1 for none).
fn stream_element(source: i32) -> StreamElement {
    StreamElement {
        req_no: 1,
        pad_0: 0,
        category: 2,
        command: 3,
        read_type: 4,
        global: 5,
        pad_01: 0,
        id_1: -1,
        id_2: 6,
        id_3: -7,
        priority: 8,
        prio_mode: 9,
        pad_02: 0,
        limit: 10,
        link: -1,
        pan: 11,
        vol: 1.0,
        effect_send: 0.75,
        pitch_shift: -12,
        delay_timer: 13,
        booking_timer: 14,
        volume_curve_id: -1,
        effect_curve_id: -1,
        directional_curve_id: -1,
        time: 15,
        kill_time: 16,
        free_area00_07: 17,
        free_area08: 18,
        free_area09: 19,
        free_area10: 20,
        free_area11: 21,
        free_area12: -22,
        free_area13: 23,
        free_area14: -24,
        free_area15: 25,
        src_file_name_table_index: source,
        disk_location: 26,
        lfe_send: 0.125,
        center_volume: 27,
        lfe_curve_id: -1,
        eq_no: 28,
        eq_effect_no: 29,
        effect_no: 30,
        pad_03: 0,
        interior_distance: 3.5,
        doppler_scaler: 1.0,
        speaker_set_index: 0,
        speaker_set: Word(0),
        source: Word(0),
    }
}

fn stream(path: Option<&str>) -> StreamInfo {
    StreamInfo {
        path: path.map(Text::from),
        format: StreamFormat {
            stream_length: 0xa78c,
            sample_num: 0x2_cef8,
            channel_num: 1,
            sample_rate: 48_000,
            loop_start: -1,
            loop_end: -1,
            dti_id: 0x255d_51cd,
            format: 3,
        },
    }
}

/// A request of a stream per path, an element per stream and `speakers` of each speaker
/// block.
fn stream_request_of(paths: &[Option<&str>], speakers: usize) -> StreamRequest {
    let sources = 0..i32::try_from(paths.len()).expect("few streams");
    StreamRequest {
        streams: paths.iter().copied().map(stream).collect(),
        elements: sources.map(stream_element).collect(),
        speaker_sets: vec![
            SpeakerSet {
                coordinate: 1,
                speaker_num: 2,
                speaker: SignedWord(0),
            };
            speakers
        ],
        speakers: vec![speaker(); speakers],
        curves: vec![
            DirectionalCurve {
                element_num: 1,
                zero_radian_value: 1.0,
                pi_radian_value: 0.25,
                element: SignedWord(0),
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

fn stream_request(paths: &[Option<&str>], speakers: usize) -> SoundStreamRequest {
    SoundStreamRequest::V2(stream_request_of(paths, speakers))
}

#[rstest]
#[case::empty(stream_request(&[], 0))]
#[case::one_stream(stream_request(&[Some("sound\\stream\\a")], 0))]
#[case::a_stream_without_its_path(stream_request(&[None, Some("b")], 0))]
#[case::many_with_speakers(stream_request(&[Some("sound\\a"), Some("sound\\bb"), Some("c")], 2))]
fn a_stream_request_round_trips_and_crosses_layouts(#[case] request: SoundStreamRequest) {
    round_trip(&request);
}

#[rstest]
#[case::pc(Layout::Pc, 0x38, 0x24, 0x8c, 12 + 28 + 16 + 8)]
#[case::ps4(Layout::Ps4, 0x50, 0x28, 0x98, 16 + 32 + 0x18 + 8)]
fn a_stream_request_s_blocks_take_the_layout_s_width(
    #[case] layout: Layout,
    #[case] header: usize,
    #[case] info: usize,
    #[case] element: usize,
    #[case] speaker_blocks: usize,
) {
    let bytes = stream_request(&[Some("ab")], 1)
        .write(layout)
        .expect("writes");
    let pointer = layout.pointer_width();
    let elements = header + info;
    let sets = (elements + element).next_multiple_of(16);
    let paths = sets + speaker_blocks;
    assert_eq!(bytes.len(), paths + 3);
    let offset = |at| usize::try_from(word(&bytes, at)).expect("small");
    assert_eq!(word(&bytes, 0), 0x5251_5453);
    assert_eq!(offset(0x20), header);
    assert_eq!(offset(0x20 + pointer), elements);
    assert_eq!(offset(0x20 + 2 * pointer), sets);
    assert_eq!(offset(header), paths);
    assert_eq!(&bytes[paths..], b"ab\0");
}

/// `stream_request(&[Some("ab")], 0)` at the PC width: the stream info at 0x38, the element at
/// 0x5c, the padding from 0xe8 to 0xf0, the path at 0xf0.
#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "rSoundStreamRequest", at: 0 })]
#[case::a_path_offset_off_by_one(
    |bytes: Vec<u8>| set_word(bytes, 0x38, 0xf1),
    Error::Unexpected { what: "StreamInfo::mPathOffset", at: 0x38, found: 0xf1, expected: 0xf0 }
)]
#[case::a_padding_byte(
    |mut bytes: Vec<u8>| { bytes[0xe9] = 1; bytes },
    Error::NonZero { what: "padding", at: 0xe9 }
)]
#[case::an_element_offset_elsewhere(
    |bytes: Vec<u8>| set_word(bytes, 0x24, 0),
    Error::Unexpected { what: "a ReadHeader offset", at: 0x24, found: 0, expected: 0x5c }
)]
#[case::a_path_past_the_end(
    |mut bytes: Vec<u8>| { bytes.pop(); bytes },
    Error::Truncated { what: "rSoundStreamRequest", at: 0 }
)]
#[case::a_trailing_byte(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Error::Trailing { at: 0xf3, count: 1 }
)]
fn a_malformed_stream_request_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = stream_request(&[Some("ab")], 0)
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(
        SoundStreamRequest::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[rstest]
#[case::an_element_s_pointer(0x50 + 0x28 + 0x84)]
#[case::a_curve_s_pointer(0x50 + 0x28 + 0x98 + 16 + 32 + 12)]
fn a_stream_request_s_ps4_padding_is_refused(#[case] at: usize) {
    let bytes = stream_request(&[Some("ab")], 1)
        .write(Layout::Ps4)
        .expect("writes");
    let spoiled = set_word(bytes, at, 1);
    assert_eq!(
        SoundStreamRequest::read(&spoiled, Layout::Ps4),
        Err(Error::NonZero {
            what: "padding",
            at
        })
    );
}

#[test]
fn a_stream_request_s_pointer_past_32_bits_is_refused_in_the_pc_layout() {
    let mut request = stream_request_of(&[Some("ab")], 0);
    request.elements[0].source = Word(1 << 32);
    let request = SoundStreamRequest::V2(request);
    assert_eq!(
        request.write(Layout::Pc),
        Err(Error::Overflow {
            what: "a pointer-width word"
        })
    );
    assert!(request.write(Layout::Ps4).is_ok());
}

#[rstest]
#[case::pc(Layout::Pc, 0x84, 0x88)]
#[case::ps4(Layout::Ps4, 0x88, 0x90)]
fn a_stream_request_s_field_table_places_the_pointers(
    #[case] layout: Layout,
    #[case] speaker_set: usize,
    #[case] source: usize,
) {
    let rows = SoundStreamRequest::field_table(layout);
    assert_eq!(
        row(&rows, "Element", "mpSpeakerSet").offset,
        Some(speaker_set)
    );
    assert_eq!(row(&rows, "Element", "mpSource").offset, Some(source));
    assert_eq!(
        row(&rows, "StreamInfo", "mFormat").offset,
        Some(layout.pointer_width() + 28)
    );
    assert_eq!(
        row(&rows, "DirectionalCurve", "mpElement").offset,
        Some(0x10 - 4 * usize::from(layout == Layout::Pc))
    );
}

// Every class's other versions.

/// Each class's file with its version word replaced by `version`, as read, with its bytes.
fn with_version<T: Resource>(model: &T, version: u32) -> (Result<T, Error>, Vec<u8>) {
    let bytes = set_word(model.write(Layout::Pc).expect("writes"), 4, version);
    (T::read(&bytes, Layout::Pc), bytes)
}

#[rstest]
#[case::a_bank(5)]
#[case::the_version_before(3)]
fn a_bank_of_another_version_reads_as_bytes(#[case] version: u32) {
    let (read, bytes) = with_version(&bank(1, 1, 1), version);
    let expected = SoundBank::Unknown {
        version,
        bytes: Rest(bytes[8..].to_vec()),
    };
    assert_eq!(read.as_ref(), Ok(&expected));
    assert_eq!(expected.version_status(), VersionStatus::Unknown(version));
    assert_eq!(expected.write(Layout::Pc), Ok(bytes));
}

#[test]
fn a_request_of_another_version_reads_as_bytes() {
    let (read, bytes) = with_version(&request(&[0], &["ab"], 1, 1), 2);
    let expected = SoundRequest::Unknown {
        version: 2,
        bytes: Rest(bytes[8..].to_vec()),
    };
    assert_eq!(read.as_ref(), Ok(&expected));
    assert_eq!(expected.version_status(), VersionStatus::Unknown(2));
    assert_eq!(expected.write(Layout::Ps4), Ok(bytes));
}

#[test]
fn a_stream_request_of_another_version_reads_as_bytes() {
    let (read, bytes) = with_version(&stream_request(&[Some("ab")], 1), 3);
    let expected = SoundStreamRequest::Unknown {
        version: 3,
        bytes: Rest(bytes[8..].to_vec()),
    };
    assert_eq!(read.as_ref(), Ok(&expected));
    assert_eq!(expected.version_status(), VersionStatus::Unknown(3));
    assert_eq!(expected.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::a_bank(SoundBank::read(&[0; 8], Layout::Pc).map(|_| ()))]
#[case::a_request(SoundRequest::read(&[0; 8], Layout::Pc).map(|_| ()))]
#[case::a_stream_request(SoundStreamRequest::read(&[0; 8], Layout::Pc).map(|_| ()))]
fn another_magic_is_refused(#[case] read: Result<(), Error>) {
    assert!(
        matches!(&read, Err(Error::Binary { at: Some(0), .. })),
        "{read:?}"
    );
}
