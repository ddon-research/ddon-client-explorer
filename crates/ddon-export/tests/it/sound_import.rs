//! A sound written back into its class with the original as its template: the original's own
//! samples give it back unchanged, changed samples are encoded in its format and decode back
//! close to what was given, every chunk but `data` is kept, and a source of another shape is
//! refused.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::sound_source_ogg::OggVorbis;
use ddon_client::wave::{Chunk, SampleLoop, Sampler, Wave};
use ddon_export::sound::{
    self, DecodeError, ImportError, Imported, Pcm, import_wave, read_source, rewrap_stream,
};
use rstest::rstest;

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
/// The rate of the synthetic waves.
const RATE: u32 = 48_000;
/// The largest difference a sample re-encoded and decoded may have from the one given, as a
/// share of the signal's amplitude: Microsoft ADPCM's step adapts to the signal, and a smooth
/// tone's error stays within a few percent of it.
const TOLERANCE: f64 = 0.05;
/// The amplitude of the synthetic tone.
const AMPLITUDE: f64 = 8_000.0;

/// A Microsoft ADPCM `fmt ` chunk of `channels` with blocks of `align` bytes.
fn adpcm_format(channels: u16, align: u16) -> Vec<u8> {
    let frames = (align - 7 * channels) * 2 / channels + 2;
    let mut fmt = Vec::new();
    for half in [2u16, channels] {
        fmt.extend(half.to_le_bytes());
    }
    for word in [RATE, 24_000] {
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

/// A 16-bit PCM `fmt ` chunk of `channels`.
fn pcm16_format(channels: u16) -> Vec<u8> {
    let mut fmt = Vec::new();
    for half in [1u16, channels] {
        fmt.extend(half.to_le_bytes());
    }
    for word in [RATE, RATE * 2 * u32::from(channels)] {
        fmt.extend(word.to_le_bytes());
    }
    for half in [2 * channels, 16] {
        fmt.extend(half.to_le_bytes());
    }
    fmt
}

/// `frames` of a tone on each of `channels`, a different pitch per channel, interleaved.
fn tone(channels: u16, frames: usize) -> Vec<i16> {
    (0..frames)
        .flat_map(|frame| {
            (0..channels).map(move |channel| {
                #[expect(clippy::cast_precision_loss, reason = "a test tone's phase")]
                let phase = frame as f64 * (440.0 + 110.0 * f64::from(channel)) / f64::from(RATE);
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "within i16 by its amplitude"
                )]
                let sample = (AMPLITUDE * (phase * std::f64::consts::TAU).sin()) as i16;
                sample
            })
        })
        .collect()
}

/// A wave of `format` with the PC files' chunks around its data: `smpl`, then `tIME` and
/// `ver.` after the RIFF size.
fn wave(format: Vec<u8>, data: Vec<u8>) -> Wave {
    looped(format, data, 0, 10)
}

/// [`wave`] whose `smpl` chunk's one loop runs from frame `start` to frame `end`.
fn looped(format: Vec<u8>, data: Vec<u8>, start: u32, end: u32) -> Wave {
    let sampler = Sampler {
        manufacturer: 0,
        product: 0,
        sample_period: 1_000_000_000 / RATE,
        midi_unity_note: 60,
        midi_pitch_fraction: 0,
        smpte_format: 0,
        smpte_offset: 0,
        loops: vec![SampleLoop {
            cue_point_id: 0,
            loop_type: 0,
            start,
            end,
            fraction: 0,
            play_count: 1,
        }],
    };
    Wave {
        chunks: vec![
            Chunk::read(*b"fmt ", format),
            Chunk::Data { bytes: data },
            Chunk::Sampler(sampler),
        ],
        trailer: vec![Chunk::Time, Chunk::Version],
    }
}

/// The start and end of the first loop of `wave`'s `smpl` chunk.
fn first_loop(wave: &Wave) -> Option<(u32, u32)> {
    wave.chunks.iter().find_map(|chunk| match chunk {
        Chunk::Sampler(sampler) => sampler.loops.first().map(|found| (found.start, found.end)),
        _ => None,
    })
}

