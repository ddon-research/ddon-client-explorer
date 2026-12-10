//! Conformance checks for `event export` against the real DDON client folder: canary cutscene
//! `st0120ev045` and milestone cutscenes `st0405ev300` and `st0120ev010`.

use crate::support::run_cli;
use ddon_client_fs::{ClientDirs, ClientFolder};
use gltf::Gltf;
use std::collections::BTreeSet;

fn assert_glb_event_export(rom: &str, event_id: &str, decode_audio: bool) -> (serde_json::Value, serde_json::Value, String, Gltf, String) {
    let dir = tempfile::tempdir().expect("tempdir");
    let glb_path = dir.path().join(format!("{event_id}.glb"));
    let glb_str = glb_path.to_str().expect("UTF-8 output path");
    let mut args = vec!["event", "export", event_id, "--client", rom, "--out", glb_str];
    if decode_audio {
        args.push("--audio");
    }
    let (result, out) = run_cli(&args);
    assert!(result.is_ok(), "{event_id} export failed: {result:?}\n{out}");

    let glb_bytes = std::fs::read(&glb_path).expect("glb written");
    let gltf = Gltf::from_slice(&glb_bytes).expect("valid GLB");

    let timeline_bytes =
        std::fs::read(dir.path().join(format!("{event_id}.timeline.json"))).expect("timeline.json");
    let timeline: serde_json::Value = serde_json::from_slice(&timeline_bytes).expect("valid JSON");

    let audio_bytes =
        std::fs::read(dir.path().join(format!("{event_id}.audio.json"))).expect("audio.json");
    let audio: serde_json::Value = serde_json::from_slice(&audio_bytes).expect("valid JSON");

    let vtt_path = dir.path().join(format!("{event_id}.vtt"));
    let vtt = if vtt_path.is_file() {
        std::fs::read_to_string(&vtt_path).expect("vtt UTF-8")
    } else {
        String::new()
    };

    if decode_audio {
        let cues = audio["cues"].as_array().expect("audio cues array");
        for cue in cues {
            let streams = cue["streams"].as_array().expect("streams array");
            for stream in streams {
                if let Some(wav_rel) = stream["wav_file"].as_str() {
                    let wav = std::fs::read(dir.path().join(wav_rel)).expect("decoded wav exists");
                    assert!(wav.starts_with(b"RIFF"), "{wav_rel} is not RIFF WAV");
                }
            }
        }
    }

    (timeline, audio, vtt, gltf, out)
}

#[test]
fn canary_st0120ev045_exports_camera_actors_lights_subtitles_and_audio() {
    let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: event_export: unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let rom = rom.to_str().expect("client folder path is UTF-8");
    let (timeline, audio, vtt, gltf, stdout) =
        assert_glb_event_export(rom, "st0120ev045", false);

    assert_eq!(timeline["event"], "st0120ev045");
    assert_ne!(
        timeline["timelines"]
            .as_array()
            .expect("timelines array")
            .len(),
        0
    );
    assert_ne!(
        timeline["completeness"]["placeholders"]
            .as_array()
            .expect("placeholders array")
            .len(),
        0
    );

    assert!(
        gltf.cameras().count() >= 1,
        "expected animated camera from uOfsMotionCamera"
    );
    assert!(
        gltf.animations().count() >= 1,
        "expected camera/actor animation tracks"
    );
    assert!(
        gltf.extensions_used()
            .any(|ext| ext == "KHR_lights_punctual"),
        "expected KHR_lights_punctual lights"
    );
    assert!(
        gltf.nodes()
            .any(|n| n.name().is_some_and(|name| name.contains("pl_000")))
    );
    assert!(
        gltf.nodes()
            .any(|n| n.name().is_some_and(|name| name.contains("npc0002_000")))
    );

    assert!(vtt.starts_with("WEBVTT\n"));
    let cue_count = vtt.matches(" --> ").count();
    assert_eq!(cue_count, 17, "expected 17 subtitle cues in st0120ev045");

    let audio_cues = audio["cues"].as_array().expect("cues array");
    let audio_units: BTreeSet<&str> = audio_cues
        .iter()
        .filter_map(|c| c["unit_name"].as_str())
        .collect();
    assert!(
        audio_units.len() >= 4,
        "expected at least 4 audio units, got {audio_units:?}"
    );
    assert!(
        stdout.contains("summary\tst0120ev045\t"),
        "missing summary line: {stdout}"
    );
    eprintln!(
        "conformance: event_export st0120ev045: cameras {}, animations {}, subtitle cues \
         {cue_count}, audio units {}",
        gltf.cameras().count(),
        gltf.animations().count(),
        audio_units.len()
    );
}

#[ignore = "milestone: exports sample cutscene events st0405ev300 and st0120ev010"]
#[test]
fn milestone_cutscene_events_st0405ev300_and_st0120ev010() {
    let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: event_export milestone: unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let rom = rom.to_str().expect("client folder path is UTF-8");
    for event_id in ["st0405ev300", "st0120ev010"] {
        let (timeline, _audio, _vtt, gltf, _stdout) =
            assert_glb_event_export(rom, event_id, true);
        assert_eq!(timeline["event"], event_id);
        assert!(gltf.cameras().count() >= 1);
        eprintln!(
            "conformance: event_export milestone {event_id}: cameras {}, nodes {}, animations {}",
            gltf.cameras().count(),
            gltf.nodes().count(),
            gltf.animations().count()
        );
    }
}
