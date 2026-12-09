//! Dependency extraction and resolution for text/message tables, audio chains, and effect
//! chains, including case-insensitive path conventions, loose native roots, and cyclic effect
//! graphs.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::{Resource, Rest, Word};
use ddon_client::deps::{
    Edge, Named, Need, Reading, Reference, ResourceKey, names_references, references,
};
use ddon_client::dti::type_id_of_class;
use ddon_client::effect_2d::Effect2D;
use ddon_client::effect_anim::EffectAnim;
use ddon_client::effect_list::EffectList;
use ddon_client::effect_provider::{EffectElement, EffectIndex, EffectProvider, Info as EpvInfo};
use ddon_client::effect_strip::EffectStrip;
use ddon_client::framed::{
    RTutorialDialogMessageCDialogPage, TutorialDialogMessage, TutorialDialogMessageV2,
};
use ddon_client::grass_wind::GrassWind;
use ddon_client::gui_message::GuiMessage;
use ddon_client::index::{ArchiveIndex, ByteSource, ClientBuild, SourceName};
use ddon_client::model::ModelFile;
use ddon_client::msg_set::{Groups, MsgData, MsgGroup, MsgSet, Slot};
use ddon_client::quest_text::{QuestText, TextData, Texts};
use ddon_client::resolve::{ClientArchives, Origin, Resolver, Status};
use ddon_client::sound_bank::SoundBank;
use ddon_client::sound_request::{Request, RequestElement, SoundRequest};
use ddon_client::source::MemorySource;
use ddon_client::stream_request::{SoundStreamRequest, StreamFormat, StreamInfo, StreamRequest};
use ddon_client::tbl2::types::{Array, Bool, Bool32, F32, List, Words};
use ddon_client::tbl2::{AreaMasterSpotData, CAreaMasterSpotData, Tbl2Body};
use ddon_client::texture::Texture;
use ddon_client::vibration::Vibration;
use ddon_client::wave::Wave;
use ddon_client::{Layout, Platform, Text};
use rstest::rstest;

/// `rSoundSourceOggVorbis`'s DTI id in `StreamInfo::mDTIID`.
const OGG_VORBIS_DTI: u32 = 0x255d_51cd;

fn type_id(class: &str) -> u32 {
    type_id_of_class(class).expect("the class has a DTI id")
}

fn path_ref(edge: Edge, class: &str, path: &str) -> Reference {
    Reference {
        edge,
        key: ResourceKey::Path {
            type_id: type_id(class),
            path: path.to_owned(),
        },
        need: Need::Required,
    }
}

fn reading() -> Reading<'static> {
    Reading {
        layout: Layout::Pc,
        effect: None,
        objects: None,
    }
}

fn quest_text_bytes() -> Vec<u8> {
    QuestText::V2(Texts {
        texts: vec![TextData {
            kind: 1,
            msg_gmd_idx: 0,
        }],
    })
    .write(Layout::Pc)
    .expect("qtd writes")
}

fn msg_set_bytes() -> Vec<u8> {
    MsgSet::V3(Groups {
        groups: vec![Slot(Some(MsgGroup {
            group_serial: 1,
            npc_id: 1,
            group_name_serial: 0,
            group_type: 0,
            name_disp_off: Bool(false),
            messages: vec![Slot(Some(MsgData {
                msg_serial: 0,
                gmd_index: 0,
                msg_type: 0,
                jump_group_serial: 0,
                disp_type: 0,
                disp_time: 0,
                set_motion: 0,
                voice_req_no: -1,
                talk_face_type: 0,
            }))],
        }))],
    })
    .write(Layout::Pc)
    .expect("mss writes")
}

fn tutorial_dialog_bytes() -> Vec<u8> {
    TutorialDialogMessage::V2(Box::new(TutorialDialogMessageV2 {
        title_gmd_idx: 5,
        category_gmd_idx: 0,
        page_info: List(vec![RTutorialDialogMessageCDialogPage {
            text_gmd_idx: 0,
            image_id: 0,
        }]),
    }))
    .write(Layout::Pc)
    .expect("tdm writes")
}

