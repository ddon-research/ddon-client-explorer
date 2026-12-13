//! Headless tests for pure export/import pipelines, toolbar and palette actions, and edit-buffer
//! staging across documents, 2D textures/fonts/screens, 3D models/collisions/stages/screenshots,
//! WAV/FLAC/OGG sound, HLSL/WGSL shaders, and Names/Catalogue TSV without invoking native dialogs.

mod fixtures;

use crate::common::{BUILD, stage_client};
use ddon_client::core::Resource;
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::quest_text::{QuestText, TextData, Texts};
use ddon_client::wave::Wave;
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::gui_screen::{K, P, ScreenBuilder, blend_alpha_effect};
use ddon_export::document::TextForm;
use ddon_export::sound::{self as audio, EncodeError, Pcm};
use ddon_gui::edit::key_of_selected;
use ddon_gui::export_io::{
    self, BatchExportKind, ExportPayload, ImportRequest, ModelContainer, ShaderFormat, SoundFormat,
};
use ddon_gui::model3d::EFFECT_FILE;
use ddon_gui::objects::Kind;
use ddon_gui::palette::{
    Action, ClientShown, ExportAction, FileShown, ImportAction, Selection, StageShown,
};
use ddon_gui::state::Asked;
use ddon_gui::ui::{Pane, Request};
use egui_kittest::kittest::Queryable;
use fixtures::{
    adjust_bytes, effect_bytes, expect_folder, expect_single_file, full_media_client,
    open_client_state, open_explorer, select_slashed,
};
use rstest::rstest;

#[test]
fn ddon_export_sound_wav_and_flac_round_trip_and_zero_channels_refused() {
    let pcm = Pcm {
        encoding: "PCM16",
        channels: 2,
        sample_rate: 16_000,
        samples: (0..64)
            .flat_map(|i| {
                let s = i16::try_from((i * 256) - 8192).expect("in range");
                [s, -s]
            })
            .collect(),
    };
    let wav = audio::encode_wav(&pcm).expect("WAV encodes");
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
    assert_eq!(
        audio::read_source(&wav).expect("WAV decodes").samples,
        pcm.samples
    );

    let flac = audio::encode_flac(&pcm).expect("FLAC encodes");
    assert_eq!(&flac[..4], b"fLaC");
    assert_eq!(
        audio::read_source(&flac).expect("FLAC decodes").samples,
        pcm.samples
    );

    let empty = Pcm {
        encoding: "PCM16",
        channels: 0,
        sample_rate: 8_000,
        samples: Vec::new(),
    };
    assert_eq!(audio::encode_wav(&empty), Err(EncodeError::NoChannels));
    assert_eq!(audio::encode_flac(&empty), Err(EncodeError::NoChannels));
}

#[test]
fn raw_json_yaml_export_and_document_import_overlay() {
    let client = full_media_client();
    let mut state = open_client_state(&client);
    select_slashed(&mut state, "param/adjust.ajp");

    let (default_name, orig_bytes, _) = expect_single_file(
        export_io::export_raw(state.selected.as_ref().expect("selected")).expect("raw"),
    );
    assert_eq!(default_name, "adjust.ajp");
    assert_eq!(orig_bytes, adjust_bytes(2.5));

    let (json_name, json_bytes, _) =
        expect_single_file(export_io::export_document(&state, TextForm::Json).expect("json"));
    assert_eq!(json_name, "adjust.ajp.json");
    let json_text = String::from_utf8(json_bytes).expect("utf-8");
    assert!(json_text.contains("2.5"));

    let (yaml_name, yaml_bytes, _) =
        expect_single_file(export_io::export_document(&state, TextForm::Yaml).expect("yaml"));
    assert_eq!(yaml_name, "adjust.ajp.yaml");
    let yaml_text = String::from_utf8(yaml_bytes).expect("utf-8");
    let edited_yaml = yaml_text.replace("2.5", "9.25");

    let key = key_of_selected(state.selected.as_ref().expect("selected"));
    state.opener().imported_edit(
        key.clone(),
        "rAdjustParam",
        "adjust.yaml".to_owned(),
        edited_yaml.into_bytes(),
    );
    state.receive();
    assert!(state.edits.entries().contains_key(&key));

    let (_, new_bytes, _) = expect_single_file(
        export_io::export_raw(state.selected.as_ref().expect("selected")).expect("raw"),
    );
    assert_eq!(new_bytes, adjust_bytes(9.25));

    select_slashed(&mut state, "obj/m01/m01_BM.tex");
    let (_, _, sidecars) =
        expect_single_file(export_io::export_document(&state, TextForm::Json).expect("tex json"));
    assert!(sidecars.contains_key("m01_BM.tex.pixels"));
}

