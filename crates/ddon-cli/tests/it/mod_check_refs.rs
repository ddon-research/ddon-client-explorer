//! `mod check` reference validation for text/message tables (missing `.gmd` files and
//! out-of-range message indices or keys), audio chains (`.srqr` -> `.sbkr` -> `.xsew`), and
//! effect chains (`.epv` -> `.efl`).
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::catalog::ResourceId;
use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::{Resource, Word};
use ddon_client::dti::type_id_of_class;
use ddon_client::effect_provider::{EffectElement, EffectIndex, EffectProvider, Info as EpvInfo};
use ddon_client::framed::{
    RTutorialDialogMessageCDialogPage, TutorialDialogMessage, TutorialDialogMessageV2,
};
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::msg_set::{Groups, MsgData, MsgGroup, MsgSet, Slot};
use ddon_client::quest_text::{QuestText, TextData, Texts};
use ddon_client::shader::Shader;
use ddon_client::sound_request::{Request, RequestElement, SoundRequest};
use ddon_client::tbl2::types::{Array, Bool, Bool32, F32, List, Words};
use ddon_client::tbl2::{AreaMasterSpotData, CAreaMasterSpotData, Tbl2Body};
use ddon_client::{Layout, Text};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_client_test::fixture::model as model_fixture;
use ddon_export::document::{self, TextForm};
use rstest::rstest;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const ARCHIVE: &str = "quest/q00000012.arc";

fn cipher() -> Cipher {
    Cipher::pc().expect("the PC key suits Blowfish")
}

fn type_id(class: &str) -> u32 {
    type_id_of_class(class).expect("the class has a DTI id")
}

fn text(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 path")
}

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

fn gmd_bytes(texts: &[&str], keys: &[(&str, u32)]) -> Vec<u8> {
    GuiMessage::V10302(Package {
        language_id: 1,
        update_time: 0,
        package_name: Text::from("q00000012_00"),
        indices: keys
            .iter()
            .map(|&(name, index)| Index {
                index,
                same_hash_different_name: None,
                hash_a: None,
                hash_b: None,
                name: Text::from(name),
                link: None,
            })
            .collect(),
        hash_table: None,
        messages: texts.iter().copied().map(Text::from).collect(),
    })
    .write(Layout::Pc)
    .expect("gmd writes")
}

fn qtd_bytes(indices: &[u32]) -> Vec<u8> {
    QuestText::V2(Texts {
        texts: indices
            .iter()
            .map(|&msg_gmd_idx| TextData {
                kind: 1,
                msg_gmd_idx,
            })
            .collect(),
    })
    .write(Layout::Pc)
    .expect("qtd writes")
}

