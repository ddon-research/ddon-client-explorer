//! `event export`: CLI command exporting an event's timeline JSON sidecar, glTF/GLB scene,
//! WebVTT subtitles, and audio manifest (with optional WAV decoding) over a synthetic client.
#![expect(
    clippy::expect_used,
    reason = "synthetic fixture builders fail tests directly via expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::core::{RelOffset, Resource};
use ddon_client::deps::EFFECT_FILE;
use ddon_client::dti::{class_id, type_id_of_class};
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::material::{
    Material, MaterialInfo, Materials, State, StateBlock, StateKind, TextureData, TextureInfo,
    name_hash,
};
use ddon_client::model::ModelFile;
use ddon_client::model::vertex::Format;
use ddon_client::scheduler::{
    Key, MetaText, Name, Resource as SdlResource, Schedule, Scheduler, Track, Value,
};
use ddon_client::shader::Shader;
use ddon_client::stream_request::{SoundStreamRequest, StreamFormat, StreamInfo, StreamRequest};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::tbl2::{CEventParam, EventParam, Tbl2Body};
use ddon_client::wave::{Chunk, Wave};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::camera_lists::two_cuts;
use ddon_client_test::fixture::model::{effect, element, extra, model};
use gltf::Gltf;
use rstest::rstest;
use std::path::Path;

const MOVIE_ON_DISK_DTI: u32 = 0x31f6_93d6;

fn type_id(class: &str) -> u32 {
    type_id_of_class(class).expect("class has a DTI id")
}

struct ScheduleBuilder {
    tracks: Vec<Track>,
    offset: u32,
}

impl ScheduleBuilder {
    fn new() -> Self {
        let tracks = vec![Track {
            track_type: 1,
            prop_type: 0,
            key_num: None,
            parent_index: 0,
            name: Name::Meta(MetaText {
                at: None,
                text: Text::from("Root"),
            }),
            prop_index: 0,
            unit_group: 0,
            key_frame: RelOffset(None),
            key_value: RelOffset(None),
            keys: Vec::new(),
        }];
        Self { tracks, offset: 0 }
    }

    fn unit(&mut self, name: &str, dti_id: u32) -> u32 {
        let idx = u32::try_from(self.tracks.len()).expect("small track count");
        self.tracks.push(Track {
            track_type: 2,
            prop_type: 2,
            key_num: Some(0),
            parent_index: 0,
            name: Name::Meta(MetaText {
                at: None,
                text: Text::from(name),
            }),
            prop_index: dti_id,
            unit_group: 0,
            key_frame: RelOffset(None),
            key_value: RelOffset(None),
            keys: Vec::new(),
        });
        idx
    }

    fn prop(&mut self, parent: u32, track_type: u8, name: &str, keys: Vec<(u32, Value)>) {
        let count_u16 = u16::try_from(keys.len()).expect("small key count");
        let count = u32::from(count_u16);
        let kf_off = if keys.is_empty() {
            RelOffset(None)
        } else {
            let off = self.offset;
            self.offset += count * 4 + 4;
            RelOffset(Some(off))
        };
        let kv_off = if keys.is_empty() {
            RelOffset(None)
        } else {
            let off = self.offset;
            self.offset += count * 16 + 16;
            RelOffset(Some(off))
        };
        let built_keys = keys
            .into_iter()
            .map(|(frame, value)| Key {
                frame: Some(frame),
                mode: Some(1),
                value,
            })
            .collect();
        self.tracks.push(Track {
            track_type,
            prop_type: track_type,
            key_num: Some(count_u16),
            parent_index: parent,
            name: Name::Meta(MetaText {
                at: None,
                text: Text::from(name),
            }),
            prop_index: 0,
            unit_group: 0,
            key_frame: kf_off,
            key_value: kv_off,
            keys: built_keys,
        });
    }

    fn finish(self, frame_max: u32) -> Vec<u8> {
        Scheduler::V22(Schedule {
            crc: 0,
            frame_max,
            floor_frame: false,
            reserved: 0,
            base_track: 0,
            meta_data: RelOffset(Some(self.offset)),
            tracks: self.tracks,
        })
        .write(Layout::Pc)
        .expect("scheduler writes")
    }
}

