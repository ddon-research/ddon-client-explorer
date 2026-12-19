//! Instanced stage scene building, `O(instances)` visibility toggles, and on-demand stage layout loading.

use crate::common::{client_of, no_repaint, quad_scene, stage_client};
use crate::stage_drawn::{file, image, plan, textured};
use ddon_client::index::StageLayouts;
use ddon_client_fs::VersionList;
use ddon_client_test::fixture::stage::{STAGE, STAGE_NAME};
use ddon_export::stage::Layer;
use ddon_gui::stage_scene::{self, Placed, Showing, StageLayoutsState};
use ddon_gui::state::Job;
use ddon_gui::ui::Explorer;
use ddon_render::glam::{Mat4, Vec3};
use ddon_render::{CompressedFormat, CompressedImage, Scene};
use eframe::egui::accesskit::Role;
use eframe::egui::vec2;
use eframe::egui_wgpu::{ScreenDescriptor, wgpu};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};

#[test]
fn combine_clears_per_part_skin_node_and_variant_material_indices() {
    let mut part = Arc::unwrap_or_clone(quad_scene([
        [-1.0, -1.0, 0.0],
        [1.0, -1.0, 0.0],
        [1.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0],
    ]));
    part.draws[0].skin = Some(ddon_render::DrawSkin {
        skin: 0,
        vertices: Vec::new(),
    });
    part.draws[0].node = Some(2);
    part.draws[0].variant_materials = BTreeMap::from([(0, 1)]);
    let stage = plan(vec![file(Layer::Scenery, Arc::new(part))]);
    let combined = stage_scene::combine(&stage, &Showing::default()).expect("combined");
    assert_eq!(combined.scene.draws.len(), 1);
    let draw = &combined.scene.draws[0];
    assert_eq!(draw.skin, None);
    assert_eq!(draw.node, None);
    assert!(draw.variant_materials.is_empty());
}

#[test]
fn cached_image_hashes_deduplicate_across_combines_and_fallback_handles_direct_mutation() {
    let shared = image(2, 2, 7);
    let mut stage = plan(vec![
        file(
            Layer::Scenery,
            textured(0.0, 1.0, vec![shared.clone(), image(2, 2, 8)]),
        ),
        file(
            Layer::Objects,
            textured(0.0, 1.0, vec![image(2, 2, 9), shared]),
        ),
    ]);
    let first = stage_scene::combine(&stage, &Showing::default()).expect("first");
    assert_eq!(first.scene.images.len(), 3);
    assert!(first.summary.contains("3 images (1 shared)"));
    stage.files[1].built = Some(Ok(textured(
        0.0,
        1.0,
        vec![image(2, 2, 10), image(2, 2, 8)],
    )));
    let second = stage_scene::combine(&stage, &Showing::default()).expect("second");
    assert_eq!(second.scene.images.len(), 3);
    assert!(second.summary.contains("3 images (1 shared)"));
}

