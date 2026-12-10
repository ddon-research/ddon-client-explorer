//! Editable GUI document export, value edits, count-changing rebuilds, sprite cutting, and
//! refusals.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::Resource;
use ddon_client::gui::Gui;
use ddon_client::gui::values::{Horizontal, Vertical};
use ddon_client::tbl2::types::F32;
use ddon_client::{Layout, Text};
use ddon_client_test::fixture::gui_screen::{K, P, ScreenBuilder};
use ddon_export::gui::{
    AlignmentValue, GuiDocument, GuiError, ImportKind, KeyDoc, KeyMode, KeyedParamDoc, ObjectDoc,
    ParamType, ParamValueDoc, SequenceDoc, TextureDoc, cut_sprites, export_document,
    import_document, need_counters,
};
use image::{Rgba, RgbaImage};
use rstest::rstest;
use std::collections::BTreeMap;

fn sample_screen_bytes() -> Vec<u8> {
    let mut builder = ScreenBuilder::new().view_size([1280, 720]);
    builder.texture(1, 32.0, 32.0);
    builder.instance("Null", "cGUIInstNull", &[], None);
    let root = builder.animation(3, "anim", &[("DEFAULT", 99)]);
    builder.instance(
        "inst",
        "cGUIInstAnimation",
        &[("AnimationId", P::Int(3))],
        Some(0),
    );
    let panel = builder.object(
        root,
        "panel",
        "cGUIObjPolygon",
        &[
            ("PosX", P::Float(10.0)),
            ("PosY", P::Float(10.0)),
            ("Size", P::Vector([64.0, 32.0, 0.0, 0.0])),
            ("VertexColor", P::Vector([255.0, 255.0, 255.0, 255.0])),
            ("Visible", P::Bool(true)),
            ("ControlPoint", P::InitInt(5)),
        ],
    );
    let icon = builder.object(
        panel,
        "icon",
        "cGUIObjTexture",
        &[
            ("Texture", P::Int(1)),
            ("mTextureRect", P::Vector([0.0, 0.0, 8.0, 8.0])),
            ("Visible", P::Bool(true)),
        ],
    );
    builder.keyed(
        icon,
        0,
        "PosX",
        &[K(0, 3, P::Float(0.0)), K(99, 0, P::Float(100.0))],
    );
    builder.bytes()
}

fn export_sample() -> (Vec<u8>, GuiDocument) {
    let bytes = sample_screen_bytes();
    let doc = export_document(&bytes, Layout::Pc, None).expect("exports");
    (bytes, doc)
}

#[test]
fn unedited_document_imports_byte_identical_through_json() {
    let (bytes, doc) = export_sample();
    let json = serde_json::to_vec(&doc).expect("serializes");
    let parsed: GuiDocument = serde_json::from_slice(&json).expect("deserializes");
    let imported = import_document(&bytes, &parsed, Layout::Pc).expect("imports");
    assert_eq!(imported.kind, ImportKind::Identical);
    assert_eq!(imported.bytes, bytes);
}

#[test]
fn value_edits_preserve_shared_pool_entries_and_align_sections() {
    let (bytes, mut doc) = export_sample();
    let panel = &mut doc.animations[0].objects[0].children[0];
    // Move PosX (originally shared with PosY = 10.0) and recolour VertexColor, toggle Visible,
    // and change ControlPoint.
    panel.init_params[0].value = ParamValueDoc::Float(F32(25.0));
    panel.init_params[3].value = ParamValueDoc::Vector([10.0, 20.0, 30.0, 255.0].map(F32));
    panel.init_params[4].value = ParamValueDoc::Bool(false);
    panel.init_params[5].value = ParamValueDoc::Alignment(AlignmentValue {
        horizontal: Horizontal::Right,
        vertical: Vertical::Bottom,
    });
    // Also edit a keyed value on `icon`.
    let icon = &mut panel.children[0];
    icon.sequences[0].params[0].keys[1].value = Some(ParamValueDoc::Float(F32(150.0)));

    let imported = import_document(&bytes, &doc, Layout::Pc).expect("imports");
    assert_eq!(imported.kind, ImportKind::ValuesEdited);
    assert_ne!(imported.bytes, bytes);

    // Re-export and check exact edits + untouched shared PosY = 10.0.
    let reexported = export_document(&imported.bytes, Layout::Pc, None).expect("re-exports");
    let re_panel = &reexported.animations[0].objects[0].children[0];
    assert_eq!(
        re_panel.init_params[0].value,
        ParamValueDoc::Float(F32(25.0))
    );
    assert_eq!(
        re_panel.init_params[1].value,
        ParamValueDoc::Float(F32(10.0))
    );
    assert_eq!(
        re_panel.init_params[3].value,
        ParamValueDoc::Vector([10.0, 20.0, 30.0, 255.0].map(F32))
    );
    assert_eq!(re_panel.init_params[4].value, ParamValueDoc::Bool(false));
    assert_eq!(
        re_panel.init_params[5].value,
        ParamValueDoc::Alignment(AlignmentValue {
            horizontal: Horizontal::Right,
            vertical: Vertical::Bottom,
        })
    );
    assert_eq!(
        re_panel.children[0].sequences[0].params[0].keys[1].value,
        Some(ParamValueDoc::Float(F32(150.0)))
    );
}

