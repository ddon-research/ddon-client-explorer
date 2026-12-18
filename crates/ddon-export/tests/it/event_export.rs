//! In-memory unit tests for [`ddon_export::event`]: cutscene export (camera, actor + motion,
//! `KHR_lights_punctual` light, WebVTT subtitles, audio cues + WAV decode, timeline JSON sidecar,
//! `.gltf` and `.glb`), talk event without a 3D scene, WebVTT timestamp/formatting boundaries,
//! and error cases.
#![expect(
    clippy::expect_used,
    reason = "synthetic fixture builders fail tests directly via expect"
)]

use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::container::Cipher;
use ddon_client::core::{RelOffset, Resource};
use ddon_client::deps::EFFECT_FILE;
use ddon_client::dti::{class_id, type_id_of_class};
use ddon_client::event::EventRequest;
use ddon_client::event_list::EventName;
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::material::{
    Material, MaterialInfo, Materials, State, StateBlock, StateKind, TextureData, TextureInfo,
    name_hash,
};
use ddon_client::model::ModelFile;
use ddon_client::model::vertex::Format;
use ddon_client::motion_list::codec::TrackType as MotionTrackType;
use ddon_client::scheduler::{
    Key, MetaText, Name, Resource as SdlResource, Schedule, Scheduler, Track, Value,
};
use ddon_client::shader::Shader;
use ddon_client::stream_request::{SoundStreamRequest, StreamFormat, StreamInfo, StreamRequest};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::tbl2::{CEventParam, EventParam, Tbl2Body};
use ddon_client::wave::{Chunk, Wave};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::camera_lists::two_cuts;
use ddon_client_test::fixture::model::{effect, element, extra, model};
use ddon_client_test::fixture::motion_lists::{MotionSpec, keyed, lmt};
use ddon_export::event::{
    AudioMode, ExportOptions, PlaceholderKind, Source, StageContext, SubtitleCue, export,
    format_timestamp_ms, format_vtt,
};
use ddon_export::model::Container;
use gltf::Gltf;
use rstest::rstest;

