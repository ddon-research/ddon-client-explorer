//! rSoundSourceMSADPCM and rSoundBank read, write back in both layouts, cross between them,
//! refuse what their writes would not give back, and keep another version as bytes; another
//! magic is refused for every sound class.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus, Word};
use ddon_client::sound_bank::{self, Bank, Bus, Element, Program, SoundBank};
use ddon_client::sound_request::SoundRequest;
use ddon_client::stream_request::SoundStreamRequest;
use ddon_client::wave::{Chunk, Wave};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

// The wave.

fn chunk(id: [u8; 4], length: usize) -> Chunk {
    Chunk::read(id, (1..=7).cycle().take(length).collect())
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
    assert_eq!(
        wave.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn the_riff_size_leaves_the_trailer_out() {
    let bytes = client_wave().write(Layout::Pc).expect("writes");
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
    assert_eq!(word(&bytes, 4), 4 + 58 + 78 + 68);
    assert_eq!(bytes.len(), 8 + 208 + 16 + 12);
    let wave = client_wave();
    assert_eq!(wave.data().map(<[u8]>::len), Some(70));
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
fn a_wave_s_field_table_lists_the_header_a_chunk_and_the_typed_chunks() {
    let rows = Wave::field_table(Layout::Pc);
    let rows: Vec<_> = rows
        .iter()
        .map(|row| (row.record, row.name, row.offset))
        .collect();
    let fields = |record, names: &[(&'static str, usize)]| {
        names
            .iter()
            .map(move |&(name, offset)| (record, name, Some(offset)))
            .collect::<Vec<_>>()
    };
    let mut expected = vec![
        ("RIFF", "ckID", Some(0)),
        ("RIFF", "ckSize", Some(4)),
        ("RIFF", "formType", Some(8)),
        ("RIFF", "chunks", Some(12)),
        ("RIFF", "trailer", None),
    ];
    expected.extend(fields(
        "chunk",
        &[("ckID", 0), ("ckSize", 4), ("ckData", 8)],
    ));
    expected.extend(fields(
        "ADPCMWAVEFORMAT",
        &[
            ("wFormatTag", 0),
            ("nChannels", 2),
            ("nSamplesPerSec", 4),
            ("nAvgBytesPerSec", 8),
            ("nBlockAlign", 12),
            ("wBitsPerSample", 14),
            ("cbSize", 16),
            ("wSamplesPerBlock", 18),
            ("wNumCoef", 20),
            ("aCoef", 22),
        ],
    ));
    expected.extend(fields("ADPCMCOEFSET", &[("iCoef1", 0), ("iCoef2", 2)]));
    expected.extend(fields(
        "smpl",
        &[
            ("dwManufacturer", 0),
            ("dwProduct", 4),
            ("dwSamplePeriod", 8),
            ("dwMIDIUnityNote", 12),
            ("dwMIDIPitchFraction", 16),
            ("dwSMPTEFormat", 20),
            ("dwSMPTEOffset", 24),
            ("cSampleLoops", 28),
            ("cbSamplerData", 32),
            ("Loops", 36),
        ],
    ));
    expected.extend(fields(
        "sample-loop",
        &[
            ("dwIdentifier", 0),
            ("dwType", 4),
            ("dwStart", 8),
            ("dwEnd", 12),
            ("dwFraction", 16),
            ("dwPlayCount", 20),
        ],
    ));
    assert_eq!(rows, expected);
}

// The bank.

/// A program holding `element_num` elements from `first_element`.
fn program(first_element: u64, element_num: u16) -> Program {
    Program {
        program_number: 0xffff,
        monophonic: true,
        element_num,
        historical_random: false,
        padding: 0xf,
        first_element: Some(Word(first_element)),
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
        // One element to each program while they last, none after.
        programs: (0..programs)
            .map(|at| program(at.min(elements) as u64, u16::from(at < elements)))
            .collect(),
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
    assert_eq!(
        bank.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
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
    // The bit fields: 0xffff | 1 << 16 | 1 << 17 | 0xf << 28.
    assert_eq!(word(&bytes, 0x14), 0xf003_ffff);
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
    |bank: &mut Bank| {
        bank.programs[0].element_num = 0x400;
        bank.elements = vec![bank.elements[0].clone(); 0x400];
    },
    Error::Overflow { what: "mElementNum" }
)]
#[case::a_random_amount_past_24_bits(
    |bank: &mut Bank| bank.programs[0].random_amount = 1 << 24,
    Error::Overflow { what: "mRandomAmount" }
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

// Other versions and magics.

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
    assert_eq!(
        expected.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(version)
    );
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

/// The bank's programs with their first elements left out.
fn strip_bank(bank: &mut Bank) {
    for program in &mut bank.programs {
        program.first_element = None;
    }
}

/// Whether each program of a bank read back starts where the one before it ends, inside the
/// element list.
fn bank_ranges_hold(bank: &Bank) -> bool {
    let mut next = 0u64;
    for program in &bank.programs {
        if program.first_element != Some(Word(next)) {
            return false;
        }
        next += u64::from(program.element_num);
    }
    usize::try_from(next).is_ok_and(|end| end <= bank.elements.len())
}

#[rstest]
#[case::add_an_element(
    |bank: &mut Bank| {
        strip_bank(bank);
        bank.programs[0].element_num += 1;
        bank.elements.insert(0, bank.elements[1].clone());
    },
    None
)]
#[case::remove_an_element(
    |bank: &mut Bank| {
        strip_bank(bank);
        bank.programs[0].element_num = 0;
        bank.elements.remove(0);
    },
    None
)]
#[case::remove_a_program(|bank: &mut Bank| { strip_bank(bank); bank.programs.remove(0); }, None)]
#[case::add_a_program(
    |bank: &mut Bank| { strip_bank(bank); bank.programs.push(Program { first_element: None, ..program(0, 2) }); },
    None
)]
#[case::a_range_one_past_the_elements(
    |bank: &mut Bank| { strip_bank(bank); bank.programs[2].element_num = 4; },
    Some(Error::Field {
        record: "program".to_owned(),
        field: "ranges",
        why: "hold 6 items, past the 5 the list holds".to_owned(),
    })
)]
#[case::a_first_element_that_disagrees(
    |bank: &mut Bank| bank.programs[1].first_element = Some(Word(0)),
    Some(Error::Field {
        record: "program 1".to_owned(),
        field: "mpElements",
        why: "is Word(0), not the computed Word(1)".to_owned(),
    })
)]
fn an_edited_bank_writes_ranges_its_programs_can_find(
    #[case] edit: fn(&mut Bank),
    #[case] refused: Option<Error>,
) {
    let mut bank = bank_of(3, 5, 1);
    edit(&mut bank);
    let written = SoundBank::V4(bank).write(Layout::Pc);
    match refused {
        Some(refused) => assert_eq!(written, Err(refused)),
        None => match SoundBank::read(&written.expect("writes"), Layout::Pc) {
            Ok(SoundBank::V4(read)) => assert!(bank_ranges_hold(&read), "{read:?}"),
            other => assert!(other.is_err(), "reads back as version 4"),
        },
    }
}

