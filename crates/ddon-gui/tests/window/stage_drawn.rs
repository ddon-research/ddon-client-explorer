//! A stage put on the device: an image larger than the stage's side halved until it fits, an
//! image two files hold added once, and the view framing the stage's ground, its scroll
//! collision, within the whole stage.

use crate::common::{at_once, client_of, no_repaint, quad_scene, stage_client};
use ddon_client::deps::ResourceKey;
use ddon_client_fs::VersionList;
use ddon_client_test::fixture::stage::{STAGE, STAGE_NAME};
use ddon_export::stage::Layer;
use ddon_gui::model3d::{Framing, Orbit};
use ddon_gui::stage_scene::{self, Placed, Showing, StageFile, StageLayoutsState, StagePlan};
use ddon_gui::state::Job;
use ddon_gui::ui::Explorer;
use ddon_render::glam::{Mat4, Vec2, Vec3};
use ddon_render::{
    Bounds, Draw, Image, Material, Projection, Sampler, Scene, SceneImage, Texture, UvTransform,
    Vertex, Wrap,
};
use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;
use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};

/// An image of `width` by `height` pixels, each pixel's channels `value`.
pub(super) fn image(width: u32, height: u32, value: u8) -> Image {
    let pixels = usize::try_from(width * height * 4).expect("small");
    Image {
        width,
        height,
        pixels: vec![value; pixels],
    }
}

#[rstest]
#[case::fits_already(image(4, 4, 9), 4, None)]
#[case::one_halving(image(4, 4, 9), 2, Some((2, 2)))]
#[case::two_halvings(image(8, 8, 9), 2, Some((2, 2)))]
#[case::a_long_side(image(8, 2, 9), 2, Some((2, 1)))]
#[case::odd_sides(image(3, 3, 9), 1, Some((1, 1)))]
#[case::pixels_short_of_the_size(Image { width: 4, height: 4, pixels: vec![0; 3] }, 2, None)]
fn an_image_is_halved_until_it_fits(
    #[case] image: Image,
    #[case] side: u32,
    #[case] fitted: Option<(u32, u32)>,
) {
    let found = stage_scene::fitted(&image, side);
    assert_eq!(
        found.as_ref().map(|found| (found.width, found.height)),
        fitted
    );
    if let Some(found) = found {
        assert_eq!(
            found.pixels.len(),
            usize::try_from(found.width * found.height * 4).expect("small")
        );
    }
}

#[test]
fn a_halved_pixel_is_the_mean_of_the_four_it_covers() {
    let mut pixels = Vec::new();
    for value in [0_u8, 100, 50, 250] {
        pixels.extend([value; 4]);
    }
    let two = Image {
        width: 2,
        height: 2,
        pixels,
    };
    let one = stage_scene::fitted(&two, 1).expect("halved");
    assert_eq!(one.pixels, [100; 4]);
}

#[test]
fn a_stage_s_images_are_halved_as_its_files_are_built() {
    let scene = Scene {
        images: vec![
            SceneImage::Rgba(image(2048, 1024, 1)),
            SceneImage::Rgba(image(512, 512, 2)),
        ],
        ..Scene::default()
    };
    let fitted = stage_scene::fit_images(scene, stage_scene::STAGE_IMAGE_SIDE);
    let sides: Vec<(u32, u32)> = fitted
        .images
        .iter()
        .map(|image| (image.width(), image.height()))
        .collect();
    assert_eq!(sides, [(1024, 512), (512, 512)]);
}

