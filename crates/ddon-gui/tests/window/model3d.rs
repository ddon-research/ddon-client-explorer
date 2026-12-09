//! The 3D tab: a model and a collision mesh built through the library into the scene a
//! renderer draws, their bounds, each collision part in a colour of its own, a refusal shown
//! with its reason, the orbit camera's turns and zoom, and the tab driven by its labels with
//! no graphics device. The scene's drawing on the device prints `unavailable` without one.

use crate::common::{BUILD, at_once, client_of, no_repaint};
use ddon_client::core::Resource;
use ddon_client::model::ModelFile;
use ddon_client::shader::Shader;
use ddon_client::{BuildNumber, Layout};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::collision::{PartSpec, sbc};
use ddon_client_test::fixture::model::{effect, extra, model};
use ddon_gui::model3d::{self, EFFECT_FILE, Kind, Mesh, Orbit};
use ddon_gui::state::{Asked, State};
use ddon_gui::ui::Explorer;
use ddon_gui::view3d::Drawing;
use ddon_render::glam::Vec3;
use ddon_render::{Bounds, Fill, Projection, Renderer, Shading, View};
use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Modifiers, PointerButton};
use eframe::egui_wgpu::{RenderState, RendererOptions, ScreenDescriptor, WgpuConfiguration, wgpu};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;
use std::sync::{Arc, OnceLock};

/// A model of one triangle, its vertices at (0, 1, 0.5), (1, 0, 0.5) and (2, -1, 0.5).
fn model_file() -> Vec<u8> {
    ModelFile::V210(model(&extra(vec![], &[]), 0))
        .write(Layout::Pc)
        .expect("the model writes")
}

/// The effect file the model's vertices are read through.
fn effect_file() -> Vec<u8> {
    let mut effect = effect(&extra(vec![], &[]));
    // The fixture's texture object holds a constant buffer's body: written as one.
    if let Some(Some(object)) = effect.objects.get_mut(2) {
        object.kind = ddon_client::shader::CBUFFER;
    }
    Shader::V33(effect)
        .write(Layout::Pc)
        .expect("the effect file writes")
}

/// A model of a version with no layout: the model with its version's low byte changed.
fn unknown_model() -> Vec<u8> {
    let mut bytes = model_file();
    bytes[4] = 0xee;
    bytes
}

/// Two parts of three vertices each, vertex `i` at (`i`, 2, -3), one triangle each.
fn collision_file() -> Vec<u8> {
    sbc(&[
        PartSpec {
            vertices: 3,
            triangles: &[([0, 1, 2], 0, 0)],
        },
        PartSpec {
            vertices: 3,
            triangles: &[([0, 1, 2], 1, 0)],
        },
    ])
}

fn entries() -> Vec<ArchiveEntry<'static>> {
    vec![
        ArchiveEntry {
            path: "obj\\m02\\m02",
            class: "rModel",
            bytes: model_file(),
        },
        ArchiveEntry {
            path: "obj\\m02\\unknown",
            class: "rModel",
            bytes: unknown_model(),
        },
        ArchiveEntry {
            path: "stage\\st02\\st02_h00",
            class: "rCollision",
            bytes: collision_file(),
        },
        ArchiveEntry {
            path: "stage\\st02\\broken",
            class: "rCollision",
            bytes: vec![1, 2, 3, 4],
        },
        ArchiveEntry {
            path: "obj\\m02\\m02",
            class: "rTexture",
            bytes: ddon_client_test::fixture::archive::texture(),
        },
    ]
}

/// The client of the meshes, with the effect file or without it.
fn client(with_effect: bool) -> SyntheticClient {
    let client = SyntheticClient::pc(BuildNumber::new(BUILD)).archive("obj/m02.arc", &entries());
    if with_effect {
        client.loose(EFFECT_FILE, effect_file())
    } else {
        client
    }
}

/// The client of the meshes with an effect file of `bytes`.
fn client_with_effect(bytes: Vec<u8>) -> SyntheticClient {
    SyntheticClient::pc(BuildNumber::new(BUILD))
        .archive("obj/m02.arc", &entries())
        .loose(EFFECT_FILE, bytes)
}

