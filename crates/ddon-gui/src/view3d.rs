//! The 3D tab drawn: the mesh's summary, the frame-all button and the wireframe and normal
//! shading toggles, then the mesh seen through the orbit camera, steered by the mouse and the
//! keyboard ([`crate::steer`]). The window's own graphics device draws it, through a paint callback: the
//! scene is put on the device once a mesh, and each frame is encoded into a target of the
//! canvas's size, then drawn into the window's pass.

mod stage;

use crate::handlers::motion3d::Scene3dState;
use crate::handlers::motion3d_ui::{camera_controls, paint_selection_box, variant_selector};
use crate::model3d::{self, Kind, Mesh, Orbit};
use crate::orbit::{AxisView, CameraPrefs, valid_aspect};
use crate::stage_scene::InstancedStage;
use crate::state::{Asked, State};
use crate::steer::{
    self, Alt, Button, Drag, FlyKey, FlyMode, Keyboard, Moving, Pace, Reset, Steer,
};
use crate::ui::Request;
use crate::ux::{ErrorBanner, Severity};
use ddon_render::glam::{Mat4, Vec2};
use ddon_render::{
    Blit, Bounds, Fill, Renderer, Shading, ShadowProxies, Shot, Target, Uploaded, View,
};
use eframe::egui::accesskit::Role;
use eframe::egui::{self, Key, PointerButton, Sense, Ui, WidgetInfo};
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor, wgpu};
use stage::StageGpuCache;
use std::sync::{Arc, Mutex, Weak};

/// Whether the window has a graphics device to draw the 3D tab with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drawing {
    /// The window's device.
    Device(Device),
    /// None, and why.
    Unavailable(String),
}

/// The window's graphics device, as the 3D tab sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// Its adapter's name.
    pub adapter: String,
    /// The mesh the device did not take, and why.
    refused: Refused,
}

/// The mesh the device did not take, by its allocation, and why: written by the paint
/// callback that puts a mesh on the device, read by the 3D tab.
#[derive(Debug, Clone, Default)]
struct Refused(Arc<Mutex<Option<(usize, String)>>>);

impl PartialEq for Refused {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Refused {}

impl Refused {
    /// Why the mesh at `key` was not taken, where it was not.
    fn of(&self, key: usize) -> Option<String> {
        let refused = self.0.lock().ok()?;
        refused
            .as_ref()
            .filter(|(at, _)| *at == key)
            .map(|(_, why)| why.clone())
    }