#[test]
fn texture_png_dds_export_and_import_stages_edit() {
    let client = full_media_client();
    let mut state = open_client_state(&client);
    select_slashed(&mut state, "obj/m01/m01_BM.tex");

    let (default_name, png_bytes, _) =
        expect_single_file(export_io::export_texture_png(&state).expect("png export"));
    assert_eq!(default_name, "m01_BM.png");
    assert_eq!(&png_bytes[..4], b"\x89PNG");
    let decoded = ddon_export::texture::decode_png(&png_bytes).expect("valid PNG");
    assert_eq!((decoded.width(), decoded.height()), (2, 2));

    let (dds_name, dds_bytes, _) =
        expect_single_file(export_io::export_texture_dds(&state).expect("dds export"));
    assert_eq!(dds_name, "m01_BM.dds");
    assert_eq!(&dds_bytes[..4], b"DDS ");

    let (key, layout, original) =
        match export_io::prepare_texture_import(&state).expect("prepare texture import") {
            ImportRequest::Texture {
                key,
                layout,
                original,
                coverage: _,
            } => (key, layout, original),
            other => {
                assert!(matches!(other, ImportRequest::Texture { .. }));
                return;
            }
        };
    let mut modified_rgba = vec![0u8; 16];
    for px in modified_rgba.as_chunks_mut::<4>().0 {
        *px = [10, 20, 30, 255];
    }
    let modified_png =
        ddon_export::texture::encode_rgba_png(2, 2, modified_rgba).expect("encode png");
    let staged = export_io::import_texture_bytes(
        key.clone(),
        layout,
        &original,
        "edited.png",
        &modified_png,
    )
    .expect("import png");
    state
        .opener()
        .imported_edit(staged.key, staged.class, staged.label, staged.bytes);
    state.receive();
    assert!(state.edits.stack.is_dirty(&key));
}

#[test]
fn gui_font_and_browser_font_bmfont_round_trip() {
    let client = full_media_client();
    let mut state = open_client_state(&client);

    select_slashed(&mut state, "ui/font/sample.gfd");
    let files = expect_folder(export_io::export_font_bmfont(&state).expect("gfd export"));
    assert!(files.contains_key("sample.fnt"));
    assert!(files.contains_key("sample.xml"));
    assert!(files.contains_key("sample.ddon.json"));
    assert!(files.contains_key("sample_00.png"));

    let ctx = match export_io::prepare_font_import(&state).expect("prepare gfd import") {
        ImportRequest::Font(ctx) => ctx,
        other => {
            assert!(matches!(other, ImportRequest::Font(_)));
            return;
        }
    };
    let staged = export_io::import_font_files(
        &ctx,
        files.get("sample.fnt").expect("fnt"),
        files.get("sample.ddon.json").expect("sidecar"),
        &|name| {
            files
                .get(name)
                .cloned()
                .ok_or_else(|| format!("missing {name}"))
        },
    )
    .expect("import gfd");
    assert_eq!(staged.len(), 1);
    assert_eq!(staged[0].class, "rGUIFont");
    assert_eq!(
        staged[0].bytes,
        *state
            .selected
            .as_ref()
            .expect("sel")
            .bytes
            .as_ref()
            .expect("ok")
            .as_ref()
    );

    select_slashed(&mut state, "browser/fontjpn00.bft");
    let bfiles = expect_folder(export_io::export_font_bmfont(&state).expect("bft export"));
    assert!(bfiles.contains_key("fontjpn00.fnt"));
    assert!(bfiles.contains_key("fontjpn00.ddon.json"));
    assert!(bfiles.contains_key("fontjpn00_0.png"));
    assert!(bfiles.contains_key("fontjpn00_3.png"));

    let bctx = match export_io::prepare_font_import(&state).expect("prepare bft import") {
        ImportRequest::Font(ctx) => ctx,
        other => {
            assert!(matches!(other, ImportRequest::Font(_)));
            return;
        }
    };
    let bstaged = export_io::import_font_files(
        &bctx,
        bfiles.get("fontjpn00.fnt").expect("fnt"),
        bfiles.get("fontjpn00.ddon.json").expect("sidecar"),
        &|name| {
            bfiles
                .get(name)
                .cloned()
                .ok_or_else(|| format!("missing {name}"))
        },
    )
    .expect("import bft");
    assert_eq!(bstaged.len(), 1);
    assert_eq!(bstaged[0].class, "rBrowserFont");
}