fn mss_bytes(gmd_index: u32) -> Vec<u8> {
    MsgSet::V3(Groups {
        groups: vec![Slot(Some(MsgGroup {
            group_serial: 1,
            npc_id: 1,
            group_name_serial: 0,
            group_type: 0,
            name_disp_off: Bool(false),
            messages: vec![Slot(Some(MsgData {
                msg_serial: 0,
                gmd_index,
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

fn tdm_bytes(title_gmd_idx: u32, text_gmd_idx: u32) -> Vec<u8> {
    TutorialDialogMessage::V2(Box::new(TutorialDialogMessageV2 {
        title_gmd_idx,
        category_gmd_idx: 0,
        page_info: List(vec![RTutorialDialogMessageCDialogPage {
            text_gmd_idx,
            image_id: 0,
        }]),
    }))
    .write(Layout::Pc)
    .expect("tdm writes")
}

fn ams_bytes(message_id: u32) -> Vec<u8> {
    AreaMasterSpotData::V7(Tbl2Body {
        head: (),
        records: vec![CAreaMasterSpotData {
            spot_id: 1,
            category_no: 0,
            message_id,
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

fn srqr_bytes(bank: &str) -> Vec<u8> {
    SoundRequest::V3(Request {
        padding: 0,
        elements: vec![RequestElement {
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
        }],
        bank_paths: vec![Text::from(bank)],
        speaker_sets: Vec::new(),
        speakers: Vec::new(),
    })
    .write(Layout::Pc)
    .expect("srqr writes")
}

fn epv_bytes(efl: &str) -> Vec<u8> {
    let mut lists = std::array::from_fn(|_| Text::from(""));
    lists[0] = Text::from(efl);
    EffectProvider::V20(EpvInfo {
        effect_indices: List(vec![EffectIndex {
            elements: List(vec![EffectElement {
                effect_release_ver: 0,
                effect_lists: Array(lists),
                effect_2d: Text::from(""),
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
            }]),
        }]),
        mot_syncs: List(Vec::new()),
        events: List(Vec::new()),
    })
    .write(Layout::Pc)
    .expect("epv writes")
}

/// Builds a synthetic client folder with `entries` packed into `ARCHIVE` and a minimal shader
/// effect file in `nativePC/usershader/DDOShaderPackage.mfx`.
fn write_client(entries: &[(&str, &str, Vec<u8>)]) -> (TempDir, PathBuf) {
    let root = tempfile::tempdir().expect("tempdir");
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
            .expect("entry"),
        );
    }
    archive.relayout().expect("relayout");
    let bytes = Archive::Resources(archive).write(&cipher()).expect("write");
    let native = root.path().join("nativePC");
    let rom = native.join("rom");
    std::fs::create_dir_all(rom.join("quest")).expect("mkdir");
    std::fs::write(rom.join(ARCHIVE), bytes).expect("write arc");
    let mut effect = model_fixture::effect(&model_fixture::extra(vec![], &[]));
    if let Some(Some(object)) = effect.objects.get_mut(2) {
        object.kind = ddon_client::shader::CBUFFER;
    }
    let shader = Shader::V33(effect).write(Layout::Pc).expect("shader");
    std::fs::create_dir_all(native.join("usershader")).expect("mkdir");
    std::fs::write(native.join("usershader/DDOShaderPackage.mfx"), shader).expect("shader");
    (root, rom)
}

/// Builds and checks a single edited document against `rom`, returning `mod check`'s result and
/// output.
fn build_and_check(
    rom: &Path,
    id: ResourceId,
    entry_name: &str,
    base: &[u8],
    edited: &[u8],
) -> (Result<(), Failure>, String) {
    let mod_dir = tempfile::tempdir().expect("mod dir");
    let built_dir = tempfile::tempdir().expect("built dir");
    let doc = document::export(&id.info(), edited, Layout::Pc, TextForm::Json, "edit")
        .expect("export document");
    std::fs::write(mod_dir.path().join("edit.json"), &doc.document).expect("write doc");
    let manifest = json!({
        "client": "02030004",
        "files": [{
            "document": "edit.json",
            "archive": ARCHIVE,
            "entry": entry_name,
            "base_sha256": base16ct::lower::encode_string(&Sha256::digest(base)),
        }]
    });
    std::fs::write(mod_dir.path().join("mod.json"), manifest.to_string()).expect("manifest");
    let (build_res, build_out) = run_args(&[
        "mod",
        "build",
        text(mod_dir.path()),
        "--client",
        text(rom),
        "--out",
        text(built_dir.path()),
    ]);
    assert!(build_res.is_ok(), "{build_res:?}: {build_out}");
    run_args(&[
        "mod",
        "check",
        text(mod_dir.path()),
        text(built_dir.path()),
        "--client",
        text(rom),
    ])
}

#[rstest]
#[case::valid_qtd_edit(
    ResourceId::QuestText,
    "ui/00_param/quest_text/q00000012_00.qtd",
    true,
    qtd_bytes(&[0]),
    qtd_bytes(&[0, 1]),
    None
)]
#[case::qtd_missing_gmd(
    ResourceId::QuestText,
    "ui/00_param/quest_text/q00000012_00.qtd",
    false,
    qtd_bytes(&[0]),
    qtd_bytes(&[0, 1]),
    Some("it names ui\\00_message\\quest_info\\q00000012_00.gmd (message file):")
)]
#[case::qtd_out_of_range_index(
    ResourceId::QuestText,
    "ui/00_param/quest_text/q00000012_00.qtd",
    true,
    qtd_bytes(&[0]),
    qtd_bytes(&[0, 99]),
    Some("message index 99 is out of range (2 messages)")
)]
#[case::mss_out_of_range_index(
    ResourceId::MsgSet,
    "ui/00_message/npc/base/n0001.mss",
    true,
    mss_bytes(0),
    mss_bytes(42),
    Some("message index 42 is out of range (2 messages)")
)]
#[case::tdm_missing_title_key(
    ResourceId::TutorialDialogMessage,
    "ui/00_param/tutorial_guide/tutorial_guide_97.tdm",
    true,
    tdm_bytes(5, 0),
    tdm_bytes(999, 0),
    Some("no message key TUTORIAL_999")
)]
#[case::ams_out_of_range_index(
    ResourceId::AreaMasterSpotData,
    "ui/00_param/master/am_spot_07.ams",
    true,
    ams_bytes(0),
    ams_bytes(77),
    Some("message index 77 is out of range (2 messages)")
)]
fn mod_check_validates_linked_gmd_and_message_indices(
    #[case] id: ResourceId,
    #[case] entry_name: &str,
    #[case] include_gmd: bool,
    #[case] base: Vec<u8>,
    #[case] edited: Vec<u8>,
    #[case] expected_finding: Option<&str>,
) {
    let mut entries = vec![
        (
            "ui\\00_param\\quest_text\\q00000012_00",
            QuestText::CLASS,
            qtd_bytes(&[0]),
        ),
        (
            "ui\\00_message\\npc\\base\\n0001",
            MsgSet::CLASS,
            mss_bytes(0),
        ),
        (
            "ui\\00_param\\tutorial_guide\\tutorial_guide_97",
            TutorialDialogMessage::CLASS,
            tdm_bytes(5, 0),
        ),
        (
            "ui\\00_param\\master\\am_spot_07",
            AreaMasterSpotData::CLASS,
            ams_bytes(0),
        ),
    ];
    if include_gmd {
        entries.push((
            "ui\\00_message\\quest_info\\q00000012_00",
            GuiMessage::CLASS,
            gmd_bytes(&["Title", "Detail"], &[]),
        ));
        entries.push((
            "ui\\00_message\\npc\\base\\n0001",
            GuiMessage::CLASS,
            gmd_bytes(&["Hello", "Bye"], &[]),
        ));
        entries.push((
            "ui\\00_message\\tutorial_guide\\steps\\tutorial_guide_step97",
            GuiMessage::CLASS,
            gmd_bytes(&["Step 1", "Step 2"], &[]),
        ));
        entries.push((
            "ui\\00_message\\tutorial_guide\\tutorial_guide",
            GuiMessage::CLASS,
            gmd_bytes(&["Guide"], &[("TUTORIAL_5", 0)]),
        ));
        entries.push((
            "ui\\00_message\\master\\area7_spot_info",
            GuiMessage::CLASS,
            gmd_bytes(&["Spot A", "Spot B"], &[]),
        ));
    }
    let (_root, rom) = write_client(&entries);
    let (result, output) = build_and_check(&rom, id, entry_name, &base, &edited);
    match expected_finding {
        None => assert!(result.is_ok(), "{result:?}: {output}"),
        Some(needle) => {
            assert!(
                matches!(result, Err(Failure::Findings(1))),
                "{result:?}: {output}"
            );
            assert!(output.contains(needle), "{output}");
        }
    }
}

#[rstest]
#[case::srqr_missing_bank(
    ResourceId::SoundRequest,
    "sound/se/em/em01.srqr",
    srqr_bytes("sound\\se\\em\\good"),
    srqr_bytes("sound\\se\\em\\missing_bank"),
    "it names sound\\se\\em\\missing_bank.sbkr (sound bank):"
)]
#[case::epv_missing_efl(
    ResourceId::EffectProvider,
    "effect/epv/p01.epv",
    epv_bytes("effect\\efl\\good"),
    epv_bytes("effect\\efl\\missing_efl"),
    "it names effect\\efl\\missing_efl.efl (effect list):"
)]
fn mod_check_catches_missing_audio_and_effect_references(
    #[case] id: ResourceId,
    #[case] entry_name: &str,
    #[case] base: Vec<u8>,
    #[case] edited: Vec<u8>,
    #[case] expected_finding: &str,
) {
    let entries = vec![
        (
            "sound\\se\\em\\em01",
            SoundRequest::CLASS,
            srqr_bytes("sound\\se\\em\\good"),
        ),
        (
            "effect\\epv\\p01",
            EffectProvider::CLASS,
            epv_bytes("effect\\efl\\good"),
        ),
    ];
    let (_root, rom) = write_client(&entries);
    let (result, output) = build_and_check(&rom, id, entry_name, &base, &edited);
    assert!(
        matches!(result, Err(Failure::Findings(1))),
        "{result:?}: {output}"
    );
    assert!(output.contains(expected_finding), "{output}");
}
