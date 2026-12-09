//! A sound decoded block by block from a reader: the blocks add up to the whole decode, a
//! decode cut short by `take` reads only the blocks it took, and a `.sngw` file reads as its
//! Ogg stream.

use ddon_client::sound_source_ogg::{self, OggVorbis};
use ddon_client::wave::{Chunk, Wave};
use ddon_export::sound::{
    self, DecodeError, EncodeError, Pcm, SngwReader, WaveBlocks, encode_flac, encode_wav,
};
use rstest::rstest;
use std::io::{self, Read};

/// The seven standard coefficient pairs.
const STANDARD_COEFFICIENTS: [[i16; 2]; 7] = [
    [256, 0],
    [512, -256],
    [0, 0],
    [192, 64],
    [240, 0],
    [460, -208],
    [392, -232],
];

/// A Microsoft ADPCM mono `fmt ` chunk with blocks of `align` bytes.
fn adpcm_format(align: u16) -> Vec<u8> {
    let frames = (align - 7) * 2 + 2;
    let mut fmt = Vec::new();
    for half in [2u16, 1] {
        fmt.extend(half.to_le_bytes());
    }
    for word in [48_000u32, 24_000] {
        fmt.extend(word.to_le_bytes());
    }
    for half in [align, 4, 4 + 4 * 7, frames, 7] {
        fmt.extend(half.to_le_bytes());
    }
    for pair in STANDARD_COEFFICIENTS {
        fmt.extend(pair.iter().flat_map(|half| half.to_le_bytes()));
    }
    fmt
}

/// A 16-bit PCM stereo `fmt ` chunk.
fn pcm16_format() -> Vec<u8> {
    let mut fmt = Vec::new();
    for half in [1u16, 2] {
        fmt.extend(half.to_le_bytes());
    }
    for word in [22_050u32, 88_200] {
        fmt.extend(word.to_le_bytes());
    }
    for half in [4u16, 16] {
        fmt.extend(half.to_le_bytes());
    }
    fmt
}

/// `count` mono blocks of `align` bytes, each predictor 0, delta 16, first samples 100 and 50,
/// then nibbles that differ per block; `rest` bytes of one more block after them.
fn adpcm_data(align: usize, count: usize, rest: usize) -> Vec<u8> {
    let block = |index: usize| {
        let mut block = vec![0];
        for half in [16i16, 100, 50] {
            block.extend(half.to_le_bytes());
        }
        let nibble = u8::try_from(index % 15).unwrap_or(0) * 0x11;
        block.resize(align, nibble);
        block
    };
    let mut data: Vec<u8> = (0..count).flat_map(block).collect();
    data.extend(block(count).into_iter().take(rest));
    data
}

fn wave(format: Vec<u8>, data: Vec<u8>) -> Wave {
    Wave {
        chunks: vec![Chunk::read(*b"fmt ", format), Chunk::read(*b"data", data)],
        trailer: vec![],
    }
}

#[rstest]
#[case::adpcm_whole_blocks(adpcm_format(36), adpcm_data(36, 5, 0))]
#[case::adpcm_a_shorter_last_block(adpcm_format(36), adpcm_data(36, 5, 11))]
#[case::adpcm_one_block(adpcm_format(36), adpcm_data(36, 1, 0))]
#[case::adpcm_no_data(adpcm_format(36), Vec::new())]
#[case::pcm16_more_than_a_block(pcm16_format(), vec![7; 4 * 5000])]
#[case::pcm16_no_data(pcm16_format(), Vec::new())]
fn the_blocks_add_up_to_the_whole_decode(#[case] format: Vec<u8>, #[case] data: Vec<u8>) {
    let wave = wave(format, data);
    let whole = sound::decode(&wave);
    let blocks = WaveBlocks::of_wave(&wave).map(|blocks| {
        let encoding = blocks.encoding();
        let (channels, rate) = (blocks.channels(), blocks.sample_rate());
        let samples: Result<Vec<Vec<i16>>, DecodeError> = blocks.collect();
        samples.map(|samples| (encoding, channels, rate, samples.concat()))
    });
    let whole = whole.map(|pcm| (pcm.encoding, pcm.channels, pcm.sample_rate, pcm.samples));
    assert_eq!(blocks, Ok(whole));
}

#[rstest]
#[case::a_last_block_shorter_than_its_preamble(adpcm_format(36), adpcm_data(36, 2, 3))]
#[case::pcm16_not_whole_frames(pcm16_format(), vec![7; 6])]
fn a_block_that_does_not_decode_ends_the_blocks(#[case] format: Vec<u8>, #[case] data: Vec<u8>) {
    let wave = wave(format, data);
    let whole = sound::decode(&wave).err();
    let found: Vec<Result<Vec<i16>, DecodeError>> =
        WaveBlocks::of_wave(&wave).map_or_else(|error| vec![Err(error)], Iterator::collect);
    assert!(whole.is_some());
    assert_eq!(found.last().and_then(|last| last.clone().err()), whole);
}