const EVENT_ID: &str = "st0120ev045";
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

    fn object(&mut self, parent: u32, name: &str) -> u32 {
        let idx = u32::try_from(self.tracks.len()).expect("small track count");
        self.tracks.push(Track {
            track_type: 5,
            prop_type: 5,
            key_num: Some(0),
            parent_index: parent,
            name: Name::Meta(MetaText {
                at: None,
                text: Text::from(name),
            }),
            prop_index: 0,
            unit_group: 0,
            key_frame: RelOffset(None),
            key_value: RelOffset(None),
            keys: Vec::new(),
        });
        idx
    }

    fn prop(&mut self, parent: u32, track_type: u8, name: &str, keys: Vec<(u32, Value)>) {
        let has_frames = !keys.is_empty();
        let count_u16 = u16::try_from(keys.len()).expect("small key count");
        let count = u32::from(count_u16);
        let kf_off = if has_frames {
            let off = self.offset;
            self.offset += count * 4 + 4;
            RelOffset(Some(off))
        } else {
            RelOffset(None)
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
    let channels: u16 = 1;
    let mut fmt = Vec::new();
    for half in [1u16, channels] {
        fmt.extend(half.to_le_bytes());
    }
    for word in [rate, rate * 2] {
        fmt.extend(word.to_le_bytes());
    }
    for half in [2u16, 16] {
        fmt.extend(half.to_le_bytes());
    }
    let samples = vec![0i16; 160];
    let data: Vec<u8> = samples.into_iter().flat_map(i16::to_le_bytes).collect();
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

fn add_scene_units(b: &mut ScheduleBuilder) {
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
    b.prop(cam, 6, "mCut", vec![(0, Value::Int(0)), (5, Value::Int(2))]);
    b.prop(cam, 9, "mFrame", vec![(0, Value::Float(0.0))]);
    b.prop(cam, 9, "mSpeed", vec![(0, Value::Float(1.0))]);

    let actor = b.unit("actor01", class_id("uDDOActorModel"));
    b.prop(
        actor,
        13,
        "mpModel",
        vec![(0, res_val(type_id("rModel"), "event\\st0120\\ev045\\pl"))],
    );
    b.prop(
        actor,
        13,
        "mpMotionList",
        vec![(
            0,
            res_val(type_id("rMotionList"), "event\\st0120\\ev045\\pl_mot"),
        )],
    );
    b.prop(
        actor,
        8,
        "mOffsetPos",
        vec![(0, Value::Vector([10.0, 0.0, -5.0, 0.0]))],
    );
    let motion_obj = b.object(actor, "mMotion");
    b.prop(motion_obj, 6, "mMotionNo", vec![(0, Value::Int(0))]);

    let light = b.unit("light01", class_id("uPointLight"));
    b.prop(
        light,
        8,
        "Pos",
        vec![
            (0, Value::Vector([0.0, 3.0, 0.0, 1.0])),
            (15, Value::Vector([2.0, 3.0, 0.0, 1.0])),
        ],
    );
    b.prop(
        light,
        8,
        "mColor",
        vec![(0, Value::Vector([2.0, 1.0, 0.5, 1.0]))],
    );
    b.prop(light, 9, "mRadius", vec![(0, Value::Float(10.0))]);
}

fn build_cutscene_scheduler() -> Vec<u8> {
    let mut b = ScheduleBuilder::new();
    add_scene_units(&mut b);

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
        vec![(0, res_val(MOVIE_ON_DISK_DTI, "movie\\intro"))],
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
        vec![(0, Value::Bool(true)), (45, Value::Bool(false))],
    );
    b.prop(telop, 6, "MessageIndex", vec![(0, Value::Int(0))]);
    b.finish(60)
}

fn build_evp_and_stqr() -> (Vec<u8>, Vec<u8>) {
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
                stream_length: 320,
                sample_num: 160,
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

fn build_shader_model_motion() -> (ddon_client::shader::Effect, Vec<u8>, Vec<u8>, Vec<u8>) {
    let tex_extra = extra(vec![element("TexCoord", 0, Format::F32, 2, 12)], &[0; 8]);
    let mut eff = effect(&tex_extra);
    if let Some(Some(obj)) = eff.objects.get_mut(2) {
        obj.kind = ddon_client::shader::CBUFFER;
    }
    let shader_bytes = Shader::V33(eff.clone())
        .write(Layout::Pc)
        .expect("shader writes");
    let model_bytes = ModelFile::V210(model(&tex_extra, 1))
        .write(Layout::Pc)
        .expect("model writes");
    let mot_bytes = lmt(
        &[MotionSpec {
            frame_num: 10,
            info: 0,
            tracks: vec![keyed(
                MotionTrackType::LinearKey,
                1,
                0,
                None,
                &[([0.0, 0.0, 0.0, 0.0], 5), ([1.0, 0.0, 0.0, 0.0], 0)],
            )],
        }],
        &[Some(0)],
    );
    (eff, shader_bytes, model_bytes, mot_bytes)
}

fn cutscene_client(scheduler_bytes: Vec<u8>) -> (SyntheticClient, ddon_client::shader::Effect) {
    let (eff, shader_bytes, model_bytes, mot_bytes) = build_shader_model_motion();
    let (evp_bytes, stqr_bytes) = build_evp_and_stqr();
    let gmd_bytes = GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("ev045"),
        hash_table: None,
        indices: Vec::new(),
        messages: vec![Text::from("Subtitle line\r\nSecond line")],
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
                    path: "event\\st0120\\ev045\\pl_mot",
                    class: "rMotionList",
                    bytes: mot_bytes,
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

    (client, eff)
}

#[rstest]
#[case::zero(0, "00:00:00.000")]
#[case::one_frame(1, "00:00:00.033")]
#[case::half_second(15, "00:00:00.500")]
#[case::one_second(30, "00:00:01.000")]
#[case::one_minute(1_800, "00:01:00.000")]
#[case::one_hour(108_000, "01:00:00.000")]
fn format_timestamp_ms_converts_frames_to_webvtt_time(#[case] frame: u32, #[case] expected: &str) {
    assert_eq!(format_timestamp_ms(frame), expected);
}

#[rstest]
#[case::empty(vec![], "WEBVTT\n")]
#[case::single(
    vec![SubtitleCue {
        start_frame: 0,
        end_frame: 30,
        start_time: "00:00:00.000".to_owned(),
        end_time: "00:00:01.000".to_owned(),
        message_index: 0,
        text: "Hello world".to_owned(),
    }],
    "WEBVTT\n\n1\n00:00:00.000 --> 00:00:01.000\nHello world\n"
)]
fn format_vtt_formats_cues(#[case] cues: Vec<SubtitleCue>, #[case] expected: &str) {
    assert_eq!(format_vtt(&cues), expected);
}