fn area_spot_bytes() -> Vec<u8> {
    AreaMasterSpotData::V7(Tbl2Body {
        head: (),
        records: vec![CAreaMasterSpotData {
            spot_id: 1,
            category_no: 0,
            message_id: 0,
            stage_no_map: 0,
            pos_x: F32(0.0),
            pos_y: F32(0.0),
            pos_z: F32(0.0),
            image_id: 0,
            recommend_level: 1,
            key_type: 0,
            mask_type: 0,
            pos_hide: Bool(false),
        }],
    })
    .write(Layout::Pc)
    .expect("ams writes")
}

fn sound_request_bytes(banks: &[&str]) -> Vec<u8> {
    let elements = banks
        .iter()
        .enumerate()
        .map(|(index, _)| RequestElement {
            req_no: u16::try_from(index).expect("small index"),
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
            bank_file_name_table_index: i32::try_from(index).expect("small index"),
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
        })
        .collect();
    SoundRequest::V3(Request {
        padding: 0,
        elements,
        bank_paths: banks.iter().copied().map(Text::from).collect(),
        speaker_sets: Vec::new(),
        speakers: Vec::new(),
    })
    .write(Layout::Pc)
    .expect("srqr writes")
}

fn sound_bank_bytes(waves: &[(&str, u32)]) -> Vec<u8> {
    let mut file = b"SBKR".to_vec();
    for word in [4u32, 0, u32::try_from(waves.len()).expect("a few"), 0] {
        file.extend(word.to_le_bytes());
    }
    for &(path, dti_id) in waves {
        file.extend(path.as_bytes());
        file.push(0);
        let mut element = dti_id.to_le_bytes().to_vec();
        element.resize(0x50, 0);
        file.extend(element);
    }
    file
}

fn stream_request_bytes(streams: &[(Option<&str>, u32)]) -> Vec<u8> {
    SoundStreamRequest::V2(StreamRequest {
        streams: streams
            .iter()
            .map(|&(path, dti_id)| StreamInfo {
                path: path.map(Text::from),
                format: StreamFormat {
                    stream_length: 0,
                    sample_num: 0,
                    channel_num: 2,
                    sample_rate: 48_000,
                    loop_start: 0,
                    loop_end: 0,
                    dti_id,
                    format: 0,
                },
            })
            .collect(),
        elements: Vec::new(),
        speaker_sets: Vec::new(),
        speakers: Vec::new(),
        curves: Vec::new(),
        curve_elements: Vec::new(),
    })
    .write(Layout::Pc)
    .expect("stqr writes")
}

fn effect_provider_bytes(efls: &[&str], e2d: &str) -> Vec<u8> {
    let mut lists = std::array::from_fn(|_| Text::from(""));
    for (slot, &path) in efls.iter().enumerate().take(8) {
        lists[slot] = Text::from(path);
    }
    let element = EffectElement {
        effect_release_ver: 0,
        effect_lists: Array(lists),
        effect_2d: Text::from(e2d),
        resource_type: 0,
        effect_type: 0,
        set_type: 0,
        end_type: 0,
        group_flag: 0,
        material_flag: 0,
        position: Array([F32(0.0); 3]),
        cam_ofs: Array([F32(0.0); 3]),
        direction: Array([F32(0.0); 3]),
        direction_amp: Array([F32(0.0); 3]),
        axis_type: 0,
        order: 0,
        parent_no: 0,
        joint_no: 0,
        pos_type: 0,
        rot_type: 0,
        default_color: 0,
        default_color_rate: F32(0.0),
        default_color_mode: 0,
        alpha_scale: F32(1.0),
        light_priority: 0,
        scale: F32(1.0),
        scale_amp: F32(0.0),
        delta_time_coef: F32(1.0),
        incidence_angle_enable: Bool32(false),
        land_set_enable: Bool32(false),
        land_dir_enable: Bool32(false),
        om_material_enable: Bool32(false),
        zone_correct_type: 0,
        loop_frame: 0,
        e2d_type: 0,
        land_length: F32(0.0),
        custom_flag: 0,
        parent_relation_flag: 0,
        adhesion_divide_max: 0,
        weather_on_bit: Words(vec![0]),
        zone_on_bit: 0,
        quake_type: 0,
        create_cost: 0,
        finish_fade_out_frame: F32(0.0),
    };
    EffectProvider::V20(EpvInfo {
        effect_indices: List(vec![EffectIndex {
            elements: List(vec![element]),
        }]),
        mot_syncs: List(Vec::new()),
        events: List(Vec::new()),
    })
    .write(Layout::Pc)
    .expect("epv writes")
}

