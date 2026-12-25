//! Tests for situational 3D toolbar visibility, Item/Equipment `Pane::ObjectDetails`, and
//! left/right `Objects` panel deduplication.

use crate::common::{BUILD, at_once, client_of, no_repaint, records_of, stage_client};
use crate::objects_domains_fixture::domains_client;
use ddon_client::core::Resource;
use ddon_client::dti::type_id_of_class;
use ddon_client::effect_list::EffectList;
use ddon_client::material::{
    Material as ClientMaterial, MaterialInfo, Materials, State, StateBlock, StateKind, TextureData,
    TextureInfo, name_hash,
};
use ddon_client::model::ModelFile;
use ddon_client::shader::Shader;
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{ArchiveEntry, texture};
use ddon_client_test::fixture::model::{MATERIAL, effect, extra, model};
use ddon_client_test::fixture::stage::STAGE_NAME;
use ddon_gui::model3d::{EFFECT_FILE, Kind as MeshKind, Mesh};
use ddon_gui::objects::{self, Kind};
use ddon_gui::objects_panel::{item, supports_rich_panel};
use ddon_gui::state::PreviewKind;
use ddon_gui::ui::Explorer;
use ddon_gui::view3d::{ExportBar3dCaps, View3dCaps, View3dSceneCaps};
use ddon_render::glam::Vec3;
use ddon_render::plan::SceneLight;
use ddon_render::{Bounds, Fill, Look, Projection, Scene, Shading};
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;
use std::sync::Arc;

