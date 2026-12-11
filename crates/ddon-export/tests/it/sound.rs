//! A sound decoded block by block from a reader: the blocks add up to the whole decode, a
//! decode cut short by `take` reads only the blocks it took, and a `.sngw` file reads as its
//! Ogg stream.

use ddon_client::sound_source_ogg::{self, OggVorbis};
use ddon_client::wave::{Chunk, Wave};
use ddon_export::sound::{
    self, DecodeError, EncodeError, Pcm, SngwReader, StreamBlocks, WaveBlocks, decode_stream,
    encode_flac, encode_wav,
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

/// LSB-first bit packer for constructing minimal synthetic Vorbis headers and audio packets.
struct BitWriter {
    bytes: Vec<u8>,
    bit_pos: u8,
}

impl BitWriter {
    const fn new() -> Self {
        Self {
            bytes: Vec::new(),
            bit_pos: 0,
        }
    }

    fn push_bits(&mut self, value: u32, bits: u8) {
        for shift in 0..bits {
            if self.bit_pos == 0 {
                self.bytes.push(0);
            }
            if ((value >> shift) & 1) != 0
                && let Some(last) = self.bytes.last_mut()
            {
                *last |= 1 << self.bit_pos;
            }
            self.bit_pos = (self.bit_pos + 1) & 7;
        }
    }

    fn push_bytes(&mut self, data: &[u8]) {
        for &byte in data {
            self.push_bits(u32::from(byte), 8);
        }
    }
}

/// RFC 3533 unreflected CRC-32 (`0x04c11db7`) over an Ogg page with its CRC field zeroed.
fn ogg_crc(page: &[u8]) -> u32 {
    let mut crc = 0_u32;
    for &byte in page {
        crc ^= u32::from(byte) << 24;
        for _ in 0..8 {
            crc = if (crc & 0x8000_0000) != 0 {
                (crc << 1) ^ 0x04c1_1db7
            } else {
                crc << 1
            };
        }
    }
    crc
}

fn ogg_page(header_type: u8, absgp: i64, seq: u32, packets: &[&[u8]]) -> Vec<u8> {
    let mut segments = Vec::new();
    let mut body = Vec::new();
    for pkt in packets {
        let mut remaining = pkt.len();
        while remaining >= 255 {
            segments.push(255_u8);
            remaining -= 255;
        }
        segments.push(u8::try_from(remaining).unwrap_or(0));
        body.extend_from_slice(pkt);
    }
    let mut page = Vec::with_capacity(27 + segments.len() + body.len());
    page.extend_from_slice(b"OggS");
    page.push(0);
    page.push(header_type);
    page.extend_from_slice(&absgp.to_le_bytes());
    page.extend_from_slice(&1_u32.to_le_bytes());
    page.extend_from_slice(&seq.to_le_bytes());
    page.extend_from_slice(&0_u32.to_le_bytes());
    page.push(u8::try_from(segments.len()).unwrap_or(0));
    page.extend_from_slice(&segments);
    page.extend_from_slice(&body);
    let crc = ogg_crc(&page);
    page[22..26].copy_from_slice(&crc.to_le_bytes());
    page
}

/// Builds a valid 6-channel Vorbis Ogg stream (48 kHz, blocksize 64) with `audio_packets` silent
/// audio packets whose final Ogg page carries `absgp` frames.
fn synthetic_6ch_vorbis_ogg(audio_packets: usize, absgp: i64) -> Vec<u8> {
    let mut ident = Vec::with_capacity(30);
    ident.push(1);
    ident.extend_from_slice(b"vorbis");
    ident.extend_from_slice(&0_u32.to_le_bytes());
    ident.push(6);
    ident.extend_from_slice(&48_000_u32.to_le_bytes());
    ident.extend_from_slice(&0_i32.to_le_bytes());
    ident.extend_from_slice(&0_i32.to_le_bytes());
    ident.extend_from_slice(&0_i32.to_le_bytes());
    ident.push(0x66);
    ident.push(1);

    let mut comment = Vec::with_capacity(16);
    comment.push(3);
    comment.extend_from_slice(b"vorbis");
    comment.extend_from_slice(&0_u32.to_le_bytes());
    comment.extend_from_slice(&0_u32.to_le_bytes());
    comment.push(1);

    let mut setup = BitWriter::new();
    setup.push_bits(5, 8);
    setup.push_bytes(b"vorbis");
    setup.push_bits(0, 8); // 1 codebook
    setup.push_bits(0x0056_4342, 24);
    setup.push_bits(1, 16); // dimensions = 1
    setup.push_bits(2, 24); // entries = 2
    setup.push_bits(0, 1); // unordered
    setup.push_bits(0, 1); // non-sparse
    setup.push_bits(0, 5); // entry 0 length = 1
    setup.push_bits(0, 5); // entry 1 length = 1
    setup.push_bits(0, 4); // lookup_type = 0
    setup.push_bits(0, 6); // 1 time domain transform
    setup.push_bits(0, 16);
    setup.push_bits(0, 6); // 1 floor
    setup.push_bits(1, 16); // floor_type = 1
    setup.push_bits(0, 5); // partitions = 0
    setup.push_bits(0, 2); // multiplier - 1 = 0 (2 bits)
    setup.push_bits(1, 4); // rangebits = 1 (x_list = [0, 2])
    setup.push_bits(0, 6); // 1 residue
    setup.push_bits(0, 16); // residue_type = 0
    setup.push_bits(0, 24); // begin = 0
    setup.push_bits(32, 24); // end = 32
    setup.push_bits(31, 24); // partition_size - 1 = 31
    setup.push_bits(0, 6); // classifications - 1 = 0
    setup.push_bits(0, 8); // classbook = 0
    setup.push_bits(0, 4); // cascade[0] = 0
    setup.push_bits(0, 6); // 1 mapping
    setup.push_bits(0, 16); // mapping_type = 0
    setup.push_bits(0, 1); // submaps = 1
    setup.push_bits(0, 1); // coupling_steps = 0
    setup.push_bits(0, 2); // reserved
    setup.push_bits(0, 8); // reserved submap_time[0] = 0
    setup.push_bits(0, 8); // submap_floor[0] = 0
    setup.push_bits(0, 8); // submap_residue[0] = 0
    setup.push_bits(0, 6); // 1 mode
    setup.push_bits(0, 1); // blockflag = 0
    setup.push_bits(0, 16); // windowtype = 0
    setup.push_bits(0, 16); // transformtype = 0
    setup.push_bits(0, 8); // mapping = 0
    setup.push_bits(1, 1); // framing = 1

    let mut ogg = ogg_page(0x02, 0, 0, &[&ident]);
    let second_flags = if audio_packets == 0 { 0x04 } else { 0x00 };
    ogg.extend(ogg_page(second_flags, 0, 1, &[&comment, &setup.bytes]));
    if audio_packets > 0 {
        let pkts: Vec<&[u8]> = vec![&[0_u8]; audio_packets];
        ogg.extend(ogg_page(0x04, absgp, 2, &pkts));
    }
    ogg
}

fn sngw_from_ogg(ogg: &[u8]) -> OggVorbis {
    OggVorbis {
        key: [0x11, 0x22, 0x33, 0x44],
        stream: ogg.get(4..).unwrap_or_default().to_vec(),
    }
}

#[test]
fn six_channel_vorbis_decodes_and_trims_end_padding() {
    // 3 packets of blocksize 64 -> packet 0 initializes overlap-add (0 frames), packets 1 & 2
    // decode 32 frames each (64 frames total), trimmed by absgp=40 to 40 frames (240 samples).
    let ogg = synthetic_6ch_vorbis_ogg(3, 40);
    let stream = sngw_from_ogg(&ogg);
    let pcm = decode_stream(&stream).expect("6-ch synthetic Vorbis decodes");
    assert_eq!(pcm.encoding, "OGG_VORBIS");
    assert_eq!(pcm.channels, 6);
    assert_eq!(pcm.sample_rate, 48_000);
    assert_eq!(pcm.samples.len(), 40 * 6);

    let blocks = StreamBlocks::new(ogg.as_slice())
        .expect("StreamBlocks initializes")
        .collect::<Result<Vec<_>, _>>()
        .expect("StreamBlocks decodes all packets");
    assert_eq!(blocks.len(), 3);
    assert_eq!(blocks[0].samples, [] as [i16; 0]);
    let concatenated: Vec<i16> = blocks.into_iter().flat_map(|b| b.samples).collect();
    assert_eq!(concatenated, pcm.samples);
}

#[test]
fn decode_stream_rejects_header_only_or_corrupt_vorbis() {
    let header_only = sngw_from_ogg(&synthetic_6ch_vorbis_ogg(0, 0));
    assert!(matches!(
        decode_stream(&header_only),
        Err(DecodeError::Vorbis(_) | DecodeError::Shape(_))
    ));

    let corrupt = sngw_from_ogg(b"OggSnot-valid-vorbis");
    assert!(matches!(
        decode_stream(&corrupt),
        Err(DecodeError::Vorbis(_))
    ));
}
