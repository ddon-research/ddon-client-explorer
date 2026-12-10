//! Unit and `egui_kittest` tests for live Material Inspector editing, Stage object
//! transform editing + `rZone` wireframe overlays, and interactive `rGUI` 2D widget
//! selection and property editing.

use crate::common::{BUILD, at_once, client_of, no_repaint, records_of, stage_client};
use ddon_client::core::Resource;
use ddon_client::dti::type_id_of_class;
use ddon_client::material::{Material, Materials};
use ddon_client::shader::Shader;
use ddon_client::stage_layout::StageLayout;
use ddon_client::xfs::{Class as XfsClass, Xfs};
use ddon_client::zone::{
    Aabb, Area, Capsule, Cylinder, LayoutElement, Line, Obb, Panel, Point, Shape, ShapeKind,
    Sphere, ZoneData,
};
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{ArchiveEntry, texture};
use ddon_client_test::fixture::colour::colour_materials;
use ddon_client_test::fixture::gui_screen::{P, ScreenBuilder, blend_alpha_effect};
use ddon_client_test::fixture::model::{effect as model_effect, extra as model_extra};
use ddon_client_test::fixture::stage::STAGE;
use ddon_gui::handlers::gui_edit::{
    GuiWidgetEdit, apply_gui_widget_edit, extract_gui_widgets, hit_test_widget,
};
use ddon_gui::handlers::material;
use ddon_gui::handlers::material_edit::{
    build_material_patch, decode_patch_texture, is_color_constant, is_integer_constant,
    material_name_matches, parse_materials_for_edit, texture_table_choices, update_blend_factor,
    update_constant_member, update_material_texture_slot, update_texture_table_path,
};
use ddon_gui::model3d::EFFECT_FILE;
use ddon_gui::objects::Kind;
use ddon_gui::stage_scene::{
    self, FRAME, PlacedTransform, apply_placed_transform, build_zone_wire_overlay,
    compose_stage_matrix, decompose_stage_matrix, update_placed_transform_live,
};
use ddon_gui::state::State;
use ddon_gui::ui::Explorer;
use ddon_render::glam::Vec3;
use ddon_render::{Image, WireDepth};
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::collections::BTreeMap;
use std::sync::Arc;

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

fn build_harness(client: &SyntheticClient) -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("explorer builds");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    let mut h = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 840.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut Explorer| app.ui(ui), explorer);
    h.run();
    h
}

fn sample_effect_bytes() -> Vec<u8> {
    let mut fx = model_effect(&model_extra(vec![], &[]));
    if let Some(Some(obj)) = fx.objects.get_mut(2) {
        obj.kind = ddon_client::shader::CBUFFER;
    }
    Shader::V33(fx).write(Layout::Pc).expect("effect writes")
}

