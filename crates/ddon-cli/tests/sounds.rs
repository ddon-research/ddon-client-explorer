//! `sound` through the CLI's `run`: synthetic waves the schema writes, one per encoding,
//! converted in a temporary folder of each test's own and read back.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::verify::{self, Files};
use ddon_cli::{Context, Failure, run};
use ddon_explorer::{ClientFolder, Unavailable};
use ddon_schema::Layout;
use ddon_schema::wave::{Adpcm, Chunk, Extension, STANDARD_COEFFICIENTS, Wave, WaveFormat};
use rstest::rstest;
use std::path::Path;
use tempfile::TempDir;

fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
    let context = Context {
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: verify::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut out = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, &context, &mut out);
    (result, String::from_utf8(out).expect("UTF-8"))
}

fn text(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 temporary path")
}

/// A Microsoft ADPCM wave of `channels` with blocks of `align` bytes holding `data`.
fn adpcm(channels: u16, align: u16, data: Vec<u8>) -> Wave {
    let frames = (align - 7 * channels) * 2 / channels + 2;
    Wave {
        format: WaveFormat {
            tag: 2,
            channels,
            sample_rate: 48_000,
            byte_rate: 24_000,
            block_align: align,
            bits_per_sample: 4,
            extension: Extension::Adpcm(Adpcm {
                samples_per_block: frames,
                coefficients: STANDARD_COEFFICIENTS.to_vec(),
            }),
        },
        chunks: vec![Chunk::Data(data)],
        trailing: vec![],
    }
}

/// A mono block by the *Multimedia Standards Update*'s algorithm: predictor 0 (coefficients
/// 256 and 0), delta 16, first samples 100 and 50, then `nibbles` bytes of nibbles.
fn mono_block(nibble_byte: u8, nibbles: usize) -> Vec<u8> {
    let mut block = vec![0];
    for half in [16i16, 100, 50] {
        block.extend(half.to_le_bytes());
    }
    block.extend(vec![nibble_byte; nibbles]);
    block
}

/// A stereo block: each channel's predictor 0, delta 16, samples 100 and 50 on the left and
/// -100 and -50 on the right, then zero nibbles.
fn stereo_block(nibbles: usize) -> Vec<u8> {
    let mut block = vec![0, 0];
    for half in [16i16, 16, 100, -100, 50, -50] {
        block.extend(half.to_le_bytes());
    }
    block.extend(vec![0; nibbles]);
    block
}

fn pcm16(samples: &[i16]) -> Wave {
    Wave {
        format: WaveFormat {
            tag: 1,
            channels: 1,
            sample_rate: 22_050,
            byte_rate: 44_100,
            block_align: 2,
            bits_per_sample: 16,
            extension: Extension::None,
        },
        chunks: vec![Chunk::Data(
            samples.iter().flat_map(|s| s.to_le_bytes()).collect(),
        )],
        trailing: vec![],
    }
}

/// Converts `wave` to `target` and returns the run's output and the WAV's samples.
fn convert(wave: &Wave, target: &str) -> (Result<(), Failure>, String, Option<Vec<u8>>) {
    let root = TempDir::new().expect("a temporary folder");
    let input = root.path().join("w.xsew");
    std::fs::write(&input, wave.write(Layout::Pc).expect("the wave writes")).expect("a file");
    let out = root.path().join("out");
    let (result, output) = run_args(&["sound", text(&input), "--to", target, "--out", text(&out)]);
    let written = std::fs::read(out.join(format!("w.{target}"))).ok();
    (result, output, written)
}

fn wav_samples(bytes: &[u8]) -> (u16, Vec<i16>) {
    let reader = hound::WavReader::new(bytes).expect("a WAV");
    let channels = reader.spec().channels;
    let samples = reader
        .into_samples::<i16>()
        .collect::<Result<_, _>>()
        .expect("samples");
    (channels, samples)
}

#[rstest]
#[case::adpcm_steady(adpcm(1, 16, mono_block(0x00, 9)), "MS_ADPCM", 1, vec![50, 100, 100, 100])]
#[case::adpcm_rising(adpcm(1, 16, mono_block(0x11, 9)), "MS_ADPCM", 1, vec![50, 100, 116, 132])]
#[case::adpcm_stereo(adpcm(2, 16, stereo_block(2)), "MS_ADPCM", 2, vec![50, -50, 100, -100])]
#[case::adpcm_short_last_block(
    adpcm(1, 16, [mono_block(0x00, 9), mono_block(0x11, 1)].concat()),
    "MS_ADPCM",
    1,
    vec![50, 100, 100, 100]
)]
#[case::pcm16(pcm16(&[1, -2, 3, i16::MIN]), "PCM16", 1, vec![1, -2, 3, i16::MIN])]
fn each_encoding_converts_to_wav(
    #[case] wave: Wave,
    #[case] encoding: &str,
    #[case] channels: u16,
    #[case] first: Vec<i16>,
) {
    let (result, output, written) = convert(&wave, "wav");
    assert!(result.is_ok(), "{output}");
    assert_eq!(output, format!("encoding\t{encoding}\t1\nconverted\t1\n"));
    let (found_channels, samples) = wav_samples(&written.expect("the WAV is written"));
    assert_eq!(found_channels, channels);
    assert_eq!(samples[..first.len()], first[..]);
}