#[test]
fn screen_png_export_renders_active_frame() {
    let mut builder = ScreenBuilder::new().view_size([16, 16]);
    builder.instance("Null", "cGUIInstNull", &[], None);
    let root = builder.animation(3, "anim", &[("DEFAULT", 2)]);
    builder.instance(
        "inst",
        "cGUIInstAnimation",
        &[("AnimationId", P::Int(3))],
        Some(0),
    );
    let polygon = builder.object(
        root,
        "white",
        "cGUIObjPolygon",
        &[
            ("Size", P::Vector([4.0, 4.0, 0.0, 0.0])),
            ("VertexColor", P::Vector([255.0; 4])),
            ("BlendState", P::InitInt(1)),
        ],
    );
    builder.keyed(
        polygon,
        0,
        "PosX",
        &[K(0, 3, P::Float(0.0)), K(2, 3, P::Float(4.0))],
    );
    let gui_bytes = builder.bytes();
    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose(EFFECT_FILE, blend_alpha_effect())
        .archive(
            "ui/screen.arc",
            &[ArchiveEntry {
                path: "ui\\screen",
                class: "rGUI",
                bytes: gui_bytes,
            }],
        );
    let mut state = open_client_state(&client);
    select_slashed(&mut state, "ui/screen.gui");
    let (default_name, bytes, _) =
        expect_single_file(export_io::export_screen_png(&state).expect("screen png"));
    assert_eq!(default_name, "screen_frame0.png");
    assert_eq!(&bytes[..4], b"\x89PNG");
    let img = ddon_export::texture::decode_png(&bytes).expect("valid screen PNG");
    assert_eq!((img.width(), img.height()), (16, 16));
}

