//! `sound` through the CLI's `run`: synthetic waves the schema writes, one per encoding,
//! converted in a temporary folder of each test's own and read back.
#![expect(
    clippy::expect_used,
    clippy::unwrap_in_result,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::wave::{Chunk, Wave};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use rstest::rstest;
use std::path::Path;
use tempfile::TempDir;

fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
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

/// The `fmt ` chunk's fields: `WAVEFORMATEX` and, for tag 2, `ADPCMWAVEFORMAT`'s.
#[derive(Debug, Clone)]
struct WaveFormat {
    tag: u16,
    channels: u16,
    sample_rate: u32,
    byte_rate: u32,
    block_align: u16,
    bits_per_sample: u16,
    extension: Extension,
}

#[derive(Debug, Clone)]
enum Extension {
    None,
    Adpcm(Adpcm),
    Bytes(Vec<u8>),
}

#[derive(Debug, Clone)]
struct Adpcm {
    samples_per_block: u16,
    coefficients: Vec<[i16; 2]>,
}

/// A synthetic wave: its format and its `data` chunk, if any.
#[derive(Debug, Clone)]
struct Synthetic {
    format: WaveFormat,
    data: Option<Vec<u8>>,
}

impl Synthetic {
    /// The `.xsew` file, through the schema's writer.
    fn write(&self, layout: Layout) -> Result<Vec<u8>, ddon_client::Error> {
        let format = &self.format;
        let mut fmt = Vec::new();
        for half in [format.tag, format.channels] {
            fmt.extend(half.to_le_bytes());
        }
        for word in [format.sample_rate, format.byte_rate] {
            fmt.extend(word.to_le_bytes());
        }
        for half in [format.block_align, format.bits_per_sample] {
            fmt.extend(half.to_le_bytes());
        }
        match &format.extension {
            Extension::None => {}
            Extension::Adpcm(fields) => {
                let count = u16::try_from(fields.coefficients.len()).expect("a few pairs");
                for half in [4 + 4 * count, fields.samples_per_block, count] {
                    fmt.extend(half.to_le_bytes());
                }
                for pair in &fields.coefficients {
                    fmt.extend(pair.iter().flat_map(|half| half.to_le_bytes()));
                }
            }
            Extension::Bytes(bytes) => {
                let size = u16::try_from(bytes.len()).expect("a few bytes");
                fmt.extend(size.to_le_bytes());
                fmt.extend(bytes);
            }
        }
        let mut chunks = vec![Chunk::read(*b"fmt ", fmt)];
        chunks.extend(self.data.clone().map(|data| Chunk::read(*b"data", data)));
        Wave {
            chunks,
            trailer: vec![],
        }
        .write(layout)
    }
}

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