fn res_val(dti: u32, path: &str) -> Value {
    Value::Resource(Some(SdlResource::new(None, dti, Text::from(path))))
}

fn build_pcm_wave_bytes() -> Vec<u8> {
    let rate: u32 = 48_000;
    let mut fmt = Vec::new();
    for half in [1u16, 1] {
        fmt.extend(half.to_le_bytes());
    }
    for word in [rate, rate * 2] {
        fmt.extend(word.to_le_bytes());
    }
    for half in [2u16, 16] {
        fmt.extend(half.to_le_bytes());
    }
    let data: Vec<u8> = vec![0i16; 120]
        .into_iter()
        .flat_map(i16::to_le_bytes)
        .collect();
    Wave {
        chunks: vec![Chunk::read(*b"fmt ", fmt), Chunk::Data { bytes: data }],
        trailer: Vec::new(),
    }
    .write(Layout::Pc)
    .expect("wave writes")
}

fn build_material_bytes() -> Vec<u8> {
    Material::V34(Materials {
        shader_version: 0,
        textures: vec![TextureInfo {
            dti: type_id("rTexture"),
            data: TextureData::Path {
                path: Text::from("event\\st0120\\ev045\\tex\\pl_BM"),
            },
        }],
        materials: vec![MaterialInfo {
            dti: 0x7a11_6358,
            name: name_hash(b"body"),
            bsstate: 0,
            dsstate: 0,
            rsstate: 0,
            reserved1: false,
            id: 0,
            fog: false,
            tangent: false,
            half_lambert: false,
            stencil_ref: 0,
            alphatest_ref: 0,
            polygon_offset: 0,
            alphatest: false,
            alphatest_func: 0,
            draw_pass: 0,
            layer_id: 0,
            deferred_lighting: false,
            blend_factor: [1.0; 4],
            states: StateBlock {
                states: vec![State {
                    kind: StateKind::Texture,
                    group: 0,
                    index: 0,
                    value: 1,
                    handle: 2,
                }],
                constants: Vec::new(),
            },
            animation: None,
        }],
    })
    .write(Layout::Pc)
    .expect("material writes")
}

fn build_cutscene_scheduler() -> Vec<u8> {
    let mut b = ScheduleBuilder::new();
    let cam = b.unit("cam01", class_id("uOfsMotionCamera"));
    b.prop(
        cam,
        13,
        "mpCameraList",
        vec![(
            0,
            res_val(type_id("rCameraList"), "event\\st0120\\ev045\\cam"),
        )],
    );
    b.prop(cam, 6, "mCut", vec![(0, Value::Int(0))]);

    let actor = b.unit("actor01", class_id("uDDOActorModel"));
    b.prop(
        actor,
        13,
        "mpModel",
        vec![(0, res_val(type_id("rModel"), "event\\st0120\\ev045\\pl"))],
    );
    b.prop(
        actor,
        8,
        "mOffsetPos",
        vec![(0, Value::Vector([1.0, 2.0, 3.0, 0.0]))],
    );

    let light = b.unit("light01", class_id("uPointLight"));
    b.prop(
        light,
        8,
        "Pos",
        vec![(0, Value::Vector([0.0, 5.0, 0.0, 1.0]))],
    );
    b.prop(
        light,
        8,
        "mColor",
        vec![(0, Value::Vector([1.0, 0.8, 0.6, 1.0]))],
    );

    let telop = b.unit("telop01", class_id("uGUITelop"));
    b.prop(
        telop,
        13,
        "MessageResource",
        vec![(
            0,
            res_val(
                type_id("rGUIMessage"),
                "ui\\00_message\\event\\st0120\\ev045",
            ),
        )],
    );
    b.prop(
        telop,
        11,
        "Draw",
        vec![(0, Value::Bool(true)), (30, Value::Bool(false))],
    );
    b.prop(telop, 6, "MessageIndex", vec![(0, Value::Int(0))]);

    let snd = b.unit("snd01", class_id("uSoundStream"));
    b.prop(
        snd,
        13,
        "mpStream",
        vec![(
            0,
            res_val(type_id("rSoundStreamRequest"), "sound\\stream\\st0120ev045"),
        )],
    );
    b.prop(snd, 6, "mStreamId", vec![(0, Value::Int(1))]);

    let mov = b.unit("mov01", class_id("uMovie"));
    b.prop(
        mov,
        13,
        "mpMovie",
        vec![(0, res_val(MOVIE_ON_DISK_DTI, "movie\\missing_intro"))],
    );

    b.finish(60)
}

