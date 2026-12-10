//! Tests for stage sidecar export, custom `rGUI` screen export and off-thread rastering, and
//! texture PNG hash sidecars / `Coverage::Alpha` / multi-layer cube PNG import.

use crate::common::{BUILD, at_once, client_of, no_repaint, stage_client};
use ddon_client::core::Resource;
use ddon_client::shader::Shader;
use ddon_client::texture::{Header, Image, ShFactor, Texture};
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::gui_screen::{K, P, ScreenBuilder, blend_alpha_effect};
use ddon_client_test::fixture::model::{effect as model_effect, extra as model_extra};
use ddon_client_test::fixture::stage::STAGE;
use ddon_export::modding::validate::sha256_hex;
use ddon_export::texture::{Coverage, PixelHash, decode_png, encode_rgba_png};
use ddon_gui::edit::key_of_selected;
use ddon_gui::export_io::{self, ExportPayload, TextureLayer};
use ddon_gui::handlers::View2dExtra;
use ddon_gui::model3d::EFFECT_FILE;
use ddon_gui::state::{Job, State};
use ddon_gui::ui::{Explorer, Pane, Request};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const RGBA8: u8 = 7;
const YCCA: u8 = 43;

fn open_state(client: &SyntheticClient) -> State {
    let mut state = State::new(at_once(), no_repaint()).expect("state builds");
    state.open(client_of(
        Arc::new(client.source()),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    state.receive();
    state
}

fn open_explorer(client: &SyntheticClient) -> Harness<'static, Explorer> {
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

fn select_slashed(state: &mut State, slashed: &str) {
    let idx = state
        .tree
        .entries
        .iter()
        .position(|e| e.slashed() == slashed)
        .expect("entry found in tree");
    state.select(idx);
    state.receive();
}

fn effect_bytes() -> Vec<u8> {
    let mut eff = model_effect(&model_extra(vec![], &[]));
    if let Some(Some(object)) = eff.objects.get_mut(2) {
        object.kind = ddon_client::shader::CBUFFER;
    }
    Shader::V33(eff).write(Layout::Pc).expect("effect writes")
}

fn expect_folder(payload: ExportPayload) -> BTreeMap<String, Vec<u8>> {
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

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SidecarClientEntry {
    archive: String,
    entry: String,
    base_sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SidecarPlacedLayout {
    file: String,
    #[serde(flatten)]
    entry: SidecarClientEntry,
    placed: Vec<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SidecarDrawnFile {
    folder: String,
    name: String,
    layer: String,
    #[serde(flatten)]
    entry: SidecarClientEntry,
    written: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageSidecarJson {
    stage: u32,
    layouts: Vec<SidecarPlacedLayout>,
    parts_layouts: Vec<String>,
    drawn: Vec<SidecarDrawnFile>,
}

#[test]
fn stage_export_writes_sidecar_matching_cli_schema_and_file_hashes() {
    let stage = stage_client().loose(EFFECT_FILE, effect_bytes());
    let state = open_state(&stage);
    let files = expect_folder(export_io::export_stage(&state, &STAGE.to_string()).expect("stage"));
    let scene_name = format!("st{STAGE:04}.gltf");
    let sidecar_name = format!("st{STAGE:04}.ddon-stage.json");
    assert!(files.contains_key(&scene_name), "missing {scene_name}");
    let sidecar_bytes = files.get(&sidecar_name).expect("stage sidecar written");
    let sidecar: StageSidecarJson =
        serde_json::from_slice(sidecar_bytes).expect("sidecar matches StageSidecar schema");
    assert_eq!(sidecar.stage, STAGE);
    assert_eq!(sidecar.parts_layouts.len(), 0);
    assert_ne!(sidecar.layouts.len(), 0);
    for layout in &sidecar.layouts {
        assert_ne!(layout.file, "");
        assert_ne!(layout.entry.archive, "");
        assert_ne!(layout.entry.entry, "");
        assert_eq!(layout.entry.base_sha256.len(), 64);
        assert_ne!(layout.placed.len(), 0);
    }
    assert_ne!(sidecar.drawn.len(), 0);
    for drawn in &sidecar.drawn {
        assert_ne!(drawn.entry.archive, "");
        assert_ne!(drawn.entry.entry, "");
        assert_eq!(drawn.entry.base_sha256.len(), 64);
        assert_ne!(drawn.layer, "");
        let gltf_key = format!("{}/{}.gltf", drawn.folder, drawn.name);
        let gltf_bytes = files.get(&gltf_key).expect("drawn gltf present");
        let recorded = drawn
            .written
            .get(&format!("{}.gltf", drawn.name))
            .expect("gltf hash recorded");
        assert_eq!(recorded, &sha256_hex(gltf_bytes));
        let bin_name = format!("{}.bin", drawn.name);
        if let Some(bin_bytes) = files.get(&format!("{}/{bin_name}", drawn.folder)) {
            assert_eq!(
                drawn.written.get(&bin_name).map(String::as_str),
                Some(sha256_hex(bin_bytes).as_str())
            );
        }
    }
}

fn solid_rgba_tex(rgba: [u8; 4]) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(4 * 4 * 4);
    for _ in 0..16 {
        pixels.extend_from_slice(&rgba);
    }
    Texture::V209d(Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 1,
            width: 4,
            height: 4,
            array_count: 1,
            format: RGBA8,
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

fn custom_screen_client() -> SyntheticClient {
    let mut builder = ScreenBuilder::new().view_size([16, 16]);
    builder.instance("Null", "cGUIInstNull", &[], None);
    let root = builder.animation(3, "anim", &[("DEFAULT", 2), ("OPEN", 4)]);
    builder.instance(
        "inst",
        "cGUIInstAnimation",
        &[("AnimationId", P::Int(3))],
        Some(0),
    );
    builder.texture(0, 4.0, 4.0);
    let tex = builder.object(
        root,
        "lang_bg",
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
    builder.keyed(
        tex,
        1,
        "PosX",
        &[K(0, 3, P::Float(0.0)), K(4, 3, P::Float(8.0))],
    );

    let overlay_root = builder.animation(4, "overlay_anim", &[("DEFAULT", 2), ("OPEN", 4)]);
    builder.instance(
        "overlay_node",
        "cGUIInstAnimation",
        &[("AnimationId", P::Int(4))],
        Some(0),
    );
    let _overlay = builder.object(
        overlay_root,
        "overlay_quad",
        "cGUIObjPolygon",
        &[
            ("PosX", P::Float(2.0)),
            ("PosY", P::Float(2.0)),
            ("Size", P::Vector([4.0, 4.0, 0.0, 0.0])),
            ("VertexColor", P::Vector([255.0; 4])),
            ("BlendState", P::InitInt(1)),
        ],
    );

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
        .push(Text::from("ui\\01_hud\\lbl_jpn"));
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
                    path: "ui\\01_hud\\custom",
                    class: "rGUI",
                    bytes: gui_bytes,
                },
                ArchiveEntry {
                    path: "ui\\01_hud\\lbl_jpn",
                    class: "rTexture",
                    bytes: solid_rgba_tex([0, 0, 255, 255]),
                },
                ArchiveEntry {
                    path: "ui\\01_hud\\lbl_eng",
                    class: "rTexture",
                    bytes: solid_rgba_tex([255, 255, 0, 255]),
                },
            ],
        )
}

fn export_screen_pixels(state: &State, extra: &View2dExtra) -> Vec<u8> {
    let payload = export_io::export_screen_png_with(state, extra).expect("screen png exports");
    let ExportPayload::SingleFile { bytes, .. } = payload else {
        assert!(
            matches!(payload, ExportPayload::SingleFile { .. }),
            "expected SingleFile, got {payload:?}"
        );
        return Vec::new();
    };
    decode_png(&bytes).expect("valid png").into_raw()
}

#[test]
fn screen_png_export_respects_custom_sequence_language_and_hidden_nodes() {
    let client = custom_screen_client();
    let mut state = open_state(&client);
    select_slashed(&mut state, "ui/01_hud/custom.gui");

    let mut extra = View2dExtra::default();
    let default_px = export_screen_pixels(&state, &extra);
    assert_eq!(&default_px[0..4], &[0, 0, 255, 255]);
    let overlay_idx = (2 * 16 + 2) * 4;
    assert_eq!(
        &default_px[overlay_idx..overlay_idx + 4],
        &[255, 255, 255, 255]
    );

    extra.gui_language = Some("eng".to_owned());
    let eng_px = export_screen_pixels(&state, &extra);
    assert_eq!(&eng_px[0..4], &[255, 255, 0, 255]);

    extra.gui_hidden.insert("overlay_node".to_owned());
    let hidden_px = export_screen_pixels(&state, &extra);
    assert_eq!(
        &hidden_px[overlay_idx..overlay_idx + 4],
        &[255, 255, 0, 255]
    );

    extra.gui_sequence = "OPEN".to_owned();
    state.view.level = 4;
    let seq_px = export_screen_pixels(&state, &extra);
    assert_eq!(&seq_px[0..4], &[0, 0, 0, 0]);
    let shifted_idx = 8 * 4;
    assert_eq!(&seq_px[shifted_idx..shifted_idx + 4], &[255, 255, 0, 255]);

    let mut harness = open_explorer(&client);
    select_slashed(&mut harness.state_mut().state, "ui/01_hud/custom.gui");
    if let Some(tab) = harness.state().dock().find_tab(&Pane::Picture) {
        let _ = harness.state_mut().dock_mut().set_active_tab(tab);
    }
    harness.run();
    harness.state_mut().handlers.view2d_extra.gui_language = Some("eng".to_owned());
    harness
        .state_mut()
        .handlers
        .view2d_extra
        .gui_hidden
        .insert("overlay_node".to_owned());
    harness.run();
    harness.get_by_label("Export Screen PNG...").click();
    harness.run();
    let req = harness.state_mut().take_request();
    let Some(Request::Export(ExportPayload::SingleFile { bytes, .. })) = req else {
        assert!(
            matches!(req, Some(Request::Export(ExportPayload::SingleFile { .. }))),
            "expected SingleFile, got {req:?}"
        );
        return;
    };
    let exported = decode_png(&bytes).expect("exported screen png").into_raw();
    assert_eq!(exported, hidden_px);
}

#[test]
fn custom_screen_rastering_runs_off_thread_and_cancels_superseded_frames() {
    let client = custom_screen_client();
    let deferred: Arc<Mutex<Vec<Job>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&deferred);
    let spawn: ddon_gui::state::Spawn = Arc::new(move |job| {
        sink.lock().expect("lock").push(job);
    });
    let mut explorer = Explorer::new(spawn, no_repaint()).expect("explorer builds");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 860.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut Explorer| app.ui(ui), explorer);
    harness.step();
    let flush = |harness: &mut Harness<'_, Explorer>| {
        while !deferred.lock().expect("lock").is_empty() {
            let batch: Vec<_> = deferred.lock().expect("lock").drain(..).collect();
            for job in batch {
                job();
            }
            harness.step();
        }
    };
    flush(&mut harness);
    select_slashed(&mut harness.state_mut().state, "ui/01_hud/custom.gui");
    flush(&mut harness);
    if let Some(tab) = harness.state().dock().find_tab(&Pane::Picture) {
        let _ = harness.state_mut().dock_mut().set_active_tab(tab);
    }
    harness.step();
    flush(&mut harness);

    harness.state_mut().handlers.view2d_extra.gui_sequence = "OPEN".to_owned();
    harness.state_mut().state.view.level = 1;
    harness.step();
    assert!(harness.state().state.is_rastering_screen());
    assert!(
        harness
            .state()
            .state
            .active_jobs()
            .iter()
            .any(|j| j.label == "Rastering screen")
    );

    harness.state_mut().state.view.level = 4;
    harness.step();
    let jobs: Vec<_> = deferred.lock().expect("lock").drain(..).collect();
    assert_eq!(jobs.len(), 2);
    for job in jobs {
        job();
    }
    harness.step();
    assert!(!harness.state().state.is_rastering_screen());
}

fn cube_rgba_texture(faces: [[u8; 4]; 6]) -> Vec<u8> {
    let subresources: Vec<Vec<u8>> = faces
        .into_iter()
        .map(|rgba| {
            let mut pixels = Vec::with_capacity(4 * 4 * 4);
            for _ in 0..16 {
                pixels.extend_from_slice(&rgba);
            }
            pixels
        })
        .collect();
    Texture::V209d(Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 6,
            level_count: 1,
            width: 4,
            height: 4,
            array_count: 6,
            format: RGBA8,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: Some(ShFactor {
            r: [0.0; 9],
            g: [0.0; 9],
            b: [0.0; 9],
        }),
        subresources,
    })
    .write(Layout::Pc)
    .expect("cube tex writes")
}

fn ycca_texture() -> Vec<u8> {
    let mut block = vec![240, 240, 0, 0, 0, 0, 0, 0];
    block.extend([0x10, 0x7c, 0x00, 0x7c, 0x55, 0x55, 0x55, 0x55]);
    Texture::V209d(Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 1,
            width: 8,
            height: 4,
            array_count: 1,
            format: YCCA,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![block.repeat(2)],
    })
    .write(Layout::Pc)
    .expect("YCCA texture writes")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PngSidecarJson {
    pixels_sha256: PixelHash,
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "end-to-end fixture testing single-layer, alpha-coverage, and cube-map PNG round-trips together"
)]
fn texture_png_sidecar_byte_identical_reimport_coverage_alpha_and_multilayer() {
    let single_tex = solid_rgba_tex([12, 34, 56, 255]);
    let cube_tex = cube_rgba_texture([
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 0, 255],
        [0, 255, 255, 255],
        [255, 0, 255, 255],
    ]);
    let ycca_tex = ycca_texture();
    let client = SyntheticClient::pc(BuildNumber::new(BUILD)).archive(
        "tex/bundle.arc",
        &[
            ArchiveEntry {
                path: "tex\\single",
                class: "rTexture",
                bytes: single_tex.clone(),
            },
            ArchiveEntry {
                path: "tex\\cube",
                class: "rTexture",
                bytes: cube_tex.clone(),
            },
            ArchiveEntry {
                path: "tex\\font_page",
                class: "rTexture",
                bytes: ycca_tex.clone(),
            },
        ],
    );

    let mut state = open_state(&client);
    select_slashed(&mut state, "tex/single.tex");
    let payload = export_io::export_texture_png(&state).expect("single png");
    let ExportPayload::SingleFile {
        default_name,
        bytes: single_png,
        sidecars,
        ..
    } = payload
    else {
        assert!(matches!(payload, ExportPayload::SingleFile { .. }));
        return;
    };
    assert_eq!(default_name, "single.png");
    let sidecar_bytes = sidecars
        .get("single.png.json")
        .expect("<png>.json sidecar written");
    let parsed: PngSidecarJson =
        serde_json::from_slice(sidecar_bytes).expect("sidecar matches schema");
    let decoded = decode_png(&single_png).expect("valid png");
    assert_eq!(parsed.pixels_sha256, PixelHash::of(&decoded));

    let key = key_of_selected(state.selected.as_ref().expect("selected"));
    let unchanged = export_io::import_texture_layers(
        key,
        Layout::Pc,
        &single_tex,
        "single.png",
        &[TextureLayer {
            bytes: &single_png,
            sidecar: Some(sidecar_bytes),
        }],
        Coverage::Colour,
    )
    .expect("unchanged re-import");
    assert_eq!(unchanged.bytes, single_tex);

    select_slashed(&mut state, "tex/cube.tex");
    let cube_files = expect_folder(export_io::export_texture_png(&state).expect("cube png"));
    let mut cube_layers = Vec::new();
    for face in 0..6 {
        let png_name = format!("cube_{face}.png");
        let sidecar_name = format!("{png_name}.json");
        let png = cube_files.get(&png_name).expect("face png");
        let json = cube_files.get(&sidecar_name).expect("face json");
        cube_layers.push(TextureLayer {
            bytes: png,
            sidecar: Some(json),
        });
    }
    let cube_key = key_of_selected(state.selected.as_ref().expect("selected"));
    let unchanged_cube = export_io::import_texture_layers(
        cube_key.clone(),
        Layout::Pc,
        &cube_tex,
        "cube_0.png",
        &cube_layers,
        Coverage::Colour,
    )
    .expect("cube unchanged re-import");
    assert_eq!(unchanged_cube.bytes, cube_tex);

    let edited_face = encode_rgba_png(4, 4, vec![42u8; 4 * 4 * 4]).expect("edited face encodes");
    cube_layers[2].bytes = &edited_face;
    let modified_cube = export_io::import_texture_layers(
        cube_key,
        Layout::Pc,
        &cube_tex,
        "cube_0.png",
        &cube_layers,
        Coverage::Colour,
    )
    .expect("cube modified import");
    assert_ne!(modified_cube.bytes, cube_tex);

    select_slashed(&mut state, "tex/font_page.tex");
    let alpha_payload =
        export_io::export_texture_png_with(&state, Coverage::Alpha).expect("alpha png");
    let ExportPayload::SingleFile {
        bytes: alpha_png,
        sidecars: alpha_sidecars,
        ..
    } = alpha_payload
    else {
        assert!(matches!(alpha_payload, ExportPayload::SingleFile { .. }));
        return;
    };
    let alpha_decoded = decode_png(&alpha_png).expect("alpha png decodes");
    assert_eq!(&alpha_decoded.as_raw()[0..3], &[255, 255, 255]);
    let alpha_sidecar = alpha_sidecars
        .get("font_page.png.json")
        .expect("alpha sidecar");
    let ycca_key = key_of_selected(state.selected.as_ref().expect("selected"));
    let unchanged_alpha = export_io::import_texture_layers(
        ycca_key,
        Layout::Pc,
        &ycca_tex,
        "font_page.png",
        &[TextureLayer {
            bytes: &alpha_png,
            sidecar: Some(alpha_sidecar),
        }],
        Coverage::Alpha,
    )
    .expect("alpha unchanged re-import");
    assert_eq!(unchanged_alpha.bytes, ycca_tex);

    let mut harness = open_explorer(&client);
    select_slashed(&mut harness.state_mut().state, "tex/font_page.tex");
    if let Some(tab) = harness.state().dock().find_tab(&Pane::Picture) {
        let _ = harness.state_mut().dock_mut().set_active_tab(tab);
    }
    harness.run();
    harness.get_by_label("Coverage").click();
    harness.run();
    harness.get_by_label("Alpha").click();
    harness.run();
    assert_eq!(
        harness.state().handlers.view2d_extra.texture_coverage,
        Coverage::Alpha
    );
}

#[rstest]
#[case::underscore("sky_0.png", 6, Some(&["sky_0.png", "sky_1.png", "sky_2.png", "sky_3.png", "sky_4.png", "sky_5.png"][..]))]
#[case::dotted("sky.0.png", 2, Some(&["sky.0.png", "sky.1.png"][..]))]
#[case::single("sky_0.png", 1, None)]
#[case::non_zero("sky_1.png", 6, None)]
fn texture_layer_names_resolves_siblings(
    #[case] first: &str,
    #[case] count: usize,
    #[case] expected: Option<&[&str]>,
) {
    let actual = export_io::texture_layer_names(first, count);
    let expected = expected.map(|items| items.iter().map(|s| (*s).to_owned()).collect());
    assert_eq!(actual, expected);
}