/// A Microsoft ADPCM wave of `channels` with blocks of `align` bytes holding `data`.
fn adpcm(channels: u16, align: u16, data: Vec<u8>) -> Synthetic {
    let frames = (align - 7 * channels) * 2 / channels + 2;
    Synthetic {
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
        data: Some(data),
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

fn pcm16(samples: &[i16]) -> Synthetic {
    Synthetic {
        format: WaveFormat {
            tag: 1,
            channels: 1,
            sample_rate: 22_050,
            byte_rate: 44_100,
            block_align: 2,
            bits_per_sample: 16,
            extension: Extension::None,
        },
        data: Some(samples.iter().flat_map(|s| s.to_le_bytes()).collect()),
    }
}

/// Converts `wave` to `target` and returns the run's output and the WAV's samples.
fn convert(wave: &Synthetic, target: &str) -> (Result<(), Failure>, String, Option<Vec<u8>>) {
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
    #[case] wave: Synthetic,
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
fn every_stored_sample_is_decoded_and_no_more(#[case] wave: Synthetic, #[case] samples: usize) {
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

fn edited(edit: impl FnOnce(&mut Synthetic)) -> Synthetic {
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
#[case::no_data(edited(|wave| wave.data = None), "the wave has no `data` chunk")]
#[case::an_invalid_predictor(adpcm(1, 16, [vec![7], mono_block(0, 9)[1..].to_vec()].concat()), "Microsoft ADPCM: ")]
fn a_wave_that_does_not_decode_is_a_finding(#[case] wave: Synthetic, #[case] why: &str) {
    let (result, output, written) = convert(&wave, "wav");
    assert!(matches!(result, Err(Failure::Findings(1))), "{output}");
    assert!(output.starts_with("converted\t0\nfinding\t"), "{output}");
    assert!(output.contains(why), "{output}");
    assert_eq!(written, None);
}

#[rstest]
#[case::a_stream_without_a_page("s.sngw", b"shYF".to_vec(), &["--to", "wav"], "Ogg Vorbis: ")]
#[case::a_stream_without_its_key("s.sngw", b"shY".to_vec(), &["--to", "flac"], "finding\t")]
#[case::not_a_wave("w.xsew", b"RIFX\x04\0\0\0WAVE".to_vec(), &["--to", "wav"], "magic at byte 0x0")]
#[case::a_short_format(
    "w.xsew",
    Wave { chunks: vec![Chunk::read(*b"fmt ", vec![2, 0, 1, 0])], trailer: vec![] }.write(Layout::Pc).expect("writes"),
    &["--to", "flac"],
    "a `fmt ` chunk shorter than its fields"
)]
#[case::no_format(
    "w.xsew",
    Wave { chunks: vec![Chunk::read(*b"data", vec![0; 4])], trailer: vec![] }.write(Layout::Pc).expect("writes"),
    &["--to", "wav", "--layout", "ps4"],
    "the wave has no `fmt ` chunk"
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

/// `wave` converted to `target`, then that file imported back with `like` as the template:
/// the run's result and output, the file the import wrote and `like`'s bytes.
fn import_back(
    wave: &Synthetic,
    target: &str,
    like: &Synthetic,
) -> (Result<(), Failure>, String, Option<Vec<u8>>, Vec<u8>) {
    let root = TempDir::new().expect("a temporary folder");
    let input = root.path().join("w.xsew");
    std::fs::write(&input, wave.write(Layout::Pc).expect("the wave writes")).expect("a file");
    let out = root.path().join("out");
    let (result, output) = run_args(&["sound", text(&input), "--to", target, "--out", text(&out)]);
    assert!(result.is_ok(), "{output}");
    let original = root.path().join("like.xsew");
    let like = like.write(Layout::Pc).expect("the template writes");
    std::fs::write(&original, &like).expect("a file");
    let source = out.join(format!("w.{target}"));
    let back = root.path().join("back.xsew");
    let (result, output) = run_args(&[
        "sound",
        "import",
        text(&source),
        "--like",
        text(&original),
        "--out",
        text(&back),
    ]);
    (result, output, std::fs::read(&back).ok(), like)
}

#[rstest]
#[case::adpcm_mono_through_wav(adpcm(1, 16, mono_block(0x11, 9)), "wav")]
#[case::adpcm_mono_through_flac(adpcm(1, 16, mono_block(0x11, 9)), "flac")]
#[case::adpcm_a_short_last_block(adpcm(1, 16, [mono_block(0x00, 9), mono_block(0x11, 1)].concat()), "wav")]
#[case::adpcm_stereo_through_wav(adpcm(2, 16, stereo_block(2)), "wav")]
#[case::adpcm_stereo_through_flac(adpcm(2, 16, stereo_block(2)), "flac")]
#[case::pcm16_through_wav(pcm16(&[1, -2, 3, i16::MIN]), "wav")]
#[case::no_samples(adpcm(1, 16, vec![]), "wav")]
fn an_unchanged_export_imports_back_as_the_original_s_bytes(
    #[case] wave: Synthetic,
    #[case] target: &str,
) {
    let (result, output, written, original) = import_back(&wave, target, &wave);
    assert!(result.is_ok(), "{output} {result:?}");
    assert!(output.starts_with("unchanged: "), "{output}");
    assert_eq!(written, Some(original));
}

#[rstest]
#[case::mono(adpcm(1, 16, mono_block(0x11, 9)), adpcm(1, 16, mono_block(0x00, 9)))]
#[case::stereo(adpcm(2, 16, stereo_block(2)), adpcm(2, 16, [stereo_block(2), stereo_block(2)].concat()))]
fn changed_samples_are_encoded_into_the_template(#[case] wave: Synthetic, #[case] like: Synthetic) {
    let (result, output, written, original) = import_back(&wave, "wav", &like);
    assert!(result.is_ok(), "{output}");
    assert!(output.starts_with("encoded: "), "{output}");
    let written = Wave::read(&written.expect("written"), Layout::Pc).expect("reads");
    let original = Wave::read(&original, Layout::Pc).expect("reads");
    assert_eq!(written.chunk(*b"fmt "), original.chunk(*b"fmt "));
    assert_ne!(written.chunk(*b"data"), original.chunk(*b"data"));
}

#[rstest]
#[case::more_channels(
    adpcm(2, 16, stereo_block(2)),
    adpcm(1, 16, mono_block(0, 9)),
    "the source has 2 channels and the original 1"
)]
#[case::another_rate(pcm16(&[1, 2, 3]), adpcm(1, 16, mono_block(0, 9)), "the source's rate is 22050 Hz and the original's 48000 Hz")]
fn a_source_of_another_shape_is_refused(
    #[case] wave: Synthetic,
    #[case] like: Synthetic,
    #[case] why: &str,
) {
    let (result, output, written, _) = import_back(&wave, "wav", &like);
    let refusal = match result {
        Err(Failure::Refused(refusal)) => Some(refusal),
        _ => None,
    }
    .expect(&output);
    assert!(refusal.contains(why), "{refusal}");
    assert_eq!(written, None);
}

#[rstest]
#[case::unsupported_like_ext("wav", "bin", "not an .xsew or .sngw file")]
#[case::missing_like("wav", "xsew", "missing_like")]
#[case::missing_source("missing_src", "xsew", "missing_src")]
fn sound_import_refuses_bad_paths(
    #[case] src_name: &str,
    #[case] like_ext: &str,
    #[case] expected: &str,
) {
    let root = TempDir::new().expect("a temporary folder");
    let src = root.path().join(format!("{src_name}.wav"));
    if src_name == "wav" {
        std::fs::write(&src, b"not wav").expect("writes dummy source");
    }
    let like = root.path().join(format!("missing_like.{like_ext}"));
    if like_ext == "bin" {
        std::fs::write(&like, b"raw").expect("writes dummy like");
    }
    let out = root.path().join("out.xsew");
    let (result, _) = run_args(&[
        "sound",
        "import",
        text(&src),
        "--like",
        text(&like),
        "--out",
        text(&out),
    ]);
    assert!(matches!(result, Err(Failure::Refused(_))), "{result:?}");
    if let Err(Failure::Refused(why)) = result
        && expected == "not an .xsew or .sngw file"
    {
        assert!(why.contains(expected), "{why}");
    }
}

#[test]
fn multi_block_pcm16_converts_to_bit_exact_flac() {
    let samples: Vec<i16> = (0..5_000 * 2)
        .map(|i| {
            let signed = (i % 4096) - 2048;
            i16::try_from(signed * 7).expect("fits")
        })
        .collect();
    let stereo = Synthetic {
        format: WaveFormat {
            tag: 1,
            channels: 2,
            sample_rate: 44_100,
            byte_rate: 176_400,
            block_align: 4,
            bits_per_sample: 16,
            extension: Extension::None,
        },
        data: Some(samples.iter().flat_map(|s| s.to_le_bytes()).collect()),
    };
    let (result, output, written) = convert(&stereo, "flac");
    assert!(result.is_ok(), "{output}");
    let flac = written.expect("the FLAC is written");
    let decoded = ddon_export::sound::read_source(&flac).expect("FLAC decodes");
    assert_eq!(decoded.channels, 2);
    assert_eq!(decoded.sample_rate, 44_100);
    assert_eq!(decoded.samples, samples);
}

#[test]
fn varied_sounds_in_a_folder_convert_to_flac_in_parallel() {
    let root = TempDir::new().expect("a temporary folder");
    let small: Vec<i16> = (0..128)
        .map(|i| i16::try_from(i * 11).expect("fits"))
        .collect();
    let large: Vec<i16> = (0..6_000)
        .map(|i| i16::try_from((i % 1024) * 13 - 6000).expect("fits"))
        .collect();
    for (name, data) in [("a_small.xsew", &small), ("b_large.xsew", &large)] {
        let path = root.path().join("in").join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(
            path,
            pcm16(data).write(Layout::Pc).expect("the wave writes"),
        )
        .expect("writes");
    }
    let out = root.path().join("out");
    let input = root.path().join("in");
    let (result, output) = run_args(&["sound", text(&input), "--to", "flac", "--out", text(&out)]);
    assert!(result.is_ok(), "{output}");
    assert_eq!(output, "encoding\tPCM16\t2\nconverted\t2\n");
    for (name, expected) in [("a_small.flac", &small), ("b_large.flac", &large)] {
        let flac = std::fs::read(out.join(name)).expect("FLAC reads");
        let decoded = ddon_export::sound::read_source(&flac).expect("FLAC decodes");
        assert_eq!(&decoded.samples, expected);
    }
}