#[rstest]
#[case::stage_with_selection_and_lights(
    View3dSceneCaps {
        mesh_kind: MeshKind::Stage,
        preview_kind: Some(PreviewKind::Stage),
        has_lights: true,
        has_single_sided: true,
        has_helper_materials: true,
        has_selection: true,
        has_bound_motion_mesh: false,
        look: Look::DEFAULT,
        projection: Some(Projection::Perspective),
    },
    View3dCaps {
        frame_selection: true,
        zone_bounds: true,
        wireframe_and_shading: true,
        shading_tier: false,
        lighting_time: true,
        interior_two_sided: true,
        helper_proxies: true,
        fov: true,
    }
)]
#[case::stage_without_selection_unlit_ortho(
    View3dSceneCaps {
        mesh_kind: MeshKind::Stage,
        preview_kind: Some(PreviewKind::Stage),
        has_lights: true,
        has_single_sided: true,
        has_helper_materials: false,
        has_selection: false,
        has_bound_motion_mesh: false,
        look: Look {
            shading: Shading::Unlit,
            fill: Fill::Edges,
            ..Look::DEFAULT
        },
        projection: Some(Projection::Orthographic),
    },
    View3dCaps {
        frame_selection: false,
        zone_bounds: true,
        wireframe_and_shading: true,
        shading_tier: false,
        lighting_time: false,
        interior_two_sided: false,
        helper_proxies: false,
        fov: false,
    }
)]
#[case::model_no_lights_single_sided_no_helper(
    View3dSceneCaps {
        mesh_kind: MeshKind::Model,
        preview_kind: None,
        has_lights: false,
        has_single_sided: true,
        has_helper_materials: false,
        has_selection: false,
        has_bound_motion_mesh: false,
        look: Look::DEFAULT,
        projection: Some(Projection::Perspective),
    },
    View3dCaps {
        frame_selection: false,
        zone_bounds: false,
        wireframe_and_shading: true,
        shading_tier: false,
        lighting_time: false,
        interior_two_sided: true,
        helper_proxies: false,
        fov: true,
    }
)]
#[case::npc_preview_hides_zone_bounds_and_frame_selection(
    View3dSceneCaps {
        mesh_kind: MeshKind::Model,
        preview_kind: Some(PreviewKind::Npc),
        has_lights: false,
        has_single_sided: true,
        has_helper_materials: false,
        has_selection: true,
        has_bound_motion_mesh: false,
        look: Look::DEFAULT,
        projection: Some(Projection::Perspective),
    },
    View3dCaps {
        frame_selection: false,
        zone_bounds: false,
        wireframe_and_shading: true,
        shading_tier: false,
        lighting_time: false,
        interior_two_sided: true,
        helper_proxies: false,
        fov: true,
    }
)]
#[case::equipment_preview_hides_zone_bounds(
    View3dSceneCaps {
        mesh_kind: MeshKind::Model,
        preview_kind: Some(PreviewKind::Equipment),
        has_lights: false,
        has_single_sided: true,
        has_helper_materials: true,
        has_selection: false,
        has_bound_motion_mesh: false,
        look: Look::DEFAULT,
        projection: Some(Projection::Perspective),
    },
    View3dCaps {
        frame_selection: false,
        zone_bounds: false,
        wireframe_and_shading: true,
        shading_tier: false,
        lighting_time: false,
        interior_two_sided: true,
        helper_proxies: true,
        fov: true,
    }
)]
#[case::effect_hides_wireframe_and_shading(
    View3dSceneCaps {
        mesh_kind: MeshKind::Effect,
        preview_kind: None,
        has_lights: true,
        has_single_sided: true,
        has_helper_materials: true,
        has_selection: false,
        has_bound_motion_mesh: false,
        look: Look::DEFAULT,
        projection: Some(Projection::Perspective),
    },
    View3dCaps {
        frame_selection: false,
        zone_bounds: false,
        wireframe_and_shading: false,
        shading_tier: false,
        lighting_time: false,
        interior_two_sided: false,
        helper_proxies: false,
        fov: true,
    }
)]
#[case::camera_hides_wireframe_and_shading(
    View3dSceneCaps {
        mesh_kind: MeshKind::Camera,
        preview_kind: None,
        has_lights: false,
        has_single_sided: false,
        has_helper_materials: false,
        has_selection: false,
        has_bound_motion_mesh: false,
        look: Look::DEFAULT,
        projection: Some(Projection::Perspective),
    },
    View3dCaps {
        frame_selection: false,
        zone_bounds: false,
        wireframe_and_shading: false,
        shading_tier: false,
        lighting_time: false,
        interior_two_sided: false,
        helper_proxies: false,
        fov: true,
    }
)]
#[case::motion_unbound_hides_wireframe_and_shading(
    View3dSceneCaps {
        mesh_kind: MeshKind::Motion,
        preview_kind: None,
        has_lights: false,
        has_single_sided: false,
        has_helper_materials: false,
        has_selection: false,
        has_bound_motion_mesh: false,
        look: Look::DEFAULT,
        projection: Some(Projection::Perspective),
    },
    View3dCaps {
        frame_selection: false,
        zone_bounds: false,
        wireframe_and_shading: false,
        shading_tier: false,
        lighting_time: false,
        interior_two_sided: false,
        helper_proxies: false,
        fov: true,
    }
)]
#[case::motion_bound_shows_wireframe_and_shading(
    View3dSceneCaps {
        mesh_kind: MeshKind::Motion,
        preview_kind: None,
        has_lights: false,
        has_single_sided: true,
        has_helper_materials: false,
        has_selection: false,
        has_bound_motion_mesh: true,
        look: Look::DEFAULT,
        projection: Some(Projection::Perspective),
    },
    View3dCaps {
        frame_selection: false,
        zone_bounds: false,
        wireframe_and_shading: true,
        shading_tier: false,
        lighting_time: false,
        interior_two_sided: true,
        helper_proxies: false,
        fov: true,
    }
)]
#[case::shaded_model_shows_shading_tier(
    View3dSceneCaps {
        mesh_kind: MeshKind::Model,
        preview_kind: None,
        has_lights: false,
        has_single_sided: true,
        has_helper_materials: false,
        has_selection: false,
        has_bound_motion_mesh: false,
        look: Look {
            shading: Shading::Shaded,
            ..Look::DEFAULT
        },
        projection: Some(Projection::Perspective),
    },
    View3dCaps {
        frame_selection: false,
        zone_bounds: false,
        wireframe_and_shading: true,
        shading_tier: true,
        lighting_time: false,
        interior_two_sided: true,
        helper_proxies: false,
        fov: true,
    }
)]
fn view3d_caps_cover_all_preview_kinds(
    #[case] input: View3dSceneCaps,
    #[case] expected: View3dCaps,
) {
    assert_eq!(View3dCaps::from_inputs(input), expected);
}