    fn set(&self, key: usize, why: String) {
        if let Ok(mut refused) = self.0.lock() {
            *refused = Some((key, why));
        }
    }
}

/// The key a mesh is put on the device by: its allocation.
fn mesh_key(mesh: &Arc<Mesh>) -> usize {
    Arc::as_ptr(mesh).addr()
}

impl Default for Drawing {
    fn default() -> Self {
        Self::Unavailable("the window has no graphics device".to_owned())
    }
}

/// Opens the renderer on the window's device and keeps it in the window renderer's callback
/// resources, where the 3D tab's paint callbacks find it.
pub fn attach(render_state: &egui_wgpu::RenderState) -> Drawing {
    let info = render_state.adapter.get_info();
    match Renderer::on_device(
        render_state.device.clone(),
        render_state.queue.clone(),
        &info,
    ) {
        Ok(renderer) => {
            let adapter = renderer.adapter().to_owned();
            let blit = Blit::new(&renderer, render_state.target_format);
            let refused = Refused::default();
            render_state
                .renderer
                .write()
                .callback_resources
                .insert(Viewport {
                    renderer,
                    blit,
                    uploaded: None,
                    last_pose: None,
                    stage_cache: None,
                    target: None,
                    source: None,
                    refused: refused.clone(),
                });
            Drawing::Device(Device { adapter, refused })
        }
        Err(why) => Drawing::Unavailable(why.to_string()),
    }
}

/// The renderer on the window's device, and what the last frame drew with: the scene put on
/// the device, by its mesh's allocation, the target and the bind group that reads it.
struct Viewport {
    renderer: Renderer,
    blit: Blit,
    uploaded: Option<(usize, Uploaded)>,
    last_pose: Option<Arc<[Mat4]>>,
    stage_cache: Option<StageGpuCache>,
    target: Option<Target>,
    source: Option<wgpu::BindGroup>,
    refused: Refused,
}

impl Viewport {
    /// Encodes `paint`'s frame into `encoder`, its scene put on the device and its target
    /// made where they are not yet.
    fn prepare(
        &mut self,
        paint: &Paint,
        pixels_per_point: f32,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let key = mesh_key(&paint.mesh);
        if self.refused.of(key).is_some() {
            self.source = None;
            return;
        }
        if let Some(instanced) = &paint.instanced
            && paint.mesh.scene.draws.is_empty()
        {
            self.prepare_instanced(instanced, paint, key, pixels_per_point, encoder);
            return;
        }
        self.stage_cache = None;
        if self.uploaded.as_ref().is_none_or(|(at, _)| *at != key) {
            // The last mesh leaves the device before the next is put on it.
            self.uploaded = None;
            self.last_pose = None;
            match self.renderer.upload(&paint.mesh.scene) {
                Ok(uploaded) => self.uploaded = Some((key, uploaded)),
                Err(why) => {
                    self.refused.set(key, why.to_string());
                    self.source = None;
                    return;
                }
            }
        }
        let (width, height) = (
            pixels(paint.size.x, pixels_per_point),
            pixels(paint.size.y, pixels_per_point),
        );
        if self
            .target
            .as_ref()
            .is_none_or(|target| target.size() != (width, height))
        {
            self.target = None;
            match self.renderer.target(width, height) {
                Ok(target) => self.target = Some(target),
                Err(why) => self.refused.set(key, why.to_string()),
            }
            self.source = self
                .target
                .as_ref()
                .map(|target| self.blit.source(&self.renderer, target));
        }
        let (Some((_, uploaded)), Some(target)) = (&self.uploaded, &self.target) else {
            self.source = None;
            return;
        };
        let pose_changed = match (&self.last_pose, &paint.pose) {
            (None, None) => false,
            (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
            _ => true,
        };
        if pose_changed {
            self.renderer.update_pose(
                uploaded,
                &paint.mesh.scene,
                paint.pose.as_deref().unwrap_or(&[]),
            );
            self.last_pose.clone_from(&paint.pose);
        }
        self.renderer
            .encode_variant(uploaded, paint.variant, &paint.shot, target, encoder);
    }
}

/// Points as whole pixels, at least one.
fn pixels(points: f32, pixels_per_point: f32) -> u32 {
    let pixels = (points * pixels_per_point).round();
    if pixels.is_finite() && pixels >= 1.0 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a positive whole number of pixels, a canvas's side, far below 2^32"
        )]
        let pixels = pixels as u32;
        pixels
    } else {
        1
    }
}

/// One frame of the 3D tab: the mesh, optional instanced stage data, what it is seen
/// through, and the canvas's size.
struct Paint {
    mesh: Arc<Mesh>,
    instanced: Option<Arc<InstancedStage>>,
    variant: Option<usize>,
    pose: Option<Arc<[Mat4]>>,
    shot: Shot,
    size: egui::Vec2,
}

impl CallbackTrait for Paint {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(viewport) = resources.get_mut::<Viewport>() {
            viewport.prepare(self, screen.pixels_per_point, encoder);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        if let Some(viewport) = resources.get::<Viewport>()
            && let Some(source) = &viewport.source
        {
            viewport.blit.paint(pass, source);
        }
    }
}

/// The 3D tab.
pub(crate) fn tab(
    state: &mut State,
    scene3d: &mut Scene3dState,
    drawing: &Drawing,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
    if state.game.stage_shown().is_some() {
        stage(state, drawing, request, ui);
        return;
    }
    let Some(selected) = state.selected.clone() else {
        ui.label("No record selected");
        return;
    };
    let class = selected.entry.class;
    if !model3d::shows(class) {
        ui.label(format!(
            "No 3D view of {class}: it shows {}",
            model3d::CLASSES.join(", ")
        ));
        return;
    }
    state.want_mesh();
    let mesh = match &state.mesh {
        Asked::No | Asked::Building | Asked::Built(None) => return drop(ui.spinner()),
        Asked::Built(Some(Err(why))) => {
            ErrorBanner::show(ui, Severity::Error, &format!("Refused: {why}"));
            return;
        }
        Asked::Built(Some(Ok(mesh))) => Arc::clone(mesh),
    };
    scene3d.ensure(&selected);
    let sz = ui.available_size();
    let bm = match scene3d.active.as_ref() {
        Some(crate::handlers::motion3d::Active3d::Motion(p)) => p.bound_model,
        _ => None,
    };
    crate::ui::export_bar_3d(state, &mesh, state.orbit, sz, bm, request, ui);
    let mut orbit_slot = state.orbit;
    scene3d.draw_controls(state, &mut orbit_slot, ui);
    state.orbit = orbit_slot;
    let shown_mesh = scene3d.effective_mesh(&mesh);
    let pose = scene3d.active_pose();
    let (outcome, _) = show_mesh(
        &mut state.orbit,
        &shown_mesh,
        None,
        &mut state.look,
        &mut state.material_variant,
        pose,
        drawing,
        (None, None),
        false,
        Some(scene3d),
        ui,
    );
    if let (Some((cursor, aspect)), Some(orbit)) = (outcome.click, state.orbit) {
        let camera = orbit.camera(valid_aspect(aspect));
        scene3d.handle_click(&shown_mesh, &camera, cursor);
    }
}

