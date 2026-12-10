//! Synthetic event archive and client source builders for event dependency resolution tests.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::camera_list::{CameraList, Cameras};
use ddon_client::character_edit::{CharacterEdit, EditParam, EditValues};
use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::{RelOffset, Resource, Word};
use ddon_client::deps::EFFECT_FILE;
use ddon_client::dti::{class_id, type_id_of_class};
use ddon_client::effect_list::EffectList;
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::index::{ClientBuild, SourceName};
use ddon_client::material::{
    Material, MaterialInfo, Materials, State, StateBlock, StateKind, TextureData, TextureInfo,
    name_hash,
};
use ddon_client::model::ModelFile;
use ddon_client::model::vertex::Format;
use ddon_client::npc_edit::{NpcEdit, NpcEditData};
use ddon_client::scheduler::{
    Key, MetaText, Name, Resource as SdlResource, Schedule, Scheduler, Track, Value,
};
use ddon_client::shader::{CBUFFER, Shader};
use ddon_client::sound_request::{Request, RequestElement, SoundRequest};
use ddon_client::source::MemorySource;
use ddon_client::stream_request::{SoundStreamRequest, StreamFormat, StreamInfo, StreamRequest};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::tbl2::{CEventParam, EventParam, Tbl2Body};
use ddon_client::vibration::{Vibration, Vibrations};
use ddon_client::{Layout, Platform, Text};
use ddon_client_test::fixture::model::{effect, element, extra, model};

const MOVIE_ON_DISK_DTI: u32 = 0x31f6_93d6;
const OGG_VORBIS_DTI: u32 = 0x255d_51cd;
pub(crate) const UNKNOWN_UNIT_DTI: u32 = 0x7fff_0001;
pub(crate) const UNKNOWN_RESOURCE_DTI: u32 = 0x7fff_0002;

fn type_id(class: &str) -> u32 {
    type_id_of_class(class).expect("the class has a DTI id")
}

struct UnitSpec<'a> {
    name: &'a str,
    dti_id: u32,
    props: &'a [(&'a str, u32, &'a str)],
}