#[rstest]
#[case::stage_preview(true, PreviewKind::Stage, None, true, false)]
#[case::npc_preview(true, PreviewKind::Npc, None, true, false)]
#[case::enemy_preview(true, PreviewKind::Enemy, None, true, false)]
#[case::equipment_preview(true, PreviewKind::Equipment, None, false, false)]
#[case::model_file(false, PreviewKind::Stage, Some("rModel"), true, true)]
#[case::collision_file(false, PreviewKind::Stage, Some("rCollision"), true, true)]
#[case::obj_collision_file(false, PreviewKind::Stage, Some("rObjCollision"), true, true)]
#[case::motion_file(false, PreviewKind::Stage, Some("rMotionList"), true, true)]
#[case::camera_file(false, PreviewKind::Stage, Some("rCameraList"), true, true)]
#[case::navmesh_file(false, PreviewKind::Stage, Some("rNavigationMesh"), true, true)]
#[case::effect_list(false, PreviewKind::Stage, Some("rEffectList"), false, false)]
#[case::effect_2d(false, PreviewKind::Stage, Some("rEffect2D"), false, false)]
#[case::effect_anim(false, PreviewKind::Stage, Some("rEffectAnim"), false, false)]
#[case::effect_provider(false, PreviewKind::Stage, Some("rEffectProvider"), false, false)]
#[case::effect_strip(false, PreviewKind::Stage, Some("rEffectStrip"), false, false)]
fn export_bar_caps_gate_effect_and_equipment(
    #[case] is_stage_preview: bool,
    #[case] preview_kind: PreviewKind,
    #[case] class: Option<&str>,
    #[case] export_gltf: bool,
    #[case] export_glb: bool,
) {
    assert_eq!(
        ExportBar3dCaps::from_state(is_stage_preview, preview_kind, class),
        ExportBar3dCaps {
            export_gltf,
            export_glb,
        }
    );
}

#[rstest]
#[case::item(Kind::Item, true)]
#[case::equipment(Kind::Equipment, true)]
#[case::dialog(Kind::Dialog, true)]
#[case::job_skill(Kind::JobSkill, true)]
#[case::area(Kind::Area, true)]
#[case::shop_craft(Kind::ShopCraft, true)]
#[case::achievement(Kind::Achievement, true)]
#[case::quest(Kind::Quest, true)]
#[case::stage(Kind::Stage, false)]
#[case::map(Kind::Map, false)]
#[case::npc(Kind::Npc, false)]
#[case::enemy(Kind::Enemy, false)]
#[case::event(Kind::Event, false)]
#[case::audio(Kind::Audio, false)]
#[case::scene(Kind::Scene, false)]
#[case::gui(Kind::Gui, false)]
#[case::effect(Kind::Effect, false)]
fn rich_panel_support_matches_expected_kinds(#[case] kind: Kind, #[case] expected: bool) {
    assert_eq!(supports_rich_panel(kind), expected);
}

