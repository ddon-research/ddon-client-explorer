//! `event resolve`: CLI command resolving an event's `.sdl` timelines, units, referenced
//! resources, transitive dependencies, JSON output, strict exit counts, and refusals.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::camera_list::{CameraList, Cameras};
use ddon_client::core::{RelOffset, Resource};
use ddon_client::deps::EFFECT_FILE;
use ddon_client::dti::{class_id, type_id_of_class};
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::material::{
    Material, MaterialInfo, Materials, State, StateBlock, StateKind, TextureData, TextureInfo,
    name_hash,
};
use ddon_client::model::ModelFile;
use ddon_client::scheduler::{
    Key, MetaText, Name, Resource as SdlResource, Schedule, Scheduler, Track, Value,
};
use ddon_client::stream_request::{SoundStreamRequest, StreamFormat, StreamInfo, StreamRequest};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::tbl2::{CEventParam, EventParam, Tbl2Body};
use ddon_client::{Layout, Text};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::model::{effect, element, extra, model};
use rstest::rstest;
use std::path::Path;

const OGG_VORBIS_DTI: u32 = 0x255d_51cd;
const MOVIE_ON_DISK_DTI: u32 = 0x31f6_93d6;
const UNKNOWN_UNIT_DTI: u32 = 0x7fff_0010;
const UNKNOWN_RES_DTI: u32 = 0x7fff_0020;

fn type_id(class: &str) -> u32 {
    type_id_of_class(class).expect("the class has a DTI id")
}