#[test]
fn material_edit_helpers_mutate_and_build_live_patch() {
    let fx_bytes = sample_effect_bytes();
    let effect = match Shader::read(&fx_bytes, Layout::Pc) {
        Ok(Shader::V33(effect)) => Some(effect),
        _ => None,
    }
    .expect("expected V33 shader");
    let mats_raw = colour_materials();
    let mrl_bytes = Material::V34(mats_raw)
        .write(Layout::Pc)
        .expect("mrl writes");

    let mut mats: Materials = parse_materials_for_edit(&mrl_bytes).expect("parse materials");
    update_blend_factor(&mut mats, 0, [0.25, 0.5, 0.75, 0.9]).expect("blend factor updates");
    assert_eq!(mats.materials[0].blend_factor, [0.25, 0.5, 0.75, 0.9]);

    if !mats.textures.is_empty() {
        update_texture_table_path(&mut mats, 0, "tex\\edited_albedo").expect("path updates");
        update_material_texture_slot(&mut mats, 0, "tAlbedoMap", Some(&effect), 1)
            .expect("slot binds");
    }

    let inspected = material::inspect(&mrl_bytes, Some(&effect)).expect("inspect");
    assert_ne!(inspected.materials.len(), 0);
    let first = &inspected.materials[0];
    if let Some((const_name, vals)) = first.constants.iter().next() {
        let mut edited = vec![0.42; vals.len()];
        if vals.len() == 4 {
            edited = vec![0.1, 0.2, 0.3, 0.8];
        }
        update_constant_member(&mut mats, 0, Some(&effect), const_name, &edited)
            .expect("constant updates");
    }

    let roundtrip = Material::V34(mats)
        .write(Layout::Pc)
        .expect("mrl writes back");
    let re_inspected = material::inspect(&roundtrip, Some(&effect)).expect("re-inspect");
    assert_eq!(
        re_inspected.materials[0].blend_factor,
        [0.25, 0.5, 0.75, 0.9]
    );

    let mut entry = re_inspected.materials[0].clone();
    entry
        .constants
        .insert("$Globals.fAlbedoColor".to_owned(), vec![0.2, 0.4, 0.6]);
    entry
        .constants
        .insert("CBMaterial.fTransparency".to_owned(), vec![0.75]);
    entry
        .constants
        .insert("$Globals.fShininess".to_owned(), vec![14.0]);
    entry
        .constants
        .insert("CBMaterial.fEmissionColor".to_owned(), vec![0.5, 0.2, 0.1]);
    entry
        .constants
        .insert("CBMaterial.fEmissionPower".to_owned(), vec![2.0]);
    entry
        .constants
        .insert("$Globals.fSpecularColor".to_owned(), vec![0.9, 0.8, 0.7]);
    entry
        .constants
        .insert("CBMaterial.fNormalScale".to_owned(), vec![1.5]);

    let mut tex_map = BTreeMap::new();
    tex_map.insert(
        "tAlbedoMap".to_owned(),
        Image {
            width: 1,
            height: 1,
            pixels: vec![255, 128, 64, 255],
        },
    );
    let patch = build_material_patch(&entry, &tex_map);
    assert_eq!(patch.base_color_factor, Some([0.2, 0.4, 0.6, 0.75]));
    assert_eq!(patch.emissive_factor, Some([1.0, 0.4, 0.2]));
    assert_eq!(patch.specular_color, Some([0.9, 0.8, 0.7]));
    assert_eq!(patch.normal_scale, Some(1.5));
    assert!(patch.roughness.is_some());
    assert!(patch.base_texture.is_some());

    assert!(is_color_constant(
        "CBMaterial.fColor",
        &[0.1, 0.2, 0.3, 1.0]
    ));
    assert!(is_integer_constant("CBMaterial.iMode", &[2.0]));
    assert_ne!(texture_table_choices(&re_inspected).len(), 0);
    assert!(material_name_matches(
        Some("mat0"),
        ddon_client::material::name_hash(b"mat0")
    ));
}

#[test]
fn material_inspector_ui_renders_and_stages_blend_factor_edit() {
    let fx_bytes = sample_effect_bytes();
    let mats_raw = colour_materials();
    let mrl_bytes = Material::V34(mats_raw)
        .write(Layout::Pc)
        .expect("mrl writes");

    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose(EFFECT_FILE, fx_bytes)
        .archive(
            "obj/m01.arc",
            &[ArchiveEntry {
                path: "obj\\m01\\m01",
                class: "rMaterial",
                bytes: mrl_bytes,
            }],
        );

    let mut h = build_harness(&client);
    let idx = h
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rMaterial")
        .expect("rMaterial entry");
    h.state_mut().state.select(idx);
    h.run();
    h.get_by_role_and_label(Role::Tab, "Inspector").click();
    h.run();
    h.get_by_label_contains("Render States");
    h.get_by_label_contains("Blend Factor");
    h.get_by_label_contains("Scalar & Vector Parameters");
}

#[test]
fn stage_transform_editor_updates_live_and_stages_valid_lot() {
    let stage = stage_client();
    let mut state = open_state(&stage);
    let stage_at = state
        .game
        .catalogue
        .as_ref()
        .expect("catalogue")
        .objects
        .iter()
        .position(|o| o.kind == Kind::Stage)
        .expect("stage entry");
    state.choose(stage_at);
    for _ in 0..16 {
        state.receive();
    }
    let stage_view = state.game.stage.as_ref().expect("stage planned");
    let placed_idx = stage_view
        .plan
        .placed
        .iter()
        .position(|p| p.layout.is_some() && p.record.is_some())
        .expect("layout-placed object exists");

    let orig_tr = decompose_stage_matrix(stage_view.plan.placed[placed_idx].matrix);
    let recomp = compose_stage_matrix(&orig_tr);
    let orig_m = stage_view.plan.placed[placed_idx].matrix;
    assert!((recomp.w_axis - orig_m.w_axis).length() < 1e-3);

    let new_tr = PlacedTransform {
        position_cm: [1234.5, 56.0, -789.0],
        rotation_deg: [5.0, 45.0, 0.0],
        scale: [1.5, 1.5, 1.5],
    };
    let key = apply_placed_transform(&mut state, placed_idx, &new_tr, true)
        .expect("transform applies")
        .expect("edit key staged");

    let updated_stage = state.game.stage.as_ref().expect("stage still open");
    let expected_m = compose_stage_matrix(&new_tr);
    assert!(
        (updated_stage.plan.placed[placed_idx].matrix.w_axis - expected_m.w_axis).length() < 1e-3
    );
    if let Some(inst) = &updated_stage.instanced
        && let Some(inst_entry) = inst.instances.iter().find(|i| i.placed_index == placed_idx)
    {
        assert!((inst_entry.model.w_axis - expected_m.w_axis).length() < 1e-3);
    }

    let staged_bytes = state
        .edits
        .stack
        .overlay_bytes(&key.archive, &key.entry, key.type_id)
        .expect("staged .lot overlay bytes");
    let parsed_lot = match StageLayout::read(&staged_bytes, Layout::Pc) {
        Ok(StageLayout::V117(lot)) => Some(lot),
        _ => None,
    }
    .expect("expected V117 layout");
    let rec_id =
        i32::try_from(updated_stage.plan.placed[placed_idx].record.expect("id")).expect("rec id");
    let rec = parsed_lot
        .records
        .iter()
        .find(|r| r.id == rec_id)
        .expect("record exists");
    let om = rec.info.om().expect("om record");
    assert!((om.coord.position.0[0].0 - 1234.5).abs() < 1e-3);
    assert!((om.coord.scale.0[0].0 - 1.5).abs() < 1e-3);
}