#[rstest]
#[case::an_effect_file_that_does_not_read(vec![1, 2, 3], EFFECT_FILE)]
fn a_model_whose_effect_file_does_not_read_is_refused(
    #[case] effect: Vec<u8>,
    #[case] reason: &str,
) {
    let mut state = State::new(at_once(), no_repaint()).expect("the cipher keys");
    state.open(client_of(
        Arc::new(client_with_effect(effect).source()),
        VersionList::Absent,
        None,
    ));
    state.receive();
    state.select(at(&state, "obj/m02/m02.mod"));
    state.receive();
    state.want_mesh();
    state.receive();
    let why = match state.mesh.clone() {
        Asked::Built(Some(Err(why))) => Some(why),
        _ => None,
    }
    .expect("refused");
    assert!(why.contains(reason), "{why}");
}

fn opened(with_effect: bool) -> State {
    let mut state = State::new(at_once(), no_repaint()).expect("the cipher keys");
    state.open(client_of(
        Arc::new(client(with_effect).source()),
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

/// `path` selected and its mesh built.
fn built(path: &str, with_effect: bool) -> (State, Option<Result<Arc<Mesh>, String>>) {
    let mut state = opened(with_effect);
    state.select(at(&state, path));
    state.receive();
    state.want_mesh();
    state.receive();
    let mesh = match state.mesh.clone() {
        Asked::Built(mesh) => Some(mesh),
        Asked::No | Asked::Building => None,
    };
    (state, mesh.expect("the mesh is built"))
}

fn close(a: Vec3, b: Vec3) -> bool {
    (a - b).abs().max_element() < 1.0e-4
}

#[rstest]
#[case::a_model(
    "obj/m02/m02.mod",
    Kind::Model,
    Vec3::new(0.0, -1.0, 0.5),
    Vec3::new(2.0, 1.0, 0.5),
    "1 primitives, 1 triangles"
)]
#[case::a_collision(
    "stage/st02/st02_h00.sbc",
    Kind::Collision,
    Vec3::new(0.0, 2.0, -3.0),
    Vec3::new(5.0, 2.0, -3.0),
    "2 parts, 2 triangles"
)]
fn a_mesh_is_built_with_its_bounds(
    #[case] path: &str,
    #[case] kind: Kind,
    #[case] min: Vec3,
    #[case] max: Vec3,
    #[case] summary: &str,
) {
    let (state, mesh) = built(path, true);
    let mesh = mesh.expect("the tab shows the class").expect("it builds");
    assert_eq!(mesh.kind, kind);
    assert!(
        close(mesh.bounds.min, min) && close(mesh.bounds.max, max),
        "{:?}",
        mesh.bounds
    );
    assert!(mesh.summary.starts_with(summary), "{}", mesh.summary);
    let orbit = state.orbit.expect("a built mesh is framed");
    assert!(close(orbit.target, (min + max) * 0.5));
}

#[test]
fn each_collision_part_has_a_colour_of_its_own() {
    let (_, mesh) = built("stage/st02/st02_h00.sbc", true);
    let scene = mesh.expect("shown").expect("it builds").scene.clone();
    let colours: Vec<[f32; 4]> = scene
        .draws
        .iter()
        .map(|draw| scene.materials[draw.material].base_color)
        .collect();
    assert_eq!(colours, [model3d::part_colour(0), model3d::part_colour(1)]);
    assert_ne!(colours[0], colours[1]);
}

#[rstest]
#[case::a_model_with_no_effect_file("obj/m02/m02.mod", false, "no effect file")]
#[case::a_model_version_with_no_layout("obj/m02/unknown.mod", true, "has no layout here")]
#[case::a_collision_that_does_not_read("stage/st02/broken.sbc", true, "")]
fn a_refusal_carries_its_reason(
    #[case] path: &str,
    #[case] with_effect: bool,
    #[case] reason: &str,
) {
    let (state, mesh) = built(path, with_effect);
    let why = mesh.expect("the tab shows the class").expect_err("refused");
    assert!(!why.is_empty() && why.contains(reason), "{why}");
    assert!(state.orbit.is_none(), "a refusal has no camera");
}

#[test]
fn a_class_without_a_mesh_has_none() {
    let (_, mesh) = built("obj/m02/m02.tex", true);
    assert!(mesh.is_none());
}

/// A box from (-1, -1, -1) to (1, 1, 1) plus `centre`.
fn cube(centre: Vec3) -> Bounds {
    Bounds {
        min: centre - Vec3::ONE,
        max: centre + Vec3::ONE,
    }
}