#[test]
fn model_collision_stage_gltf_and_3d_screenshot_round_trip() {
    let client = full_media_client();
    let mut state = open_client_state(&client);

    select_slashed(&mut state, "obj/m02/m02.mod");
    let files =
        expect_folder(export_io::export_model(&state, ModelContainer::Gltf).expect("model gltf"));
    assert!(files.contains_key("m02.gltf"));
    assert!(files.contains_key("m02.bin"));
    assert!(files.contains_key("m02.ddon.json"));

    let (key, layout, effect) =
        match export_io::prepare_model_import(&state).expect("prepare model import") {
            ImportRequest::Model {
                key,
                layout,
                effect,
            } => (key, layout, effect),
            other => {
                assert!(matches!(other, ImportRequest::Model { .. }));
                return;
            }
        };
    let staged = export_io::import_model_files(
        key.clone(),
        layout,
        &effect,
        "m02.gltf",
        files.get("m02.gltf").expect("gltf"),
        files.get("m02.ddon.json").expect("sidecar"),
        &|uri| {
            files
                .get(uri)
                .cloned()
                .ok_or_else(|| format!("missing {uri}"))
        },
    )
    .expect("model import");
    assert_eq!(staged.class, "rModel");
    state
        .opener()
        .imported_edit(staged.key, staged.class, staged.label, staged.bytes);
    state.receive();
    assert!(state.edits.entries().contains_key(&key));

    select_slashed(&mut state, "stage/st02/st02_h00.sbc");
    let (default_name, glb, _) = expect_single_file(
        export_io::export_collision(&state, ModelContainer::Glb).expect("collision glb"),
    );
    assert_eq!(default_name, "st02_h00.glb");
    assert_eq!(&glb[..4], b"glTF");

    state.want_mesh();
    state.receive();
    let mesh = match &state.mesh {
        Asked::Built(Some(Ok(mesh))) => mesh,
        other => {
            assert!(matches!(other, Asked::Built(Some(Ok(_)))));
            return;
        }
    };
    let orbit = state.orbit.expect("orbit initialized");
    let shot_payload = export_io::screenshot_3d(mesh, &orbit, state.look, 640, 360, "st02_h00");
    match shot_payload {
        ExportPayload::Screenshot3d {
            default_name: png_name,
            width,
            height,
            shot,
            ..
        } => {
            assert_eq!(png_name, "st02_h00.png");
            assert_eq!((width, height), (640, 360));
            assert_eq!(shot.look, state.look);
        }
        other => assert!(matches!(other, ExportPayload::Screenshot3d { .. })),
    }

    let stage = stage_client().loose(EFFECT_FILE, effect_bytes());
    let stage_state = open_client_state(&stage);
    let stage_id = ddon_client_test::fixture::stage::STAGE.to_string();
    let stage_files =
        expect_folder(export_io::export_stage(&stage_state, &stage_id).expect("stage export"));
    let expected_scene = format!("st{:04}.gltf", ddon_client_test::fixture::stage::STAGE);
    assert!(stage_files.contains_key(&expected_scene));
}

#[test]
fn sound_wav_flac_export_and_import_stages_edit() {
    let client = full_media_client();
    let mut state = open_client_state(&client);

    select_slashed(&mut state, "sound/se/wave_a.xsew");
    let (wav_name, wav_bytes, _) = expect_single_file(
        export_io::export_selected_sound(&state, SoundFormat::Wav, false).expect("wav"),
    );
    assert_eq!(wav_name, "wave_a.wav");
    assert_eq!(&wav_bytes[..4], b"RIFF");

    let (flac_name, flac_bytes, _) = expect_single_file(
        export_io::export_selected_sound(&state, SoundFormat::Flac, false).expect("flac"),
    );
    assert_eq!(flac_name, "wave_a.flac");
    assert_eq!(&flac_bytes[..4], b"fLaC");

    let (key, class, layout, original) =
        match export_io::prepare_sound_import(&state).expect("prepare sound import") {
            ImportRequest::Sound {
                key,
                class,
                layout,
                original,
            } => (key, class, layout, original),
            other => {
                assert!(matches!(other, ImportRequest::Sound { .. }));
                return;
            }
        };
    let new_samples = [1000i16, -1000, 2000, -2000, 3000, -3000, 0, 0];
    let replacement_wav = audio::encode_wav(&Pcm {
        encoding: "PCM16",
        channels: 1,
        sample_rate: 8_000,
        samples: new_samples.to_vec(),
    })
    .expect("encode replacement wav");
    let staged = export_io::import_sound_bytes(
        key.clone(),
        class,
        layout,
        &original,
        "replacement.wav",
        &replacement_wav,
    )
    .expect("import wav");
    state
        .opener()
        .imported_edit(staged.key, staged.class, staged.label, staged.bytes);
    state.receive();
    assert!(state.edits.stack.is_dirty(&key));
    let edited_bytes = state
        .edits
        .entries()
        .get(&key)
        .expect("staged")
        .edited_bytes();
    let round = Wave::read(&edited_bytes, Layout::Pc).expect("valid wave");
    assert_eq!(audio::decode(&round).expect("decodes").samples, new_samples);

    select_slashed(&mut state, "sound/se/bank.sbkr");
    let files = expect_folder(
        export_io::export_selected_sound(&state, SoundFormat::Wav, true).expect("bank wav"),
    );
    assert_eq!(files.len(), 2);
    assert!(files.contains_key("wave_a.wav"));
    assert!(files.contains_key("wave_b.wav"));
}

