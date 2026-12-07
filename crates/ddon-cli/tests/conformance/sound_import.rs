//! `sound import` on the client's sounds: every wave and every stream exported as a 16-bit
//! WAV file's samples imports back unchanged, so its bytes are the original's; and one stream's
//! Ogg file imported with another stream as its template is stored under that stream's key and
//! reads and decodes as the Ogg file did.

use crate::sound::streams;
use crate::support::{format_of, rom, run_cli, shown, walked};
use ddon_client::Layout;
use ddon_client::catalog::{Kind, ResourceId};
use ddon_client::core::Resource;
use ddon_client::sound_source_ogg::OggVorbis;
use ddon_client::wave::{Chunk, Wave};
use ddon_export::sound::{self, Imported, Pcm};
use std::path::{Path, PathBuf};

/// `pcm` as a 16-bit PCM WAV file's bytes.
fn wav(pcm: &Pcm) -> Result<Vec<u8>, String> {
    let block = pcm.channels.checked_mul(2).ok_or("too many channels")?;
    let mut fmt = Vec::new();
    for half in [1, pcm.channels] {
        fmt.extend(half.to_le_bytes());
    }
    for word in [pcm.sample_rate, pcm.sample_rate * u32::from(block)] {
        fmt.extend(word.to_le_bytes());
    }
    for half in [block, 16] {
        fmt.extend(half.to_le_bytes());
    }
    let data = pcm.samples.iter().flat_map(|sample| sample.to_le_bytes()).collect();
    Wave {
        chunks: vec![
            Chunk {
                id: *b"fmt ",
                data: fmt,
            },
            Chunk { id: *b"data", data },
        ],
        trailer: vec![],
    }
    .write(Layout::Pc)
    .map_err(|error| error.to_string())
}

/// The file at `path` exported as a WAV file and imported back with itself as the template:
/// `Ok` where the import gives the original unchanged.
fn imports_back_unchanged(path: &Path) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let text = |error: &dyn std::fmt::Display| error.to_string();
    let unchanged = if path
        .extension()
        .is_some_and(|extension| extension == OggVorbis::EXTENSION)
    {
        let stream = OggVorbis::read(&bytes, Layout::Pc).map_err(|error| text(&error))?;
        let pcm = sound::decode_stream(&stream).map_err(|error| text(&error))?;
        let source = sound::read_source(&wav(&pcm)?).map_err(|error| text(&error))?;
        let imported = sound::import_stream(&stream, &source).map_err(|error| text(&error))?;
        matches!(imported, Imported::Unchanged)
    } else {
        let wave = Wave::read(&bytes, Layout::Pc).map_err(|error| text(&error))?;
        let pcm = sound::decode(&wave).map_err(|error| text(&error))?;
        let source = sound::read_source(&wav(&pcm)?).map_err(|error| text(&error))?;
        let imported = sound::import_wave(&wave, &source).map_err(|error| text(&error))?;
        matches!(imported, Imported::Unchanged)
    };
    if unchanged {
        Ok(())
    } else {
        Err("written anew".to_owned())
    }
}

#[test]
#[ignore = "milestone: every wave and every stream, decoded and imported back"]
fn every_wave_and_stream_imports_back_unchanged() {
    use rayon::prelude::*;
    let Some((rom, paths)) = walked() else {
        return;
    };
    let Some(streams) = streams(&rom) else {
        return;
    };
    let waves: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| {
            format_of(path).is_some_and(|info| info.kind == Kind::Resource(ResourceId::Wave))
        })
        .collect();
    for (class, files) in [
        (Wave::CLASS, waves),
        (OggVorbis::CLASS, streams.iter().collect()),
    ] {
        let failures: Vec<String> = files
            .par_iter()
            .filter_map(|path| {
                imports_back_unchanged(path)
                    .err()
                    .map(|why| format!("{}: {why}", shown(path, &rom)))
            })
            .collect();
        eprintln!(
            "conformance: sound import {class}: {} files, {} unchanged, {} failures",
            files.len(),
            files.len() - failures.len(),
            failures.len()
        );
        let shown = &failures[..failures.len().min(20)];
        assert!(failures.is_empty(), "{} failed: {shown:#?}", failures.len());
        assert!(!files.is_empty(), "no {class} file");
    }
}

#[test]
fn a_stream_s_ogg_file_imports_under_another_stream_s_key() {
    let Some(rom) = rom() else {
        return;
    };
    let Some(native) = rom.parent() else {
        return;
    };
    let voice = |name: &str| native.join(format!("sound/stream/vo/jp/np/{name}/wave/npc_{name}_01.sngw"));
    let read = |path: &Path| {
        OggVorbis::read(&std::fs::read(path).expect("reads"), Layout::Pc).expect("a stream")
    };
    let (template, source) = (voice("m_06"), read(&voice("m_05")));
    let folder = tempfile::tempdir().expect("a temporary folder");
    let ogg = folder.path().join("m_05.ogg");
    std::fs::write(&ogg, source.ogg()).expect("the Ogg file writes");
    let out = folder.path().join("m_06.sngw");
    let text = |path: &Path| path.to_str().expect("a UTF-8 path").to_owned();
    let (result, output) = run_cli(&[
        "sound",
        "import",
        &text(&ogg),
        "--like",
        &text(&template),
        "--out",
        &text(&out),
    ]);
    assert!(result.is_ok(), "{output}");
    assert!(output.starts_with("rewrapped: "), "{output}");
    let written = read(&out);
    assert_eq!(written.key, read(&template).key);
    assert_eq!(written.ogg(), source.ogg());
    assert!(written.checked_pages().is_ok());
    assert_eq!(
        sound::decode_stream(&written),
        sound::decode_stream(&source)
    );
}