#[rstest]
#[case::at_the_origin(Vec3::ZERO)]
#[case::away_from_it(Vec3::new(100.0, -20.0, 5.0))]
fn the_orbit_frames_the_bounds_as_a_fitted_camera_does(#[case] centre: Vec3) {
    let bounds = cube(centre);
    let orbit = Orbit::framing(bounds);
    let fitted = ddon_render::Camera::fit(bounds, 1.0);
    assert!(close(orbit.target, centre));
    assert!(
        close(orbit.eye(), fitted.eye),
        "{} {}",
        orbit.eye(),
        fitted.eye
    );
    let projected = orbit.project(1.0, centre).expect("in front");
    assert!(projected.x.abs() < 1.0e-5 && projected.y.abs() < 1.0e-5);
    assert!((0.0..=1.0).contains(&projected.z));
    for corner in [bounds.min, bounds.max] {
        let at = orbit.project(1.0, corner).expect("in front");
        assert!(at.x.abs() <= 1.0 && at.y.abs() <= 1.0, "{at}");
        assert!((0.0..=1.0).contains(&at.z), "{at}");
    }
}

#[rstest]
#[case::a_turn(40.0, 0.0, None)]
#[case::up_past_the_top(0.0, 1.0e4, Some(Orbit::MAX_PITCH))]
#[case::down_past_the_bottom(0.0, -1.0e4, Some(-Orbit::MAX_PITCH))]
fn a_drag_turns_the_camera_at_its_distance(
    #[case] dx: f32,
    #[case] dy: f32,
    #[case] pitch: Option<f32>,
) {
    let mut orbit = Orbit::framing(cube(Vec3::ZERO));
    let before = orbit;
    orbit.rotate(dx, dy);
    assert!(((orbit.eye() - orbit.target).length() - before.distance).abs() < 1.0e-3);
    assert!((orbit.yaw - (before.yaw - dx * Orbit::TURN)).abs() < 1.0e-6);
    if let Some(pitch) = pitch {
        assert!((orbit.pitch - pitch).abs() < f32::EPSILON);
    }
}

#[rstest]
#[case::in_by_half(1.0, 0.5, None)]
#[case::past_the_nearest_on_unit_cube(1.0, 1.0e-6, Some(false))]
#[case::past_the_nearest_on_large_stage(101.4, 1.0e-6, Some(false))]
#[case::past_the_nearest_on_tiny_prop(0.03, 1.0e-6, Some(false))]
#[case::past_the_farthest(1.0, 1.0e6, Some(true))]
#[case::zero_is_ignored(1.0, 0.0, None)]
#[case::not_a_number_is_ignored(1.0, f32::NAN, None)]
fn the_zoom_stays_within_its_bounds(
    #[case] half_extent: f32,
    #[case] factor: f32,
    #[case] bound: Option<bool>,
) {
    let bounds = Bounds {
        min: Vec3::splat(-half_extent),
        max: Vec3::splat(half_extent),
    };
    let mut orbit = Orbit::framing(bounds);
    let before = orbit.distance;
    let (near, far) = orbit.zoom_bounds();
    orbit.zoom(factor);
    let expected = match bound {
        Some(false) => near,
        Some(true) => far,
        None if factor.is_finite() && factor > 0.0 => before * factor,
        None => before,
    };
    assert!(
        (orbit.distance - expected).abs() < 1.0e-4,
        "{} vs {expected}",
        orbit.distance
    );
}