fn put_u32(buf: &mut [u8], at: usize, value: u32) {
    buf[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn put_path64(buf: &mut [u8], at: usize, path: &str) {
    buf[at..at + path.len()].copy_from_slice(path.as_bytes());
}

fn typed(code: u32, offset: u32) -> u32 {
    code | (offset << 8)
}

/// Builds a valid `rEffectList` file header around `params` with `list_num` units and optional
/// `unit_param_offset` head.
fn efl_file(list_num: u16, unit_param_offset: u32, params: &[u8]) -> Vec<u8> {
    let mut header = vec![0u8; 0x30];
    put_u32(&mut header, 0x00, 0x004c_4645);
    put_u32(&mut header, 0x04, 0x2012_0306);
    put_u32(
        &mut header,
        0x08,
        u32::try_from(params.len()).expect("size"),
    );
    put_u32(&mut header, 0x0c, 30.0f32.to_bits());
    put_u32(&mut header, 0x10, u32::from(list_num));
    put_u32(&mut header, 0x2c, unit_param_offset);
    header.extend_from_slice(params);
    header
}

/// Builds an `rEffectList` holding a generator (with strip, vibration, and sound request path
/// offsets), a billboard particle (with texture and anim paths), a model particle, a force
/// particle (grass wind), a move path strip, and a unit referencing a sub-effect.
fn rich_efl_bytes(sub_effect: &str) -> Vec<u8> {
    // 3 units: 3 * 0x10 = 0x30 bytes index.
    // 0x030: Generator (0xc0) -> end 0x0f0
    // 0x0f0: Path strip (0x40) -> end 0x130
    // 0x130: Path vibration (0x40) -> end 0x170
    // 0x170: Path sound request (0x40) -> end 0x1b0
    // 0x1b0: ParticleBillboard (0x1a0) -> end 0x350
    // 0x350: ParticleModel (0x140) -> end 0x490
    // 0x490: ParticleForce (0x110) -> end 0x5a0
    // 0x5a0: MovePathStrip (0xd0) -> end 0x670
    // 0x670: Unit (0x10) -> end 0x680
    // 0x680: SubEffect (0x50) -> end 0x6d0
    let mut params = vec![0u8; 0x6d0];
    // Unit 0: Generator 0x030, ParticleBillboard (type 0) 0x1b0, generator_type 1, MovePathStrip (type 3) 0x5a0.
    put_u32(&mut params, 0x00, typed(0, 0x030));
    put_u32(&mut params, 0x04, typed(0, 0x1b0));
    put_u32(&mut params, 0x08, 1);
    put_u32(&mut params, 0x0c, typed(3, 0x5a0));
    // Unit 1: ParticleModel (type 5) 0x350.
    put_u32(&mut params, 0x14, typed(5, 0x350));
    // Unit 2: ParticleForce (type 24) 0x490.
    put_u32(&mut params, 0x24, typed(24, 0x490));
    // Generator offsets relative to 0x030.
    put_u32(&mut params, 0x030 + 0xb8, 0x0c0 | (0x100 << 16));
    put_u32(&mut params, 0x030 + 0xbc, 0x140);
    put_path64(&mut params, 0x0f0, "effect\\efs\\s01");
    put_path64(&mut params, 0x130, "effect\\vib\\v01");
    put_path64(&mut params, 0x170, "sound\\se\\fx\\fx01");
    // ParticleBillboard (ParticlePrimCommon starts at +0x00, texture_path at +0x70, anim_path at +0x130).
    put_path64(&mut params, 0x1b0 + 0x70, "effect\\tex\\t01_BM");
    put_path64(&mut params, 0x1b0 + 0xb0, "effect\\tex\\t02_NM");
    put_path64(&mut params, 0x1b0 + 0x130, "effect\\tex\\t01");
    // ParticleModel (model_path at +0x50).
    put_path64(&mut params, 0x350 + 0x50, "effect\\mod\\m01");
    // ParticleForce (force_path at +0x40).
    put_path64(&mut params, 0x490 + 0x40, "effect\\grw\\w01");
    // MovePathStrip (path_strip_path at +0x80).
    put_path64(&mut params, 0x5a0 + 0x80, "effect\\efs\\s02");
    // Unit at 0x670: SerialEffectParamOffset (+0x08 high 16 bits) -> +0x10 = 0x680.
    put_u32(&mut params, 0x670 + 0x08, 0x10 << 16);
    put_path64(&mut params, 0x680, sub_effect);
    efl_file(3, 0x670, &params)
}

/// Builds a minimal `rEffectList` referencing only `sub_effect` via `Unit::SerialEffectParamOffset`.
fn sub_efl_bytes(sub_effect: &str) -> Vec<u8> {
    // 0 units -> records start at 0x00, but header offsets must be non-zero, so include 1 empty index (0x10).
    // 0x10: Unit (0x10), 0x20: SubEffect (0x50) -> total 0x70.
    let mut params = vec![0u8; 0x70];
    put_u32(&mut params, 0x10 + 0x08, 0x10 << 16);
    put_path64(&mut params, 0x20, sub_effect);
    efl_file(1, 0x10, &params)
}

#[rstest]
#[case::quest_text(QuestText::CLASS, true)]
#[case::msg_set(MsgSet::CLASS, true)]
#[case::tutorial_dialog(TutorialDialogMessage::CLASS, true)]
#[case::area_master_spot(AreaMasterSpotData::CLASS, true)]
#[case::sound_request(SoundRequest::CLASS, true)]
#[case::sound_bank(SoundBank::CLASS, true)]
#[case::stream_request(SoundStreamRequest::CLASS, true)]
#[case::effect_provider(EffectProvider::CLASS, true)]
#[case::effect_list(EffectList::CLASS, true)]
#[case::gui_message(GuiMessage::CLASS, false)]
#[case::wave(Wave::CLASS, false)]
fn expanded_classes_are_reported_by_names_references(#[case] class: &str, #[case] expected: bool) {
    assert_eq!(names_references(type_id(class)), expected);
}

#[rstest]
#[case::msg_set_archive_path(
    MsgSet::CLASS,
    "ui\\00_message\\npc\\base\\n0001",
    msg_set_bytes(),
    vec![path_ref(Edge::MessageFile, GuiMessage::CLASS, "ui\\00_message\\npc\\base\\n0001")]
)]
#[case::msg_set_uppercase_suffix(
    MsgSet::CLASS,
    "npc/n0001/ui/00_message/npc/base/n0001.MSS",
    msg_set_bytes(),
    vec![path_ref(Edge::MessageFile, GuiMessage::CLASS, "npc\\n0001\\ui\\00_message\\npc\\base\\n0001")]
)]
#[case::quest_text_archive_path(
    QuestText::CLASS,
    "ui\\00_param\\quest_text\\q00000012_00",
    quest_text_bytes(),
    vec![path_ref(Edge::MessageFile, GuiMessage::CLASS, "ui\\00_message\\quest_info\\q00000012_00")]
)]
#[case::quest_text_mixed_case_full_path(
    QuestText::CLASS,
    "quest/q00000012/UI/00_Param/Quest_Text/q00000012_00.QTD",
    quest_text_bytes(),
    vec![path_ref(Edge::MessageFile, GuiMessage::CLASS, "quest\\q00000012\\ui\\00_message\\quest_info\\q00000012_00")]
)]
#[case::quest_text_unrelated_path(
    QuestText::CLASS,
    "other\\file",
    quest_text_bytes(),
    vec![]
)]
#[case::tutorial_dialog_archive_path(
    TutorialDialogMessage::CLASS,
    "ui\\00_param\\tutorial_guide\\tutorial_guide_97",
    tutorial_dialog_bytes(),
    vec![
        path_ref(Edge::MessageFile, GuiMessage::CLASS, "ui\\00_message\\tutorial_guide\\steps\\tutorial_guide_step97"),
        path_ref(Edge::TutorialGuide, GuiMessage::CLASS, "ui\\00_message\\tutorial_guide\\tutorial_guide"),
    ]
)]
#[case::tutorial_dialog_mixed_case(
    TutorialDialogMessage::CLASS,
    "tguide/tutorial_guide_97/UI/00_PARAM/TUTORIAL_GUIDE/TUTORIAL_GUIDE_97.TDM",
    tutorial_dialog_bytes(),
    vec![
        path_ref(Edge::MessageFile, GuiMessage::CLASS, "tguide\\tutorial_guide_97\\ui\\00_message\\tutorial_guide\\steps\\tutorial_guide_step97"),
        path_ref(Edge::TutorialGuide, GuiMessage::CLASS, "ui\\00_message\\tutorial_guide\\tutorial_guide"),
    ]
)]
#[case::area_master_spot_strips_leading_zero(
    AreaMasterSpotData::CLASS,
    "ui\\00_param\\master\\am_spot_07",
    area_spot_bytes(),
    vec![path_ref(Edge::MessageFile, GuiMessage::CLASS, "ui\\00_message\\master\\area7_spot_info")]
)]
#[case::area_master_spot_mixed_case(
    AreaMasterSpotData::CLASS,
    "ui/uGUIAreaMaster/ui/00_PARAM/MASTER/AM_SPOT_0012.AMS",
    area_spot_bytes(),
    vec![path_ref(Edge::MessageFile, GuiMessage::CLASS, "ui\\uGUIAreaMaster\\ui\\00_message\\master\\area12_spot_info")]
)]
fn text_tables_resolve_their_linked_gmd_references(
    #[case] class: &str,
    #[case] path: &str,
    #[case] bytes: Vec<u8>,
    #[case] expected: Vec<Reference>,
) {
    let named = Named {
        type_id: type_id(class),
        path,
        bytes: &bytes,
    };
    assert_eq!(references(&named, &reading()).expect("reads"), expected);
}