/// The stage chosen in the Objects pane, drawn whole; a click on the view picks the place
/// under it.
fn stage(state: &mut State, drawing: &Drawing, request: &mut Option<Request>, ui: &mut Ui) {
    let look = state.look;
    let Some(stage) = state.game.stage.as_ref() else {
        return;
    };
    let (number, orbit_before, mesh, instanced) = (
        stage.plan.number,
        stage.orbit,
        stage.mesh.clone(),
        stage.instanced.clone(),
    );
    let mesh = match mesh {
        None => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!("Building stage {number}"));
            });
            return;
        }
        Some(Err(why)) => {
            ErrorBanner::show(ui, Severity::Error, &format!("Stage {number}: {why}"));
            return;
        }
        Some(Ok(mesh)) => mesh,
    };
    let sz = ui.available_size();
    crate::ui::export_bar_3d(state, &mesh, orbit_before, sz, None, request, ui);
    let Some(stage) = state.game.stage.as_mut() else {
        return;
    };
    let visible_picked = stage.picked.filter(|&at| {
        stage
            .plan
            .placed
            .get(at)
            .is_some_and(|placed| stage.showing.shows(placed))
    });
    let corners = visible_picked.and_then(|at| crate::stage_scene::placed_corners(&stage.plan, at));
    let bounds = corners.and_then(Bounds::of);
    let mut new_look = look;
    let mut new_variant = state.material_variant;
    let user_controlled = stage.is_user_controlled();
    let (outcome, bar_moved) = show_mesh(
        &mut stage.orbit,
        &mesh,
        instanced,
        &mut new_look,
        &mut new_variant,
        None,
        drawing,
        (bounds, corners),
        user_controlled,
        None,
        ui,
    );
    let Some(orbit_snapshot) = stage.orbit else {
        return;
    };
    if outcome.moved || bar_moved || (outcome.frame_selection && bounds.is_some()) {
        stage.take_camera_control();
    }
    if let Some((cursor, aspect)) = outcome.click {
        stage.picked =
            crate::stage_scene::pick(&stage.plan, &stage.showing, &orbit_snapshot, aspect, cursor);
    }
    state.look = new_look;
    state.material_variant = new_variant;
}

