//! A wave's chunks read by their id: `fmt `, `data`, `smpl`, `tIME` and `ver.` as their
//! layouts, the constant `tIME` and `ver.` bodies derived, and a body off its id's layout, or of
//! another id, kept as its bytes; each writes back the same bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::wave::{
    Chunk, Coefficient, FORMAT_ADPCM, Format, SampleLoop, Sampler, TIME, VERSION, Wave,
};
use rstest::rstest;

/// The seven standard coefficient pairs.
const PAIRS: [(i16, i16); 7] = [
    (256, 0),
    (512, -256),
    (0, 0),
    (192, 64),
    (240, 0),
    (460, -208),
    (392, -232),
];

/// A client wave's format: mono, 48,000 frames a second, blocks of 70 bytes.
fn format() -> Format {
    Format {
        format_tag: FORMAT_ADPCM,
        channels: 1,
        samples_per_sec: 48_000,
        avg_bytes_per_sec: 26_250,
        block_align: 70,
        bits_per_sample: 4,
        samples_per_block: 128,
        coefficients: PAIRS
            .iter()
            .map(|&(first, second)| Coefficient { first, second })
            .collect(),
    }
}

/// [`format`]'s 50 bytes.
fn format_body() -> Vec<u8> {
    let mut body = Vec::new();
    for half in [FORMAT_ADPCM, 1] {
        body.extend(half.to_le_bytes());
    }
    for word in [48_000u32, 26_250] {
        body.extend(word.to_le_bytes());
    }
    for half in [70u16, 4, 32, 128, 7] {
        body.extend(half.to_le_bytes());
    }
    for (first, second) in PAIRS {
        body.extend(first.to_le_bytes());
        body.extend(second.to_le_bytes());
    }
    body
}

/// A client wave's sampler: unity note 60, one loop from frame 3 to frame 900.
fn sampler() -> Sampler {
    Sampler {
        manufacturer: 0,
        product: 0,
        sample_period: 20_833,
        midi_unity_note: 60,
        midi_pitch_fraction: 0,
        smpte_format: 0,
        smpte_offset: 0,
        loops: vec![SampleLoop {
            cue_point_id: 0,
            loop_type: 0,
            start: 3,
            end: 900,
            fraction: 0,
            play_count: 1,
        }],
    }
}

/// [`sampler`]'s 60 bytes.
fn sampler_body() -> Vec<u8> {
    [0u32, 0, 20_833, 60, 0, 0, 0, 1, 0, 0, 0, 3, 900, 0, 1]
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect()
}

/// `body` with the byte at `at` changed.
fn changed(mut body: Vec<u8>, at: usize) -> Vec<u8> {
    body[at] ^= 0x40;
    body
}

/// `body` with `bytes` after it.
fn longer(mut body: Vec<u8>, bytes: &[u8]) -> Vec<u8> {
    body.extend_from_slice(bytes);
    body
}

/// `body` without its last byte.
fn shorter(mut body: Vec<u8>) -> Vec<u8> {
    body.pop();
    body
}

/// A wave holding `chunk` inside the RIFF size and the constant chunks after it, written, then
/// read back: refused where the chunk does not give its bytes back.
fn written_and_read(chunk: Chunk) -> Wave {
    let wave = Wave {
        chunks: vec![chunk],
        trailer: vec![Chunk::Time, Chunk::Version],
    };
    let bytes = wave.write(Layout::Pc).expect("writes");
    let read = Wave::read(&bytes, Layout::Pc).expect("reads back");
    assert_eq!(read, wave);
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
    read
}

#[rstest]
#[case::format(*b"fmt ", format_body(), Chunk::Format(format()))]
#[case::data(*b"data", vec![1, 2, 3], Chunk::Data { bytes: vec![1, 2, 3] })]
#[case::empty_data(*b"data", vec![], Chunk::Data { bytes: vec![] })]
#[case::sampler(*b"smpl", sampler_body(), Chunk::Sampler(sampler()))]
#[case::sampler_without_loops(
    *b"smpl",
    sampler_body()[..36].iter().enumerate().map(|(at, &byte)| if at == 28 { 0 } else { byte }).collect(),
    Chunk::Sampler(Sampler { loops: vec![], ..sampler() })
)]
#[case::time(*b"tIME", TIME.to_vec(), Chunk::Time)]
#[case::version(*b"ver.", VERSION.to_vec(), Chunk::Version)]
#[case::another_id(*b"LIST", vec![5; 7], Chunk::Unknown { id: *b"LIST", data: vec![5; 7] })]
fn each_chunk_reads_by_its_id_and_writes_back_its_body(
    #[case] id: [u8; 4],
    #[case] body: Vec<u8>,
    #[case] expected: Chunk,
) {
    let chunk = Chunk::read(id, body.clone());
    assert_eq!(chunk, expected);
    assert_eq!(chunk.id(), id);
    assert_eq!(chunk.body().expect("its body").as_ref(), body.as_slice());
    written_and_read(chunk);
}

#[rstest]
#[case::time(Chunk::Time, "\"Time\"", &TIME)]
#[case::version(Chunk::Version, "\"Version\"", &VERSION)]
fn a_constant_chunk_holds_no_bytes_in_a_document(
    #[case] chunk: Chunk,
    #[case] json: &str,
    #[case] body: &[u8],
) {
    let document = serde_json::to_string(&chunk).expect("serializes");
    assert_eq!(document, json);
    let read = serde_json::from_str::<Chunk>(json).expect("and back");
    assert_eq!(read.body().expect("its body").as_ref(), body);
}

#[rstest]
#[case::a_time_byte_changed(*b"tIME", changed(TIME.to_vec(), 0))]
#[case::a_time_byte_past(*b"tIME", longer(TIME.to_vec(), &[0]))]
#[case::a_version_byte_changed(*b"ver.", changed(VERSION.to_vec(), 3))]
#[case::a_version_a_byte_short(*b"ver.", shorter(VERSION.to_vec()))]
#[case::a_format_of_another_tag(*b"fmt ", changed(format_body(), 0))]
#[case::a_format_s_cb_size_changed(*b"fmt ", changed(format_body(), 17))]
#[case::a_format_a_byte_short(*b"fmt ", shorter(format_body()))]
#[case::a_format_a_byte_past(*b"fmt ", longer(format_body(), &[0]))]
#[case::a_format_without_its_extension(*b"fmt ", format_body()[..16].to_vec())]
#[case::a_sampler_with_sampler_data(
    *b"smpl",
    longer(changed(sampler_body(), 32), &[0; 0x40]),
)]
#[case::a_sampler_a_byte_short(*b"smpl", shorter(sampler_body()))]
#[case::a_sampler_a_loop_past_its_count(*b"smpl", changed(sampler_body(), 28))]
#[case::empty(*b"fmt ", vec![])]
fn a_body_off_its_id_s_layout_is_kept_as_its_bytes(#[case] id: [u8; 4], #[case] body: Vec<u8>) {
    let chunk = Chunk::read(id, body.clone());
    assert_eq!(chunk, Chunk::Unknown { id, data: body });
    written_and_read(chunk);
}

#[test]
fn a_typed_wave_gives_its_data_and_chunks_by_id() {
    let wave = written_and_read(Chunk::Data { bytes: vec![9; 4] });
    assert_eq!(wave.data(), Some([9; 4].as_slice()));
    assert_eq!(wave.chunk(*b"data").map(Chunk::id), Some(*b"data"));
    assert_eq!(wave.chunk(*b"fmt "), None);
    let without = written_and_read(Chunk::Format(format()));
    assert_eq!(without.data(), None);
}