#[test]
fn instanced_stage_toggles_layers_and_layouts_in_place_without_rebuilding_prototypes() {
    let proto_a = quad_scene([
        [-1.0, -1.0, 0.0],
        [1.0, -1.0, 0.0],
        [1.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0],
    ]);
    let proto_b = quad_scene([
        [-0.5, -0.5, 0.0],
        [0.5, -0.5, 0.0],
        [0.5, 0.5, 0.0],
        [-0.5, 0.5, 0.0],
    ]);
    let mut stage = plan(vec![
        file(Layer::Scenery, Arc::clone(&proto_a)),
        file(Layer::Objects, Arc::clone(&proto_b)),
        file(Layer::ShadowProxy, Arc::clone(&proto_b)),
    ]);
    stage.layouts = vec!["lot_a".to_owned(), "lot_b".to_owned()];
    stage.placed = vec![
        Placed {
            file: 0,
            layer: Layer::Scenery,
            matrix: Mat4::IDENTITY,
            name: "scenery".to_owned(),
            layout: None,
            record: None,
        },
        Placed {
            file: 1,
            layer: Layer::Objects,
            matrix: Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0)),
            name: "obj_a".to_owned(),
            layout: Some("lot_a".to_owned()),
            record: Some(1),
        },
        Placed {
            file: 1,
            layer: Layer::Objects,
            matrix: Mat4::from_translation(Vec3::new(20.0, 0.0, 0.0)),
            name: "obj_b".to_owned(),
            layout: Some("lot_b".to_owned()),
            record: Some(2),
        },
        Placed {
            file: 2,
            layer: Layer::ShadowProxy,
            matrix: Mat4::IDENTITY,
            name: "proxy".to_owned(),
            layout: None,
            record: None,
        },
    ];
    let (mut inst, mesh) =
        stage_scene::build_instanced(42, &stage, &Showing::default()).expect("instanced");
    assert_eq!(inst.stage_id, 42);
    assert_eq!(mesh.scene.draws, []);
    assert!(mesh.summary.contains("3 places drawn (2 unique meshes)"));
    assert_eq!(inst.visible_instances().len(), 3);

    // Filter to lot_a: scenery (no layout) + obj_a remain (2 instances).
    let lot_a = Showing {
        layers: BTreeSet::from([Layer::Scenery, Layer::Objects]),
        layout: Some("lot_a".to_owned()),
    };
    let mesh_a = inst.set_showing(&lot_a).expect("lot_a");
    assert!(mesh_a.summary.contains("2 places drawn (2 unique meshes)"));
    assert_eq!(inst.visible_instances().len(), 2);

    // Toggle ShadowProxy on alone.
    let proxy_only = Showing {
        layers: BTreeSet::from([Layer::ShadowProxy]),
        layout: None,
    };
    let mesh_p = inst.set_showing(&proxy_only).expect("proxy");
    assert!(mesh_p.summary.contains("1 places drawn (1 unique meshes)"));
    assert_eq!(inst.visible_instances().len(), 1);
    assert_eq!(inst.visible_instances()[0].prototype, 2);
}

#[test]
fn deferred_stage_layouts_skip_objects_until_loaded_and_preserve_built_scenery() {
    use ddon_client::index::{StageLayouts, stage_layout_count};

    let client = stage_client();
    let (records, tree) = crate::common::records_of(&client);
    let effect = ddon_gui::model3d::effect(&records).ok();

    let (mut plan, _, mut stage_tree) = stage_scene::plan_with(
        &records,
        &tree,
        effect.as_ref(),
        &STAGE.to_string(),
        StageLayouts::Skip,
    )
    .expect("skip plan");
    assert_eq!(
        stage_layout_count(&records.index, &stage_tree.own),
        1,
        "fixture stage has 1 layout entry"
    );
    assert_eq!(
        plan.layouts_state,
        StageLayoutsState::Deferred { available: 1 }
    );
    assert_eq!(
        plan.placed
            .iter()
            .filter(|p| p.layer == Layer::Objects)
            .count(),
        0
    );
    // Build scenery before loading layouts.
    let own = plan.own.clone();
    for file in &mut plan.files {
        file.built = Some(stage_scene::build(&records, &own, effect.as_ref(), file).map(Arc::new));
    }

    stage_scene::load_layouts(&records, &tree, effect.as_ref(), &mut stage_tree, &mut plan)
        .expect("layouts load");
    assert_eq!(plan.layouts_state, StageLayoutsState::Loaded);
    assert_eq!(
        plan.placed
            .iter()
            .filter(|p| p.layer == Layer::Objects)
            .count(),
        2
    );
    assert!(
        plan.files
            .iter()
            .filter(|f| f.layer == Layer::Scenery)
            .all(|f| matches!(f.built, Some(Ok(_)))),
        "already-built scenery is preserved when deferred layouts load"
    );
}

