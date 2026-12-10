//! Synthetic client fixtures for `gui_parity_io_2` tests.

use crate::common::{BUILD, at_once, client_of, no_repaint, stage_client};
use ddon_client::core::Resource;
use ddon_client::dti::{class_id, type_id_of_class};
use ddon_client::model::ModelFile;
use ddon_client::motion_list::codec::TrackType as MotionTrackType;
use ddon_client::scheduler::{
    Key, MetaText, Name, Resource as SdlResource, Schedule, Scheduler, Track, Value,
};
use ddon_client::shader::Shader;
use ddon_client::shader_package::{Package, PackageData, Program, ShaderPackage, TABLE_SIZE};
use ddon_client::stream_request::{SoundStreamRequest, StreamFormat, StreamInfo, StreamRequest};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::tbl2::{CEventParam, EventParam, Tbl2Body};
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::wave::{Chunk, Wave};
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::camera_lists::two_cuts;
use ddon_client_test::fixture::gui_screen::{K, P, ScreenBuilder, blend_alpha_effect};
use ddon_client_test::fixture::model::{
    effect as model_effect, extra as model_extra, model as sample_model,
};
use ddon_client_test::fixture::motion_lists::{MotionSpec, keyed, lmt};
use ddon_gui::export_io::ExportPayload;
use ddon_gui::model3d::EFFECT_FILE;
use ddon_gui::state::State;
use ddon_gui::ui::Explorer;
use egui_kittest::Harness;
use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) const EVENT_ID: &str = "st0007ev001";

pub(super) fn open_state(client: &SyntheticClient) -> State {
    let mut state = State::new(at_once(), no_repaint()).expect("state builds");
    state.open(client_of(
        Arc::new(client.source()),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    state.receive();
    state
}

pub(super) fn open_explorer(client: &SyntheticClient) -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("explorer builds");
    explorer.set_search_debounce(0.0);
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 860.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut Explorer| app.ui(ui), explorer);
    harness.run();
    harness
}

pub(super) fn select_slashed(state: &mut State, slashed: &str) {
    let idx = state
        .tree
        .entries
        .iter()
        .position(|e| e.slashed() == slashed)
        .expect("entry found in tree");
    state.select(idx);
    state.receive();
}

pub(super) fn has_ext(name: &str, expected: &str) -> bool {
    std::path::Path::new(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(expected))
}

pub(super) fn expect_folder(payload: ExportPayload) -> BTreeMap<String, Vec<u8>> {
    match payload {
        ExportPayload::Folder { files, .. } => files,
        other => {
            assert!(
                matches!(other, ExportPayload::Folder { .. }),
                "expected Folder, got {other:?}"
            );
            BTreeMap::new()
        }
    }
}

pub(super) fn effect_bytes() -> Vec<u8> {
    let mut eff = model_effect(&model_extra(vec![], &[]));
    if let Some(Some(object)) = eff.objects.get_mut(2) {
        object.kind = ddon_client::shader::CBUFFER;
    }
    Shader::V33(eff).write(Layout::Pc).expect("effect writes")
}

pub(super) fn motion_lmt_bytes() -> Vec<u8> {
    lmt(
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
    )
}

pub(super) fn motion_and_camera_client() -> SyntheticClient {
    let model = ModelFile::V210(sample_model(&model_extra(vec![], &[]), 2))
        .write(Layout::Pc)
        .expect("model writes");
    SyntheticClient::pc(BuildNumber::new(BUILD))
        .archive(
            "mot/sample.arc",
            &[
                ArchiveEntry {
                    path: "obj\\pl\\pl000\\motion\\pl000",
                    class: "rMotionList",
                    bytes: motion_lmt_bytes(),
                },
                ArchiveEntry {
                    path: "obj\\pl\\pl000\\model\\pl000",
                    class: "rModel",
                    bytes: model,
                },
                ArchiveEntry {
                    path: "ev\\ev001\\cam",
                    class: "rCameraList",
                    bytes: two_cuts(),
                },
            ],
        )
        .loose(EFFECT_FILE, effect_bytes())
}