fn push_unit(
    tracks: &mut Vec<Track>,
    offset: &mut u32,
    name: &str,
    dti_id: u32,
    props: &[(&str, u32, &str)],
) {
    let parent = u32::try_from(tracks.len()).expect("small track count");
    tracks.push(Track {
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
    for &(prop, res_dti, path) in props {
        tracks.push(Track {
            track_type: 13,
            prop_type: 13,
            key_num: Some(1),
            parent_index: parent,
            name: Name::Meta(MetaText {
                at: None,
                text: Text::from(prop),
            }),
            prop_index: 0,
            unit_group: 0,
            key_frame: RelOffset(None),
            key_value: RelOffset(Some(*offset)),
            keys: vec![Key {
                frame: None,
                mode: None,
                value: Value::Resource(Some(SdlResource::new(None, res_dti, Text::from(path)))),
            }],
        });
        *offset += 4;
    }
}

fn build_scheduler() -> Vec<u8> {
    let mut tracks = Vec::new();
    let mut offset = 0u32;
    push_unit(
        &mut tracks,
        &mut offset,
        "cam01",
        class_id("uOfsMotionCamera"),
        &[(
            "mpCameraList",
            type_id("rCameraList"),
            "event\\st0120\\ev045\\cam",
        )],
    );
    push_unit(
        &mut tracks,
        &mut offset,
        "pl01",
        class_id("uDDOActorModelPl"),
        &[("mpModel", type_id("rModel"), "event\\st0120\\ev045\\pl")],
    );
    push_unit(
        &mut tracks,
        &mut offset,
        "telop01",
        class_id("uGUITelop"),
        &[(
            "MessageResource",
            type_id("rGUIMessage"),
            "ui\\00_message\\event\\st0120\\ev045",
        )],
    );
    push_unit(
        &mut tracks,
        &mut offset,
        "snd01",
        class_id("uSoundStream"),
        &[(
            "mpStream",
            type_id("rSoundStreamRequest"),
            "sound\\stream\\st0120ev045",
        )],
    );
    push_unit(
        &mut tracks,
        &mut offset,
        "mov01",
        class_id("uMovie"),
        &[("mpMovie", MOVIE_ON_DISK_DTI, "movie\\missing_intro")],
    );
    push_unit(
        &mut tracks,
        &mut offset,
        "mystery01",
        UNKNOWN_UNIT_DTI,
        &[(
            "mpMystery",
            UNKNOWN_RES_DTI,
            "event\\st0120\\ev045\\mystery",
        )],
    );
    Scheduler::V22(Schedule {
        crc: 0,
        frame_max: 60,
        floor_frame: false,
        reserved: 0,
        base_track: 0,
        meta_data: RelOffset(Some(offset)),
        tracks,
    })
    .write(Layout::Pc)
    .expect("scheduler writes")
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

fn build_stqr_bytes() -> Vec<u8> {
    SoundStreamRequest::V2(StreamRequest {
        streams: vec![StreamInfo {
            path: Some(Text::from("sound\\stream\\st0120ev045")),
            format: StreamFormat {
                stream_length: 0,
                sample_num: 0,
                channel_num: 2,
                sample_rate: 48_000,
                loop_start: 0,
                loop_end: 0,
                dti_id: OGG_VORBIS_DTI,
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
    .expect("stqr writes")
}

fn build_event_entries() -> Vec<ArchiveEntry<'static>> {
    let extra = extra(
        vec![element(
            "TexCoord",
            0,
            ddon_client::model::vertex::Format::F32,
            2,
            12,
        )],
        &[0; 8],
    );
    let model_bytes = ModelFile::V210(model(&extra, 0))
        .write(Layout::Pc)
        .expect("model writes");
    let cam_bytes = CameraList::V5(Cameras {
        camera_num: 0,
        cameras: Vec::new(),
    })
    .write(Layout::Pc)
    .expect("camera writes");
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
    vec![
        ArchiveEntry {
            path: "event\\st0120\\ev045\\st0120ev045",
            class: "rScheduler",
            bytes: build_scheduler(),
        },
        ArchiveEntry {
            path: "event\\st0120\\ev045\\cam",
            class: "rCameraList",
            bytes: cam_bytes,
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
            bytes: build_stqr_bytes(),
        },
    ]
}

fn install_client(root: &Path) -> std::path::PathBuf {
    let extra = extra(
        vec![element(
            "TexCoord",
            0,
            ddon_client::model::vertex::Format::F32,
            2,
            12,
        )],
        &[0; 8],
    );
    let mut eff = effect(&extra);
    if let Some(Some(obj)) = eff.objects.get_mut(2) {
        obj.kind = ddon_client::shader::CBUFFER;
    }
    let shader_bytes = ddon_client::shader::Shader::V33(eff)
        .write(Layout::Pc)
        .expect("shader writes");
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

    let client = SyntheticClient::pc(None)
        .archive("event/st0120/st0120ev045.arc", &build_event_entries())
        .archive(
            "base.arc",
            &[ArchiveEntry {
                path: "base\\event\\event_list",
                class: "rEventParam",
                bytes: evp_bytes,
            }],
        )
        .loose(EFFECT_FILE, shader_bytes)
        .loose("sound/stream/st0120ev045.sngw", b"OggS".to_vec());

    for file in client.install_files() {
        let path = root.join(&file.path);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(path, file.bytes).expect("write");
    }
    root.join("nativePC/rom")
}

fn run_resolve(flags: &[&str]) -> (Result<(), Failure>, String) {
    let root = tempfile::tempdir().expect("tempdir");
    let rom = install_client(root.path());
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::resolve(Some(rom.into_os_string()), Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut args = vec!["ddon-client-explorer", "event", "resolve"];
    args.extend_from_slice(flags);
    let mut out = Vec::new();
    let result = run(args, &context, &mut out);
    (result, String::from_utf8(out).expect("utf8"))
}

#[test]
fn event_resolve_text_prints_units_resources_transitive_and_completeness() {
    let (result, out) = run_resolve(&["st0120ev045"]);
    assert!(result.is_ok(), "{result:?}: {out}");
    let lines: Vec<&str> = out.lines().collect();
    assert!(
        lines.contains(&"event\tst0120ev045\tevent/st0120/st0120ev045.arc\t1"),
        "{out}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("record\t0\tTYPE_CUTIN\tFLAG_LIGHT1\t")),
        "{out}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("unit\t") && l.contains("uOfsMotionCamera\tcamera")),
        "{out}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("transitive\t") && l.contains("sound/stream/st0120ev045.sngw")),
        "{out}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("missing\tmovie/missing_intro.wmv\tmovie\tnon_exported\t")),
        "{out}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("non-exported\taudio\t")),
        "{out}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("unrecognized-unit\t") && l.contains("0x7fff0010")),
        "{out}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("unrecognized-resource\t") && l.contains("0x7fff0020")),
        "{out}"
    );
    assert!(
        lines
            .last()
            .is_some_and(|l| l.starts_with("completeness\t")),
        "{out}"
    );
}

#[test]
fn event_resolve_json_serializes_structured_resolution() {
    let (result, out) = run_resolve(&[
        "st0120ev045",
        "--timeline",
        "event/st0120/ev045/st0120ev045.sdl",
        "--json",
    ]);
    assert!(result.is_ok(), "{result:?}: {out}");
    let parsed: serde_json::Value = serde_json::from_str(&out).expect("valid JSON");
    assert_eq!(parsed["event"], "st0120ev045");
    assert_eq!(parsed["timelines"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        parsed["timelines"][0]["units"].as_array().map(Vec::len),
        Some(6)
    );
    assert_eq!(parsed["completeness"]["counts"]["missing"], 2);
}

#[rstest]
#[case::lenient(&["st0120ev045"], None)]
#[case::strict(&["st0120ev045", "--strict"], Some(2))]
#[case::strict_applied(&["st0120ev045", "--strict-applied"], Some(2))]
fn strict_counts_missing_findings(#[case] flags: &[&str], #[case] expected: Option<usize>) {
    let actual = match run_resolve(flags).0 {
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
fn invalid_inputs_are_refused(#[case] flags: &[&str], #[case] why: &str) {
    let (result, out) = run_resolve(flags);
    assert!(
        matches!(&result, Err(Failure::Refused(msg)) if msg.contains(why)),
        "{result:?}"
    );
    assert_eq!(out, "");
}

#[test]
fn missing_client_folder_is_refused() {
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
        ["ddon-client-explorer", "event", "resolve", "st0120ev045"],
        &context,
        &mut out,
    );
    assert!(matches!(result, Err(Failure::Refused(_))), "{result:?}");
}