fn build_talk_scheduler() -> Vec<u8> {
    let mut b = ScheduleBuilder::new();
    let telop = b.unit("telop01", class_id("uGUITelop"));
    b.prop(
        telop,
        13,
        "MessageResource",
        vec![(
            0,
            res_val(
                type_id("rGUIMessage"),
                "ui\\00_message\\event\\st0120\\ev045",
            ),
        )],
    );
    b.prop(
        telop,
        11,
        "Draw",
        vec![(0, Value::Bool(true)), (30, Value::Bool(false))],
    );
    b.prop(telop, 6, "MessageIndex", vec![(0, Value::Int(0))]);
    b.finish(60)
}

fn build_evp_and_stqr_bytes() -> (Vec<u8>, Vec<u8>) {
    let evp_bytes = EventParam::V18(Tbl2Body {
        head: (),
        records: vec![CEventParam {
            type_: 0,
            stage: 120,
            ev_no: 45,
            flag: 1,
            fname: Text::from("event\\st0120\\ev045\\st0120ev045"),
            quest_id: 0,
            light_ctrl: 0,
            start_fade_type: 0,
            end_fade_type: 0,
            sub_mixer_before: -1,
            sub_mixer_after: -1,
            om_aqc_scale: F32(1.0),
            om_list: List(Vec::new()),
        }],
    })
    .write(Layout::Pc)
    .expect("evp writes");
    let adpcm_dti = type_id("rSoundSourceMSADPCM");
    let stqr_bytes = SoundStreamRequest::V2(StreamRequest {
        streams: vec![StreamInfo {
            path: Some(Text::from("sound\\stream\\ev045_tone")),
            format: StreamFormat {
                stream_length: 240,
                sample_num: 120,
                channel_num: 1,
                sample_rate: 48_000,
                loop_start: 0,
                loop_end: 0,
                dti_id: adpcm_dti,
                format: 0,
            },
        }],
        elements: Vec::new(),
        speaker_sets: Vec::new(),
        speakers: Vec::new(),
        curves: Vec::new(),
        curve_elements: Vec::new(),
    })
    .write(Layout::Pc)
    .expect("stqr writes");
    (evp_bytes, stqr_bytes)
}