#[rstest]
#[case::within((0, 10), (0, 10))]
#[case::ending_on_the_last_frame((0, 39), (0, 39))]
#[case::ending_one_past_it((0, 40), (0, 39))]
#[case::wholly_past_it((50, 60), (39, 39))]
fn an_edited_import_writes_the_loops_within_its_frames(
    #[case] (start, end): (u32, u32),
    #[case] written: (u32, u32),
) {
    let original = looped(adpcm_format(1, 70), adpcm_silence(1, 70), start, end);
    let edited = match import_wave(&original, &pcm(1, RATE, tone(1, 40))) {
        Ok(Imported::Changed(edited)) => Some(edited),
        _ => None,
    }
    .expect("the tone is written anew");
    assert_eq!(first_loop(&edited), Some(written));
    let bytes = edited.write(Layout::Pc).expect("writes");
    let read = Wave::read(&bytes, Layout::Pc).expect("reads back");
    assert_eq!(first_loop(&read), Some(written));
}

/// An ADPCM wave of `channels` holding `frames` of the tone, encoded by the import itself
/// into a template with silent data.
fn adpcm_wave(channels: u16, align: u16, frames: usize) -> Wave {
    let template = wave(
        adpcm_format(channels, align),
        adpcm_silence(channels, align),
    );
    let source = pcm(channels, RATE, tone(channels, frames));
    match import_wave(&template, &source).expect("the tone encodes") {
        Imported::Changed(wave) => wave,
        Imported::Unchanged => template,
    }
}

/// One block of silence: predictor 0, delta 16, samples 0, nibbles 0.
fn adpcm_silence(channels: u16, align: u16) -> Vec<u8> {
    let mut block = vec![0; usize::from(channels)];
    for _ in 0..usize::from(channels) {
        block.extend(16i16.to_le_bytes());
    }
    block.resize(usize::from(align), 0);
    block
}

fn pcm(channels: u16, sample_rate: u32, samples: Vec<i16>) -> Pcm {
    Pcm {
        encoding: "PCM16",
        channels,
        sample_rate,
        samples,
    }
}

#[rstest]
#[case::adpcm_mono_whole_blocks(adpcm_wave(1, 70, 128 * 4))]
#[case::adpcm_mono_a_shorter_last_block(adpcm_wave(1, 70, 128 * 4 + 37))]
#[case::adpcm_stereo(adpcm_wave(2, 140, 128 * 3 + 5))]
#[case::pcm16_mono(wave(pcm16_format(1), vec![5; 2 * 300]))]
#[case::pcm16_stereo(wave(pcm16_format(2), vec![5; 4 * 300]))]
fn a_wave_s_own_samples_give_it_back_unchanged(#[case] original: Wave) {
    let decoded = sound::decode(&original).expect("decodes");
    assert_eq!(import_wave(&original, &decoded), Ok(Imported::Unchanged));
}