/// A scene of one triangle from `low` to `high`, textured with each of `images`.
pub(super) fn textured(low: f32, high: f32, images: Vec<Image>) -> Arc<Scene> {
    let vertex = |position: [f32; 3]| Vertex {
        position,
        normal: [0.0, 1.0, 0.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        uv1: [0.0, 0.0],
        color: [1.0; 4],
    };
    let materials = (0..images.len())
        .map(|at| Material {
            texture: Some(Texture {
                image: at,
                sampler: Sampler {
                    wrap_u: Wrap::Repeat,
                    wrap_v: Wrap::Repeat,
                    linear: true,
                },
                transform: UvTransform::IDENTITY,
            }),
            ..Material::default()
        })
        .collect();
    let draws = (0..images.len())
        .map(|material| Draw {
            vertices: vec![
                vertex([low, low, low]),
                vertex([high, low, low]),
                vertex([high, high, high]),
            ],
            indices: vec![0, 1, 2],
            material,
            mesh: 0,
            ..Draw::default()
        })
        .collect();
    Arc::new(Scene {
        draws,
        materials,
        images: images.into_iter().map(SceneImage::Rgba).collect(),
        notes: Vec::new(),
        ..Scene::default()
    })
}

pub(super) fn file(layer: Layer, scene: Arc<Scene>) -> StageFile {
    StageFile::with_scene(
        layer,
        ResourceKey::Path {
            type_id: 0,
            path: "file".to_owned(),
        },
        None,
        scene,
    )
}

fn place(file: usize, layer: Layer) -> Placed {
    Placed {
        file,
        layer,
        matrix: Mat4::IDENTITY,
        name: String::new(),
        layout: None,
        record: None,
    }
}

/// A stage of `files`, each placed once.
pub(super) fn plan(files: Vec<StageFile>) -> StagePlan {
    let placed = files
        .iter()
        .enumerate()
        .map(|(at, file)| place(at, file.layer))
        .collect();
    StagePlan {
        number: 7,
        own: String::new(),
        files,
        placed,
        layouts: Vec::new(),
        layouts_state: StageLayoutsState::Loaded,
        lines: Vec::new(),
        completeness: String::new(),
    }
}

#[test]
fn an_image_two_files_hold_is_added_once() {
    let shared = image(2, 2, 7);
    let stage = plan(vec![
        file(
            Layer::Scenery,
            textured(0.0, 1.0, vec![shared.clone(), image(2, 2, 8)]),
        ),
        file(
            Layer::Objects,
            textured(0.0, 1.0, vec![image(2, 2, 9), shared]),
        ),
    ]);
    let mesh = stage_scene::combine(&stage, &Showing::default()).expect("drawn");
    assert_eq!(mesh.scene.images.len(), 3);
    assert!(
        mesh.summary.contains("3 images (1 shared)"),
        "{}",
        mesh.summary
    );
    // Each material reads the image it read in its file.
    let px = |idx: usize| mesh.scene.images[idx].as_rgba().expect("rgba").pixels[0];
    let read: Vec<u8> = mesh
        .scene
        .materials
        .iter()
        .map(|material| px(material.texture.as_ref().expect("textured").image))
        .collect();
    assert_eq!(read, [7, 8, 9, 7]);
}

#[rstest]
#[case::the_ground(true, Vec3::splat(-1.0), Vec3::splat(1.0))]
#[case::every_vertex_without_ground(false, Vec3::splat(-1.0), Vec3::splat(100.0))]
fn the_view_frames_the_stage_s_ground(
    #[case] with_ground: bool,
    #[case] min: Vec3,
    #[case] max: Vec3,
) {
    let mut files = vec![file(
        Layer::Scenery,
        textured(-1.0, 100.0, vec![image(1, 1, 0)]),
    )];
    if with_ground {
        files.push(file(
            Layer::ScrollCollision,
            textured(-1.0, 1.0, vec![image(1, 1, 0)]),
        ));
    }
    let stage = plan(files);
    let scenery = Showing {
        layers: BTreeSet::from([Layer::Scenery]),
        layout: None,
    };
    let mesh = stage_scene::combine(&stage, &scenery).expect("drawn");
    assert_eq!(
        mesh.bounds,
        Bounds {
            min: Vec3::splat(-1.0),
            max: Vec3::splat(100.0)
        }
    );
    assert_eq!(mesh.framed, Bounds { min, max });
}

#[test]
fn an_orbit_fits_the_framed_box_and_keeps_to_the_whole() {
    let framed = Bounds {
        min: Vec3::splat(-1.0),
        max: Vec3::splat(1.0),
    };
    let whole = Bounds {
        min: Vec3::splat(-100.0),
        max: Vec3::splat(100.0),
    };
    let orbit = Orbit::fitting(Framing { framed, whole });
    let alone = Orbit::framing(framed);
    assert_eq!(orbit.target, alone.target);
    assert_eq!(orbit.distance, alone.distance);
    assert!((orbit.extent - whole.radius()).abs() < 1.0e-3);
    assert!(orbit.limit.min.x < whole.min.x && orbit.limit.max.x > whole.max.x);
    let camera = orbit.camera(1.0);
    assert!(
        camera.far > orbit.distance + whole.radius(),
        "the far plane holds the whole stage"
    );
}

#[test]
fn ray_picking_picks_interior_prop_inside_enclosing_outer_room() {
    let v = |position: [f32; 3]| Vertex {
        position,
        normal: [0.0, 0.0, 1.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        uv1: [0.0, 0.0],
        color: [1.0; 4],
    };
    // Outer room: back wall at z=-20 (y in [-5, 5]) and side walls at x=+-20 extending to z=+20,
    // open in front so the camera at z=10 sees inside, with AABB enclosing the interior prop.
    let room = Arc::new(Scene {
        draws: vec![Draw {
            vertices: vec![
                // Back wall (indices 0..4)
                v([-20.0, -5.0, -20.0]),
                v([20.0, -5.0, -20.0]),
                v([20.0, 5.0, -20.0]),
                v([-20.0, 5.0, -20.0]),
                // Left wall (indices 4..8)
                v([-20.0, -20.0, -20.0]),
                v([-20.0, -20.0, 20.0]),
                v([-20.0, 20.0, 20.0]),
                v([-20.0, 20.0, -20.0]),
                // Right wall (indices 8..12)
                v([20.0, -20.0, -20.0]),
                v([20.0, -20.0, 20.0]),
                v([20.0, 20.0, 20.0]),
                v([20.0, 20.0, -20.0]),
            ],
            indices: vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7, 8, 9, 10, 8, 10, 11],
            material: 0,
            mesh: 0,
            ..Draw::default()
        }],
        materials: vec![Material::default()],
        images: Vec::new(),
        notes: Vec::new(),
        ..Scene::default()
    });
    let prop = quad_scene([
        [-1.0, -1.0, 0.0],
        [1.0, -1.0, 0.0],
        [1.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0],
    ]);
    let stage = plan(vec![file(Layer::Scenery, room), file(Layer::Objects, prop)]);
    let mut orbit = Orbit::framing(Bounds {
        min: Vec3::splat(-1.0),
        max: Vec3::splat(1.0),
    });
    orbit.target = Vec3::ZERO;
    orbit.yaw = 0.0;
    orbit.pitch = 0.0;
    orbit.distance = 10.0;

    let showing = Showing::default();
    assert_eq!(
        stage_scene::pick(&stage, &showing, &orbit, 1.0, Vec2::ZERO),
        Some(1),
        "interior prop wins over enclosing room AABB and farther back wall"
    );
    // Aiming above the prop and above the back wall's y=5 top misses all triangles -> None.
    assert_eq!(
        stage_scene::pick(&stage, &showing, &orbit, 1.0, Vec2::new(0.0, 0.6)),
        None
    );
    // Aiming at the back wall beside the prop picks the room.
    assert_eq!(
        stage_scene::pick(&stage, &showing, &orbit, 1.0, Vec2::new(0.5, 0.0)),
        Some(0)
    );
    // Orthographic picking works through parallel rays too.
    orbit.projection = Projection::Orthographic;
    assert_eq!(
        stage_scene::pick(&stage, &showing, &orbit, 1.0, Vec2::ZERO),
        Some(1)
    );
}

#[test]
fn ray_picking_handles_partially_behind_camera_geometry() {
    let floor = quad_scene([
        [-50.0, 0.0, -50.0],
        [50.0, 0.0, -50.0],
        [50.0, 0.0, 50.0],
        [-50.0, 0.0, 50.0],
    ]);
    let stage = plan(vec![file(Layer::Scenery, floor)]);
    let mut orbit = Orbit::framing(Bounds {
        min: Vec3::splat(-50.0),
        max: Vec3::splat(50.0),
    });
    orbit.target = Vec3::ZERO;
    orbit.yaw = 0.0;
    orbit.pitch = 0.2;
    orbit.distance = 10.0;
    // Corners at z = +50 are behind the eye at z ≈ 9.8, so < 8 corners project in front.
    assert_eq!(
        stage_scene::pick(&stage, &Showing::default(), &orbit, 1.0, Vec2::ZERO),
        Some(0)
    );
}

#[test]
fn placed_bounds_and_clipped_box_edges_cover_transformed_placement() {
    let box_scene = quad_scene([
        [-1.0, -1.0, -1.0],
        [1.0, -1.0, -1.0],
        [1.0, 1.0, 1.0],
        [-1.0, 1.0, 1.0],
    ]);
    let mut stage = plan(vec![file(Layer::Objects, box_scene)]);
    stage.placed[0].matrix = Mat4::from_translation(Vec3::new(10.0, 2.0, -5.0));
    let bounds = stage_scene::placed_bounds(&stage, 0).expect("bounds");
    assert_eq!(bounds.center(), Vec3::new(10.0, 2.0, -5.0));

    let corners = stage_scene::placed_corners(&stage, 0).expect("corners");
    let mut orbit = Orbit::framing(bounds);
    orbit.target = Vec3::new(10.0, 2.0, -5.0);
    orbit.yaw = 0.0;
    orbit.pitch = 0.0;
    orbit.distance = 0.5;
    let camera = orbit.camera(1.0);
    let edges = stage_scene::clip_box_edges(camera.view_projection(), corners);
    assert!(!edges.is_empty(), "visible edges survive near-plane clip");
    assert!(
        edges
            .iter()
            .flatten()
            .all(|p| p.x.is_finite() && p.y.is_finite())
    );
}

fn click_pos(harness: &mut Harness<'static, Explorer>, pos: Pos2) {
    let event = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.hover_at(pos);
    harness.step();
    harness.event(event(true));
    harness.step();
    harness.event(event(false));
    harness.step();
    harness.step();
}

fn drag_canvas(harness: &mut Harness<'static, Explorer>, from: Pos2, to: Pos2) {
    harness.hover_at(from);
    harness.drag_at(from);
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.drop_at(to);
    harness.step();
}

fn stage_window_with_quad() -> (
    Harness<'static, Explorer>,
    usize,
    Bounds,
    Pos2,
    eframe::egui::Rect,
) {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("keys");
    explorer.state.open(client_of(
        Arc::new(stage_client().source()),
        VersionList::Absent,
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(vec2(1200.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run_steps(8);

    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.run_steps(4);
    let btn = format!("{STAGE_NAME} ({STAGE})");
    harness.get_by_role_and_label(Role::Button, &btn).click();
    harness.run_steps(8);

    let quad = quad_scene([
        [-20.0, -20.0, 0.0],
        [20.0, -20.0, 0.0],
        [20.0, 20.0, 0.0],
        [-20.0, 20.0, 0.0],
    ]);
    let (target_index, target_bounds) = {
        let stage = harness
            .state_mut()
            .state
            .game
            .stage
            .as_mut()
            .expect("stage");
        let idx = stage_scene::shown(
            &stage.plan,
            &Showing {
                layers: BTreeSet::from([Layer::Objects]),
                layout: None,
            },
        )
        .next()
        .expect("object place");
        let file = stage.plan.placed[idx].file;
        stage.plan.files[file].built = Some(Ok(quad));
        let mesh = stage_scene::combine(&stage.plan, &stage.showing).expect("combined");
        let bounds = stage_scene::placed_bounds(&stage.plan, idx).expect("bounds");
        stage.orbit = Some(Orbit::framing(mesh.bounds));
        stage.mesh = Some(Ok(Arc::new(mesh)));
        (idx, bounds)
    };
    harness.run_steps(4);

    let rect = harness.get_by_role_and_label(Role::Image, "3D view").rect();
    let aspect = rect.width() / rect.height();
    let orbit = harness
        .state()
        .state
        .game
        .stage
        .as_ref()
        .expect("stage")
        .orbit
        .expect("orbit");
    let ndc = orbit
        .project(aspect, target_bounds.center())
        .expect("in front");
    let screen_pos = Pos2::new(
        rect.min.x + f32::midpoint(ndc.x, 1.0) * rect.width(),
        rect.min.y + (1.0 - ndc.y) * 0.5 * rect.height(),
    );
    (harness, target_index, target_bounds, screen_pos, rect)
}

fn stage_ref<'a>(harness: &'a Harness<'static, Explorer>) -> &'a ddon_gui::state::StageView {
    harness.state().state.game.stage.as_ref().expect("stage")
}

#[test]
fn focus_click_does_not_pick_and_frame_selection_frames_picked_place() {
    let (mut harness, target_index, target_bounds, screen_pos, rect) = stage_window_with_quad();

    assert!(harness.query_by_label("Frame selection").is_none());

    // First click focuses the unfocused canvas without picking.
    click_pos(&mut harness, screen_pos);
    assert_eq!(
        stage_ref(&harness).picked,
        None,
        "focus-granting click must not pick"
    );
    harness.hover_at(Pos2::ZERO);
    harness.run_steps(30);

    // Second click on the already-focused canvas picks the placement.
    click_pos(&mut harness, screen_pos);
    assert_eq!(stage_ref(&harness).picked, Some(target_index));

    // Frame selection button centers orbit.target on the picked placement and marks user control.
    harness.get_by_label("Frame selection").click();
    harness.run();
    let framed_sel = stage_ref(&harness).orbit.expect("orbit");
    assert!(
        (framed_sel.target - target_bounds.center()).length() < 1.0e-4,
        "{} vs {}",
        framed_sel.target,
        target_bounds.center()
    );
    assert!(stage_ref(&harness).is_user_controlled());

    // Dragging to orbit must not clear or re-pick selection.
    drag_canvas(
        &mut harness,
        rect.center(),
        rect.center() + vec2(40.0, 15.0),
    );
    let after_drag = stage_ref(&harness).orbit.expect("orbit");
    assert_ne!(after_drag.yaw, framed_sel.yaw);
    assert_eq!(stage_ref(&harness).picked, Some(target_index));

    // Shift+F frames the selection again without triggering bare F (Frame all).
    harness.key_combination_modifiers(Modifiers::SHIFT, &[Key::F]);
    harness.run();
    let after_shift_f = stage_ref(&harness).orbit.expect("orbit");
    assert!((after_shift_f.target - target_bounds.center()).length() < 1.0e-4);
    assert!((after_shift_f.yaw - framed_sel.yaw).abs() < 1.0e-4);
}

#[rstest]
#[case::user_moved_keeps_camera(true)]
#[case::auto_camera_frames_late_ground(false)]
fn late_scroll_collision_respects_user_camera_control(#[case] user_moves: bool) {
    let queue: Arc<Mutex<VecDeque<Job>>> = Arc::new(Mutex::new(VecDeque::new()));
    let q_spawn = Arc::clone(&queue);
    let spawn = Arc::new(move |job: Job| {
        q_spawn.lock().expect("lock").push_back(job);
    });
    let mut explorer = Explorer::new(spawn, no_repaint()).expect("keys");
    explorer.state.open(client_of(
        Arc::new(stage_client().source()),
        VersionList::Absent,
        None,
    ));

    let drain_all = |harness: &mut Harness<'static, Explorer>,
                     queue: &Arc<Mutex<VecDeque<Job>>>| {
        let mut drained = false;
        for _ in 0..128 {
            let next = queue.lock().expect("lock").pop_front();
            let Some(job) = next else {
                drained = true;
                break;
            };
            job();
            harness.step();
        }
        assert!(drained, "job queue did not drain within 128 steps");
    };

    let mut harness = Harness::builder()
        .with_size(vec2(1200.0, 900.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    drain_all(&mut harness, &queue);
    harness.run_steps(2);

    harness.get_by_role_and_label(Role::Tab, "Objects").click();
    harness.step();
    let btn = format!("{STAGE_NAME} ({STAGE})");
    harness.get_by_role_and_label(Role::Button, &btn).click();
    harness.step();

    // Run StagePlanned (and ObjectFiles), calling `receive()` directly so `build_layers()`
    // queues only the 3 layer jobs before `combine_stage()` runs.
    let mut deferred = Vec::new();
    for _ in 0..64 {
        let next = queue.lock().expect("lock").pop_front();
        let Some(job) = next else {
            break;
        };
        job();
        harness.state_mut().state.receive();
        if harness.state().state.game.stage.is_some() {
            loop {
                let layer_job = queue.lock().expect("lock").pop_front();
                let Some(layer_job) = layer_job else {
                    break;
                };
                deferred.push(layer_job);
            }
            break;
        }
    }

    // Run non-ground jobs (`Scenery`, `Objects`, and initial `StageMesh`), holding `ScrollCollision` (index 2).
    assert_eq!(
        deferred.len(),
        4,
        "expected Scenery, Objects, ScrollCollision, StageMesh"
    );
    let mut deferred_iter = deferred.into_iter();
    let scenery_job = deferred_iter.next().expect("scenery");
    let objects_job = deferred_iter.next().expect("objects");
    let ground_job = deferred_iter.next().expect("ground");
    let initial_combine = deferred_iter.next().expect("initial combine");
    scenery_job();
    objects_job();
    initial_combine();
    // Stepping drains `StageBuilt` and calls `combine_stage()` to queue `StageMesh`.
    harness.step();
    drain_all(&mut harness, &queue);
    harness.run_steps(2);
    assert!(
        ddon_gui::stage_scene::ground(
            &harness
                .state()
                .state
                .game
                .stage
                .as_ref()
                .expect("stage")
                .plan
        )
        .is_none(),
        "ground must still be unbuilt before late ScrollCollision arrives"
    );

    let initial = harness
        .state()
        .state
        .game
        .stage
        .as_ref()
        .expect("stage")
        .orbit
        .expect("initial orbit from scenery");

    if user_moves {
        let rect = harness.get_by_role_and_label(Role::Image, "3D view").rect();
        drag_canvas(
            &mut harness,
            rect.center(),
            rect.center() + vec2(60.0, 20.0),
        );
    }
    let before_ground = harness
        .state()
        .state
        .game
        .stage
        .as_ref()
        .expect("stage")
        .orbit
        .expect("orbit before ground");
    if user_moves {
        assert_ne!(before_ground.yaw, initial.yaw);
    }

    // Now the late ScrollCollision job completes and triggers StageMesh with grounded=true.
    ground_job();
    harness.run();
    drain_all(&mut harness, &queue);
    harness.run();

    let after_ground = harness
        .state()
        .state
        .game
        .stage
        .as_ref()
        .expect("stage")
        .orbit
        .expect("orbit after ground");
    if user_moves {
        assert_eq!(
            after_ground, before_ground,
            "late ScrollCollision must not yank a user-moved camera"
        );
    } else {
        assert_ne!(
            after_ground, before_ground,
            "auto camera still frames ground when user has not moved it"
        );
    }
}

#[test]
fn stage_combine_remaps_extended_texture_indices_and_preserves_state() {
    let mut mat_a = Material {
        name: Some("terrain_a".to_owned()),
        technique: Some("TDDMaterialStdScrVtxAlpBld".to_owned()),
        technique_kind: ddon_render::TechniqueKind::TerrainVertexAlphaBlend,
        technique_family: ddon_render::TechniqueFamily::Stage,
        blend_mode: ddon_render::BlendMode::Additive,
        depth: ddon_render::DepthState {
            test: true,
            write: false,
        },
        draw_pass: Some(15),
        ..Material::default()
    };
    let tex = |image: usize| Texture {
        image,
        sampler: Sampler {
            wrap_u: Wrap::Repeat,
            wrap_v: Wrap::Repeat,
            linear: true,
        },
        transform: UvTransform::IDENTITY,
    };
    mat_a.texture = Some(tex(0));
    mat_a.extended.albedo_ex_texture = Some(tex(1));
    mat_a.extended.lightmap_texture = Some(tex(1));
    let mut scene_a = (*textured(0.0, 1.0, vec![image(2, 2, 10), image(2, 2, 20)])).clone();
    scene_a.materials = vec![mat_a];
    scene_a.draws.truncate(1);
    scene_a.draws[0].vertices[0].uv1 = [0.25, 0.75];

    let mut mat_b = Material {
        name: Some("terrain_b".to_owned()),
        technique: Some("TWater".to_owned()),
        technique_kind: ddon_render::TechniqueKind::Water,
        technique_family: ddon_render::TechniqueFamily::Stage,
        ..Material::default()
    };
    mat_b.texture = Some(tex(0));
    mat_b.extended.normal_ex_texture = Some(tex(1));
    mat_b.extended.albedo_blend_texture = Some(tex(1));
    let mut scene_b = (*textured(0.0, 1.0, vec![image(2, 2, 30), image(2, 2, 40)])).clone();
    scene_b.materials = vec![mat_b];
    scene_b.draws.truncate(1);

    let stage = plan(vec![
        file(Layer::Scenery, Arc::new(scene_a)),
        file(Layer::Objects, Arc::new(scene_b)),
    ]);
    let mesh = stage_scene::combine(&stage, &Showing::default()).expect("drawn");
    assert_eq!(mesh.scene.images.len(), 4);
    let out_b = &mesh.scene.materials[1];
    assert_eq!(out_b.technique.as_deref(), Some("TWater"));
    let px = |t: Texture| mesh.scene.images[t.image].as_rgba().expect("rgba").pixels[0];
    assert_eq!(out_b.extended.normal_ex_texture.map(px), Some(40));
    assert_eq!(out_b.extended.albedo_blend_texture.map(px), Some(40));
    assert_eq!(mesh.scene.draws[0].vertices[0].uv1, [0.25, 0.75]);
    assert_eq!(
        mesh.scene.materials[0].blend_mode,
        ddon_render::BlendMode::Additive
    );
    assert!(!mesh.scene.materials[0].depth.write);
    assert_eq!(mesh.scene.materials[0].draw_pass, Some(15));
}