#[rstest]
#[case::whole_blocks(adpcm(1, 16, [mono_block(0, 9), mono_block(0, 9)].concat()), 40)]
#[case::a_short_last_block(adpcm(1, 16, [mono_block(0, 9), mono_block(0, 1)].concat()), 24)]
#[case::stereo(adpcm(2, 16, stereo_block(2)), 8)]
#[case::no_samples(adpcm(1, 16, vec![]), 0)]
fn every_stored_sample_is_decoded_and_no_more(#[case] wave: Wave, #[case] samples: usize) {
    let (result, output, written) = convert(&wave, "wav");
    assert!(result.is_ok(), "{output}");
    let (_, found) = wav_samples(&written.expect("the WAV is written"));
    assert_eq!(found.len(), samples);
}

#[test]
fn a_wave_converts_to_flac() {
    let (result, output, written) = convert(&adpcm(1, 16, mono_block(0x11, 9)), "flac");
    assert!(result.is_ok(), "{output}");
    assert!(written.expect("the FLAC is written").starts_with(b"fLaC"));
}

fn edited(edit: impl FnOnce(&mut Wave)) -> Wave {
    let mut wave = adpcm(1, 16, mono_block(0, 9));
    edit(&mut wave);
    wave
}

#[rstest]
#[case::another_tag(edited(|wave| { wave.format.tag = 0x55; wave.format.extension = Extension::Bytes(vec![]); }), "format tag 85 is not one `sound` decodes")]
#[case::pcm_of_8_bits(edited(|wave| { wave.format.tag = 1; wave.format.bits_per_sample = 8; wave.format.extension = Extension::None; }), "PCM of another width than 16 bits")]
#[case::own_coefficients(edited(|wave| if let Extension::Adpcm(fields) = &mut wave.format.extension { fields.coefficients[0] = [1, 1]; }), "with its own coefficients")]
#[case::eight_bits(edited(|wave| wave.format.bits_per_sample = 8), "Microsoft ADPCM of another width than 4 bits")]
#[case::block_frames(edited(|wave| if let Extension::Adpcm(fields) = &mut wave.format.extension { fields.samples_per_block = 3; }), "wSamplesPerBlock is not the frames")]
#[case::a_last_block_without_its_preamble(adpcm(1, 16, [mono_block(0, 9), vec![0; 3]].concat()), "a last block shorter than its preamble")]
#[case::no_data(edited(|wave| wave.chunks.clear()), "the wave has no data chunk")]
#[case::an_invalid_predictor(adpcm(1, 16, [vec![7], mono_block(0, 9)[1..].to_vec()].concat()), "Microsoft ADPCM: ")]
fn a_wave_that_does_not_decode_is_a_finding(#[case] wave: Wave, #[case] why: &str) {
    let (result, output, written) = convert(&wave, "wav");
    assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
    assert!(output.starts_with("converted\t0\nfinding\t"), "{output}");
    assert!(output.contains(why), "{output}");
    assert_eq!(written, None);
}

#[rstest]
#[case::a_stream("s.sngw", b"shYF".to_vec(), &["--to", "wav"], "rSoundSourceOggVorbis (.sngw): refused")]
#[case::not_a_wave("w.xsew", b"RIFX\x04\0\0\0WAVE".to_vec(), &["--to", "wav"], "it does not start with a RIFF chunk")]
#[case::the_ps4(
    "w.xsew",
    adpcm(1, 16, mono_block(0, 9)).write(Layout::Pc).expect("writes"),
    &["--to", "flac", "--layout", "ps4"],
    "the PS4 client has no such class"
)]
fn a_file_that_does_not_convert_is_a_finding(
    #[case] name: &str,
    #[case] bytes: Vec<u8>,
    #[case] options: &[&str],
    #[case] why: &str,
) {
    let root = TempDir::new().expect("a temporary folder");
    let input = root.path().join(name);
    std::fs::write(&input, bytes).expect("a file");
    let out = root.path().join("out");
    let mut args = vec!["sound", text(&input), "--out", text(&out)];
    args.extend(options);
    let (result, output) = run_args(&args);
    assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
    assert!(output.contains(why), "{output}");
    assert!(!out.exists());
}

#[test]
fn a_folder_keeps_its_paths_and_shared_names_are_refused() {
    let root = TempDir::new().expect("a temporary folder");
    let bytes = adpcm(1, 16, mono_block(0, 9))
        .write(Layout::Pc)
        .expect("writes");
    for name in ["in/w.xsew", "in/b/w.xsew", "in/notes.txt", "other/w.XSEW"] {
        let path = root.path().join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        std::fs::write(path, &bytes).expect("a file");
    }
    let out = root.path().join("out");
    let (folder, single) = (root.path().join("in"), root.path().join("other/w.XSEW"));
    let (result, output) = run_args(&[
        "sound",
        text(&folder),
        text(&single),
        "--to",
        "wav",
        "--out",
        text(&out),
    ]);
    assert!(matches!(result, Err(Failure::Findings(2))), "{output}");
    assert!(
        output.starts_with("encoding\tMS_ADPCM\t1\nconverted\t1\n"),
        "{output}"
    );
    assert!(output.contains("would also be"), "{output}");
    assert!(out.join("b/w.wav").is_file());
    assert!(!out.join("w.wav").exists());
}