#[rstest]
#[case::sound_request_dedups_and_skips_empty(
    SoundRequest::CLASS,
    sound_request_bytes(&["sound\\se\\a\\a", "", "sound\\se\\a\\a", "sound\\se\\b\\b"]),
    vec![
        path_ref(Edge::SoundBank, SoundBank::CLASS, "sound\\se\\a\\a"),
        path_ref(Edge::SoundBank, SoundBank::CLASS, "sound\\se\\b\\b"),
    ]
)]
#[case::sound_bank_waves_and_default_dti(
    SoundBank::CLASS,
    sound_bank_bytes(&[
        ("sound\\se\\a\\wave\\one", type_id(Wave::CLASS)),
        ("", type_id(Wave::CLASS)),
        ("sound\\se\\a\\wave\\two", 0),
        ("sound\\se\\a\\wave\\one", type_id(Wave::CLASS)),
    ]),
    vec![
        path_ref(Edge::SoundWave, Wave::CLASS, "sound\\se\\a\\wave\\one"),
        path_ref(Edge::SoundWave, Wave::CLASS, "sound\\se\\a\\wave\\two"),
    ]
)]
#[case::stream_request_streams_and_default_dti(
    SoundStreamRequest::CLASS,
    stream_request_bytes(&[
        (Some("sound\\stream\\sfx\\a"), OGG_VORBIS_DTI),
        (None, OGG_VORBIS_DTI),
        (Some(""), OGG_VORBIS_DTI),
        (Some("sound\\stream\\sfx\\b"), 0),
        (Some("sound\\se\\wave\\c"), type_id(Wave::CLASS)),
    ]),
    vec![
        path_ref(Edge::SoundStream, Wave::CLASS, "sound\\se\\wave\\c"),
        Reference {
            edge: Edge::SoundStream,
            key: ResourceKey::File("sound/stream/sfx/a.sngw".to_owned()),
            need: Need::Required,
        },
        Reference {
            edge: Edge::SoundStream,
            key: ResourceKey::File("sound/stream/sfx/b.sngw".to_owned()),
            need: Need::Required,
        },
    ]
)]
#[case::effect_provider_efl_and_e2d(
    EffectProvider::CLASS,
    effect_provider_bytes(&["effect\\efl\\a", "effect\\efl\\a", "effect\\efl\\b"], "effect\\e2d\\c"),
    vec![
        path_ref(Edge::EffectList, EffectList::CLASS, "effect\\efl\\a"),
        path_ref(Edge::EffectList, EffectList::CLASS, "effect\\efl\\b"),
        path_ref(Edge::Effect2D, Effect2D::CLASS, "effect\\e2d\\c"),
    ]
)]
fn audio_and_effect_provider_references_extract_cleanly(
    #[case] class: &str,
    #[case] bytes: Vec<u8>,
    #[case] expected: Vec<Reference>,
) {
    let named = Named {
        type_id: type_id(class),
        path: "test\\asset",
        bytes: &bytes,
    };
    assert_eq!(references(&named, &reading()).expect("reads"), expected);
}

