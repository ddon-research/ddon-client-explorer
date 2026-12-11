//! The sound classes: their files are counted by version status, the banks and requests write
//! back byte for byte with their derived ranges left out, and a sample of the waves converts to
//! WAV and FLAC. The streams beside `rom` (`nativePC/sound`) each read, write back byte for
//! byte and have every Ogg page checked, and a sample of them decodes to WAV. A sub-mixer and a
//! weapon's hit sounds are each read from a named file and written back.

use crate::support::{Stripped, every_file_writes_back_stripped, format_of, run_cli};
use crate::support::{rom, shown, walked};
use ddon_client::Layout;
use ddon_client::catalog::{Kind, ResourceId};
use ddon_client::core::Resource;
use ddon_client::sound_bank::SoundBank;
use ddon_client::sound_hit_info::SoundHitInfo;
use ddon_client::sound_request::SoundRequest;
use ddon_client::sound_source_ogg::OggVorbis;
use ddon_client::sound_sub_mixer::SoundSubMixer;
use ddon_client::stream_request::SoundStreamRequest;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One wave in this many is converted, each file name once.
const WAVE_SAMPLE: usize = 40;
/// One stream in this many is decoded.
const STREAM_SAMPLE: usize = 100;

/// Each class whose ranges derive from the rest of the model, with its file's model written
/// with those left out.
const STRIPPED: [(&str, Stripped); 3] = [
    (SoundBank::CLASS, |bytes| {
        let Ok(SoundBank::V4(mut bank)) = SoundBank::read(bytes, Layout::Pc) else {
            return None;
        };
        for program in &mut bank.programs {
            program.first_element = None;
        }
        Some(SoundBank::V4(bank).write(Layout::Pc))
    }),
    (SoundRequest::CLASS, |bytes| {
        let Ok(SoundRequest::V3(mut request)) = SoundRequest::read(bytes, Layout::Pc) else {
            return None;
        };
        for set in &mut request.speaker_sets {
            set.speaker = None;
        }
        Some(SoundRequest::V3(request).write(Layout::Pc))
    }),
    (SoundStreamRequest::CLASS, |bytes| {
        let Ok(SoundStreamRequest::V2(mut request)) = SoundStreamRequest::read(bytes, Layout::Pc)
        else {
            return None;
        };
        for set in &mut request.speaker_sets {
            set.speaker = None;
        }
        for curve in &mut request.curves {
            curve.element = None;
        }
        Some(SoundStreamRequest::V2(request).write(Layout::Pc))
    }),
];

#[test]
#[ignore = "milestone: every sound file with derived fields"]
fn every_ranged_file_writes_back_without_its_derived_fields() {
    every_file_writes_back_stripped(&STRIPPED);
}

#[test]
#[ignore = "milestone: a sample across every wave"]
fn a_sample_of_the_waves_converts_to_wav_and_flac() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let waves: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| {
            format_of(path).is_some_and(|info| info.kind == Kind::Resource(ResourceId::Wave))
        })
        .collect();
    let mut names = std::collections::BTreeSet::new();
    let sample: Vec<&str> = waves
        .iter()
        .step_by(WAVE_SAMPLE)
        .filter(|path| names.insert(path.file_name().map(std::ffi::OsStr::to_ascii_lowercase)))
        .map(|path| path.to_str().expect("a UTF-8 client path"))
        .collect();
    let out = tempfile::tempdir().expect("a temporary folder");
    let out = out.path().to_str().expect("a UTF-8 temporary path");
    for target in ["wav", "flac"] {
        let mut argv = vec!["sound"];
        argv.extend(&sample);
        argv.extend(["--to", target, "--out", out]);
        let (result, output) = run_cli(&argv);
        assert!(result.is_ok(), "{target} under {}: {output}", rom.display());
        for line in output.lines() {
            eprintln!("conformance: sound --to {target}: {line}");
        }
        let converted = format!("converted\t{}", sample.len());
        assert!(output.lines().any(|line| line == converted), "{output}");
    }
}

/// The PC client's streams, `nativePC/sound` beside `rom`, sorted; `None` (reported
/// `unavailable`) without that folder.
pub(crate) fn streams(rom: &Path) -> Option<Vec<PathBuf>> {
    let folder = rom.parent().map(|native| native.join("sound"));
    let Some(folder) = folder.filter(|folder| folder.is_dir()) else {
        eprintln!("conformance: streams unavailable (no nativePC/sound beside rom)");
        return None;
    };
    let mut streams: Vec<PathBuf> = ddon_client_fs::walk(&folder)
        .expect("the streams list")
        .into_iter()
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == OggVorbis::EXTENSION)
        })
        .collect();
    streams.sort();
    Some(streams)
}