#[test]
fn a_bank_without_its_first_elements_writes_the_same_bytes() {
    let bytes = bank(3, 5, 1).write(Layout::Pc).expect("writes");
    let mut read = match SoundBank::read(&bytes, Layout::Pc) {
        Ok(SoundBank::V4(read)) => Some(read),
        _ => None,
    }
    .expect("the bank reads back");
    strip_bank(&mut read);
    assert_eq!(SoundBank::V4(read).write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::text(*b"fmt ", "\"fmt \"")]
#[case::a_byte_past_ascii([b'v', b'e', b'r', 0xff], "\"ver\u{ff}\"")]
#[case::zeros([0; 4], r#""\u0000\u0000\u0000\u0000""#)]
fn a_chunk_id_is_four_characters_in_a_document(#[case] id: [u8; 4], #[case] json: &str) {
    let chunk = Chunk::read(id, vec![]);
    let document = serde_json::to_value(&chunk).expect("serializes");
    let expected: serde_json::Value = serde_json::from_str(json).expect("JSON");
    assert_eq!(document["Unknown"]["id"], expected);
    assert_eq!(
        serde_json::from_value::<Chunk>(document).expect("and back"),
        chunk
    );
}

#[rstest]
#[case::three_characters("fmt")]
#[case::five_characters("fmt  ")]
#[case::a_character_past_u_00ff("fm\u{100} ")]
#[case::not_a_string("[102, 109, 116, 32]")]
fn a_chunk_id_that_is_not_four_bytes_is_refused(#[case] id: &str) {
    let id = serde_json::from_str::<serde_json::Value>(id).unwrap_or_else(|_| id.into());
    let document = serde_json::json!({ "Unknown": { "id": id, "data": "" } });
    assert!(serde_json::from_value::<Chunk>(document).is_err());
}