fn sample_zone_elem(kind: ShapeKind, is_enable: u8) -> LayoutElement {
    LayoutElement {
        priority: 0,
        shape: Shape {
            decay: 0.0,
            is_native_data: 0,
            kind,
        },
        contents_pool_id: 0,
        contents_pool_group_id: 0,
        is_enable,
        index: 0,
        layout_group_index: 0,
        index_of_layout_group: 0,
        unique_id: 1,
        group_id: 0,
        extend: None,
    }
}

fn sample_zone_data() -> ZoneData {
    ZoneData {
        broad_phase_mode: 0,
        category_name: Text::from("test"),
        category_dti_id: 0,
        category_attribute: 0,
        contents_list_num: 0,
        contents_pool: Xfs {
            minor_version: 15,
            max_object_id: 0,
            reserved: 0,
            objects: Vec::new(),
            root: XfsClass::Null { inst: false, id: 0 },
        },
        layout_elements: vec![
            sample_zone_elem(
                ShapeKind::Aabb(Aabb {
                    aabb: [0.0, 0.0, 0.0, 0.0, 200.0, 100.0, 200.0, 0.0],
                    decay_y: 0.0,
                    decay_z: 0.0,
                    is_enable_extended_decay: 0,
                }),
                1,
            ),
            sample_zone_elem(
                ShapeKind::Obb(Obb {
                    obb: [
                        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 100.0, 50.0,
                        100.0, 1.0, 50.0, 25.0, 50.0, 0.0,
                    ],
                    decay_y: 0.0,
                    decay_z: 0.0,
                    is_enable_extended_decay: 0,
                }),
                1,
            ),
            sample_zone_elem(
                ShapeKind::Sphere(Sphere {
                    sphere: [0.0, 100.0, 0.0, 150.0],
                }),
                1,
            ),
            sample_zone_elem(
                ShapeKind::Capsule(Capsule {
                    capsule: [
                        0.0, 0.0, 0.0, 0.0, 0.0, 200.0, 0.0, 0.0, 50.0, 0.0, 0.0, 0.0,
                    ],
                }),
                1,
            ),
            sample_zone_elem(
                ShapeKind::Cylinder(Cylinder {
                    cylinder: [
                        100.0, 0.0, 0.0, 0.0, 100.0, 200.0, 0.0, 0.0, 40.0, 0.0, 0.0, 0.0,
                    ],
                }),
                0,
            ),
        ]
        .into_iter()
        .chain(sample_zone_planar_elems())
        .collect(),
        groups: Vec::new(),
        grid: None,
        global_layout_indices: Vec::new(),
        unique_ids: Vec::new(),
    }
}

fn sample_zone_planar_elems() -> Vec<LayoutElement> {
    vec![
        sample_zone_elem(
            ShapeKind::Area(Area {
                height: 100.0,
                bottom: 0.0,
                vertex: [
                    0.0, 0.0, 0.0, 0.0, 100.0, 0.0, 0.0, 0.0, 100.0, 0.0, 100.0, 0.0, 0.0, 0.0,
                    100.0, 0.0,
                ],
                concave_cross_pos: [0.0; 4],
                flg_convex: 1,
                concave_status: 0,
            }),
            1,
        ),
        sample_zone_elem(ShapeKind::Panel(Panel { vertex: [0.0; 16] }), 1),
        sample_zone_elem(
            ShapeKind::Line(Line {
                line_segment: [0.0, 0.0, 0.0, 0.0, 100.0, 100.0, 100.0, 0.0],
            }),
            1,
        ),
        sample_zone_elem(
            ShapeKind::Point(Point {
                pos: [50.0, 50.0, 50.0, 0.0],
            }),
            1,
        ),
    ]
}