/// Draws controls and 3D canvas for `mesh`, managing view preferences and viewport-aspect fit.
#[expect(
    clippy::too_many_arguments,
    reason = "3D canvas state and optional overlay"
)]
fn show_mesh(
    orbit_slot: &mut Option<Orbit>,
    mesh: &Arc<Mesh>,
    instanced: Option<Arc<InstancedStage>>,
    look: &mut ddon_render::Look,
    variant: &mut Option<usize>,
    pose: Option<Arc<[Mat4]>>,
    drawing: &Drawing,
    selection: (Option<Bounds>, Option<[ddon_render::glam::Vec3; 8]>),
    user_controlled: bool,
    overlay: Option<&mut Scene3dState>,
    ui: &mut Ui,
) -> (CanvasOutcome, bool) {
    ui.label(&mesh.summary);
    let mut needs_fit = orbit_slot
        .as_mut()
        .is_some_and(|orbit| ViewMemory::sync(ui.ctx(), mesh, orbit));
    let canvas_look = *look;
    let (frame_action, bar_moved) =
        controls(look, variant, orbit_slot.as_mut(), mesh, selection.0, ui);
    let aspect = valid_aspect(ui.available_size().x / ui.available_size().y);
    let mut framed = false;
    if let Some(action) = frame_action {
        let prefs = orbit_slot.as_ref().map_or_default(Orbit::prefs);
        let framing = match action {
            FrameAction::Selection => mesh.framing().with_selection(selection.0),
            FrameAction::All => mesh.framing(),
        };
        let mut reset = Orbit::fitting_with(framing, aspect, prefs.fov_y, prefs.projection);
        reset.apply_prefs(prefs);
        *orbit_slot = Some(reset);
        needs_fit = false;
        framed = true;
    }
    let Some(orbit) = orbit_slot.as_mut() else {
        return (CanvasOutcome::default(), framed || bar_moved);
    };
    if !user_controlled && needs_fit {
        orbit.fit_distance_for(aspect);
    }
    let outcome = canvas(
        orbit,
        Arc::clone(mesh),
        instanced,
        canvas_look,
        *variant,
        pose,
        drawing,
        selection.1,
        overlay,
        ui,
    );
    if outcome.frame_selection
        && let Some(bounds) = selection.0
    {
        orbit.reset_framing(mesh.framing().with_selection(Some(bounds)), outcome.aspect);
    }
    ViewMemory::store(ui.ctx(), mesh, orbit.prefs());
    (outcome, framed || bar_moved)
}

#[derive(Default)]
struct CanvasOutcome {
    click: Option<(Vec2, f32)>,
    moved: bool,
    frame_selection: bool,
    aspect: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameAction {
    All,
    Selection,
}

/// The view of `mesh` through `orbit`, steered by input.
#[expect(
    clippy::too_many_arguments,
    reason = "3D viewport rendering parameters and optional overlay"
)]
fn canvas(
    orbit: &mut Orbit,
    mesh: Arc<Mesh>,
    instanced: Option<Arc<InstancedStage>>,
    look: ddon_render::Look,
    variant: Option<usize>,
    pose: Option<Arc<[Mat4]>>,
    drawing: &Drawing,
    selection_corners: Option<[ddon_render::glam::Vec3; 8]>,
    overlay: Option<&mut Scene3dState>,
    ui: &mut Ui,
) -> CanvasOutcome {
    match drawing {
        Drawing::Unavailable(why) => {
            ErrorBanner::show(ui, Severity::Warning, &format!("Not drawn: {why}"));
        }
        Drawing::Device(device) => {
            if let Some(why) = device.refused.of(mesh_key(&mesh)) {
                ErrorBanner::show(ui, Severity::Error, &format!("Refused: {why}"));
                return CanvasOutcome {
                    aspect: 1.0,
                    ..CanvasOutcome::default()
                };
            }
        }
    }
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "3D view"));
    let was_focused = response.has_focus();
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    let response = response.on_hover_text(CONTROLS);
    let steer = steer_of(ui, &response, rect);
    let frame_selection =
        was_focused && ui.input(|input| input.modifiers.shift && input.key_pressed(Key::F));
    let click = response
        .interact_pointer_pos()
        .filter(|_| {
            was_focused
                && response.clicked_by(PointerButton::Primary)
                && !response.double_clicked()
                && !response.drag_stopped()
                && steer.drag.is_none()
                && rect.is_positive()
        })
        .map(|at| (ndc_at(at, rect), rect.width() / rect.height()));
    let before = *orbit;
    let preset_moved = apply_view_shortcuts(ui, was_focused, orbit);
    let moving = if frame_selection {
        Moving::Still
    } else {
        steer::apply(orbit, &steer, mesh.framing())
    };
    if moving == Moving::Flying {
        ui.ctx().request_repaint();
    }
    let moved = preset_moved
        || moving == Moving::Flying
        || steer.reset == Reset::Asked
        || orbit.pose_changed(&before);
    let aspect = valid_aspect(rect.width() / rect.height());
    if rect.is_positive() {
        let camera = orbit.camera(aspect);
        if matches!(drawing, Drawing::Device(_)) {
            let shot = Shot {
                camera,
                look,
                background: View::BACKGROUND,
            };
            ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                rect,
                Paint {
                    mesh,
                    instanced,
                    variant,
                    pose,
                    shot,
                    size: rect.size(),
                },
            ));
        }
        if let Some(corners) = selection_corners {
            paint_selection_box(ui.painter(), rect, &camera, corners);
        }
        if let Some(scene3d) = overlay {
            scene3d.paint_overlay(ui.painter(), rect, &camera);
        }
    }
    CanvasOutcome {
        click,
        moved,
        frame_selection,
        aspect,
    }
}