fn build_scheduler(units: &[UnitSpec<'_>]) -> Vec<u8> {
    let mut tracks = Vec::new();
    let mut value_offset = 0u32;
    for unit in units {
        let unit_index = u32::try_from(tracks.len()).expect("small track count");
        tracks.push(Track {
            track_type: 2,
            prop_type: 2,
            key_num: Some(0),
            parent_index: 0,
            name: Name::Meta(MetaText {
                at: None,
                text: Text::from(unit.name),
            }),
            prop_index: unit.dti_id,
            unit_group: 0,
            key_frame: RelOffset(None),
            key_value: RelOffset(None),
            keys: Vec::new(),
        });
        for &(prop, res_dti, path) in unit.props {
            tracks.push(Track {
                track_type: 13,
                prop_type: 13,
                key_num: Some(1),
                parent_index: unit_index,
                name: Name::Meta(MetaText {
                    at: None,
                    text: Text::from(prop),
                }),
                prop_index: 0,
                unit_group: 0,
                key_frame: RelOffset(None),
                key_value: RelOffset(Some(value_offset)),
                keys: vec![Key {
                    frame: None,
                    mode: None,
                    value: Value::Resource(Some(SdlResource::new(None, res_dti, Text::from(path)))),
                }],
            });
            value_offset += 4;
        }
    }
    Scheduler::V22(Schedule {
        crc: 0,
        frame_max: 120,
        floor_frame: false,
        reserved: 0,
        base_track: 0,
        meta_data: RelOffset(Some(value_offset)),
        tracks,
    })
    .write(Layout::Pc)
    .expect("scheduler writes")
}

fn build_archive(entries: &[(&str, u32, Vec<u8>)]) -> Vec<u8> {
    let mut archive = ResourceArchive::new(Ciphering::Plain);
    for (path, tid, bytes) in entries {
        archive.entries.push(
            Entry::new(
                EntryName {
                    path,
                    type_id: *tid,
                    quality: 2,
                },
                bytes,
            )
            .expect("entry compresses"),
        );
    }
    archive.relayout().expect("relayout");
    Archive::Resources(archive)
        .write(&Cipher::pc().expect("cipher"))
        .expect("archive writes")
}

fn minimal_model_and_effect() -> (Vec<u8>, Vec<u8>) {
    let extra = extra(vec![element("TexCoord", 0, Format::F32, 2, 12)], &[0; 8]);
    let model = ModelFile::V210(model(&extra, 0))
        .write(Layout::Pc)
        .expect("model writes");
    let mut eff = effect(&extra);
    if let Some(Some(obj)) = eff.objects.get_mut(2) {
        obj.kind = CBUFFER;
    }
    let shader = Shader::V33(eff).write(Layout::Pc).expect("effect writes");
    (model, shader)
}

fn minimal_material(textures: &[(u32, &str)]) -> Vec<u8> {
    Material::V34(Materials {
        shader_version: 0,
        textures: textures
            .iter()
            .map(|&(dti, path)| TextureInfo {
                dti,
                data: TextureData::Path {
                    path: Text::from(path),
                },
            })
            .collect(),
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

fn minimal_stream_request(stream_path: &str) -> Vec<u8> {
    SoundStreamRequest::V2(StreamRequest {
        streams: vec![StreamInfo {
            path: Some(Text::from(stream_path)),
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

fn minimal_sound_request(bank_path: &str) -> Vec<u8> {
    let element = RequestElement {
        req_no: 0,
        key: 0,
        velocity: 0,
        category: 0,
        command: 0,
        global: 0,
        pad_01: 0,
        id_1: 0,
        id_2: 0,
        id_3: 0,
        priority: 0,
        prio_mode: 0,
        pad_02: 0,
        limit: 0,
        link: -1,
        program_no: 0,
        pan: 0,
        pad_04: 0,
        vol: 1.0,
        effect_send: 0.0,
        pitch_shift: 0,
        delay_timer: 0,
        booking_timer: 0,
        volume_curve_id: -1,
        effect_curve_id: -1,
        directional_curve_id: -1,
        free_area00_07: 0,
        free_area08: 0,
        free_area09: 0,
        free_area10: 0,
        free_area11: 0,
        free_area12: 0,
        free_area13: 0,
        free_area14: 0,
        free_area15: 0,
        bank_file_name_table_index: 0,
        bank: Word(0),
        package: Word(0),
        lfe_send: 0.0,
        lfe_curve_id: -1,
        center_volume: 0,
        eq_no: -1,
        eq_effect_no: -1,
        effect_no: -1,
        pad_03: 0,
        interior_distance: 0.0,
        doppler_scaler: 0.0,
        speaker_set_index: -1,
        speaker_set: Word(0),
    };
    SoundRequest::V3(Request {
        padding: 0,
        elements: vec![element],
        bank_paths: vec![Text::from(bank_path)],
        speaker_sets: Vec::new(),
        speakers: Vec::new(),
    })
    .write(Layout::Pc)
    .expect("srqr writes")
}

fn minimal_sound_bank(wave_path: &str) -> Vec<u8> {
    let mut file = b"SBKR".to_vec();
    for word in [4u32, 0, 1, 0] {
        file.extend(word.to_le_bytes());
    }
    file.extend(wave_path.as_bytes());
    file.push(0);
    let mut element = type_id("rSoundSourceMSADPCM").to_le_bytes().to_vec();
    element.resize(0x50, 0);
    file.extend(element);
    file
}

fn minimal_efl(tex_path: &str, srqr_path: &str) -> Vec<u8> {
    let mut params = vec![0u8; 0x350];
    let put_u32 = |buf: &mut [u8], at: usize, val: u32| {
        buf[at..at + 4].copy_from_slice(&val.to_le_bytes());
    };
    let put_path = |buf: &mut [u8], at: usize, path: &str| {
        buf[at..at + path.len()].copy_from_slice(path.as_bytes());
    };
    put_u32(&mut params, 0x00, 0x10 << 8);
    put_u32(&mut params, 0x04, 0x110 << 8);
    put_u32(&mut params, 0x08, 1);
    put_u32(&mut params, 0x10 + 0xbc, 0xc0);
    put_path(&mut params, 0xd0, srqr_path);
    put_path(&mut params, 0x110 + 0x70, tex_path);

    let mut header = vec![0u8; 0x30];
    put_u32(&mut header, 0x00, 0x004c_4645);
    put_u32(&mut header, 0x04, 0x2012_0306);
    put_u32(
        &mut header,
        0x08,
        u32::try_from(params.len()).expect("size fits"),
    );
    put_u32(&mut header, 0x0c, 30.0f32.to_bits());
    put_u32(&mut header, 0x10, 1);
    header.extend_from_slice(&params);
    header
}

fn minimal_event_list(stage: u16, number: u16) -> Vec<u8> {
    let fname = format!("event\\st{stage:04}\\ev{number:03}\\st{stage:04}ev{number:03}");
    EventParam::V18(Tbl2Body {
        head: (),
        records: vec![CEventParam {
            type_: 0,
            stage,
            ev_no: number,
            flag: 1,
            fname: Text::from(fname.as_str()),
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
    .expect("event_list writes")
}

fn event_scheduler_bytes() -> Vec<u8> {
    build_scheduler(&[
        UnitSpec {
            name: "cam01",
            dti_id: class_id("uOfsMotionCamera"),
            props: &[(
                "mpCameraList",
                type_id("rCameraList"),
                "event\\st0120\\ev045\\cam",
            )],
        },
        UnitSpec {
            name: "pl01",
            dti_id: class_id("uDDOActorModelPl"),
            props: &[
                ("mpModel", type_id("rModel"), "event\\st0120\\ev045\\pl"),
                (
                    "mpMotionList",
                    type_id("rMotionList"),
                    "event\\st0120\\ev045\\pl",
                ),
                (
                    "mpEditData",
                    type_id("rCharacterEdit"),
                    "event\\st0120\\ev045\\pl",
                ),
                ("mpNpcEditData", type_id("rNpcEditData"), "npc\\n0001_00"),
            ],
        },
        UnitSpec {
            name: "telop01",
            dti_id: class_id("uGUITelop"),
            props: &[(
                "MessageResource",
                type_id("rGUIMessage"),
                "ui\\00_message\\event\\st0120\\ev045",
            )],
        },
        UnitSpec {
            name: "snd01",
            dti_id: class_id("uSoundStream"),
            props: &[(
                "mpStream",
                type_id("rSoundStreamRequest"),
                "sound\\stream\\st0120ev045",
            )],
        },
        UnitSpec {
            name: "efx01",
            dti_id: class_id("uEffectExt"),
            props: &[(
                "mpEffectList",
                type_id(EffectList::CLASS),
                "event\\st0120\\ev045\\efx01",
            )],
        },
        UnitSpec {
            name: "mov01",
            dti_id: class_id("uMovie"),
            props: &[("mpMovie", MOVIE_ON_DISK_DTI, "movie\\st0120ev045")],
        },
        UnitSpec {
            name: "vib01",
            dti_id: class_id("sVibrationExt"),
            props: &[(
                "mpVibration",
                type_id("rVibration"),
                "event\\st0120\\ev045\\vib01",
            )],
        },
        UnitSpec {
            name: "missing01",
            dti_id: class_id("uDDOActorModelEm"),
            props: &[("mpModel", type_id("rModel"), "em\\missing_em")],
        },
        UnitSpec {
            name: "mystery01",
            dti_id: UNKNOWN_UNIT_DTI,
            props: &[(
                "mpUnknown",
                UNKNOWN_RESOURCE_DTI,
                "event\\st0120\\ev045\\unknown",
            )],
        },
    ])
}

fn minimal_edit_bytes() -> Vec<u8> {
    CharacterEdit::V23(EditParam {
        version: 5,
        unit_type: 0,
        flag: 0,
        body_type: 1,
        hair: 0,
        beard: 0,
        makeup: 0,
        scar: 0,
        voice: 0,
        voice_pitch: 0,
        race: 0,
        personality: 0,
        speech_freq: 0,
        eye_preset_no: 0,
        nose_preset_no: 0,
        mouth_preset_no: 0,
        eyebrow_tex_no: 0,
        color_skin: 0,
        color_hair: 0,
        color_beard: 0,
        color_eyebrow: 0,
        color_r_eye: 0,
        color_l_eye: 0,
        color_makeup: 0,
        values: EditValues::default(),
    })
    .write(Layout::Pc)
    .expect("edt writes")
}

fn event_archive_bytes(model_bytes: Vec<u8>) -> Vec<u8> {
    let material_bytes = minimal_material(&[
        (type_id("rTexture"), "event\\st0120\\ev045\\tex\\pl_BM"),
        (type_id("rRenderTargetTexture"), "scr\\sky\\rt_CM"),
    ]);
    let camera_bytes = CameraList::V5(Cameras {
        camera_num: 0,
        cameras: Vec::new(),
    })
    .write(Layout::Pc)
    .expect("lcm writes");
    let gmd_bytes = GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("ev045"),
        hash_table: None,
        indices: Vec::new(),
        messages: vec![Text::from("Hello")],
    })
    .write(Layout::Pc)
    .expect("gmd writes");
    let vib_bytes = Vibration::V20110824(Vibrations::default())
        .write(Layout::Pc)
        .expect("vib writes");
    let efl_bytes = minimal_efl("effect\\tex\\fx01_BM", "sound\\se\\ev\\ev045");
    build_archive(&[
        (
            "event\\st0120\\ev045\\st0120ev045",
            type_id(Scheduler::CLASS),
            event_scheduler_bytes(),
        ),
        (
            "event\\st0120\\ev045\\cam",
            type_id("rCameraList"),
            camera_bytes,
        ),
        ("event\\st0120\\ev045\\pl", type_id("rModel"), model_bytes),
        (
            "event\\st0120\\ev045\\pl",
            type_id("rMaterial"),
            material_bytes,
        ),
        (
            "event\\st0120\\ev045\\tex\\pl_BM",
            type_id("rTexture"),
            b"DDS".to_vec(),
        ),
        (
            "scr\\sky\\rt_CM",
            type_id("rRenderTargetTexture"),
            b"RT".to_vec(),
        ),
        (
            "event\\st0120\\ev045\\pl",
            type_id("rMotionList"),
            b"LMT".to_vec(),
        ),
        (
            "event\\st0120\\ev045\\pl",
            type_id("rCharacterEdit"),
            minimal_edit_bytes(),
        ),
        (
            "ui\\00_message\\event\\st0120\\ev045",
            type_id("rGUIMessage"),
            gmd_bytes,
        ),
        (
            "sound\\stream\\st0120ev045",
            type_id("rSoundStreamRequest"),
            minimal_stream_request("sound\\stream\\st0120ev045"),
        ),
        (
            "event\\st0120\\ev045\\efx01",
            type_id(EffectList::CLASS),
            efl_bytes,
        ),
        (
            "event\\st0120\\ev045\\vib01",
            type_id("rVibration"),
            vib_bytes,
        ),
    ])
}

fn shared_archive_bytes() -> Vec<u8> {
    let ned_bytes = NpcEditData::V3(NpcEdit {
        equip: List(vec![0; 16]),
        item: 0,
    })
    .write(Layout::Pc)
    .expect("ned writes");
    build_archive(&[
        ("npc\\n0001_00", type_id("rNpcEditData"), ned_bytes),
        (
            "effect\\tex\\fx01_BM",
            type_id("rTexture"),
            b"FX_TEX".to_vec(),
        ),
        (
            "sound\\se\\ev\\ev045",
            type_id("rSoundRequest"),
            minimal_sound_request("sound\\se\\ev\\ev045"),
        ),
        (
            "sound\\se\\ev\\ev045",
            type_id("rSoundBank"),
            minimal_sound_bank("sound\\se\\ev\\wave\\hit"),
        ),
        (
            "sound\\se\\ev\\wave\\hit",
            type_id("rSoundSourceMSADPCM"),
            b"RIFF".to_vec(),
        ),
        (
            "event\\st0120\\ev045\\tex\\pl_BM",
            type_id("rTexture"),
            b"OTHER".to_vec(),
        ),
    ])
}

pub(crate) fn fixture_source() -> (MemorySource, Cipher) {
    let build = ClientBuild {
        platform: Platform::Pc,
        number: None,
    };
    let cipher = Cipher::pc().expect("cipher");
    let (model_bytes, shader_bytes) = minimal_model_and_effect();
    let base_arc = build_archive(&[(
        "base\\event\\event_list",
        type_id("rEventParam"),
        minimal_event_list(120, 45),
    )]);
    let source = MemorySource::new(
        build,
        [
            (
                SourceName::Archive("event/st0120/st0120ev045.arc".to_owned()),
                event_archive_bytes(model_bytes),
            ),
            (
                SourceName::Archive("npc/n0001.arc".to_owned()),
                shared_archive_bytes(),
            ),
            (SourceName::Archive("base.arc".to_owned()), base_arc),
            (SourceName::Loose(EFFECT_FILE.to_owned()), shader_bytes),
            (
                SourceName::Loose("sound/stream/st0120ev045.sngw".to_owned()),
                b"OggS".to_vec(),
            ),
            (
                SourceName::Loose("movie/st0120ev045.wmv".to_owned()),
                b"WMV".to_vec(),
            ),
        ],
    );
    (source, cipher)
}