fn install_client(root: &Path, scheduler_bytes: Vec<u8>) -> std::path::PathBuf {
    let tex_extra = extra(vec![element("TexCoord", 0, Format::F32, 2, 12)], &[0; 8]);
    let mut eff = effect(&tex_extra);
    if let Some(Some(obj)) = eff.objects.get_mut(2) {
        obj.kind = ddon_client::shader::CBUFFER;
    }
    let shader_bytes = Shader::V33(eff).write(Layout::Pc).expect("shader writes");
    let model_bytes = ModelFile::V210(model(&tex_extra, 0))
        .write(Layout::Pc)
        .expect("model writes");
    let (evp_bytes, stqr_bytes) = build_evp_and_stqr_bytes();
    let gmd_bytes = GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("ev045"),
        hash_table: None,
        indices: Vec::new(),
        messages: vec![Text::from("Subtitle")],
    })
    .write(Layout::Pc)
    .expect("gmd writes");

    let client = SyntheticClient::pc(None)
        .archive(
            "event/st0120/st0120ev045.arc",
            &[
                ArchiveEntry {
                    path: "event\\st0120\\ev045\\st0120ev045",
                    class: "rScheduler",
                    bytes: scheduler_bytes,
                },
                ArchiveEntry {
                    path: "event\\st0120\\ev045\\cam",
                    class: "rCameraList",
                    bytes: two_cuts(),
                },
                ArchiveEntry {
                    path: "event\\st0120\\ev045\\pl",
                    class: "rModel",
                    bytes: model_bytes,
                },
                ArchiveEntry {
                    path: "event\\st0120\\ev045\\pl",
                    class: "rMaterial",
                    bytes: build_material_bytes(),
                },
                ArchiveEntry {
                    path: "event\\st0120\\ev045\\tex\\pl_BM",
                    class: "rTexture",
                    bytes: b"DDS".to_vec(),
                },
                ArchiveEntry {
                    path: "ui\\00_message\\event\\st0120\\ev045",
                    class: "rGUIMessage",
                    bytes: gmd_bytes,
                },
                ArchiveEntry {
                    path: "sound\\stream\\st0120ev045",
                    class: "rSoundStreamRequest",
                    bytes: stqr_bytes,
                },
                ArchiveEntry {
                    path: "sound\\stream\\ev045_tone",
                    class: "rSoundSourceMSADPCM",
                    bytes: build_pcm_wave_bytes(),
                },
            ],
        )
        .archive(
            "base.arc",
            &[ArchiveEntry {
                path: "base\\event\\event_list",
                class: "rEventParam",
                bytes: evp_bytes,
            }],
        )
        .loose(EFFECT_FILE, shader_bytes);

    for file in client.install_files() {
        let path = root.join(&file.path);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(path, file.bytes).expect("write");
    }
    root.join("nativePC/rom")
}