#[test]
#[ignore = "milestone: every stream"]
fn every_stream_reads_writes_back_and_its_pages_check() {
    use rayon::prelude::*;
    let Some((rom, _)) = walked() else {
        return;
    };
    let Some(streams) = streams(&rom) else {
        return;
    };
    let checked: Vec<Result<([u8; 4], usize), String>> = streams
        .par_iter()
        .map(|path| {
            let bytes = std::fs::read(path).expect("the stream reads");
            let failed = |error: ddon_client::Error| format!("{}: {error}", shown(path, &rom));
            let stream = OggVorbis::read(&bytes, Layout::Pc).map_err(failed)?;
            let pages = stream.checked_pages().map_err(failed)?;
            if stream.write(Layout::Pc).map_err(failed)? != bytes {
                return Err(format!("{}: differs", shown(path, &rom)));
            }
            Ok((stream.key, pages))
        })
        .collect();
    let mut keys = BTreeMap::<String, usize>::new();
    let mut pages = 0;
    let mut failures = Vec::new();
    for result in checked {
        match result {
            Ok((key, count)) => {
                *keys
                    .entry(String::from_utf8_lossy(&key).into_owned())
                    .or_default() += 1;
                pages += count;
            }
            Err(failure) => failures.push(failure),
        }
    }
    for (key, count) in &keys {
        eprintln!("conformance: rSoundSourceOggVorbis key {key:?}: {count} files");
    }
    eprintln!(
        "conformance: rSoundSourceOggVorbis: {} files, {pages} pages, every CRC-32 checked: {} \
         failures",
        streams.len(),
        failures.len()
    );
    let shown = &failures[..failures.len().min(20)];
    assert!(failures.is_empty(), "{} failed: {shown:#?}", failures.len());
    assert!(!streams.is_empty(), "no stream under nativePC/sound");
}

#[test]
#[ignore = "milestone: a sample across every stream"]
fn a_sample_of_the_streams_decodes_to_wav() {
    let Some((rom, _)) = walked() else {
        return;
    };
    let Some(streams) = streams(&rom) else {
        return;
    };
    let mut names = std::collections::BTreeSet::new();
    let sample: Vec<&str> = streams
        .iter()
        .step_by(STREAM_SAMPLE)
        .filter(|path| names.insert(path.file_name().map(std::ffi::OsStr::to_ascii_lowercase)))
        .map(|path| path.to_str().expect("a UTF-8 client path"))
        .collect();
    let out = tempfile::tempdir().expect("a temporary folder");
    let mut argv = vec!["sound"];
    argv.extend(&sample);
    let folder = out.path().to_str().expect("a UTF-8 temporary path");
    argv.extend(["--to", "wav", "--out", folder]);
    let (result, output) = run_cli(&argv);
    assert!(result.is_ok(), "{output}");
    let converted = format!("converted\t{}", sample.len());
    assert!(output.lines().any(|line| line == converted), "{output}");
    let mut shapes = BTreeMap::<(u32, u16), (usize, u64)>::new();
    let (mut shortest, mut longest) = (u64::MAX, 0);
    for path in &sample {
        let name = Path::new(path).with_extension("wav");
        let name = name.file_name().expect("a file name");
        let wav = hound::WavReader::open(out.path().join(name)).expect("the WAV reads");
        let spec = wav.spec();
        let frames = u64::from(wav.duration());
        assert!(frames > 0, "{path}: no sample");
        let shape = shapes.entry((spec.sample_rate, spec.channels)).or_default();
        shape.0 += 1;
        shape.1 += frames;
        let millis = frames * 1000 / u64::from(spec.sample_rate);
        shortest = shortest.min(millis);
        longest = longest.max(millis);
    }
    for ((rate, channels), (count, frames)) in shapes {
        eprintln!(
            "conformance: sound .sngw: {count} streams at {rate} Hz, {channels} channels, \
             {} s in all",
            frames / u64::from(rate)
        );
    }
    eprintln!(
        "conformance: sound .sngw: {} of {} streams (one in {STREAM_SAMPLE}, each name once) \
         decoded to WAV, {shortest} ms to {longest} ms",
        sample.len(),
        streams.len()
    );
}