/// The window over the meshes' client.
fn window() -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("the cipher keys");
    explorer.state.open(client_of(
        Arc::new(client(true).source()),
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

/// `path` selected through the state, then the 3D tab shown.
fn shown_in_3d(harness: &mut Harness<'static, Explorer>, path: &str) {
    let entry = at(&harness.state().state, path);
    harness.state_mut().state.select(entry);
    harness.run();
    harness.get_by_label("3D").click();
    harness.run();
}

#[test]
fn the_3d_tab_is_driven_by_its_labels() {
    let mut harness = window();
    shown_in_3d(&mut harness, "obj/m02/m02.mod");
    harness.get_by_label_contains("1 primitives, 1 triangles");
    harness.get_by_label_contains("Not drawn: the window has no graphics device");
    harness.get_by_label("Wireframe").click();
    harness.run();
    assert_eq!(harness.state().state.look.fill, Fill::Edges);
    harness.get_by_label("Normal shading").click();
    harness.run();
    assert_eq!(harness.state().state.look.shading, Shading::Normals);
    let framed = harness.state().state.orbit.expect("framed");
    harness.get_by_role_and_label(Role::Image, "3D view");
    harness.state_mut().state.orbit = Some(Orbit {
        yaw: framed.yaw + 1.0,
        ..framed
    });
    harness.get_by_label("Frame all").click();
    harness.run();
    assert_eq!(harness.state().state.orbit, Some(framed));
}

#[test]
fn a_drag_turns_and_the_wheel_zooms_the_3d_view() {
    let mut harness = window();
    shown_in_3d(&mut harness, "obj/m02/m02.mod");
    let framed = harness.state().state.orbit.expect("framed");
    let centre = harness
        .get_by_role_and_label(Role::Image, "3D view")
        .rect()
        .center();
    harness.hover_at(centre);
    harness.drag_at(centre);
    harness.run();
    harness.hover_at(centre + eframe::egui::vec2(40.0, 0.0));
    harness.run();
    harness.drop_at(centre + eframe::egui::vec2(40.0, 0.0));
    harness.run();
    let turned = harness.state().state.orbit.expect("framed");
    assert!(turned.yaw < framed.yaw, "{} {}", turned.yaw, framed.yaw);
    harness.hover_at(centre);
    harness.event(eframe::egui::Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Point,
        delta: eframe::egui::vec2(0.0, 120.0),
        phase: eframe::egui::TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Unknown,
        modifiers: eframe::egui::Modifiers::NONE,
    });
    // The tooltip shows after a rest and the wheel scrolls smoothly: a few frames each.
    harness.run_steps(8);
    let zoomed = harness.state().state.orbit.expect("framed");
    assert!(
        zoomed.distance < framed.distance,
        "the wheel up comes closer"
    );
}

#[rstest]
#[case::a_collision("stage/st02/st02_h00.sbc", "Each part in a colour of its own")]
#[case::a_refusal("obj/m02/unknown.mod", "Refused: ")]
fn the_3d_tab_shows_what_each_record_has(#[case] path: &str, #[case] shown: &str) {
    let mut harness = window();
    shown_in_3d(&mut harness, path);
    harness.get_by_label_contains(shown);
}

// Both fixtures' triangles have their corners on one line, so only their edges show.
#[rstest]
#[case::a_model("obj/m02/m02.mod", Shading::Lit, Fill::Edges)]
#[case::a_collision_with_normals_shading("stage/st02/st02_h00.sbc", Shading::Normals, Fill::Edges)]
fn a_built_mesh_draws_on_the_device(
    #[case] path: &str,
    #[case] shading: Shading,
    #[case] fill: Fill,
) {
    let Some(state) = render_state() else {
        return;
    };
    let renderer = Renderer::on_device(
        state.device.clone(),
        state.queue.clone(),
        &state.adapter.get_info(),
    )
    .expect("the renderer opens on the window's device");
    let (_, mesh) = built(path, true);
    let mesh = mesh.expect("shown").expect("it builds");
    let view = View {
        look: ddon_render::Look { shading, fill },
        ..View::square(32)
    };
    let image = renderer.draw(&mesh.scene, &view).expect("it draws");
    let background = image.pixel(0, 0).expect("a corner");
    assert!(
        image.pixels.chunks(4).any(|pixel| pixel != background),
        "something is drawn over the background"
    );
}

/// A future polled until it is ready; wgpu's native futures are ready at once or soon.
fn ready<F: std::future::Future>(future: F) -> Option<F::Output> {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    (0..1_000).find_map(|_| match future.as_mut().poll(&mut context) {
        std::task::Poll::Ready(output) => Some(output),
        std::task::Poll::Pending => None,
    })
}

/// The window's render state on the first adapter, as eframe makes it without a surface:
/// one for every test, since a process's devices on one adapter are one device, and one
/// test's dropping it loses it for the others.
fn render_state() -> Option<&'static RenderState> {
    static STATE: OnceLock<Option<RenderState>> = OnceLock::new();
    let state = STATE.get_or_init(opened_state).as_ref();
    if state.is_none() {
        eprintln!("3D: unavailable (no graphics device)");
    }
    state
}