#[test]
fn compressed_stage_images_are_preserved_by_fit_and_deduplicated_in_combine() {
    let bc1 = CompressedImage {
        width: 2048,
        height: 2048,
        format: CompressedFormat::Bc1UnormSrgb,
        mips: vec![vec![1u8; 8]],
        fallback: None,
    };
    let fitted = stage_scene::fit_images(
        Scene {
            images: vec![
                ddon_render::SceneImage::Compressed(bc1.clone()),
                ddon_render::SceneImage::Rgba(image(2048, 1024, 9)),
            ],
            ..Scene::default()
        },
        1024,
    );
    assert_eq!(
        (fitted.images[0].width(), fitted.images[1].width()),
        (2048, 1024),
        "compressed images are preserved while oversized RGBA8 images halve"
    );
    assert_eq!(fitted.images[0].as_compressed().expect("kept").width, 2048);

    let make_compressed_scene = |comp: CompressedImage| {
        let mut s = Arc::unwrap_or_clone(textured(0.0, 1.0, vec![image(1, 1, 0)]));
        s.images = vec![ddon_render::SceneImage::Compressed(comp)];
        Arc::new(s)
    };
    let stage = plan(vec![
        file(Layer::Scenery, make_compressed_scene(bc1.clone())),
        file(Layer::Objects, make_compressed_scene(bc1)),
    ]);
    let combined = stage_scene::combine(&stage, &Showing::default()).expect("combined");
    assert_eq!(combined.scene.images.len(), 1);
    assert!(combined.scene.images[0].is_compressed());
    assert!(combined.summary.contains("1 images (1 shared)"));
}

fn drain_all(harness: &mut Harness<'static, Explorer>, queue: &Arc<Mutex<VecDeque<Job>>>) {
    for _ in 0..128 {
        let Some(job) = queue.lock().expect("lock").pop_front() else {
            return;
        };
        job();
        harness.step();
    }
}

