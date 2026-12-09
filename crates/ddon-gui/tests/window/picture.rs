//! The 2D tab: a texture's levels and layers and a font's pages with their glyph boxes, each
//! decoded through the library, a refusal shown with its reason, the channels and the view's
//! zoom; and the tab driven by its labels, its image uploaded once until what it shows
//! changes.

use crate::common::{BUILD, at_once, client_of, no_repaint};
use ddon_client::core::Resource;
use ddon_client::gui_font::{Font, FontChar, GuiFont};
use ddon_client::tbl2::types::F32;
use ddon_client::texture::{Header, Image, ShFactor, TYPE_CUBE, Texture};
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{ArchiveEntry, material_file};
use ddon_client_test::fixture::gui_screen::{K, P, ScreenBuilder, blend_alpha_effect};
use ddon_gui::picture::{Channels, GlyphBox, Picture, Rgba, View, ZOOM};
use ddon_gui::state::State;
use ddon_gui::ui::Explorer;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;
use std::sync::Arc;

/// `nDraw::FORMAT_TYPE`'s `R8G8B8A8_UNORM`, `BC1_UNORM` and `BCX_YCCA_SRGB`.
const RGBA8: u8 = 7;
const BC1: u8 = 19;
const YCCA: u8 = 43;

/// The 2×2 image's pixels: red, green, blue, and white at half alpha.
const PIXELS: [u8; 16] = [
    255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 128,
];

fn header(format: u8, width: u16, height: u16, levels: u8, layers: u8) -> Header {
    Header {
        attr: 0,
        prebias: 0,
        kind: if layers == 6 { TYPE_CUBE } else { 2 },
        level_count: levels,
        width,
        height,
        array_count: layers,
        format,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    }
}

fn file(header: Header, subresources: Vec<Vec<u8>>) -> Vec<u8> {
    let cube = header.kind == TYPE_CUBE;
    Texture::V209d(Image {
        header,
        sh_factor: cube.then_some(ShFactor {
            r: [0.0; 9],
            g: [0.0; 9],
            b: [0.0; 9],
        }),
        subresources,
    })
    .write(Layout::Pc)
    .expect("the texture writes")
}

/// A texture of version 0x20ee, which has no layout: the BC1 texture with its version's low
/// byte changed.
fn kept() -> Vec<u8> {
    let mut bytes = ddon_client_test::fixture::archive::texture();
    bytes[4] = 0xee;
    bytes
}

/// A BC1 block of one colour (RGB 5:6:5).
fn bc1(color: u16) -> Vec<u8> {
    let [low, high] = color.to_le_bytes();
    vec![low, high, low, high, 0, 0, 0, 0]
}

/// The font's one page, 8×4, every texel's coverage the same.
fn page() -> Vec<u8> {
    let mut block = vec![240, 240, 0, 0, 0, 0, 0, 0];
    block.extend([0x10, 0x7c, 0x00, 0x7c, 0x55, 0x55, 0x55, 0x55]);
    file(header(YCCA, 8, 4, 1, 1), vec![block.repeat(2)])
}

/// A font of one page holding two glyphs, its page at `path` with its number and extension.
fn font(path: &str) -> GuiFont {
    GuiFont::V10C06(font_of(path))
}

/// [`font`]'s layout.
fn font_of(path: &str) -> Font {
    let glyph = |code: u32, u: u16| FontChar {
        code,
        texture_index: 0,
        u,
        v: 0,
        tw: 3,
        th: 4,
        w: 4,
        ..FontChar::default()
    };
    Font {
        attr: 0,
        suffix: 0,
        font_type: 1,
        font_size: 12,
        texture_num: 1,
        max_ascent: 7.25,
        max_descent: 1.5,
        descents: vec![F32(0.0)],
        texture_path: Text::from(path),
        chars: vec![glyph(0x41, 0), glyph(0x42, 4)],
        dynamic: None,
    }
}

/// The font's pages' path, before each page's number.
const PAGE: &str = "ui\\00_font\\test_font";