#[test]
fn effect_list_walks_texture_anim_model_sub_effect_strip_vibration_sound_and_wind() {
    let bytes = rich_efl_bytes("effect\\efl\\child");
    let named = Named {
        type_id: type_id(EffectList::CLASS),
        path: "effect\\efl\\root",
        bytes: &bytes,
    };
    let refs = references(&named, &reading()).expect("efl reads");
    let eff = |role: &str, class: &str, path: &str| {
        path_ref(
            Edge::EffectResource {
                role: role.to_owned(),
            },
            class,
            path,
        )
    };
    let expected = vec![
        eff("anim", EffectAnim::CLASS, "effect\\tex\\t01"),
        eff("effect", EffectList::CLASS, "effect\\efl\\child"),
        eff("model", ModelFile::CLASS, "effect\\mod\\m01"),
        eff("sound", SoundRequest::CLASS, "sound\\se\\fx\\fx01"),
        eff("strip", EffectStrip::CLASS, "effect\\efs\\s01"),
        eff("strip", EffectStrip::CLASS, "effect\\efs\\s02"),
        eff("texture", Texture::CLASS, "effect\\tex\\t01_BM"),
        eff("texture", Texture::CLASS, "effect\\tex\\t02_NM"),
        eff("vibration", Vibration::CLASS, "effect\\vib\\v01"),
        eff("wind", GrassWind::CLASS, "effect\\grw\\w01"),
    ];
    assert_eq!(refs, expected);
}