/// A reader that counts the bytes it gives.
struct Counted<'a> {
    bytes: &'a [u8],
    given: usize,
}

impl Read for Counted<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.bytes.read(buf)?;
        self.given += read;
        Ok(read)
    }
}

#[rstest]
#[case::none(0, 0)]
#[case::one_block(1, 36)]
#[case::three_blocks(3, 108)]
#[case::all_and_past_the_end(9, 36 * 5 + 11)]
fn a_decode_cut_short_reads_only_the_blocks_it_took(#[case] taken: usize, #[case] read: usize) {
    let data = adpcm_data(36, 5, 11);
    let mut reader = Counted {
        bytes: &data,
        given: 0,
    };
    let blocks = WaveBlocks::new(&adpcm_format(36), &mut reader).map(|blocks| {
        blocks
            .take(taken)
            .collect::<Result<Vec<_>, _>>()
            .map(|blocks| blocks.len())
    });
    assert_eq!(blocks, Ok(Ok(taken.min(6))));
    assert_eq!(reader.given, read);
}

#[rstest]
#[case::a_stream_of_pages(b"OggS\x00\x02page and its segments".to_vec(), [0x5a, 0x01, 0xff, 0x80])]
#[case::the_pattern_alone(b"OggS".to_vec(), [1, 2, 3, 4])]
fn a_sngw_file_reads_as_its_ogg_stream(#[case] ogg: Vec<u8>, #[case] key: [u8; 4]) {
    let body = ogg.get(4..).unwrap_or_default();
    let file = [&key[..], &sound_source_ogg::encode(key, body)].concat();
    let whole = OggVorbis {
        key,
        stream: body.to_vec(),
    }
    .ogg();
    // Read three bytes at a time, so a read starts at each of the key's bytes.
    let mut reader = SngwReader::new(file.as_slice());
    let mut streamed = Vec::new();
    let mut chunk = [0; 3];
    let ended = loop {
        match reader.read(&mut chunk) {
            Ok(0) => break Ok(()),
            Ok(read) => streamed.extend(chunk.get(..read).unwrap_or_default()),
            Err(error) => break Err(error.kind()),
        }
    };
    assert_eq!(ended, Ok(()));
    assert_eq!(
        (streamed.as_slice(), whole.as_slice()),
        (ogg.as_slice(), ogg.as_slice())
    );
}

#[test]
fn a_sngw_file_shorter_than_its_key_fails_the_first_read() {
    let mut reader = SngwReader::new(&b"shY"[..]);
    let read = reader.read(&mut [0; 8]).map_err(|error| error.kind());
    assert_eq!(read, Err(io::ErrorKind::UnexpectedEof));
}

#[rstest]
#[case::zero_channels(
    Pcm { encoding: "PCM16", channels: 0, sample_rate: 48_000, samples: vec![] },
    EncodeError::NoChannels
)]
#[case::zero_sample_rate(
    Pcm { encoding: "PCM16", channels: 1, sample_rate: 0, samples: vec![100, -100] },
    EncodeError::ZeroSampleRate
)]
#[case::trailing_odd_sample(
    Pcm { encoding: "PCM16", channels: 2, sample_rate: 48_000, samples: vec![100, -100, 50] },
    EncodeError::MisalignedSamples { samples: 3, channels: 2 }
)]
fn encode_wav_and_flac_reject_invalid_pcm_specs(#[case] pcm: Pcm, #[case] expected: EncodeError) {
    assert_eq!(encode_wav(&pcm), Err(expected.clone()));
    assert_eq!(encode_flac(&pcm), Err(expected));
}

#[test]
fn encode_wav_and_flac_round_trip_valid_stereo_pcm() {
    let pcm = Pcm {
        encoding: "PCM16",
        channels: 2,
        sample_rate: 48_000,
        samples: vec![100, -100, 200, -200],
    };
    let wav = encode_wav(&pcm).expect("wav encodes");
    assert_eq!(&wav[..4], b"RIFF");
    let flac = encode_flac(&pcm).expect("flac encodes");
    assert_eq!(&flac[..4], b"fLaC");
    assert_eq!(
        sound::read_source(&wav).expect("wav decodes").samples,
        pcm.samples
    );
    assert_eq!(
        sound::read_source(&flac).expect("flac decodes").samples,
        pcm.samples
    );
}