#[test]
fn a_sub_mixer_gives_its_faders_and_writes_back() {
    let Some(rom) = rom() else {
        return;
    };
    let file = "sound/sound_common/sound/set/submix/smx/mix509_quest.smxr";
    let bytes = std::fs::read(rom.join(file)).expect("reads");
    let model = SoundSubMixer::read(&bytes, Layout::Pc).expect("reads");
    let mixer = match &model {
        SoundSubMixer::V1(mixer) => Some((mixer.active, mixer.priority, mixer.faders.0.len())),
        SoundSubMixer::Unknown { .. } => None,
    };
    // Active, at priority -2, with 35 faders.
    assert_eq!(mixer, Some((1, -2, 35)));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn a_weapons_hit_sounds_give_their_records_and_write_back() {
    let Some(rom) = rom() else {
        return;
    };
    let file = "sound/sound_battle_common/sound/se/game/hit/wep313.shi";
    let bytes = std::fs::read(rom.join(file)).expect("reads");
    let model = SoundHitInfo::read(&bytes, Layout::Pc).expect("reads");
    let hits = match &model {
        SoundHitInfo::V5(infos) => Some(&infos.hits.0),
        SoundHitInfo::Unknown { .. } => None,
    };
    // 26 records, the first with the sound 999 on a body and none on bone.
    assert_eq!(hits.map(Vec::len), Some(26));
    let first = hits.and_then(|hits| hits.first());
    assert_eq!(first.map(|hit| (hit.body, hit.bone)), Some((999, -1)));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn the_reverb_and_equalizer_lists_give_their_records_and_write_back() {
    use ddon_client::sound_eq::SoundEq;
    use ddon_client::sound_reverb::SoundReverb;
    let Some(rom) = rom() else {
        return;
    };
    let bytes = std::fs::read(rom.join("sound/sound_common/sound/set/rv/snd_reverb_list.revr"))
        .expect("reads");
    let model = SoundReverb::read(&bytes, Layout::Pc).expect("reads");
    let reverbs = match &model {
        SoundReverb::V1(reverbs) => reverbs.reverbs.as_slice(),
        SoundReverb::Unknown { .. } => &[],
    };
    // 75 reverbs; the second is reverb 200, 6.5 dB down.
    let second = reverbs.get(1).map(|reverb| (reverb.id, reverb.output_level.0));
    assert_eq!((reverbs.len(), second), (75, Some((200, -6.5))));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
    let bytes = std::fs::read(rom.join("sound/sound_common/sound/set/eq/snd_int_eq_list.equr"))
        .expect("reads");
    let model = SoundEq::read(&bytes, Layout::Pc).expect("reads");
    let ids: Vec<u32> = match &model {
        SoundEq::V1(equalizers) => equalizers.equalizers.iter().map(|eq| eq.id).collect(),
        SoundEq::Unknown { .. } => vec![],
    };
    assert_eq!((ids.len(), ids.first()), (9, Some(&0)));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn six_channel_streams_decode_cleanly() {
    let Some(rom) = rom() else {
        return;
    };
    let Some(native) = rom.parent() else {
        return;
    };
    let cases = [
        ("sound/stream/bgm/bgm_battle/wave/02bgm_b_007end.sngw", 326_400_usize),
        ("sound/stream/sfx/id_start/wave/sfx_gamestart.sngw", 192_320_usize),
    ];
    for (rel, expected_frames) in cases {
        let bytes = std::fs::read(native.join(rel)).expect("stream reads");
        let stream = OggVorbis::read(&bytes, Layout::Pc).expect("stream parses");
        let pcm = ddon_export::sound::decode_stream(&stream).expect("6-ch stream decodes");
        assert_eq!(pcm.encoding, "OGG_VORBIS", "{rel}");
        assert_eq!(pcm.channels, 6, "{rel}");
        assert_eq!(pcm.sample_rate, 48_000, "{rel}");
        assert_eq!(pcm.samples.len(), expected_frames * 6, "{rel}");
        for ch in 0..6 {
            let energy: u64 = pcm
                .samples
                .iter()
                .skip(ch)
                .step_by(6)
                .map(|&s| u64::from(s.unsigned_abs()))
                .sum();
            assert!(energy > 0, "{rel}: channel {ch} is silent");
        }
    }
}