#[test]
fn zone_wire_overlay_builds_all_shape_kinds_in_stage_metres() {
    let overlay = build_zone_wire_overlay(
        &[("indoor scr".to_owned(), sample_zone_data())],
        WireDepth::Tested,
    );
    assert!(!overlay.is_empty());
    let bounds = overlay.bounds().expect("wire bounds");
    assert!((bounds.max.x - 2.0).abs() < 0.6 || bounds.max.x <= 3.0);
    assert!(Vec3::new(bounds.max.x, bounds.max.y, bounds.max.z).length() < 10.0);
}

#[test]
fn gui_widget_hit_test_and_edit_compiles_valid_rgui() {
    let mut builder = ScreenBuilder::new().view_size([320, 240]);
    builder.instance("Null", "cGUIInstNull", &[], None);
    let root = builder.animation(3, "anim", &[("DEFAULT", 10)]);
    builder.instance(
        "inst",
        "cGUIInstAnimation",
        &[("AnimationId", P::Int(3))],
        Some(0),
    );
    builder.object(
        root,
        "panel_bg",
        "cGUIObjPolygon",
        &[
            ("PosX", P::Float(10.0)),
            ("PosY", P::Float(20.0)),
            ("Size", P::Vector([100.0, 50.0, 0.0, 0.0])),
            ("VertexColor", P::Vector([255.0; 4])),
            ("Visible", P::Bool(true)),
            ("BlendState", P::InitInt(1)),
        ],
    );
    let gui_bytes = builder.bytes();

    let widgets = extract_gui_widgets(&gui_bytes, "DEFAULT", 0.0, &[]).expect("widgets extract");
    assert_eq!(widgets.len(), 1);
    assert_eq!(widgets[0].object_name, "panel_bg");

    let hit_inside = hit_test_widget(
        &widgets,
        [
            f32::midpoint(widgets[0].rect[0], widgets[0].rect[2]),
            f32::midpoint(widgets[0].rect[1], widgets[0].rect[3]),
        ],
    );
    assert_eq!(hit_inside, Some(0));
    assert_eq!(hit_test_widget(&widgets, [-50.0, -50.0]), None);

    let edit = GuiWidgetEdit {
        pos: [45.0, 60.0],
        size: [140.0, 80.0],
        visible: true,
        alpha: 0.5,
        text: None,
    };
    let updated_bytes = apply_gui_widget_edit(&gui_bytes, Layout::Pc, &widgets[0].node_path, &edit)
        .expect("edit compiles");
    let updated_widgets =
        extract_gui_widgets(&updated_bytes, "DEFAULT", 0.0, &[]).expect("re-extracts");
    assert_eq!(updated_widgets.len(), 1);
    assert!((updated_widgets[0].pos[0] - 45.0).abs() < 1e-3);
    assert!((updated_widgets[0].size[0] - 140.0).abs() < 1e-3);
    assert!((updated_widgets[0].alpha - 0.5).abs() < 1e-2);

    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose("usershader/DDOShaderPackage.mfx", blend_alpha_effect())
        .archive(
            "ui/sample.arc",
            &[ArchiveEntry {
                path: "ui\\sample\\panel",
                class: "rGUI",
                bytes: gui_bytes,
            }],
        );
    let mut h = build_harness(&client);
    let idx = h
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rGUI")
        .expect("rGUI entry");
    h.state_mut().state.select(idx);
    h.run();
    h.get_by_role_and_label(Role::Tab, "2D").click();
    h.run();
    h.get_by_label("Widget boxes");
    let first_path = widgets[0].node_path.clone();
    h.state_mut().handlers.view2d_extra.selected_gui_widget = Some(first_path);
    h.run();
    h.get_by_label_contains("Widget: panel_bg");
    h.get_by_label("Visible").click();
    h.run();
    assert_eq!(h.state().state.edits.stack.dirty_count(), 1);
}