#[test]
fn item_and_equipment_rich_panels_and_objects_deduplication() {
    let client = domains_client();
    let (records, tree) = records_of(&client);
    let cat = objects::catalogue(&records, &tree);

    let sword = cat
        .objects
        .iter()
        .find(|o| o.kind == Kind::Equipment && o.id == "100")
        .expect("equipment 100");
    let sword_detail = item::load_item_detail(&records, &tree, sword).expect("sword detail");
    assert_eq!(sword_detail.name, "Iron Sword");
    assert!(sword_detail.description.contains("sturdy iron blade"));
    assert_eq!(sword_detail.weapon.as_ref().map(|w| w.attack), Some(120));
    assert_eq!(sword_detail.shops.len(), 1);
    assert_eq!(sword_detail.craft_qualities.len(), 1);

    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("explorer");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut Explorer| app.ui(ui), explorer);
    harness.run_steps(8);

    // Choose Equipment 100 ("Iron Sword") -> 3D preview hides Zone bounds & Export glTF.
    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.run_steps(4);
    harness.get_by_label_contains("Equipment ").click();
    harness.run_steps(4);
    harness.get_by_label_contains("Iron Sword").click();
    harness.run_steps(8);

    // Left Objects panel deduplicates details & links while keeping file summary and clickable files.
    assert!(harness.query_by_label_contains("files found").is_some());
    assert!(
        harness
            .query_by_label_contains("Model archive tag:")
            .is_none()
    );
    assert!(harness.query_by_label("Item 100").is_none());
    assert!(
        harness
            .query_by_label_contains("model obj\\wp\\wp300000")
            .is_some()
    );

    // Equipment 3D tab hides Zone bounds and Export glTF + Sidecar...
    harness.get_by_role_and_label(Role::Tab, "3D").click();
    harness.run_steps(4);
    assert!(harness.query_by_label("Zone bounds").is_none());
    assert!(harness.query_by_label("Export glTF + Sidecar...").is_none());

    // Switch to Details pane and verify Item/Equipment rich panel content.
    harness.get_by_role_and_label(Role::Tab, "Details").click();
    harness.run_steps(4);
    assert!(
        harness
            .query_by_label_contains("sturdy iron blade")
            .is_some()
    );
    assert!(harness.query_by_label("Shop goods_001").is_some());
    assert!(harness.query_by_label("Craft Quality").is_some());
    assert!(harness.query_by_label("Open in Items").is_some());

    // Non-equipment item 102 opens directly into Details tab and hides details in Objects.
    harness.get_by_label_contains("Items ").click();
    harness.run_steps(4);
    harness.get_by_label_contains("Herb").click();
    harness.run_steps(8);
    assert!(harness.query_by_label_contains("Cat 1 | Price").is_none());
    assert!(harness.query_by_label_contains("Heals HP.").is_some());
}