fn opened_state() -> Option<RenderState> {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::DX12 | wgpu::Backends::VULKAN;
    let instance = wgpu::Instance::new(descriptor);
    let created = ready(RenderState::create(
        &WgpuConfiguration::default(),
        &instance,
        None,
        RendererOptions::default(),
    ));
    match created {
        Some(Ok(state)) => Some(state),
        Some(Err(why)) => {
            eprintln!("3D view: unavailable ({why})");
            None
        }
        None => {
            eprintln!("3D view: unavailable (the device did not open)");
            None
        }
    }
}

/// The pixel at `at` of `texture`, read back from the device.
fn pixel_of(state: &RenderState, texture: &wgpu::Texture, at: [u32; 2]) -> [u8; 4] {
    let row = (texture.width() * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = state.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(row * texture.height()),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = state
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(texture.height()),
            },
        },
        texture.size(),
    );
    state.queue.submit([encoder.finish()]);
    readback.map_async(wgpu::MapMode::Read, .., |_| {});
    state
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the device finishes");
    let mapped = readback.get_mapped_range(..).expect("the buffer maps");
    let at = usize::try_from(row * at[1] + at[0] * 4).expect("small");
    mapped[at..at + 4].try_into().expect("four bytes")
}

/// A colour texture of the window's format and `size`.
fn window_texture(state: &RenderState, size: [u32; 2]) -> wgpu::Texture {
    state.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("window"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: state.target_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

#[test]
fn the_3d_view_draws_into_the_window_s_pass() {
    let Some(state) = render_state() else {
        return;
    };
    let mut harness = window();
    harness.state_mut().attach_device(Some(state));
    assert!(matches!(harness.state().drawing(), Drawing::Device(_)));
    shown_in_3d(&mut harness, "obj/m02/m02.mod");
    let rect = harness.get_by_role_and_label(Role::Image, "3D view").rect();
    let output = harness.output().clone();
    let jobs = harness
        .ctx
        .tessellate(output.shapes, output.pixels_per_point);
    let size = [1200, 800];
    let screen = ScreenDescriptor {
        size_in_pixels: size,
        pixels_per_point: output.pixels_per_point,
    };
    let texture = window_texture(state, size);
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = state
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let mut renderer = state.renderer.write();
    let prepared =
        renderer.update_buffers(&state.device, &state.queue, &mut encoder, &jobs, &screen);
    {
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("window"),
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
    state
        .queue
        .submit(prepared.into_iter().chain([encoder.finish()]));
    // A point of the view away from the triangle's edge: the view's background, a mid grey
    // (linear 0.18, 0.18, 0.2) stored as sRGB.
    let point = rect.center() + eframe::egui::vec2(rect.width() / 4.0, rect.height() / 3.0);
    let scale = output.pixels_per_point;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a point inside the 1200 by 800 window"
    )]
    let at = [(point.x * scale) as u32, (point.y * scale) as u32];
    let [r, g, b, _] = pixel_of(state, &texture, at);
    assert!(
        (110..=126).contains(&r) && (110..=126).contains(&g) && (116..=132).contains(&b),
        "the view's background is drawn there: {r} {g} {b}"
    );
}

/// A press or release of `button` at `pos`.
fn button(pos: eframe::egui::Pos2, button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// `key` pressed or released.
fn key(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn a_right_drag_looks_and_wheel_tunes_and_persists_fly_speed() {
    let mut harness = window();
    shown_in_3d(&mut harness, "obj/m02/m02.mod");
    let framed = harness.state().state.orbit.expect("framed");
    let centre = harness
        .get_by_role_and_label(Role::Image, "3D view")
        .rect()
        .center();
    let moved = centre + eframe::egui::vec2(60.0, 20.0);
    harness.hover_at(centre);
    harness.event(button(centre, PointerButton::Secondary, true));
    harness.run();
    harness.hover_at(moved);
    harness.run();
    harness.event(eframe::egui::Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Point,
        delta: eframe::egui::vec2(0.0, 120.0),
        phase: eframe::egui::TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(6);
    harness.event(button(moved, PointerButton::Secondary, false));
    harness.run();
    let looked = harness.state().state.orbit.expect("framed");
    assert!(
        close(looked.eye(), framed.eye()),
        "right drag keeps eye fixed: {} vs {}",
        looked.eye(),
        framed.eye()
    );
    assert_ne!(
        (looked.yaw, looked.pitch),
        (framed.yaw, framed.pitch),
        "right drag rotates view"
    );
    assert!(
        (looked.distance - framed.distance).abs() < 1.0e-5,
        "wheel in fly mode does not zoom"
    );
    assert!(
        looked.fly_speed > Orbit::DEFAULT_FLY_SPEED,
        "wheel up in fly mode increases fly speed: {}",
        looked.fly_speed
    );
    let tuned_speed = looked.fly_speed;
    shown_in_3d(&mut harness, "stage/st02/st02_h00.sbc");
    let collision_orbit = harness.state().state.orbit.expect("framed");
    assert!(
        (collision_orbit.fly_speed - tuned_speed).abs() < 1.0e-5,
        "fly speed persisted across mesh switch"
    );
    harness.get_by_label("1x").click();
    harness.run();
    assert!(
        (harness.state().state.orbit.expect("framed").fly_speed - Orbit::DEFAULT_FLY_SPEED).abs()
            < 1.0e-5
    );
}

#[test]
fn a_middle_drag_pans_a_fly_key_moves_and_f_frames_the_3d_view_again() {
    let mut harness = window();
    shown_in_3d(&mut harness, "obj/m02/m02.mod");
    let framed = harness.state().state.orbit.expect("framed");
    let centre = harness
        .get_by_role_and_label(Role::Image, "3D view")
        .rect()
        .center();
    let moved = centre + eframe::egui::vec2(60.0, 20.0);
    harness.hover_at(centre);
    harness.event(button(centre, PointerButton::Middle, true));
    harness.run();
    harness.hover_at(moved);
    harness.run();
    harness.event(button(moved, PointerButton::Middle, false));
    harness.run();
    let panned = harness.state().state.orbit.expect("framed");
    assert_ne!(panned.target, framed.target, "middle drag pans");
    assert_eq!((panned.yaw, panned.pitch), (framed.yaw, framed.pitch));
    harness.event(key(Key::W, true));
    harness.step();
    harness.step();
    harness.event(key(Key::W, false));
    harness.run();
    let flown = harness.state().state.orbit.expect("framed");
    assert_ne!(
        flown.target, panned.target,
        "W flies while the view has the keyboard"
    );
    harness.event(key(Key::F, true));
    harness.event(key(Key::F, false));
    harness.run();
    assert_eq!(
        harness.state().state.orbit,
        Some(framed),
        "F frames it again"
    );
}

#[test]
fn camera_presets_orthographic_and_preferences_persist_without_blocking_alt_history() {
    let mut harness = window();
    shown_in_3d(&mut harness, "obj/m02/m02.mod");
    harness.get_by_label("Orthographic").click();
    harness.get_by_label("Invert Y").click();
    harness.get_by_label("Top").click();
    harness.run();
    let top = harness.state().state.orbit.expect("orbit");
    assert_eq!(top.projection, Projection::Orthographic);
    assert!(top.invert_y);
    assert!((top.pitch - Orbit::MAX_PITCH).abs() < 1.0e-5);

    // Focus canvas and test keyboard presets (1/3/7, Ctrl+1, 5).
    let centre = harness
        .get_by_role_and_label(Role::Image, "3D view")
        .rect()
        .center();
    harness.hover_at(centre);
    harness.event(button(centre, PointerButton::Primary, true));
    harness.event(button(centre, PointerButton::Primary, false));
    harness.run();
    harness.key_press(Key::Num1);
    harness.run();
    assert!(harness.state().state.orbit.expect("orbit").pitch.abs() < 1.0e-5);
    harness.key_press(Key::Num5);
    harness.run();
    assert_eq!(
        harness.state().state.orbit.expect("orbit").projection,
        Projection::Perspective
    );

    // Preferences persist when switching to another mesh.
    shown_in_3d(&mut harness, "stage/st02/st02_h00.sbc");
    assert!(harness.state().state.orbit.expect("orbit").invert_y);

    // Alt+ArrowLeft navigates selection history rather than being swallowed by 3D view.
    harness.key_combination_modifiers(Modifiers::ALT, &[Key::ArrowLeft]);
    harness.run();
    let selected = harness
        .state()
        .state
        .selected
        .as_ref()
        .map(|s| s.entry.slashed());
    assert_eq!(selected.as_deref(), Some("obj/m02/m02.mod"));
}
