use super::{
    Adpcm, Chunk, Extension, FORMAT_ADPCM, Opaque, STANDARD_COEFFICIENTS, SampleLoop, Sampler,
    Wave, WaveFormat,
};
use crate::{Error, Layout};
use rstest::rstest;

/// A chunk's bytes: id, size, body and pad byte.
fn chunk(id: [u8; 4], body: &[u8]) -> Vec<u8> {
    let mut bytes = id.to_vec();
    let size = u32::try_from(body.len()).expect("a small chunk");
    bytes.extend(size.to_le_bytes());
    bytes.extend(body);
    if body.len() % 2 == 1 {
        bytes.push(0);
    }
    bytes
}

/// `fmt `: Microsoft ADPCM, one channel, the standard coefficients (the PC files' 50 bytes).
fn adpcm_format() -> Vec<u8> {
    let mut body = Vec::new();
    for half in [2u16, 1] {
        body.extend(half.to_le_bytes());
    }
    for word in [47_997u32, 26_248] {
        body.extend(word.to_le_bytes());
    }
    for half in [70u16, 4, 32, 128, 7] {
        body.extend(half.to_le_bytes());
    }
    for [first, second] in STANDARD_COEFFICIENTS {
        body.extend(first.to_le_bytes());
        body.extend(second.to_le_bytes());
    }
    chunk(*b"fmt ", &body)
}

fn sampler() -> Vec<u8> {
    let words = [0u32, 0, 20_890, 60, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1];
    chunk(*b"smpl", &words.map(u32::to_le_bytes).concat())
}

/// A file as the PC client's are: the form's chunks, then `tIME` and `ver.` after it.
fn file(form: &[Vec<u8>], trailing: &[Vec<u8>]) -> Vec<u8> {
    let mut body = b"WAVE".to_vec();
    body.extend(form.concat());
    let mut bytes = chunk(*b"RIFF", &body);
    bytes.extend(trailing.concat());
    bytes
}

fn pc_file(data: &[u8]) -> Vec<u8> {
    file(
        &[adpcm_format(), chunk(*b"data", data), sampler()],
        &[
            chunk(*b"tIME", &[0x0f, 0x27, 0x0c, 0x1f, 0x17, 0x3b, 0x3b, 0]),
            chunk(*b"ver.", &[1, 0, 0, 0]),
        ],
    )
}

#[test]
fn a_pc_file_reads_into_its_fields() {
    let wave = Wave::read(&pc_file(&[7; 70]), Layout::Pc).expect("reads");
    let expected = Wave {
        format: WaveFormat {
            tag: FORMAT_ADPCM,
            channels: 1,
            sample_rate: 47_997,
            byte_rate: 26_248,
            block_align: 70,
            bits_per_sample: 4,
            extension: Extension::Adpcm(Adpcm {
                samples_per_block: 128,
                coefficients: STANDARD_COEFFICIENTS.to_vec(),
            }),
        },
        chunks: vec![
            Chunk::Data(vec![7; 70]),
            Chunk::Sampler(Sampler {
                manufacturer: 0,
                product: 0,
                sample_period: 20_890,
                midi_unity_note: 60,
                midi_pitch_fraction: 0,
                smpte_format: 0,
                smpte_offset: 0,
                loops: vec![SampleLoop {
                    cue_point_id: 0,
                    kind: 0,
                    start: 0,
                    end: 0,
                    fraction: 0,
                    play_count: 1,
                }],
                sampler_data: vec![],
            }),
        ],
        trailing: vec![
            Opaque {
                id: "tIME".to_owned(),
                bytes: vec![0x0f, 0x27, 0x0c, 0x1f, 0x17, 0x3b, 0x3b, 0],
            },
            Opaque {
                id: "ver.".to_owned(),
                bytes: vec![1, 0, 0, 0],
            },
        ],
    };
    assert_eq!(wave, expected);
    assert_eq!(wave.data(), Some(&[7; 70][..]));
}