#[rstest]
#[case::qtd_unknown(QuestText::CLASS, QuestText::Unknown { version: 99, bytes: Rest(vec![0; 4]) }.write(Layout::Pc).expect("writes"))]
#[case::mss_unknown(MsgSet::CLASS, MsgSet::Unknown { version: 99, bytes: Rest(vec![0; 4]) }.write(Layout::Pc).expect("writes"))]
#[case::tdm_unknown(TutorialDialogMessage::CLASS, TutorialDialogMessage::Unknown { version: 99, bytes: Rest(vec![0; 4]) }.write(Layout::Pc).expect("writes"))]
#[case::ams_unknown(AreaMasterSpotData::CLASS, AreaMasterSpotData::Unknown { version: 99, bytes: Rest(vec![0; 4]) }.write(Layout::Pc).expect("writes"))]
#[case::srqr_unknown(SoundRequest::CLASS, SoundRequest::Unknown { version: 99, bytes: Rest(vec![0; 4]) }.write(Layout::Pc).expect("writes"))]
#[case::sbkr_unknown(SoundBank::CLASS, SoundBank::Unknown { version: 99, bytes: Rest(vec![0; 4]) }.write(Layout::Pc).expect("writes"))]
#[case::stqr_unknown(SoundStreamRequest::CLASS, SoundStreamRequest::Unknown { version: 99, bytes: Rest(vec![0; 4]) }.write(Layout::Pc).expect("writes"))]
#[case::epv_unknown(EffectProvider::CLASS, EffectProvider::Unknown { version: 99, bytes: Rest(vec![0; 4]) }.write(Layout::Pc).expect("writes"))]
#[case::efl_unknown(EffectList::CLASS, EffectList::Unknown { version: 99, bytes: Rest(vec![0; 4]) }.write(Layout::Pc).expect("writes"))]
fn unknown_versions_report_version_error(#[case] class: &str, #[case] bytes: Vec<u8>) {
    let named = Named {
        type_id: type_id(class),
        path: "test\\asset",
        bytes: &bytes,
    };
    let error = references(&named, &reading()).expect_err("unknown version is refused");
    assert!(
        error.to_string().contains("version 99 has no layout here"),
        "{error}"
    );
}

fn build_archive(entries: &[(&str, &str, Vec<u8>)]) -> Vec<u8> {
    let mut archive = ResourceArchive::new(Ciphering::Blowfish);
    for (path, class, data) in entries {
        archive.entries.push(
            Entry::new(
                EntryName {
                    path,
                    type_id: type_id(class),
                    quality: 2,
                },
                data,
            )
            .expect("valid entry"),
        );
    }
    archive.relayout().expect("relayout");
    let cipher = Cipher::pc().expect("cipher");
    Archive::Resources(archive).write(&cipher).expect("writes")
}