#[rstest]
#[case::gltf_container(Container::Gltf, AudioMode::CueListOnly)]
#[case::glb_with_wav(Container::Glb, AudioMode::DecodeWav)]
fn cutscene_exports_scene_timeline_subtitles_and_audio(
    #[case] container: Container,
    #[case] audio_mode: AudioMode,
) {
    let (client, eff) = cutscene_client(build_cutscene_scheduler());
    let source = client.source();
    let cipher = Cipher::pc().expect("PC cipher");
    let index = source.index(&cipher);
    let request = EventRequest::for_event(EventName::parse(EVENT_ID).expect("valid event id"));
    let src = Source {
        index: &index,
        source: &source,
        cipher: &cipher,
        effect: Some(&eff),
        layout: Layout::Pc,
    };
    let options = ExportOptions {
        container,
        stage: StageContext::Skip,
        audio: audio_mode,
        name: None,
    };
    let exported = export(&src, &request, &options).expect("export succeeds");

    let scene = exported.scene.as_ref().expect("cutscene produces a scene");
    assert_eq!(scene.cameras, 1);
    assert_eq!(scene.actors, 1);
    assert_eq!(scene.lights, 1);
    assert_eq!(scene.stage_parts, 0);

    let gltf = Gltf::from_slice(&scene.document).expect("valid glTF document");
    assert!(!gltf.cameras().collect::<Vec<_>>().is_empty());
    assert!(!gltf.animations().collect::<Vec<_>>().is_empty());
    assert!(
        gltf.extensions_used()
            .any(|ext| ext == "KHR_lights_punctual")
    );
    if container == Container::Glb {
        assert!(scene.buffer.is_none());
    } else {
        assert!(scene.buffer.is_some());
    }

    let subs = exported.subtitles.as_ref().expect("subtitles generated");
    assert_eq!(subs.cues.len(), 1);
    assert_eq!(subs.cues[0].start_time, "00:00:00.000");
    assert_eq!(subs.cues[0].end_time, "00:00:01.000");
    assert!(subs.vtt.starts_with("WEBVTT\n"));
    assert!(subs.vtt.contains("Subtitle line\nSecond line"));

    assert_eq!(exported.audio.manifest.cues.len(), 1);
    assert_eq!(exported.audio.manifest.cues[0].stream_id, Some(1));
    assert_eq!(exported.audio.manifest.cues[0].streams.len(), 1);
    if audio_mode == AudioMode::DecodeWav {
        if cfg!(feature = "sound") {
            assert_eq!(exported.audio.decoded.len(), 1);
            assert!(exported.audio.decoded[0].bytes.starts_with(b"RIFF"));
            assert!(
                exported.audio.manifest.cues[0].streams[0]
                    .wav_file
                    .is_some()
            );
        } else {
            assert_eq!(exported.audio.decoded.len(), 0);
            assert!(
                exported.audio.manifest.cues[0].streams[0]
                    .error
                    .as_deref()
                    .is_some_and(|e| e.contains("sound"))
            );
        }
    } else {
        assert_eq!(exported.audio.decoded.len(), 0);
    }

    assert_eq!(exported.timeline.timelines.len(), 1);
    assert!(
        exported
            .timeline
            .completeness
            .placeholders
            .iter()
            .any(|p| p.kind == PlaceholderKind::Movie && p.unit_name == "mov01")
    );
}