/// The font's page's path in its archive, without the extension.
fn page_path() -> String {
    let path = font_of(PAGE).page_paths()[0].clone();
    let path = String::from_utf8_lossy(path.as_bytes()).into_owned();
    path.rsplit_once('.').expect("an extension").0.to_owned()
}

/// A client of every picture: `pic/a.arc` holds the textures and the font with its page; the
/// font in `pic/b.arc` names a page no archive holds.
fn client() -> SyntheticClient {
    let written = |page: &str| font(page).write(Layout::Pc).expect("the font writes");
    let page_path = page_path();
    let entries = vec![
        ArchiveEntry {
            path: "tex\\rgba",
            class: "rTexture",
            bytes: file(header(RGBA8, 2, 2, 1, 1), vec![PIXELS.to_vec()]),
        },
        ArchiveEntry {
            path: "tex\\chain",
            class: "rTexture",
            bytes: file(
                header(BC1, 8, 4, 2, 1),
                vec![bc1(0xf800).repeat(2), bc1(0x07e0)],
            ),
        },
        ArchiveEntry {
            path: "tex\\cube",
            class: "rTexture",
            bytes: file(header(BC1, 4, 4, 1, 6), vec![bc1(0x001f); 6]),
        },
        ArchiveEntry {
            path: "tex\\unknown_format",
            class: "rTexture",
            bytes: file(header(99, 4, 4, 1, 1), vec![bc1(0)]),
        },
        ArchiveEntry {
            path: "tex\\kept",
            class: "rTexture",
            bytes: kept(),
        },
        ArchiveEntry {
            path: "ui\\00_font\\test_font",
            class: "rGUIFont",
            bytes: written(PAGE),
        },
        ArchiveEntry {
            path: &page_path,
            class: "rTexture",
            bytes: page(),
        },
        ArchiveEntry {
            path: "obj\\m01",
            class: "rMaterial",
            bytes: material_file(&[]),
        },
    ];
    SyntheticClient::pc(BuildNumber::new(BUILD))
        .archive("pic/a.arc", &entries)
        .archive(
            "pic/c.arc",
            &[ArchiveEntry {
                path: r"ui\01_hud\gauge",
                class: "rGUI",
                bytes: screen(),
            }],
        )
        .loose("usershader/DDOShaderPackage.mfx", blend_alpha_effect())
        .archive(
            "pic/b.arc",
            &[
                ArchiveEntry {
                    path: "ui\\00_font\\lone_font",
                    class: "rGUIFont",
                    bytes: written("ui\\00_font\\no_page"),
                },
                ArchiveEntry {
                    path: "ui\\00_font\\pageless",
                    class: "rGUIFont",
                    bytes: GuiFont::V10C06(Font {
                        texture_num: 0,
                        ..font_of(PAGE)
                    })
                    .write(Layout::Pc)
                    .expect("the font writes"),
                },
            ],
        )
}

fn opened() -> State {
    let mut state = State::new(at_once(), no_repaint()).expect("the cipher keys");
    state.open(client_of(
        Arc::new(client().source()),
        VersionList::Absent,
        None,
    ));
    state.receive();
    state
}

fn at(state: &State, path: &str) -> usize {
    state
        .tree
        .entries
        .iter()
        .position(|entry| entry.slashed() == path)
        .expect("the tree holds the path")
}

/// `path` selected and its picture read: the picture, and the shown level's images.
fn pictured(path: &str) -> (State, Option<Result<Arc<Picture>, String>>) {
    let mut state = opened();
    state.select(at(&state, path));
    state.receive();
    state.want_picture();
    state.receive();
    let picture = state.picture.clone().expect("the picture is read");
    (state, picture)
}

fn images(state: &State) -> Vec<Rgba> {
    let (_, images) = state.images.clone().expect("the level is decoded");
    images.expect("the level decodes").as_ref().clone()
}

fn sizes(images: &[Rgba]) -> Vec<(u32, u32)> {
    images
        .iter()
        .map(|image| (image.width, image.height))
        .collect()
}