fn render_harness_gpu(
    gpu: &eframe::egui_wgpu::RenderState,
    harness: &mut Harness<'static, Explorer>,
) {
    let output = harness.output().clone();
    let jobs = harness
        .ctx
        .tessellate(output.shapes, output.pixels_per_point);
    let size = [1200, 900];
    let screen = ScreenDescriptor {
        size_in_pixels: size,
        pixels_per_point: output.pixels_per_point,
    };
    let texture = crate::model3d::window_texture(gpu, size);
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let mut renderer = gpu.renderer.write();
    let prepared = renderer.update_buffers(&gpu.device, &gpu.queue, &mut encoder, &jobs, &screen);
    {
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("stage-window"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
            .forget_lifetime();
        renderer.render(&mut pass, &jobs, &screen);
    }
    drop(renderer);
    gpu.queue
        .submit(prepared.into_iter().chain([encoder.finish()]));
    let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
}

fn open_stage_window(queue: &Arc<Mutex<VecDeque<Job>>>) -> Harness<'static, Explorer> {
    let q_spawn = Arc::clone(queue);
    let spawn = Arc::new(move |job: Job| {
        q_spawn.lock().expect("lock").push_back(job);
    });
    let mut explorer = Explorer::new(spawn, no_repaint()).expect("keys");
    if let Some(gpu) = crate::model3d::render_state() {
        explorer.attach_device(Some(gpu));
    }
    explorer.state.open(client_of(
        Arc::new(stage_client().source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(vec2(1200.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    drain_all(&mut harness, queue);
    harness.run_steps(2);
    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.step();
    let btn = format!("{STAGE_NAME} ({STAGE})");
    harness.get_by_role_and_label(Role::Button, &btn).click();
    harness.step();
    drain_all(&mut harness, queue);
    harness.run_steps(2);
    harness
}

#[test]
fn instanced_stage_draws_in_window_pass_and_loads_deferred_layouts_via_ui() {
    let queue: Arc<Mutex<VecDeque<Job>>> = Arc::new(Mutex::new(VecDeque::new()));
    let mut harness = open_stage_window(&queue);

    // Toggle layer & layout synchronously on the live instanced stage.
    harness.state_mut().state.show_layer(Layer::Objects, false);
    harness.state_mut().state.show_layer(Layer::Objects, true);
    harness.state_mut().state.show_layout(1);
    harness.state_mut().state.show_layout(0);

    // When a graphics device is present, render the live instanced stage pass into a window texture.
    if let Some(gpu) = crate::model3d::render_state() {
        render_harness_gpu(gpu, &mut harness);
    }

    // Exercise the Deferred layouts UI button, spinner, and on-demand load_stage_layouts job.
    let (records, tree) = (
        harness.state().state.records.clone().expect("records open"),
        Arc::clone(&harness.state().state.tree),
    );
    let effect = ddon_gui::model3d::effect(&records).ok();
    let (skip_plan, _, _) = stage_scene::plan_with(
        &records,
        &tree,
        effect.as_ref(),
        &STAGE.to_string(),
        StageLayouts::Skip,
    )
    .expect("skip plan");
    {
        let stage = harness
            .state_mut()
            .state
            .game
            .stage
            .as_mut()
            .expect("stage");
        stage.plan = skip_plan.clone();
        stage.showing.layers.remove(&Layer::Objects);
        stage.layouts_loading = false;
    }
    harness.step();
    harness.get_by_label("Load object layouts (1)").click();
    harness.step();
    assert!(
        harness
            .state()
            .state
            .game
            .stage
            .as_ref()
            .expect("stage")
            .layouts_loading
    );
    drain_all(&mut harness, &queue);
    harness.run_steps(2);
    let final_stage = harness.state().state.game.stage.as_ref().expect("stage");
    assert_eq!(final_stage.plan.layouts_state, StageLayoutsState::Loaded);
    assert!(final_stage.showing.layers.contains(&Layer::Objects));

    // Enabling Objects on a deferred stage also triggers on-demand layout loading.
    {
        let stage = harness
            .state_mut()
            .state
            .game
            .stage
            .as_mut()
            .expect("stage");
        stage.plan = skip_plan;
        stage.showing.layers.remove(&Layer::Objects);
    }
    harness.state_mut().state.show_layer(Layer::Objects, true);
    drain_all(&mut harness, &queue);
    assert_eq!(
        harness
            .state()
            .state
            .game
            .stage
            .as_ref()
            .expect("stage")
            .plan
            .layouts_state,
        StageLayoutsState::Loaded
    );
}

#[test]
fn ray_picking_hits_distant_triangle_along_axis_aligned_ray() {
    use ddon_gui::model3d::Orbit;
    use ddon_render::glam::Vec2;
    use ddon_render::{Bounds, Draw, Material, Vertex};

    let vertex = |position: [f32; 3]| Vertex {
        position,
        normal: [0.0, 0.0, -1.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        uv1: [0.0, 0.0],
        color: [1.0; 4],
    };
    let distant = Arc::new(Scene {
        draws: vec![Draw {
            vertices: vec![
                vertex([-10.0, -10.0, 1000.0]),
                vertex([10.0, -10.0, 1000.0]),
                vertex([0.0, 10.0, 1000.0]),
            ],
            indices: vec![0, 1, 2],
            material: 0,
            mesh: 0,
            ..Draw::default()
        }],
        materials: vec![Material::default()],
        images: Vec::new(),
        notes: Vec::new(),
        ..Scene::default()
    });
    let mut stage = plan(vec![file(Layer::Scenery, distant)]);
    stage.placed[0].matrix = Mat4::from_scale(Vec3::new(1.0, 1.0, -1.0));
    let mut orbit = Orbit::framing(Bounds {
        min: Vec3::splat(-10.0),
        max: Vec3::splat(10.0),
    });
    orbit.target = Vec3::new(0.0, 0.0, -1000.0);
    orbit.yaw = 0.0;
    orbit.pitch = 0.0;
    orbit.distance = 1000.0;
    let (origin, dir) = orbit.ray(Vec2::ZERO, 1.0);
    assert_eq!(origin, Vec3::ZERO);
    assert_eq!(dir, Vec3::new(0.0, 0.0, -1.0));
    assert_eq!(
        stage_scene::pick(&stage, &Showing::default(), &orbit, 1.0, Vec2::ZERO),
        Some(0)
    );
}