fn resolver_fixture_sources() -> (MemorySource, MemorySource, Cipher) {
    let build = ClientBuild {
        platform: Platform::Pc,
        number: None,
    };
    let cipher = Cipher::pc().expect("cipher");
    let arc_bytes = build_archive(&[
        (
            "sound\\se\\a\\a",
            SoundRequest::CLASS,
            sound_request_bytes(&["sound\\se\\a\\a"]),
        ),
        (
            "sound\\se\\a\\a",
            SoundBank::CLASS,
            sound_bank_bytes(&[("sound\\se\\a\\wave\\hit", type_id(Wave::CLASS))]),
        ),
        ("sound\\se\\a\\wave\\hit", Wave::CLASS, b"RIFF".to_vec()),
        (
            "effect\\epv\\p01",
            EffectProvider::CLASS,
            effect_provider_bytes(&["effect\\efl\\loop_a"], ""),
        ),
        (
            "effect\\efl\\loop_a",
            EffectList::CLASS,
            sub_efl_bytes("effect\\efl\\loop_b"),
        ),
        (
            "effect\\efl\\loop_b",
            EffectList::CLASS,
            sub_efl_bytes("effect\\efl\\loop_a"),
        ),
    ]);
    let archives_source = MemorySource::new(
        build,
        [(SourceName::Archive("em/test.arc".to_owned()), arc_bytes)],
    );
    let native_source = MemorySource::new(
        build,
        [
            (
                SourceName::Loose("sound/stream/sfx/start.stqr".to_owned()),
                stream_request_bytes(&[(Some("sound\\stream\\sfx\\wave\\start"), OGG_VORBIS_DTI)]),
            ),
            (
                SourceName::Loose("sound/stream/sfx/wave/start.sngw".to_owned()),
                b"OggS".to_vec(),
            ),
        ],
    );
    (archives_source, native_source, cipher)
}

#[test]
fn resolver_walks_audio_chains_including_loose_native_streams_and_guards_effect_cycles() {
    let build = ClientBuild {
        platform: Platform::Pc,
        number: None,
    };
    let (archives_source, native_source, cipher) = resolver_fixture_sources();
    let index = ArchiveIndex::build(
        &archives_source,
        &archives_source.names().expect("names"),
        &cipher,
        build,
    );
    let resolver = Resolver {
        native: Some(&native_source),
        archives: Some(ClientArchives {
            index: &index,
            source: &archives_source,
            cipher: &cipher,
            own: Some("em/test.arc"),
        }),
        ..Resolver::default()
    };

    let srqr_key = ResourceKey::of_class(SoundRequest::CLASS, "sound\\se\\a\\a").expect("key");
    let srqr_tree = resolver.tree(&srqr_key, &reading());
    assert_eq!(srqr_tree.status(), Status::Resolved);
    assert_eq!(srqr_tree.children[0].status(), Status::Resolved);
    assert_eq!(srqr_tree.children[0].children[0].status(), Status::Resolved);

    let stqr_key =
        ResourceKey::of_class(SoundStreamRequest::CLASS, "sound\\stream\\sfx\\start").expect("key");
    let stqr_tree = resolver.tree(&stqr_key, &reading());
    assert_eq!(stqr_tree.status(), Status::Resolved);
    assert!(matches!(stqr_tree.origin, Origin::Loose { .. }));
    assert_eq!(stqr_tree.children[0].status(), Status::Resolved);
    assert!(matches!(stqr_tree.children[0].origin, Origin::Loose { .. }));

    let epv_key = ResourceKey::of_class(EffectProvider::CLASS, "effect\\epv\\p01").expect("key");
    let epv_tree = resolver.tree(&epv_key, &reading());
    assert_eq!(epv_tree.status(), Status::Resolved);
    let cycle_node = &epv_tree.children[0].children[0].children[0];
    assert_eq!(cycle_node.status(), Status::Unreadable);
    assert_eq!(cycle_node.unreadable.as_deref(), Some("cycle"));
}

#[rstest]
#[case::message_file(Edge::MessageFile, "message file")]
#[case::tutorial_guide(Edge::TutorialGuide, "tutorial guide")]
#[case::sound_bank(Edge::SoundBank, "sound bank")]
#[case::sound_wave(Edge::SoundWave, "sound wave")]
#[case::sound_stream(Edge::SoundStream, "sound stream")]
#[case::effect_list(Edge::EffectList, "effect list")]
#[case::effect_2d(Edge::Effect2D, "effect 2d")]
#[case::effect_resource(Edge::EffectResource { role: "texture".to_owned() }, "effect texture")]
fn new_edge_variants_display_cleanly(#[case] edge: Edge, #[case] expected: &str) {
    assert_eq!(edge.to_string(), expected);
    assert!(!edge.is_gui());
}