/// A 16×16 screen whose `DEFAULT` sequence of 10 frames moves a white 4×4 polygon from x 0 to
/// x 10.
fn screen() -> Vec<u8> {
    let mut builder = ScreenBuilder::new().view_size([16, 16]);
    builder.instance("Null", "cGUIInstNull", &[], None);
    let root = builder.animation(3, "anim", &[("DEFAULT", 10)]);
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
        &[K(0, 3, P::Float(0.0)), K(10, 3, P::Float(10.0))],
    );
    builder.bytes()
}

/// The screen at frame 0 and 10: the polygon's left edge drawn white, the pixel left of it
/// clear.
#[rstest]
#[case::first(0, 0)]
#[case::last(10, 10)]
fn a_screen_shows_each_frame_of_its_sequence(#[case] frame: u32, #[case] left: usize) {
    let (mut state, picture) = pictured("ui/01_hud/gauge.gui");
    let picture = picture.expect("a screen").expect("it draws");
    assert_eq!(picture.summary(), "DEFAULT 16×16, frames 0 to 10");
    state.show_level(frame);
    state.receive();
    let image = &images(&state)[0];
    let pixel = |x: usize| image.pixels[(16 * 2 + x) * 4..(16 * 2 + x) * 4 + 4].to_vec();
    assert_eq!(pixel(left), [255; 4]);
    if let Some(before) = left.checked_sub(1) {
        assert_eq!(pixel(before), [0; 4]);
    }
}

#[test]
fn a_2x2_rgba_texture_shows_its_pixels() {
    let (state, picture) = pictured("tex/rgba.tex");
    let picture = picture.expect("a texture").expect("it decodes");
    assert_eq!(picture.summary(), "R8G8B8A8_UNORM 2×2, 1 levels, 1 layers");
    let shown = images(&state);
    assert_eq!(sizes(&shown), [(2, 2)]);
    assert_eq!(shown[0].pixels, PIXELS);
}

#[test]
fn a_mip_chain_shows_each_level() {
    let (mut state, picture) = pictured("tex/chain.tex");
    let picture = picture.expect("a texture").expect("it decodes");
    assert_eq!(picture.levels(), 2);
    let first = images(&state);
    assert_eq!(sizes(&first), [(8, 4)]);
    assert_eq!(first[0].pixels[..4], [255, 0, 0, 255]);
    state.show_level(1);
    state.receive();
    let second = images(&state);
    assert_eq!(sizes(&second), [(4, 2)]);
    assert_eq!(second[0].pixels[..4], [0, 255, 0, 255]);
    assert_eq!(state.view.level, 1);
    state.show_level(2);
    state.receive();
    assert_eq!(state.view.level, 1, "no level past the chain");
}

#[test]
fn a_cube_shows_its_six_faces() {
    let (state, picture) = pictured("tex/cube.tex");
    let picture = picture.expect("a texture").expect("it decodes");
    assert_eq!(sizes(&images(&state)), [(4, 4); 6]);
    let faces: Vec<String> = (0..6).map(|at| picture.layer_name(at)).collect();
    assert_eq!(faces, ["+X", "-X", "+Y", "-Y", "+Z", "-Z"]);
    assert_eq!(picture.summary(), "BC1_UNORM 4×4, 1 levels, 6 faces");
}

#[test]
fn a_font_page_shows_its_two_glyphs() {
    let (state, picture) = pictured("ui/00_font/test_font.gfd");
    let picture = picture.expect("a font").expect("its page reads");
    assert_eq!(sizes(&images(&state)), [(8, 4)]);
    let boxes = |code, x| GlyphBox {
        code,
        x,
        y: 0,
        width: 3,
        height: 4,
    };
    assert_eq!(picture.glyphs(0), [boxes(0x41, 0), boxes(0x42, 4)]);
    assert_eq!(picture.summary(), "1 pages, 2 glyphs");
    assert!(picture.layer_name(0).starts_with("page 0: test_font_00"));
}