#[test]
fn shaders_hlsl_wgsl_and_names_catalogue_tsv_export() {
    let client = full_media_client();
    let mut state = open_client_state(&client);

    select_slashed(&mut state, "shader/pkg.spkg");
    let hlsl_files =
        expect_folder(export_io::export_shader(&state, ShaderFormat::Hlsl).expect("spkg hlsl"));
    assert_eq!(hlsl_files.len(), 1);
    let hlsl_text =
        String::from_utf8(hlsl_files.values().next().expect("one").clone()).expect("utf-8");
    assert!(hlsl_text.contains("main"));

    let wgsl_files =
        expect_folder(export_io::export_shader(&state, ShaderFormat::Wgsl).expect("spkg wgsl"));
    assert_eq!(wgsl_files.len(), 1);
    let wgsl_text =
        String::from_utf8(wgsl_files.values().next().expect("one").clone()).expect("utf-8");
    assert!(wgsl_text.contains("@vertex"));

    select_slashed(&mut state, "shader/eff.mfx");
    let (default_name, mfx_hlsl, _) =
        expect_single_file(export_io::export_shader(&state, ShaderFormat::Hlsl).expect("mfx hlsl"));
    assert_eq!(default_name, "eff.hlsl");
    assert!(String::from_utf8(mfx_hlsl).is_ok());
    assert!(export_io::export_shader(&state, ShaderFormat::Wgsl).is_err());

    let (names_file, names_bytes, _) =
        expect_single_file(export_io::export_names_tsv(&state).expect("names tsv"));
    assert_eq!(names_file, "names.tsv");
    let names_text = String::from_utf8(names_bytes).expect("utf-8");
    assert!(names_text.starts_with("space\tid\t"));

    let (cat_file, cat_bytes, _) =
        expect_single_file(export_io::export_catalogue_tsv(&state).expect("catalogue tsv"));
    assert_eq!(cat_file, "catalogue.tsv");
    let cat_text = String::from_utf8(cat_bytes).expect("utf-8");
    assert!(cat_text.starts_with("kind\tid\tname\tdetail\n"));
}

#[test]
fn headless_ui_buttons_emit_requests_without_native_dialogs() {
    let client = full_media_client();
    let mut harness = open_explorer(&client);

    select_slashed(&mut harness.state_mut().state, "obj/m01/m01_BM.tex");
    if let Some(tab) = harness.state().dock().find_tab(&Pane::Picture) {
        let _ = harness.state_mut().dock_mut().set_active_tab(tab);
    }
    harness.run();
    harness.get_by_label("Export PNG...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Export(ExportPayload::SingleFile { default_name, .. })) if default_name == "m01_BM.png"
    ));
    harness.get_by_label("Import PNG / DDS...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Import(ImportRequest::Texture { .. }))
    ));

    select_slashed(&mut harness.state_mut().state, "sound/se/wave_a.xsew");
    if let Some(tab) = harness.state().dock().find_tab(&Pane::Sound) {
        let _ = harness.state_mut().dock_mut().set_active_tab(tab);
    }
    harness.run();
    harness.get_by_label("Export FLAC...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Export(ExportPayload::SingleFile { default_name, .. })) if default_name == "wave_a.flac"
    ));
    harness.get_by_label("Import WAV / FLAC / OGG...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Import(ImportRequest::Sound { .. }))
    ));

    select_slashed(&mut harness.state_mut().state, "obj/m02/m02.mod");
    if let Some(tab) = harness.state().dock().find_tab(&Pane::Model) {
        let _ = harness.state_mut().dock_mut().set_active_tab(tab);
    }
    harness.run();
    harness.get_by_label("Export glTF + Sidecar...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Export(ExportPayload::Folder { files, .. })) if files.contains_key("m02.ddon.json")
    ));
    harness.get_by_label("Save 3D Screenshot PNG...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Export(ExportPayload::Screenshot3d { default_name, .. })) if default_name == "m02.png"
    ));

    select_slashed(&mut harness.state_mut().state, "param/adjust.ajp");
    if let Some(tab) = harness.state().dock().find_tab(&Pane::Text) {
        let _ = harness.state_mut().dock_mut().set_active_tab(tab);
    }
    harness.run();
    harness.get_by_label("Extract Raw...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::Export(ExportPayload::SingleFile { default_name, .. })) if default_name == "adjust.ajp"
    ));
}