#[test]
fn count_changing_edits_rebuild_indices_and_need_counters() {
    let (bytes, mut doc) = export_sample();
    let base_need = doc.need_counters.expect("need counters");
    assert_eq!(base_need.obj_polygon, 1);
    assert_eq!(base_need.obj_texture, 1);
    assert_eq!(base_need.obj_root, 1);

    // 1. Add a key to `icon`'s PosX animation.
    let icon = &mut doc.animations[0].objects[0].children[0].children[0];
    icon.sequences[0].params[0].keys.push(KeyDoc {
        frame: 120,
        mode: KeyMode::Linear,
        value: Some(ParamValueDoc::Float(F32(200.0))),
        curve: None,
        curve_offset: None,
    });
    // 2. Add a second keyed param on `icon` (`Alpha`).
    icon.sequences[0].params.push(KeyedParamDoc {
        name: Some(Text::from("PosY")),
        param_type: ParamType::Float,
        parent_id: 0,
        inline_value: None,
        keys: vec![KeyDoc {
            frame: 0,
            mode: KeyMode::Constant,
            value: Some(ParamValueDoc::Float(F32(5.0))),
            curve: None,
            curve_offset: None,
        }],
        pool_ref: None,
    });
    // 3. Add a sequence to the animation (objects without an entry get an empty ObjSequence).
    doc.animations[0].sequences.push(SequenceDoc {
        id: 2,
        name: Some(Text::from("FADE_IN")),
        frame_count: 30,
    });
    // 4. Add a new polygon object under `panel`.
    let panel = &mut doc.animations[0].objects[0].children[0];
    panel.children.push(ObjectDoc {
        id: 99,
        name: Some(Text::from("added_poly")),
        class: "cGUIObjPolygon".to_owned(),
        dti_id: None,
        init_params: vec![],
        sequences: vec![],
        extend: None,
        children: vec![],
    });
    // 5. Add a texture record.
    doc.resources.textures.push(TextureDoc {
        id: 2,
        name: Some(Text::from("added_tex")),
        path: Some(Text::from("ui\\added_tex")),
        resolved: None,
        rtype: 0,
        resize: false,
        rect: [0, 0, 16, 16],
        clamp: [0.0, 0.0, 1.0, 1.0],
        inv_size: [1.0 / 16.0, 1.0 / 16.0],
    });

    let imported = import_document(&bytes, &doc, Layout::Pc).expect("rebuilds");
    assert_eq!(imported.kind, ImportKind::Rebuilt);
    assert_eq!(imported.need_counters.obj_polygon, 2);
    assert_eq!(imported.need_counters.obj_texture, 1);
    assert!(
        imported.need_counters.obj_root_need_set_object_buffer_size
            > base_need.obj_root_need_set_object_buffer_size
    );

    let re_screen = match Gui::read(&imported.bytes, Layout::Pc).expect("re-reads") {
        Gui::V21f13(screen) => Some(screen),
        Gui::Unknown { .. } => None,
    }
    .expect("expected V21f13");
    assert_eq!(re_screen.sections.animations[0].object_num, 4);
    assert_eq!(re_screen.sections.animations[0].drawable_object_num, 3);
    assert_eq!(re_screen.sections.animations[0].sequence_num, 2);
    assert_eq!(re_screen.sections.animations[0].animate_param_num, 2);
    assert_eq!(re_screen.sections.obj_sequences.len(), 8);
    assert_eq!(re_screen.sections.keys.len(), 4);
    assert_eq!(re_screen.sections.textures.len(), 2);
    assert_eq!(need_counters(&re_screen), imported.need_counters);
}

#[test]
fn cut_sprites_crops_rect_and_handles_mirroring() {
    let (_, doc) = export_sample();
    let mut atlas = RgbaImage::new(32, 32);
    atlas.put_pixel(1, 2, Rgba([255, 0, 0, 255]));
    let mut images = BTreeMap::new();
    images.insert(
        ddon_client::gui_scene::TextureSource::Screen { id: 1 },
        atlas,
    );

    let report = cut_sprites(&doc, &images).expect("cuts sprites");
    assert_eq!(report.sprites.len(), 1);
    assert_eq!(report.sprites[0].size, [8, 8]);
    assert!(report.note.contains("ignores"));
    let decoded = image::load_from_memory(&report.sprites[0].png)
        .expect("decodes png")
        .to_rgba8();
    assert_eq!(decoded.get_pixel(1, 2).0, [255, 0, 0, 255]);
}

#[rstest]
#[case::bad_format_version(|d: &mut GuiDocument| d.format_version = 99, "format_version")]
#[case::bad_class(|d: &mut GuiDocument| d.class = "rTexture".to_owned(), "rGUI")]
#[case::bad_gui_version(|d: &mut GuiDocument| d.version = 0x1234, "0x00001234")]
#[case::baseline_control_point(
    |d: &mut GuiDocument| {
        d.animations[0].objects[0].children[0].init_params[5].value =
            ParamValueDoc::Alignment(AlignmentValue {
                horizontal: Horizontal::Left,
                vertical: Vertical::Baseline,
            });
    },
    "baseline"
)]
#[case::type_mismatch(
    |d: &mut GuiDocument| {
        d.animations[0].objects[0].children[0].init_params[0].value = ParamValueDoc::Bool(true);
    },
    "expected float"
)]
fn invalid_document_is_refused(#[case] mutate: fn(&mut GuiDocument), #[case] expected: &str) {
    let (bytes, mut doc) = export_sample();
    mutate(&mut doc);
    let err: GuiError = import_document(&bytes, &doc, Layout::Pc).expect_err("must fail");
    assert!(err.to_string().contains(expected), "got: {err}");
}