fn solid_rgba_tex(rgba: [u8; 4]) -> Vec<u8> {
    let pixels: Vec<u8> = std::iter::repeat_n(rgba, 16).flatten().collect();
    Texture::V209d(Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 1,
            width: 4,
            height: 4,
            array_count: 1,
            format: 7,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![pixels],
    })
    .write(Layout::Pc)
    .expect("rgba tex writes")
}

pub(super) fn gui_screen_client() -> SyntheticClient {
    let mut builder = ScreenBuilder::new().view_size([16, 16]);
    builder.instance("Null", "cGUIInstNull", &[], None);
    let root = builder.animation(3, "anim", &[("DEFAULT", 2)]);
    builder.instance(
        "inst",
        "cGUIInstAnimation",
        &[("AnimationId", P::Int(3))],
        Some(0),
    );
    builder.texture(0, 4.0, 4.0);
    let tex = builder.object(
        root,
        "card",
        "cGUIObjTexture",
        &[
            ("PosX", P::Float(0.0)),
            ("PosY", P::Float(0.0)),
            ("Size", P::Vector([16.0, 16.0, 0.0, 0.0])),
            ("Texture", P::Int(0)),
            ("mTextureRect", P::Vector([0.0, 0.0, 4.0, 4.0])),
            ("BlendState", P::InitInt(1)),
        ],
    );
    builder.keyed(tex, 0, "PosX", &[K(0, 3, P::Float(0.0))]);

    let mut built = builder.build();
    let offset = built
        .sections
        .strings
        .iter()
        .map(|s| s.as_bytes().len() + 1)
        .sum::<usize>();
    built
        .sections
        .strings
        .push(Text::from("ui\\custom\\sprite_tex"));
    built.sections.textures[0].path_offset = u32::try_from(offset).expect("small");
    let gui_bytes = ddon_client::gui::Gui::V21f13(Box::new(built))
        .write(Layout::Pc)
        .expect("screen writes");

    SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose(EFFECT_FILE, blend_alpha_effect())
        .archive(
            "ui/custom.arc",
            &[
                ArchiveEntry {
                    path: "ui\\custom\\panel",
                    class: "rGUI",
                    bytes: gui_bytes,
                },
                ArchiveEntry {
                    path: "ui\\custom\\sprite_tex",
                    class: "rTexture",
                    bytes: solid_rgba_tex([0, 0, 255, 255]),
                },
            ],
        )
}