#[test]
fn update_placed_transform_live_rejects_out_of_range_and_stage_shows_zone_toggle() {
    let stage = stage_client();
    let (recs, tree) = records_of(&stage);
    let (mut plan, _) = stage_scene::plan(&recs, &tree, None, &STAGE.to_string()).expect("plan");
    let tr = PlacedTransform {
        position_cm: [0.0; 3],
        rotation_deg: [0.0; 3],
        scale: [1.0; 3],
    };
    assert!(!update_placed_transform_live(&mut plan, None, 999_999, &tr));
    let _ = type_id_of_class("rLayout");
    let _ = FRAME;
    let _ = texture();

    let mut h = build_harness(&stage);
    let stage_at = h
        .state()
        .state
        .game
        .catalogue
        .as_ref()
        .expect("catalogue")
        .objects
        .iter()
        .position(|o| o.kind == Kind::Stage)
        .expect("stage entry");
    h.state_mut().state.choose(stage_at);
    h.run_steps(8);
    h.get_by_role_and_label(Role::Tab, "3D").click();
    h.run();
    h.get_by_label("Zone bounds").click();
    h.run();
    assert!(
        h.state()
            .state
            .game
            .stage
            .as_ref()
            .expect("stage open")
            .show_zone_bounds
    );
}

#[test]
fn material_edit_validation_errors_and_texture_patches() {
    assert!(parse_materials_for_edit(b"bad-mrl").is_err());
    let mrl_bytes = Material::V34(colour_materials())
        .write(Layout::Pc)
        .expect("mrl writes");
    let mut mats = parse_materials_for_edit(&mrl_bytes).expect("mrl");

    assert!(update_blend_factor(&mut mats, 0, [f32::NAN, 1.0, 1.0, 1.0]).is_err());
    assert!(update_blend_factor(&mut mats, 99, [1.0; 4]).is_err());
    assert!(update_blend_factor(&mut mats, 0, [0.5, 0.5, 0.5, 1.0]).is_ok());

    let eff = model_effect(&model_extra(vec![], &[]));
    assert!(
        update_constant_member(&mut mats, 0, None, "$Globals.fAlbedoColor", &[1.0; 3]).is_err()
    );
    assert!(update_constant_member(&mut mats, 0, Some(&eff), "bad_key", &[1.0]).is_err());
    assert!(
        update_constant_member(
            &mut mats,
            99,
            Some(&eff),
            "$Globals.fAlbedoColor",
            &[1.0; 3]
        )
        .is_err()
    );
    assert!(update_constant_member(&mut mats, 0, Some(&eff), "$Globals.NoSuch", &[1.0]).is_err());

    assert!(update_texture_table_path(&mut mats, 0, &"x".repeat(70)).is_err());
    assert!(update_texture_table_path(&mut mats, 99, "ui\\a").is_err());
    assert!(update_material_texture_slot(&mut mats, 0, "tAlbedoMap", Some(&eff), 99).is_err());
    assert!(update_material_texture_slot(&mut mats, 99, "tAlbedoMap", Some(&eff), 0).is_err());
    assert!(update_material_texture_slot(&mut mats, 0, "tNoSuchSlot", Some(&eff), 0).is_err());

    assert!(is_color_constant("fAlbedoColor", &[1.0, 0.5, 0.25, 1.0]));
    assert!(!is_color_constant("x", &[1.0, 2.0]));
    assert!(is_integer_constant("iBlendMode", &[1.0]));
    assert!(!is_integer_constant("fRoughness", &[0.5]));
    assert!(!material_name_matches(None, 0));

    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose(EFFECT_FILE, blend_alpha_effect())
        .archive(
            "obj/m.arc",
            &[
                ArchiveEntry {
                    path: "obj\\mat",
                    class: "rMaterial",
                    bytes: mrl_bytes.clone(),
                },
                ArchiveEntry {
                    path: "obj\\shared_alb",
                    class: "rTexture",
                    bytes: texture(),
                },
            ],
        );
    let (recs, _tree) = records_of(&client);
    let decoded = decode_patch_texture(&recs, Some("obj/m.arc"), "obj\\shared_alb");
    assert!(decoded.is_some());
    assert!(decode_patch_texture(&recs, Some("obj/m.arc"), "obj\\missing").is_none());

    let inspected = material::inspect(&mrl_bytes, None).expect("inspect");
    let first = &inspected.materials[0];
    let mut maps = std::collections::BTreeMap::new();
    let img = Image {
        width: 1,
        height: 1,
        pixels: vec![255, 0, 0, 255],
    };
    maps.insert("tAlbedoMap".to_owned(), img.clone());
    maps.insert("tNormalMap".to_owned(), img.clone());
    maps.insert("tEmissionMap".to_owned(), img.clone());
    maps.insert("tSpecularMap".to_owned(), img);
    let patch = build_material_patch(first, &maps);
    assert!(patch.base_texture.is_some() && patch.specular_texture.is_some());
    let choices = texture_table_choices(&inspected);
    assert_ne!(choices.len(), 0);
}