#[rstest]
#[case::a_format_the_library_does_not_decode("tex/unknown_format.tex", "99")]
#[case::a_version_kept_as_bytes("tex/kept.tex", "version 0x20ee has no layout here")]
#[case::a_font_whose_page_is_absent("ui/00_font/lone_font.gfd", "is not in the client")]
#[case::a_font_that_names_no_page("ui/00_font/pageless.gfd", "the font names no texture page")]
fn a_refusal_shows_its_reason(#[case] path: &str, #[case] reason: &str) {
    let (_, picture) = pictured(path);
    let why = picture
        .expect("a class the tab shows")
        .err()
        .expect("refused");
    assert!(why.contains(reason), "{why}");
}

#[test]
fn a_class_without_an_image_has_no_picture() {
    let (_, picture) = pictured("obj/m01.mrl");
    assert!(picture.is_none());
}

#[rstest]
#[case::every_channel(Channels::default(), PIXELS)]
#[case::no_red(Channels { red: false, ..Channels::default() }, [0, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 0, 255, 255, 128])]
#[case::no_green(Channels { green: false, ..Channels::default() }, [255, 0, 0, 255, 0, 0, 0, 255, 0, 0, 255, 255, 255, 0, 255, 128])]
#[case::no_blue(Channels { blue: false, ..Channels::default() }, [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 0, 255, 255, 255, 0, 128])]
#[case::no_alpha(Channels { alpha: false, ..Channels::default() }, [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255])]
fn the_channels_turned_off_are_taken_out(#[case] channels: Channels, #[case] expected: [u8; 16]) {
    let image = Rgba {
        width: 2,
        height: 2,
        pixels: PIXELS.to_vec(),
    };
    assert_eq!(channels.apply(&image).pixels, expected);
}

#[rstest]
#[case::in_once(2.0, 2.0)]
#[case::past_the_largest(1_000.0, ZOOM.1)]
#[case::past_the_smallest(0.000_1, ZOOM.0)]
fn the_zoom_stays_within_its_bounds(#[case] factor: f32, #[case] zoom: f32) {
    let mut view = View {
        pan: [10.0, -4.0],
        ..View::default()
    };
    view.zoom_by(factor);
    assert!((view.zoom - zoom).abs() < f32::EPSILON, "{}", view.zoom);
    assert!(
        (view.pan[0] - 10.0 * zoom).abs() < 1e-3,
        "the pan scales with the zoom"
    );
}

#[rstest]
#[case::a_small_image_grows((2, 2), [100.0, 50.0], 25.0)]
#[case::a_wide_image_fits_its_width((400, 100), [200.0, 200.0], 0.5)]
#[case::an_empty_space((64, 64), [0.0, 0.0], ZOOM.0)]
fn fit_fills_the_canvas(#[case] size: (u32, u32), #[case] space: [f32; 2], #[case] zoom: f32) {
    let mut view = View {
        pan: [3.0, 3.0],
        ..View::default()
    };
    view.fit(size, space);
    assert!((view.zoom - zoom).abs() < f32::EPSILON, "{}", view.zoom);
    assert_eq!(view.pan, [0.0; 2]);
}