fn run_export(scheduler_bytes: Vec<u8>, flags: &[&str]) -> (Result<(), Failure>, String) {
    let root = tempfile::tempdir().expect("tempdir");
    let rom = install_client(root.path(), scheduler_bytes);
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::resolve(Some(rom.into_os_string()), Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut args = vec!["ddon-client-explorer", "event", "export"];
    args.extend_from_slice(flags);
    let mut out = Vec::new();
    let result = run(args, &context, &mut out);
    (result, String::from_utf8(out).expect("utf8"))
}

#[test]
fn event_export_writes_gltf_timeline_subtitles_and_audio_manifest() {
    let out_dir = tempfile::tempdir().expect("out dir");
    let out_str = out_dir.path().to_str().expect("utf8");
    let (result, stdout) = run_export(
        build_cutscene_scheduler(),
        &["st0120ev045", "--out", out_str],
    );
    assert!(result.is_ok(), "{result:?}: {stdout}");

    let gltf_bytes = std::fs::read(out_dir.path().join("st0120ev045.gltf")).expect("gltf exists");
    let gltf = Gltf::from_slice(&gltf_bytes).expect("valid gltf");
    assert!(
        gltf.extensions_used()
            .any(|ext| ext == "KHR_lights_punctual")
    );
    assert!(out_dir.path().join("st0120ev045.bin").is_file());

    let timeline_bytes =
        std::fs::read(out_dir.path().join("st0120ev045.timeline.json")).expect("timeline json");
    let timeline: serde_json::Value = serde_json::from_slice(&timeline_bytes).expect("valid JSON");
    assert_eq!(timeline["event"], "st0120ev045");
    assert_eq!(timeline["timelines"].as_array().map(Vec::len), Some(1));

    let vtt = std::fs::read_to_string(out_dir.path().join("st0120ev045.vtt")).expect("vtt");
    assert!(vtt.starts_with("WEBVTT\n"));
    assert!(vtt.contains("Subtitle"));

    let audio_bytes =
        std::fs::read(out_dir.path().join("st0120ev045.audio.json")).expect("audio json");
    let audio: serde_json::Value = serde_json::from_slice(&audio_bytes).expect("valid JSON");
    assert_eq!(audio["cues"].as_array().map(Vec::len), Some(1));
    assert!(stdout.contains("summary\tst0120ev045\tcameras 1\tactors 1\tlights 1"));
}

#[test]
fn event_export_glb_with_audio_decodes_wav_and_packs_glb() {
    let out_dir = tempfile::tempdir().expect("out dir");
    let glb_path = out_dir.path().join("custom_scene.glb");
    let glb_str = glb_path.to_str().expect("utf8");
    let (result, stdout) = run_export(
        build_cutscene_scheduler(),
        &["st0120ev045", "--out", glb_str, "--audio"],
    );
    assert!(result.is_ok(), "{result:?}: {stdout}");

    let glb_bytes = std::fs::read(&glb_path).expect("glb exists");
    Gltf::from_slice(&glb_bytes).expect("valid glb");
    assert!(out_dir.path().join("custom_scene.timeline.json").is_file());
    assert!(out_dir.path().join("custom_scene.vtt").is_file());

    let audio_bytes =
        std::fs::read(out_dir.path().join("custom_scene.audio.json")).expect("audio json");
    let audio: serde_json::Value = serde_json::from_slice(&audio_bytes).expect("valid JSON");
    let wav_rel = audio["cues"][0]["streams"][0]["wav_file"]
        .as_str()
        .expect("wav_file populated");
    let wav_bytes = std::fs::read(out_dir.path().join(wav_rel)).expect("wav exists");
    assert!(wav_bytes.starts_with(b"RIFF"));
}

#[test]
fn event_export_talk_event_skips_gltf_and_writes_timeline_and_vtt() {
    let out_dir = tempfile::tempdir().expect("out dir");
    let out_str = out_dir.path().to_str().expect("utf8");
    let (result, stdout) = run_export(build_talk_scheduler(), &["st0120ev045", "--out", out_str]);
    assert!(result.is_ok(), "{result:?}: {stdout}");

    assert!(!out_dir.path().join("st0120ev045.gltf").exists());
    assert!(!out_dir.path().join("st0120ev045.glb").exists());
    assert!(out_dir.path().join("st0120ev045.timeline.json").is_file());
    assert!(out_dir.path().join("st0120ev045.vtt").is_file());
    assert!(out_dir.path().join("st0120ev045.audio.json").is_file());
}

#[rstest]
#[case::lenient(&[], None)]
#[case::strict(&["--strict"], Some(1))]
#[case::strict_applied(&["--strict-applied"], Some(1))]
fn strict_counts_missing_findings(#[case] extra: &[&str], #[case] expected: Option<usize>) {
    let out_dir = tempfile::tempdir().expect("out dir");
    let out_str = out_dir.path().to_str().expect("utf8");
    let mut flags = vec!["st0120ev045", "--out", out_str];
    flags.extend_from_slice(extra);
    let actual = match run_export(build_cutscene_scheduler(), &flags).0 {
        Ok(()) => Ok(None),
        Err(Failure::Findings(count)) => Ok(Some(count)),
        Err(other) => Err(other.to_string()),
    };
    assert_eq!(actual, Ok(expected));
}

#[rstest]
#[case::bad_event_id(&["not_an_event"], "expected event identifier stNNNNevMMM")]
#[case::missing_archive(&["st9999ev001"], "no event archive event/st9999/st9999ev001.arc")]
#[case::missing_target(&[], "needs an event identifier")]
fn invalid_inputs_are_refused(#[case] extra: &[&str], #[case] why: &str) {
    let out_dir = tempfile::tempdir().expect("out dir");
    let out_str = out_dir.path().to_str().expect("utf8");
    let mut flags = extra.to_vec();
    flags.extend(["--out", out_str]);
    let (result, out) = run_export(build_cutscene_scheduler(), &flags);
    assert!(
        matches!(&result, Err(Failure::Refused(msg)) if msg.contains(why)),
        "{result:?}"
    );
    assert_eq!(out, "");
}

#[test]
fn missing_client_folder_is_refused() {
    let out_dir = tempfile::tempdir().expect("out dir");
    let out_str = out_dir.path().to_str().expect("utf8");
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
    let result = run(
        [
            "ddon-client-explorer",
            "event",
            "export",
            "st0120ev045",
            "--out",
            out_str,
        ],
        &context,
        &mut out,
    );
    assert!(matches!(result, Err(Failure::Refused(_))), "{result:?}");
}