#[test]
fn non_rich_objects_keep_details_and_stage_hides_lights_by_shading() {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("explorer");
    explorer.state.open(client_of(
        Arc::new(stage_client().source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut Explorer| app.ui(ui), explorer);
    harness.run_steps(8);
    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.run_steps(4);
    let btn = format!("{STAGE_NAME} (7)");
    harness.get_by_role_and_label(Role::Button, &btn).click();
    harness.run_steps(8);

    // Non-rich Stage keeps completeness & details in Objects pane.
    assert!(harness.query_by_label_contains("completeness:").is_some());

    // Attach a stage light and verify Day/Night shows in Lit mode and hides in Unlit mode.
    if let Some(stage) = harness.state_mut().state.game.stage.as_mut() {
        let light = SceneLight::Point {
            position: [0.0, 5.0, 0.0],
            day_color: [1.0, 1.0, 1.0],
            night_color: [0.2, 0.3, 0.8],
            start: 1.0,
            end: 20.0,
        };
        stage.lights.push(light);
        if let Some(Ok(mesh)) = &mut stage.mesh {
            let mut next = (**mesh).clone();
            next.scene.lights.push(light);
            *mesh = Arc::new(next);
        }
    }
    harness.get_by_role_and_label(Role::Tab, "3D").click();
    harness.run_steps(4);
    assert!(harness.query_by_label("Zone bounds").is_some());
    assert!(harness.query_by_label("Day").is_some());
    assert!(harness.query_by_label("Night").is_some());

    harness.get_by_label("Unlit").click();
    harness.run_steps(2);
    assert!(harness.query_by_label("Day").is_none());
    assert!(harness.query_by_label("Night").is_none());
}

fn build_helper_and_effect_client() -> SyntheticClient {
    let mut eff = effect(&extra(vec![], &[]));
    if let Some(Some(obj)) = eff.objects.get_mut(2) {
        obj.kind = ddon_client::shader::CBUFFER;
    }
    let mfx = Shader::V33(eff).write(Layout::Pc).expect("mfx");
    let mdl_data = model(&extra(vec![], &[]), 0);
    let mod_bytes = ModelFile::V210(mdl_data).write(Layout::Pc).expect("mod");

    let helper_mat = ClientMaterial::V34(Materials {
        shader_version: 0,
        textures: vec![TextureInfo {
            dti: type_id_of_class("rTexture").expect("rTexture"),
            data: TextureData::Path {
                path: Text::from("obj\\helper\\h01"),
            },
        }],
        materials: vec![MaterialInfo {
            dti: 0x7a11_6358,
            name: name_hash(MATERIAL.as_bytes()),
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
            blend_factor: [1.0, 1.0, 1.0, 0.0],
            states: StateBlock {
                states: vec![State {
                    kind: StateKind::Texture,
                    group: 0,
                    index: 0,
                    value: 1,
                    handle: 2,
                }],
                constants: vec![],
            },
            animation: None,
        }],
    })
    .write(Layout::Pc)
    .expect("mrl");

    let efl_json = r#"{"V20120306":{"base_fps":60.0,"unit_generator_type":0,"unit_move_type":0,"joint_share":0,"header_0415":0,"header_1616":0,"header_3218":0,"header_321c":0,"offsets":[0,0,0,0],"params":{"index":[{"generator":{"joint_index":0,"offset":0},"particle":{"particle_type":0,"offset":0},"life":{"generator_type":0,"life_type":0,"offset":0},"moves":{"move_type":0,"particle_alternative_flag":0,"offset":0}}],"joints":[],"records":[]}}}"#;
    let efl = serde_json::from_str::<EffectList>(efl_json)
        .expect("efl json")
        .write(Layout::Pc)
        .expect("efl");

    SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose(EFFECT_FILE, mfx)
        .archive(
            "obj/helper.arc",
            &[
                ArchiveEntry {
                    path: "obj\\helper\\h01",
                    class: "rModel",
                    bytes: mod_bytes,
                },
                ArchiveEntry {
                    path: "obj\\helper\\h01",
                    class: "rMaterial",
                    bytes: helper_mat,
                },
                ArchiveEntry {
                    path: "obj\\helper\\h01",
                    class: "rTexture",
                    bytes: texture(),
                },
                ArchiveEntry {
                    path: "effect\\ef001",
                    class: "rEffectList",
                    bytes: efl,
                },
            ],
        )
}

#[test]
fn effect_and_helper_model_toolbar_visibility_in_window() {
    let client = build_helper_and_effect_client();

    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("explorer");
    explorer.state.open(client_of(
        Arc::new(client.source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut Explorer| app.ui(ui), explorer);
    harness.run_steps(4);

    // Helper model: 0 joints, 1 part -> hides skeleton/parts; has helper material -> shows Show helper proxies.
    let mod_idx = harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rModel")
        .expect("rModel");
    harness.state_mut().state.select(mod_idx);
    harness.run_steps(4);
    harness.get_by_role_and_label(Role::Tab, "3D").click();
    harness.run_steps(4);
    assert!(matches!(
        harness.state().state.mesh,
        ddon_gui::state::Asked::Built(Some(Ok(_)))
    ));
    if let ddon_gui::state::Asked::Built(Some(Ok(mesh))) = &mut harness.state_mut().state.mesh {
        let mut next = (**mesh).clone();
        for mat in &mut next.scene.materials {
            mat.is_helper = true;
        }
        *mesh = Arc::new(next);
    }
    harness.run_steps(2);
    assert!(harness.query_by_label("Show helper proxies").is_some());
    assert!(harness.query_by_label("Show skeleton bones").is_none());
    assert!(harness.query_by_label_contains("Bone Hierarchy").is_none());
    assert!(harness.query_by_label_contains("Parts (").is_none());

    // Effect in 3D hides Wireframe, Shading buttons, and glTF/GLB export buttons.
    let efl_idx = harness
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rEffectList")
        .expect("rEffectList");
    harness.state_mut().state.select(efl_idx);
    harness.run_steps(4);
    harness.get_by_role_and_label(Role::Tab, "3D").click();
    harness.run_steps(4);
    assert!(harness.query_by_label("Wireframe").is_none());
    assert!(harness.query_by_label("Unlit").is_none());
    assert!(harness.query_by_label("Lit").is_none());
    assert!(harness.query_by_label("Shaded").is_none());
    assert!(harness.query_by_label("Normals").is_none());
    assert!(harness.query_by_label("Export glTF + Sidecar...").is_none());
    assert!(harness.query_by_label("Export GLB + Sidecar...").is_none());

    // Verify helper Scene with Bounds works with View3dCaps::from_state directly.
    let dummy_mesh = Mesh {
        kind: MeshKind::Stage,
        scene: Scene::default(),
        bounds: Bounds {
            min: Vec3::ZERO,
            max: Vec3::ONE,
        },
        framed: Bounds {
            min: Vec3::ZERO,
            max: Vec3::ONE,
        },
        summary: String::new(),
    };
    let caps = View3dCaps::from_state(
        &dummy_mesh,
        None,
        Some(PreviewKind::Stage),
        Look::DEFAULT,
        Some(Projection::Perspective),
        false,
        false,
    );
    assert!(caps.zone_bounds);
    assert!(!caps.frame_selection);
}

#[test]
fn async_job_discards_stale_results_after_clear_and_cancel() {
    let mut job: ddon_gui::ux::jobs::AsyncJob<&'static str, &'static str> =
        ddon_gui::ux::jobs::AsyncJob::default();

    // (a) A stale result arriving after clear() must be discarded.
    let mut stale_sender = None;
    assert_eq!(
        job.get_or_spawn(&"first", |_cancel, sender| {
            stale_sender = Some(sender);
        }),
        None
    );
    job.clear();
    stale_sender
        .take()
        .expect("sender captured")
        .send("first", "stale-after-clear");
    job.poll();
    assert_eq!(job.get_or_spawn(&"first", |_c, _s| {}), None);

    // (b) A cancelled worker A finishing after B starts must not overwrite B.
    let mut sender_a = None;
    assert_eq!(
        job.get_or_spawn(&"A", |_cancel, sender| {
            sender_a = Some(sender);
        }),
        None
    );
    let mut sender_b = None;
    assert_eq!(
        job.get_or_spawn(&"B", |_cancel, sender| {
            sender_b = Some(sender);
        }),
        None
    );

    sender_b
        .take()
        .expect("sender B captured")
        .send("B", "value-B");
    sender_a
        .take()
        .expect("sender A captured")
        .send("A", "value-A");
    job.poll();

    assert_eq!(job.get_or_spawn(&"B", |_c, _s| {}), Some(&"value-B"));
    assert_eq!(job.get_or_spawn(&"A", |_c, _s| {}), None);
}

#[test]
fn build_name_sync_defers_catalogue_reload_until_committed() {
    let mut state = ddon_gui::state::State::new(at_once(), no_repaint()).expect("state builds");
    state.open(client_of(
        std::sync::Arc::new(SyntheticClient::pc(None).source()),
        VersionList::Absent,
        None,
    ));
    state.receive();
    state.receive();
    let before = state
        .game
        .catalogue
        .clone()
        .expect("initial catalogue built");
    assert_eq!(state.client_build().number, BuildNumber::new(BUILD));

    state.build = ddon_gui::client::BuildShown::Absent("pc 01010004".to_owned());
    state.sync_build_from_name();
    state.receive();
    assert_eq!(state.client_build().number, BuildNumber::new(1_010_004));
    let after_sync = state
        .game
        .catalogue
        .clone()
        .expect("catalogue remains loaded");
    assert!(
        std::sync::Arc::ptr_eq(&before, &after_sync),
        "typing sync should not reload catalogue before commit"
    );

    state.commit_build_catalogue();
    state.receive();
    let after_commit = state.game.catalogue.clone().expect("catalogue reloaded");
    assert!(
        !std::sync::Arc::ptr_eq(&before, &after_commit),
        "committing a changed build should reload catalogue"
    );
}