/// The window over the pictures' client.
fn window() -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("the cipher keys");
    explorer.state.open(client_of(
        Arc::new(client().source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1200.0, 800.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run();
    harness
}

/// `path` selected through the state, then the 2D tab shown.
fn shown_in_2d(harness: &mut Harness<'static, Explorer>, path: &str) {
    let entry = at(&harness.state().state, path);
    harness.state_mut().state.select(entry);
    harness.run();
    harness.get_by_label("2D").click();
    harness.run();
}

#[test]
fn the_2d_tab_uploads_once_until_what_it_shows_changes() {
    let mut harness = window();
    shown_in_2d(&mut harness, "tex/rgba.tex");
    harness.get_by_label("R8G8B8A8_UNORM 2×2, 1 levels, 1 layers");
    harness.get_by_role_and_label(Role::Image, "Image");
    let unnamed: Vec<String> = harness
        .unnamed_widgets()
        .into_iter()
        .filter(|widget| !widget.starts_with("Splitter"))
        .collect();
    assert_eq!(unnamed, Vec::<String>::new());
    assert_eq!(harness.state().uploads(), 1);
    harness.run();
    assert_eq!(
        harness.state().uploads(),
        1,
        "an unchanged frame uploads nothing"
    );
    harness.get_by_label("R").click();
    harness.run();
    assert!(!harness.state().state.view.channels.red);
    assert_eq!(harness.state().uploads(), 2);
    harness.get_by_label("Linear").click();
    harness.run();
    assert_eq!(harness.state().uploads(), 3);
    harness.get_by_label("Fit").click();
    harness.run();
    assert!(
        harness.state().state.view.zoom > 1.0,
        "a 2×2 image grows to fit"
    );
    harness.get_by_label("1:1").click();
    harness.run();
    assert!((harness.state().state.view.zoom - 1.0).abs() < f32::EPSILON);
    assert_eq!(harness.state().uploads(), 3, "zoom draws the same texture");
}

#[rstest]
#[case::a_cube("tex/cube.tex", "Layer")]
#[case::a_font("ui/00_font/test_font.gfd", "Glyph boxes")]
#[case::a_screen_with_its_frame_slider("ui/01_hud/gauge.gui", "frames 0 to 10")]
#[case::a_refusal(
    "tex/kept.tex",
    "Refused: version 0x20ee has no layout here and is kept as bytes"
)]
fn the_2d_tab_shows_what_each_record_has(#[case] path: &str, #[case] shown: &str) {
    let mut harness = window();
    shown_in_2d(&mut harness, path);
    harness.get_by_label_contains(shown);
}

#[test]
fn the_2d_tab_picks_a_level() {
    let mut harness = window();
    shown_in_2d(&mut harness, "tex/chain.tex");
    harness.get_by_label("Level").click();
    harness.run();
    harness.get_by_label("1").click();
    harness.run();
    assert_eq!(harness.state().state.view.level, 1);
    assert_eq!(harness.state().uploads(), 2);
}

fn solid_rgba_texture(rgba: [u8; 4]) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(4 * 4 * 4);
    for _ in 0..16 {
        pixels.extend_from_slice(&rgba);
    }
    file(header(RGBA8, 4, 4, 1, 1), vec![pixels])
}

fn textured_screen(paths: &[&str]) -> Vec<u8> {
    let mut builder = ScreenBuilder::new().view_size([16, 16]);
    builder.instance("Null", "cGUIInstNull", &[], None);
    let root = builder.animation(3, "anim", &[("DEFAULT", 0)]);
    builder.instance(
        "inst",
        "cGUIInstAnimation",
        &[("AnimationId", P::Int(3))],
        Some(0),
    );
    for (idx, _) in paths.iter().enumerate() {
        let id = u32::try_from(idx).expect("few");
        builder.texture(id, 4.0, 4.0);
        let obj_name = format!("tex_{idx}");
        builder.object(
            root,
            &obj_name,
            "cGUIObjTexture",
            &[
                ("PosX", P::Float(0.0)),
                ("PosY", P::Float(0.0)),
                ("Size", P::Vector([16.0, 16.0, 0.0, 0.0])),
                ("Texture", P::Int(i32::try_from(id).expect("few"))),
                ("mTextureRect", P::Vector([0.0, 0.0, 4.0, 4.0])),
                ("BlendState", P::InitInt(1)),
            ],
        );
    }
    let mut built = builder.build();
    for (idx, path) in paths.iter().enumerate() {
        let offset = built
            .sections
            .strings
            .iter()
            .map(|s| s.as_bytes().len() + 1)
            .sum::<usize>();
        built.sections.strings.push(Text::from(*path));
        built.sections.textures[idx].path_offset = u32::try_from(offset).expect("small");
    }
    ddon_client::gui::Gui::V21f13(Box::new(built))
        .write(Layout::Pc)
        .expect("screen writes")
}