#[test]
fn collision_gltf_import_stages_edit() {
    let client = full_media_client();
    let mut state = open_client_state(&client);
    select_slashed(&mut state, "stage/st02/st02_h00.sbc");
    let (_, glb, _) = expect_single_file(
        export_io::export_collision(&state, ModelContainer::Glb).expect("collision glb"),
    );
    let (col_key, col_class, col_layout, col_orig) =
        match export_io::prepare_collision_import(&state).expect("prepare collision import") {
            ImportRequest::Collision {
                key,
                class,
                layout,
                original,
            } => (key, class, layout, original),
            other => {
                assert!(matches!(other, ImportRequest::Collision { .. }));
                return;
            }
        };
    let staged = export_io::import_collision_files(
        col_key.clone(),
        col_class,
        col_layout,
        &col_orig,
        "st02_h00.glb",
        &glb,
        &|uri| Err(format!("missing {uri}")),
    )
    .expect("collision import");
    assert_eq!(staged.class, "rCollision");
    state
        .opener()
        .imported_edit(staged.key, staged.class, staged.label, staged.bytes);
    state.receive();
    assert!(state.edits.entries().contains_key(&col_key));
}

#[rstest]
#[case::raw_needs_file(Action::Export(ExportAction::Raw), None, None, true)]
#[case::png_accepts_tex(
    Action::Export(ExportAction::TexturePng),
    Some("rTexture"),
    None,
    false
)]
#[case::png_refuses_mod(Action::Export(ExportAction::TexturePng), Some("rModel"), None, true)]
#[case::font_accepts_bft(
    Action::Export(ExportAction::FontBmfont),
    Some("rBrowserFont"),
    None,
    false
)]
#[case::screen_accepts_gui(Action::Export(ExportAction::ScreenPng), Some("rGUI"), None, false)]
#[case::wgsl_refuses_mfx(Action::Export(ExportAction::ShaderWgsl), Some("rShader2"), None, true)]
#[case::hlsl_accepts_mfx(
    Action::Export(ExportAction::ShaderHlsl),
    Some("rShader2"),
    None,
    false
)]
#[case::sound_import_refuses_bank(
    Action::Import(ImportAction::Sound),
    Some("rSoundBank"),
    None,
    true
)]
#[case::collision_import_accepts_sbc(
    Action::Import(ImportAction::CollisionGltf),
    Some("rCollision"),
    None,
    false
)]
#[case::collision_import_accepts_col(
    Action::Import(ImportAction::CollisionGltf),
    Some("rObjCollision"),
    None,
    false
)]
#[case::collision_import_refuses_mod(
    Action::Import(ImportAction::CollisionGltf),
    Some("rModel"),
    None,
    true
)]
#[case::sound_export_accepts_bank(
    Action::Export(ExportAction::SoundWav),
    Some("rSoundBank"),
    None,
    false
)]
#[case::stage_object_enables_gltf(Action::Export(ExportAction::ModelGltf), None, Some((Kind::Stage, "1")), false)]
#[case::names_requires_client(Action::Export(ExportAction::NamesTsv), None, None, false)]
fn palette_export_import_refusals(
    #[case] action: Action,
    #[case] class: Option<&'static str>,
    #[case] object: Option<(Kind, &'static str)>,
    #[case] refused: bool,
) {
    let selection = Selection {
        client: Some(ClientShown { rom: Some("rom") }),
        file: class.map(|c| FileShown {
            class: c,
            path: "a\\b",
            archive: "a.arc",
        }),
        object,
        stage: StageShown::None,
        filtered: false,
        text_read: true,
    };
    assert_eq!(action.refusal(&selection).is_some(), refused);
}