#[test]
fn talk_event_without_camera_actors_or_lights_skips_gltf_scene() {
    let (client, eff) = cutscene_client(build_talk_scheduler());
    let source = client.source();
    let cipher = Cipher::pc().expect("PC cipher");
    let index = source.index(&cipher);
    let request = EventRequest::for_event(EventName::parse(EVENT_ID).expect("valid event id"));
    let src = Source {
        index: &index,
        source: &source,
        cipher: &cipher,
        effect: Some(&eff),
        layout: Layout::Pc,
    };
    let exported = export(&src, &request, &ExportOptions::default()).expect("export succeeds");

    assert!(exported.scene.is_none());
    assert!(exported.subtitles.is_some());
    assert_eq!(exported.audio.manifest.cues.len(), 0);
    assert_eq!(exported.timeline.timelines.len(), 1);
}

#[test]
fn stage_context_without_effect_file_fails_with_clear_error() {
    let (client, _) = cutscene_client(build_talk_scheduler());
    let source = client.source();
    let cipher = Cipher::pc().expect("PC cipher");
    let index = source.index(&cipher);
    let request = EventRequest::for_event(EventName::parse(EVENT_ID).expect("valid event id"));
    let src = Source {
        index: &index,
        source: &source,
        cipher: &cipher,
        effect: None,
        layout: Layout::Pc,
    };
    let options = ExportOptions {
        stage: StageContext::Include,
        ..ExportOptions::default()
    };
    let err = export(&src, &request, &options).expect_err("missing effect refused");
    assert!(err.to_string().contains("effect"), "{err}");
}

#[test]
fn live_event_evaluates_actor_poses_camera_lights_and_subtitles() {
    let (client, eff) = cutscene_client(build_cutscene_scheduler());
    let source = client.source();
    let cipher = Cipher::pc().expect("PC cipher");
    let index = source.index(&cipher);
    let request = EventRequest::for_event(EventName::parse(EVENT_ID).expect("valid event id"));
    let src = Source {
        index: &index,
        source: &source,
        cipher: &cipher,
        effect: Some(&eff),
        layout: Layout::Pc,
    };

    let live = ddon_export::event::live::LiveEvent::load(&src, &request, StageContext::Skip)
        .expect("live event loads");
    assert_eq!(live.actors.len(), 1);
    assert!(live.actors[0].model_glb.is_some());
    assert_eq!(live.cameras.len(), 1);
    assert_eq!(live.lights.len(), 1);

    let f0 = live.evaluate(0.0);
    assert_eq!(f0.actors.len(), 1);
    assert_eq!(f0.actors[0].translation, [10.0, 0.0, -5.0]);
    assert_eq!(f0.actors[0].motion_index, Some(0));
    assert_ne!(f0.actors[0].joint_worlds.len(), 0);
    assert_ne!(f0.actors[0].bone_segments.len(), 0);
    let cam0 = f0.camera.as_ref().expect("camera at frame 0");
    assert_eq!(cam0.cut_slot, 0);
    assert_ne!(f0.subtitles.len(), 0);
    assert!(f0.subtitles[0].contains("Subtitle line"));

    // Frame 6 crosses into camera cut 2 and leaves subtitle active (< 30).
    let f6 = live.evaluate(6.0);
    let cam6 = f6.camera.as_ref().expect("camera at frame 6");
    assert_eq!(cam6.cut_slot, 2);
    assert_ne!(cam0.eye, cam6.eye);
    assert_ne!(f6.subtitles.len(), 0);

    // Frame 30 is past subtitle Draw=false at frame 30.
    let f30 = live.evaluate(30.0);
    assert_eq!(f30.subtitles.len(), 0);
}