#[rstest]
#[case::a_pc_file(pc_file(&[7; 70]))]
#[case::odd_data_with_its_pad(pc_file(&[1, 2, 3]))]
#[case::no_data(file(&[adpcm_format()], &[]))]
#[case::pcm_without_cb_size(file(&[chunk(*b"fmt ", &[1, 0, 2, 0, 0x44, 0xac, 0, 0, 0x10, 0xb1, 2, 0, 4, 0, 16, 0]), chunk(*b"data", &[0; 8])], &[]))]
#[case::another_tag_extension(file(&[chunk(*b"fmt ", &[0x11, 0, 1, 0, 0x44, 0xac, 0, 0, 0, 0, 0, 0, 0, 2, 4, 0, 2, 0, 0xf9, 1])], &[]))]
#[case::an_unknown_chunk(file(&[adpcm_format(), chunk(*b"LIST", b"INFOx")], &[]))]
fn a_file_round_trips(#[case] bytes: Vec<u8>) {
    let wave = Wave::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(wave.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::empty(vec![], Error::Truncated { what: "a chunk's id", at: 0 })]
#[case::not_riff(chunk(*b"RIFX", b"WAVE"), Error::Invalid { what: "the file", why: "it does not start with a RIFF chunk" })]
#[case::not_wave(chunk(*b"RIFF", b"AVI "), Error::Invalid { what: "the RIFF form", why: "its type is not WAVE" })]
#[case::data_first(file(&[chunk(*b"data", &[0; 2])], &[]), Error::Invalid { what: "the WAVE form", why: "its first chunk is not `fmt `" })]
#[case::a_chunk_past_the_form(
    {
        let mut bytes = file(&[adpcm_format()], &[]);
        bytes[4] -= 2;
        bytes
    },
    Error::Truncated { what: "a chunk", at: 20 }
)]
#[case::a_pad_byte_not_zero(
    {
        let mut bytes = pc_file(&[1, 2, 3]);
        bytes[12 + 58 + 11] = 9;
        bytes
    },
    Error::NonZero { what: "a chunk's pad byte", at: 81 }
)]
#[case::cb_size_not_the_rest(
    file(&[chunk(*b"fmt ", &[1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0])], &[]),
    Error::Unexpected { what: "cbSize", at: 36, found: 4, expected: 2 }
)]
#[case::coefficients_not_the_rest(
    {
        let mut bytes = file(&[adpcm_format()], &[]);
        bytes[40] = 6;
        bytes
    },
    Error::Unexpected { what: "wNumCoef", at: 40, found: 6, expected: 7 }
)]
#[case::loops_past_the_chunk(
    file(&[adpcm_format(), chunk(*b"smpl", &[0u32; 7].iter().chain(&[9, 0]).flat_map(|word| u32::to_le_bytes(*word)).collect::<Vec<u8>>())], &[]),
    Error::Truncated { what: "the sample loops", at: 106 }
)]
#[case::a_trailing_id_not_ascii(
    [pc_file(&[0; 2]), chunk([0xff, b'a', b'b', b'c'], &[])].concat(),
    Error::Invalid { what: "a chunk's id", why: "it is not four ASCII characters" }
)]
fn a_file_the_writer_would_not_give_back_is_refused(#[case] bytes: Vec<u8>, #[case] error: Error) {
    assert_eq!(Wave::read(&bytes, Layout::Pc), Err(error));
}

#[test]
fn the_ps4_has_no_such_class() {
    let refused = Error::Invalid {
        what: "rSoundSourceMSADPCM",
        why: "the PS4 client has no such class: its sound sources are ATRAC9's",
    };
    let bytes = pc_file(&[0; 2]);
    assert_eq!(Wave::read(&bytes, Layout::Ps4), Err(refused.clone()));
    let wave = Wave::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(wave.write(Layout::Ps4), Err(refused));
}

fn edited(edit: impl FnOnce(&mut Wave)) -> Wave {
    let mut wave = Wave::read(&pc_file(&[0; 2]), Layout::Pc).expect("reads");
    edit(&mut wave);
    wave
}

#[rstest]
#[case::adpcm_fields_on_another_tag(
    edited(|wave| wave.format.tag = 1),
    Error::Invalid { what: "the format", why: "ADPCMWAVEFORMAT's fields are tag 2's alone" }
)]
#[case::bytes_on_tag_2(
    edited(|wave| wave.format.extension = Extension::Bytes(vec![1])),
    Error::Invalid { what: "the format", why: "tag 2's extension is ADPCMWAVEFORMAT's fields" }
)]
#[case::an_opaque_data_chunk(
    edited(|wave| wave.chunks.push(Chunk::Other(Opaque { id: "data".to_owned(), bytes: vec![] }))),
    Error::Invalid { what: "an opaque chunk", why: "its id is one this module reads as fields" }
)]
#[case::a_short_id(
    edited(|wave| wave.trailing[0].id = "tIM".to_owned()),
    Error::Invalid { what: "a chunk's id", why: "it is not four ASCII characters" }
)]
fn a_model_the_file_cannot_hold_is_not_written(#[case] wave: Wave, #[case] error: Error) {
    assert_eq!(wave.write(Layout::Pc), Err(error));
}

#[test]
fn the_field_table_names_the_documented_fields() {
    let rows = Wave::field_table(Layout::Pc);
    let names: Vec<_> = rows
        .iter()
        .filter(|row| row.record == "fmt ")
        .map(|row| (row.name, row.offset))
        .collect();
    assert_eq!(names[0], ("wFormatTag", Some(0)));
    assert_eq!(names[8], ("wNumCoef", Some(20)));
    assert!(
        rows.iter()
            .any(|row| row.record == "smpl" && row.name == "cbSamplerData")
    );
}