fn ndc_at(pos: egui::Pos2, rect: egui::Rect) -> Vec2 {
    let local = (pos - rect.min) / rect.size();
    Vec2::new(local.x * 2.0 - 1.0, 1.0 - local.y * 2.0)
}

/// Applies keyboard view-preset (`1`, `3`, `7`, with `Ctrl` for opposite) and projection (`5`)
/// shortcuts when the 3D view is focused; returns `true` when camera orientation changed.
fn apply_view_shortcuts(ui: &Ui, focused: bool, orbit: &mut Orbit) -> bool {
    if !focused {
        return false;
    }
    let (preset, toggle) = ui.input(|i| {
        if i.modifiers.alt || i.modifiers.shift {
            return (None, false);
        }
        let ctrl = i.modifiers.ctrl || i.modifiers.command;
        let preset = [
            (Key::Num1, AxisView::Front, AxisView::Back),
            (Key::Num3, AxisView::Right, AxisView::Left),
            (Key::Num7, AxisView::Top, AxisView::Bottom),
        ]
        .into_iter()
        .find_map(|(k, a, b)| i.key_pressed(k).then_some(if ctrl { b } else { a }));
        (preset, !ctrl && i.key_pressed(Key::Num5))
    });
    if toggle {
        orbit.toggle_projection();
    }
    preset.is_some_and(|view| {
        orbit.set_axis_view(view);
        true
    })
}

/// The 3D view's controls, its tooltip.
pub const CONTROLS: &str = "Left drag: orbit around target\n\
Right drag: look around in place (fly mode)\n\
Middle drag, Shift+middle drag or Alt+left drag: pan\n\
Wheel: zoom toward the cursor (or adjust fly speed while holding right button)\n\
W A S D: fly forward, left, back, right; Q E: down, up \
(after a click on the view, or with the right button held)\n\
Shift: fly faster; Ctrl: fly slower\n\
1 / 3 / 7 (Ctrl+ for opposite): Front / Right / Top view; 5: toggle Orthographic\n\
Double-click or F: frame all; Shift+F: frame selection";

fn pick_flag<T>(cond: bool, yes: T, no: T) -> T {
    if cond { yes } else { no }
}

/// The frame's input over the view at `rect`.
fn steer_of(ui: &Ui, response: &egui::Response, rect: egui::Rect) -> Steer {
    let drag = [
        (PointerButton::Primary, Button::Primary),
        (PointerButton::Secondary, Button::Secondary),
        (PointerButton::Middle, Button::Middle),
    ]
    .into_iter()
    .find(|&(pointer, _)| response.dragged_by(pointer))
    .map(|(_, button)| Drag {
        button,
        alt: pick_flag(ui.input(|i| i.modifiers.alt), Alt::Held, Alt::Up),
        delta: Vec2::new(response.drag_delta().x, response.drag_delta().y),
    });
    let cursor = response
        .hover_pos()
        .filter(|_| rect.is_positive())
        .map(|at| ndc_at(at, rect));
    let focused = response.has_focus();
    let rmb_held = response.dragged_by(PointerButton::Secondary)
        || (response.is_pointer_button_down_on()
            && ui.input(|input| input.pointer.secondary_down()));
    let listening = focused || rmb_held;
    let hovered = response.hovered();
    let double_clicked = response.double_clicked();
    ui.input(|input| {
        let reset =
            double_clicked || (focused && input.key_pressed(Key::F) && !input.modifiers.shift);
        let pace = if input.modifiers.shift {
            Pace::Fast
        } else if input.modifiers.ctrl {
            Pace::Slow
        } else {
            Pace::Normal
        };
        Steer {
            drag,
            wheel: pick_flag(hovered || rmb_held, input.smooth_scroll_delta.y, 0.0),
            cursor,
            keys: FlyKey::ALL
                .into_iter()
                .filter(|&k| input.key_down(key_of(k)))
                .collect(),
            keyboard: pick_flag(listening, Keyboard::Listening, Keyboard::Ignored),
            fly_mode: pick_flag(rmb_held, FlyMode::Active, FlyMode::Inactive),
            pace,
            seconds: input.stable_dt,
            size: Vec2::new(rect.width(), rect.height()),
            reset: pick_flag(reset, Reset::Asked, Reset::No),
        }
    })
}