#[test]
fn export_document_and_batch_emit_inline_enrichment_only_when_resolved() {
    let texts = QuestText::V2(Texts {
        texts: vec![TextData {
            kind: 0,
            msg_gmd_idx: 1,
        }],
    })
    .write(Layout::Pc)
    .expect("qtd writes");
    let messages = GuiMessage::V10302(Package {
        language_id: 1,
        update_time: 0,
        package_name: Text::from("q00000015_00"),
        indices: vec![],
        hash_table: None,
        messages: vec![Text::from("The Arisen"), Text::from("Go to the gate")],
    })
    .write(Layout::Pc)
    .expect("gmd writes");

    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose(
            "quest/q00000015/ui/00_message/quest_info/q00000015_00.gmd",
            messages,
        )
        .archive(
            "quest/q00000015.arc",
            &[
                ArchiveEntry {
                    path: "quest\\q00000015\\ui\\00_param\\quest_text\\q00000015_00",
                    class: "rQuestTextData",
                    bytes: texts,
                },
                ArchiveEntry {
                    path: "param\\adjust",
                    class: "rAdjustParam",
                    bytes: adjust_bytes(2.5),
                },
            ],
        );
    let mut state = open_client_state(&client);

    select_slashed(
        &mut state,
        "quest/q00000015/ui/00_param/quest_text/q00000015_00.qtd",
    );
    let (_, qtd_bytes, _) =
        expect_single_file(export_io::export_document(&state, TextForm::Json).expect("qtd json"));
    let qtd_doc: serde_json::Value = serde_json::from_slice(&qtd_bytes).expect("qtd JSON");
    assert_eq!(qtd_doc.get("enriched"), Some(&serde_json::json!(true)));
    assert_eq!(
        qtd_doc["data"]["class"]["quest_text"]["V2"]["texts"][0]["msg_gmd_idx_text"],
        serde_json::json!("Go to the gate")
    );

    select_slashed(&mut state, "param/adjust.ajp");
    let (_, adj_bytes, _) =
        expect_single_file(export_io::export_document(&state, TextForm::Json).expect("adj json"));
    let adj_doc: serde_json::Value = serde_json::from_slice(&adj_bytes).expect("adj JSON");
    assert!(adj_doc.get("enriched").is_none(), "{adj_doc}");

    let all_entries: Vec<usize> = (0..state.tree.total_entries()).collect();
    let files = expect_folder(
        export_io::export_batch(&state, &all_entries, BatchExportKind::Json).expect("batch json"),
    );
    let batch_qtd: serde_json::Value = serde_json::from_slice(
        files
            .get("quest/q00000015/ui/00_param/quest_text/q00000015_00.qtd.json")
            .expect("batch qtd"),
    )
    .expect("batch qtd JSON");
    assert_eq!(batch_qtd.get("enriched"), Some(&serde_json::json!(true)));
    assert_eq!(
        batch_qtd["data"]["class"]["quest_text"]["V2"]["texts"][0]["msg_gmd_idx_text"],
        serde_json::json!("Go to the gate")
    );
    let batch_adj: serde_json::Value =
        serde_json::from_slice(files.get("param/adjust.ajp.json").expect("batch adj"))
            .expect("batch adj JSON");
    assert!(batch_adj.get("enriched").is_none(), "{batch_adj}");
}