#[test]
fn screen_2d_prefers_common_gui_archive_over_launcher() {
    let hud_only = textured_screen(&["ui\\01_hud\\hud00_ID"]);
    let hud_client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose("usershader/DDOShaderPackage.mfx", blend_alpha_effect())
        .archive(
            "launcher/ui/l_uGUITitle.arc",
            &[ArchiveEntry {
                path: "ui\\01_hud\\hud00_ID",
                class: "rTexture",
                bytes: solid_rgba_texture([255, 0, 0, 255]),
            }],
        )
        .archive(
            "ui/gui_cmn.arc",
            &[ArchiveEntry {
                path: "ui\\01_hud\\hud00_ID",
                class: "rTexture",
                bytes: solid_rgba_texture([0, 255, 0, 255]),
            }],
        )
        .archive(
            "ui/uGUIGaugeExp.arc",
            &[ArchiveEntry {
                path: "ui\\01_hud\\hud_only",
                class: "rGUI",
                bytes: hud_only,
            }],
        );
    let (hud_records, hud_tree) = crate::common::records_of(&hud_client);
    let hud_entry = hud_tree
        .entries
        .iter()
        .find(|e| e.slashed() == "ui/01_hud/hud_only.gui")
        .expect("hud_only")
        .clone();
    let hud_selected = ddon_gui::content::Selected {
        entry: hud_entry,
        archive: "ui/uGUIGaugeExp.arc".to_owned(),
        bytes: Ok(Arc::new(Vec::new())),
    };
    let hud_bytes = hud_records
        .read_held(&hud_selected.entry.held)
        .expect("read");
    let hud_pic =
        ddon_gui::screen2d::screen(&hud_selected, &hud_bytes, &hud_records).expect("hud screen");
    let hud_img = hud_pic.images(0).expect("render");
    assert_eq!(&hud_img[0].pixels[0..4], &[0, 255, 0, 255]);
}

#[test]
fn screen_2d_switches_language_variant() {
    let gui_bytes = textured_screen(&["ui\\01_hud\\lbl_jpn"]);
    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose("usershader/DDOShaderPackage.mfx", blend_alpha_effect())
        .archive(
            "ui/uGUIGaugeExp.arc",
            &[
                ArchiveEntry {
                    path: "ui\\01_hud\\gauge_exp",
                    class: "rGUI",
                    bytes: gui_bytes,
                },
                ArchiveEntry {
                    path: "ui\\01_hud\\lbl_jpn",
                    class: "rTexture",
                    bytes: solid_rgba_texture([0, 0, 255, 255]),
                },
                ArchiveEntry {
                    path: "ui\\01_hud\\lbl_eng",
                    class: "rTexture",
                    bytes: solid_rgba_texture([255, 255, 0, 255]),
                },
            ],
        );

    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("cipher");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1200.0, 800.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run();
    shown_in_2d(&mut harness, "ui/01_hud/gauge_exp.gui");

    let picture = Arc::clone(
        harness
            .state()
            .state
            .picture
            .as_ref()
            .and_then(|p| p.as_ref())
            .expect("screen picture")
            .as_ref()
            .expect("screen built"),
    );
    let screen = match picture.as_ref() {
        Picture::Screen(screen) => Some(screen),
        _ => None,
    }
    .expect("expected Screen");
    let default_img = (screen.render)("DEFAULT", 0, &[], None).expect("default lang");
    assert_eq!(&default_img.pixels[0..4], &[0, 0, 255, 255]);

    harness.get_by_label("Language").click();
    harness.run();
    harness.get_by_label("eng").click();
    harness.run();
    assert_eq!(
        harness
            .state()
            .handlers
            .view2d_extra
            .gui_language
            .as_deref(),
        Some("eng")
    );
    let eng_img = (screen.render)("DEFAULT", 0, &[], Some("eng")).expect("eng lang");
    assert_eq!(&eng_img.pixels[0..4], &[255, 255, 0, 255]);
}