const fn key_of(key: FlyKey) -> Key {
    match key {
        FlyKey::Forward => Key::W,
        FlyKey::Back => Key::S,
        FlyKey::Left => Key::A,
        FlyKey::Right => Key::D,
        FlyKey::Down => Key::Q,
        FlyKey::Up => Key::E,
    }
}

/// Session-scoped 3D camera preferences and aspect-fit tracking kept in egui memory.
#[derive(Clone)]
struct ViewMemory {
    mesh: Weak<Mesh>,
    prefs: CameraPrefs,
}

impl ViewMemory {
    fn id() -> egui::Id {
        egui::Id::unique("ddon_gui_view3d_camera_prefs")
    }

    fn sync(ctx: &egui::Context, mesh: &Arc<Mesh>, orbit: &mut Orbit) -> bool {
        let weak = Arc::downgrade(mesh);
        ctx.data_mut(|data| {
            if let Some(saved) = data.get_temp::<Self>(Self::id()) {
                if saved.mesh.ptr_eq(&weak) {
                    return false;
                }
                orbit.apply_prefs(saved.prefs);
            }
            data.insert_temp(
                Self::id(),
                Self {
                    mesh: weak,
                    prefs: orbit.prefs(),
                },
            );
            true
        })
    }

    fn store(ctx: &egui::Context, mesh: &Arc<Mesh>, prefs: CameraPrefs) {
        let mesh = Arc::downgrade(mesh);
        ctx.data_mut(|data| data.insert_temp(Self::id(), Self { mesh, prefs }));
    }
}

/// The frame-all and frame-selection buttons, shading toggles, and camera controls.
fn controls(
    look: &mut ddon_render::Look,
    variant: &mut Option<usize>,
    orbit: Option<&mut Orbit>,
    mesh: &Mesh,
    selection: Option<Bounds>,
    ui: &mut Ui,
) -> (Option<FrameAction>, bool) {
    let mut frame = None;
    let mut camera_moved = false;
    ui.horizontal_wrapped(|ui| {
        if ui.button("Frame all").clicked() {
            frame = Some(FrameAction::All);
        }
        if mesh.kind == Kind::Stage
            && ui
                .add_enabled(selection.is_some(), egui::Button::new("Frame selection"))
                .on_hover_text("Frame the picked placement (Shift+F)")
                .clicked()
        {
            frame = Some(FrameAction::Selection);
        }
        let mut wireframe = look.fill == Fill::Edges;
        if ui.checkbox(&mut wireframe, "Wireframe").changed() {
            look.fill = if wireframe { Fill::Edges } else { Fill::Faces };
        }
        ui.separator();
        ui.selectable_value(&mut look.shading, Shading::Unlit, "Unlit");
        ui.selectable_value(&mut look.shading, Shading::Lit, "Lit");
        ui.selectable_value(&mut look.shading, Shading::Shaded, "Shaded");
        ui.selectable_value(&mut look.shading, Shading::Normals, "Normals");
        ui.separator();
        let mut show_proxies = look.proxies == ShadowProxies::Show;
        if ui
            .checkbox(&mut show_proxies, "Show helper proxies")
            .on_hover_text("Show TMaterialNull, near-zero alpha, and non-RGB write-mask primitives")
            .changed()
        {
            look.proxies = pick_flag(show_proxies, ShadowProxies::Show, ShadowProxies::Hide);
        }
        variant_selector(variant, mesh, ui);
        if let Some(orbit) = orbit {
            camera_moved = camera_controls(orbit, ui);
        }
        let hint = match mesh.kind {
            Kind::Collision => Some("Each part in a colour of its own; click to pick a triangle"),
            Kind::ObjCollision => Some("Capsules, spheres, and boxes by node"),
            Kind::Navigation => Some("Navigation polygons (walkable / disconnected)"),
            Kind::Motion => Some("Motion clip player and skeleton overlay"),
            Kind::Camera => Some("Camera cuts, eye/target/up gizmo, and frustum"),
            Kind::Stage => Some("Click a place to pick it"),
            Kind::Model => None,
        };
        if let Some(hint) = hint {
            ui.separator();
            ui.label(hint);
        }
    });
    (frame, camera_moved)
}