#[rstest]
#[case::mono_whole_blocks(1, 70, 128 * 6)]
#[case::mono_a_shorter_last_block(1, 70, 128 * 6 + 51)]
#[case::mono_a_last_block_of_one_frame(1, 70, 128 * 2 + 1)]
#[case::stereo_whole_blocks(2, 140, 128 * 4)]
#[case::stereo_a_shorter_last_block(2, 140, 128 * 4 + 9)]
#[case::shorter_than_a_block(1, 70, 40)]
fn changed_samples_encode_in_the_original_s_format_and_decode_back_close(
    #[case] channels: u16,
    #[case] align: u16,
    #[case] frames: usize,
) {
    let original = wave(
        adpcm_format(channels, align),
        adpcm_silence(channels, align),
    );
    let given = tone(channels, frames);
    let written = match import_wave(&original, &pcm(channels, RATE, given.clone())) {
        Ok(Imported::Changed(written)) => Some(written),
        _ => None,
    }
    .expect("the tone is not the original's silence, so it is written anew");
    // Every chunk but `data` is the original's, and the file writes and reads back.
    let others = |wave: &Wave| {
        let chunks = wave.chunks.iter().filter(|chunk| chunk.id() != *b"data");
        (chunks.cloned().collect::<Vec<_>>(), wave.trailer.clone())
    };
    assert_eq!(others(&written), others(&original));
    let bytes = written.write(Layout::Pc).expect("writes");
    let read = Wave::read(&bytes, Layout::Pc).expect("reads back");
    let decoded = sound::decode(&read).expect("decodes");
    assert_eq!((decoded.channels, decoded.sample_rate), (channels, RATE));
    // A mono last block of an odd count of nibbles decodes one frame more.
    assert!(decoded.samples.len() >= given.len());
    assert!(decoded.samples.len() <= given.len() + usize::from(channels));
    let worst = given
        .iter()
        .zip(&decoded.samples)
        .map(|(given, decoded)| (i32::from(*given) - i32::from(*decoded)).unsigned_abs())
        .max()
        .unwrap_or(0);
    assert!(
        f64::from(worst) <= TOLERANCE * AMPLITUDE,
        "worst difference {worst}"
    );
}

#[rstest]
#[case::more_channels(pcm(2, RATE, tone(2, 300)), ImportError::Channels { given: 2, original: 1 })]
#[case::another_rate(pcm(1, 44_100, tone(1, 300)), ImportError::SampleRate { given: 44_100, original: RATE })]
fn a_source_of_another_shape_is_refused(#[case] source: Pcm, #[case] refused: ImportError) {
    let original = wave(adpcm_format(1, 70), adpcm_silence(1, 70));
    assert_eq!(import_wave(&original, &source), Err(refused));
}

#[rstest]
#[case::pcm16_mono(1)]
#[case::pcm16_stereo(2)]
fn a_wav_file_reads_as_its_samples(#[case] channels: u16) {
    let samples = tone(channels, 200);
    let data = samples
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect();
    let file = Wave {
        chunks: vec![
            Chunk::read(*b"fmt ", pcm16_format(channels)),
            Chunk::read(*b"data", data),
        ],
        trailer: vec![],
    }
    .write(Layout::Pc)
    .expect("writes");
    assert_eq!(read_source(&file), Ok(pcm(channels, RATE, samples)));
}

#[rstest]
#[case::empty(Vec::new())]
#[case::another_format(b"OggS\0\x02".to_vec())]
#[case::a_flac_marker_alone(b"fLaC".to_vec())]
fn a_source_that_is_neither_wav_nor_flac_is_refused(#[case] bytes: Vec<u8>) {
    assert!(matches!(
        read_source(&bytes),
        Err(DecodeError::Shape(_) | DecodeError::Read(_))
    ));
}

/// A stream whose body is `stream`, under the key 1, 2, 3, 4.
fn stream(stream: &[u8]) -> OggVorbis {
    OggVorbis {
        key: [1, 2, 3, 4],
        stream: stream.to_vec(),
    }
}

#[rstest]
#[case::the_original_s_own_stream(b"OggS\0\x02page".to_vec(), Ok(Imported::Unchanged))]
#[case::not_an_ogg_file(b"RIFF\0\x02page".to_vec(), Err(ImportError::NotOgg))]
#[case::shorter_than_a_capture_pattern(b"Ogg".to_vec(), Err(ImportError::NotOgg))]
#[case::a_page_too_short(
    b"OggS\0\x02other".to_vec(),
    Err(ImportError::Pages(String::new()))
)]
fn an_ogg_file_is_rewrapped_under_the_original_s_key(
    #[case] ogg: Vec<u8>,
    #[case] imported: Result<Imported<OggVorbis>, ImportError>,
) {
    let original = stream(b"\0\x02page");
    let found = rewrap_stream(&original, &ogg);
    match (&found, &imported) {
        (Err(ImportError::Pages(_)), Err(ImportError::Pages(_))) => {}
        _ => assert_eq!(found, imported),
    }
}