pub(super) fn minimal_vs30_tokens(first_reg: u32) -> Vec<u8> {
    let kind = |k: u32| ((k & 7) << 28) | (((k >> 3) & 3) << 11);
    let dst = |reg: u32, num: u32, mask: u32| 0x8000_0000 | kind(reg) | (mask << 16) | num;
    let src = |reg: u32, num: u32| 0x8000_0000 | kind(reg) | (0xe4 << 16) | num;
    let op = |opcode: u32, params: &[u32]| -> Vec<u32> {
        let len = u32::try_from(params.len()).expect("few");
        let mut v = vec![opcode | (len << 24)];
        v.extend_from_slice(params);
        v
    };
    let mut words = vec![0xfffe_0300u32];
    words.extend(op(31, &[0x8000_0000, dst(1, first_reg, 0xf)]));
    words.extend(op(31, &[0x8000_0000, dst(6, 0, 0xf)]));
    words.extend(op(1, &[dst(6, 0, 0xf), src(1, first_reg)]));
    words.push(0x0000_ffff);
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

pub(super) fn shader_package_bytes() -> Vec<u8> {
    ShaderPackage {
        shader_version: 0x4363_cdf4,
        data: PackageData::V36(Package {
            buckets: vec![0; TABLE_SIZE],
            shaders: Vec::new(),
            params: Vec::new(),
            resources: Vec::new(),
            vertex: vec![Program {
                reserved: false,
                compiled: true,
                regcount: 1,
                crc: 0,
                code: minimal_vs30_tokens(0),
            }],
            pixel: Vec::new(),
            geometry: Vec::new(),
            tables: Vec::new(),
            inputs: Vec::new(),
        }),
    }
    .write(Layout::Pc)
    .expect("shader package writes")
}

pub(super) fn shader_package_client() -> SyntheticClient {
    SyntheticClient::pc(BuildNumber::new(BUILD)).archive(
        "usershader/test_pkg.arc",
        &[
            ArchiveEntry {
                path: "usershader\\test_pkg",
                class: "rShaderPackage",
                bytes: shader_package_bytes(),
            },
            ArchiveEntry {
                path: "usershader\\test_fx",
                class: "rShader2",
                bytes: effect_bytes(),
            },
        ],
    )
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

fn push_scheduler_prop(
    tracks: &mut Vec<Track>,
    offset: &mut u32,
    track_type: u8,
    name: &str,
    keys: Vec<(u32, Value)>,
) {
    let count_u16 = u16::try_from(keys.len()).expect("small key count");
    let count = u32::from(count_u16);
    let kf_off = ddon_client::core::RelOffset(Some(*offset));
    *offset += count * 4 + 4;
    let kv_off = ddon_client::core::RelOffset(Some(*offset));
    *offset += count * 16 + 16;
    let built_keys = keys
        .into_iter()
        .map(|(frame, value)| Key {
            frame: Some(frame),
            mode: Some(1),
            value,
        })
        .collect();
    tracks.push(Track {
        track_type,
        prop_type: track_type,
        key_num: Some(count_u16),
        parent_index: 1,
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

fn build_event_scheduler() -> Vec<u8> {
    let mut tracks = vec![
        Track {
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
            key_frame: ddon_client::core::RelOffset(None),
            key_value: ddon_client::core::RelOffset(None),
            keys: Vec::new(),
        },
        Track {
            track_type: 2,
            prop_type: 2,
            key_num: Some(0),
            parent_index: 0,
            name: Name::Meta(MetaText {
                at: None,
                text: Text::from("snd01"),
            }),
            prop_index: class_id("uSoundStream"),
            unit_group: 0,
            key_frame: ddon_client::core::RelOffset(None),
            key_value: ddon_client::core::RelOffset(None),
            keys: Vec::new(),
        },
    ];
    let mut offset = 0u32;
    let dti = type_id_of_class("rSoundStreamRequest").expect("dti");
    push_scheduler_prop(
        &mut tracks,
        &mut offset,
        13,
        "mpStream",
        vec![(
            0,
            Value::Resource(Some(SdlResource::new(
                None,
                dti,
                Text::from("sound\\stream\\st0007ev001"),
            ))),
        )],
    );
    push_scheduler_prop(
        &mut tracks,
        &mut offset,
        6,
        "mStreamId",
        vec![(0, Value::Int(1))],
    );
    Scheduler::V22(Schedule {
        crc: 0,
        frame_max: 30,
        floor_frame: false,
        reserved: 0,
        base_track: 0,
        meta_data: ddon_client::core::RelOffset(Some(offset)),
        tracks,
    })
    .write(Layout::Pc)
    .expect("scheduler writes")
}

pub(super) fn event_with_stage_client() -> SyntheticClient {
    let evp_bytes = EventParam::V18(Tbl2Body {
        head: (),
        records: vec![CEventParam {
            type_: 0,
            stage: 7,
            ev_no: 1,
            flag: 1,
            fname: Text::from("event\\st0007\\ev001\\st0007ev001"),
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
    let adpcm_dti = type_id_of_class("rSoundSourceMSADPCM").expect("dti");
    let stqr_bytes = SoundStreamRequest::V2(StreamRequest {
        streams: vec![StreamInfo {
            path: Some(Text::from("sound\\stream\\ev001_tone")),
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
    stage_client()
        .loose(EFFECT_FILE, effect_bytes())
        .archive(
            "etc/event_base.arc",
            &[ArchiveEntry {
                path: "base\\event\\event_list",
                class: "rEventParam",
                bytes: evp_bytes,
            }],
        )
        .archive(
            "event/st0007/st0007ev001.arc",
            &[
                ArchiveEntry {
                    path: "event\\st0007\\ev001\\st0007ev001",
                    class: "rScheduler",
                    bytes: build_event_scheduler(),
                },
                ArchiveEntry {
                    path: "sound\\stream\\st0007ev001",
                    class: "rSoundStreamRequest",
                    bytes: stqr_bytes,
                },
                ArchiveEntry {
                    path: "sound\\stream\\ev001_tone",
                    class: "rSoundSourceMSADPCM",
                    bytes: build_pcm_wave_bytes(),
                },
            ],
        )
}
