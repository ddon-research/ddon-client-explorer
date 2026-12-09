//! The 3D tab drawn: the mesh's summary, the frame-all button and the wireframe and normal
//! shading toggles, then the mesh seen through the orbit camera, steered by the mouse and the
//! keyboard ([`crate::steer`]). The window's own graphics device draws it, through a paint callback: the
//! scene is put on the device once a mesh, and each frame is encoded into a target of the
//! canvas's size, then drawn into the window's pass.

use crate::model3d::{self, Kind, Mesh, Orbit};
use crate::state::{Asked, State};
use crate::steer::{
    self, Alt, Button, Drag, FlyKey, FlyMode, Keyboard, Moving, Pace, Reset, Steer,
};
use crate::ux::{ErrorBanner, Severity};
use ddon_render::glam::Vec2;
use ddon_render::{Blit, Fill, Renderer, Shading, Shot, Target, Uploaded, View};
use eframe::egui::accesskit::Role;
use eframe::egui::{self, Key, PointerButton, Sense, Ui, WidgetInfo};
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor, wgpu};
use std::sync::{Arc, Mutex};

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
        if self.uploaded.as_ref().is_none_or(|(at, _)| *at != key) {
            // The last mesh leaves the device before the next is put on it.
            self.uploaded = None;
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
        self.renderer.encode(uploaded, &paint.shot, target, encoder);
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

/// One frame of the 3D tab: the mesh, what it is seen through and the canvas's size.
struct Paint {
    mesh: Arc<Mesh>,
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
pub(crate) fn tab(state: &mut State, drawing: &Drawing, ui: &mut Ui) {
    if state.game.stage_shown().is_some() {
        stage(state, drawing, ui);
        return;
    }
    let Some(selected) = &state.selected else {
        ui.label("No record selected");
        return;
    };
    let class = selected.entry.class;
    if !model3d::shows(class) {
        ui.label(format!(
            "No 3D view of {class}: it shows {}",
            model3d::CLASSES.join(" and ")
        ));
        return;
    }
    state.want_mesh();
    let mesh = match &state.mesh {
        Asked::No | Asked::Building | Asked::Built(None) => {
            ui.spinner();
            return;
        }
        Asked::Built(Some(Err(why))) => {
            ErrorBanner::show(ui, Severity::Error, &format!("Refused: {why}"));
            return;
        }
        Asked::Built(Some(Ok(mesh))) => Arc::clone(mesh),
    };
    ui.label(&mesh.summary);
    let key = mesh_key(&mesh);
    if let Some(orbit) = state.orbit.as_mut() {
        sync_fly_speed(ui.ctx(), key, orbit);
    }
    if let Some(framed) = controls(&mut state.look, state.orbit.as_mut(), &mesh, ui) {
        state.orbit = Some(framed);
    }
    if let Some(orbit) = state.orbit.as_mut() {
        let _ = canvas(orbit, mesh, state.look, drawing, ui);
        store_fly_speed(ui.ctx(), key, orbit.fly_speed);
    }
}

/// The stage chosen in the Objects pane, drawn whole; a click on the view picks the place
/// under it.
fn stage(state: &mut State, drawing: &Drawing, ui: &mut Ui) {
    let look = state.look;
    let Some(stage) = state.game.stage.as_mut() else {
        return;
    };
    let mesh = match &stage.mesh {
        None => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!("Building stage {}", stage.plan.number));
            });
            return;
        }
        Some(Err(why)) => {
            ErrorBanner::show(
                ui,
                Severity::Error,
                &format!("Stage {}: {why}", stage.plan.number),
            );
            return;
        }
        Some(Ok(mesh)) => Arc::clone(mesh),
    };
    ui.label(&mesh.summary);
    let key = mesh_key(&mesh);
    if let Some(orbit) = stage.orbit.as_mut() {
        sync_fly_speed(ui.ctx(), key, orbit);
    }
    let mut new_look = look;
    if let Some(framed) = controls(&mut new_look, stage.orbit.as_mut(), &mesh, ui) {
        stage.orbit = Some(framed);
    }
    let Some(orbit) = stage.orbit.as_mut() else {
        return;
    };
    let clicked = canvas(orbit, mesh, look, drawing, ui);
    store_fly_speed(ui.ctx(), key, orbit.fly_speed);
    if let Some(at) = clicked {
        let orbit = *orbit;
        let picked =
            crate::stage_scene::pick(&stage.plan, &stage.showing, &orbit, at.aspect, at.cursor);
        stage.picked = picked;
    }
    state.look = new_look;
}

/// A click on the view: the cursor's place (x and y from -1 to 1, y up) and the view's
/// aspect.
struct Click {
    cursor: Vec2,
    aspect: f32,
}

/// The view of `mesh` through `orbit`, steered by the frame's input; the click on it this
/// frame, where there was one.
fn canvas(
    orbit: &mut Orbit,
    mesh: Arc<Mesh>,
    look: ddon_render::Look,
    drawing: &Drawing,
    ui: &mut Ui,
) -> Option<Click> {
    match drawing {
        Drawing::Unavailable(why) => {
            ErrorBanner::show(ui, Severity::Warning, &format!("Not drawn: {why}"));
        }
        Drawing::Device(device) => {
            if let Some(why) = device.refused.of(mesh_key(&mesh)) {
                ErrorBanner::show(ui, Severity::Error, &format!("Refused: {why}"));
                return None;
            }
        }
    }
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "3D view"));
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    let response = response.on_hover_text(CONTROLS);
    let steer = steer_of(ui, &response, rect);
    let click = steer
        .cursor
        .filter(|_| response.clicked() && rect.is_positive())
        .map(|cursor| Click {
            cursor,
            aspect: rect.width() / rect.height(),
        });
    if steer::apply(orbit, &steer, mesh.framing()) == Moving::Flying {
        ui.ctx().request_repaint();
    }
    if matches!(drawing, Drawing::Device(_)) && rect.is_positive() {
        let shot = Shot {
            camera: orbit.camera(rect.width() / rect.height()),
            look,
            background: View::BACKGROUND,
        };
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(
            rect,
            Paint {
                mesh,
                shot,
                size: rect.size(),
            },
        ));
    }
    click
}

/// The 3D view's controls, its tooltip.
pub const CONTROLS: &str = "Left drag: orbit around target\n\
Right drag: look around in place (fly mode)\n\
Middle drag, Shift+middle drag or Alt+left drag: pan\n\
Wheel: zoom toward the cursor (or adjust fly speed while holding right button)\n\
W A S D: fly forward, left, back, right; Q E: down, up \
(after a click on the view, or with the right button held)\n\
Shift: fly faster; Ctrl: fly slower\n\
Double-click or F: frame all";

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
        alt: if ui.input(|input| input.modifiers.alt) {
            Alt::Held
        } else {
            Alt::Up
        },
        delta: Vec2::new(response.drag_delta().x, response.drag_delta().y),
    });
    let cursor = response
        .hover_pos()
        .filter(|_| rect.is_positive())
        .map(|at| {
            let local = (at - rect.min) / rect.size();
            Vec2::new(local.x * 2.0 - 1.0, 1.0 - local.y * 2.0)
        });
    let focused = response.has_focus();
    let rmb_held = response.dragged_by(PointerButton::Secondary)
        || (response.is_pointer_button_down_on()
            && ui.input(|input| input.pointer.secondary_down()));
    let listening = focused || rmb_held;
    let hovered = response.hovered();
    let double_clicked = response.double_clicked();
    ui.input(|input| Steer {
        drag,
        wheel: if hovered || rmb_held {
            input.smooth_scroll_delta.y
        } else {
            0.0
        },
        cursor,
        keys: FlyKey::ALL
            .into_iter()
            .filter(|&key| input.key_down(key_of(key)))
            .collect(),
        keyboard: if listening {
            Keyboard::Listening
        } else {
            Keyboard::Ignored
        },
        fly_mode: if rmb_held {
            FlyMode::Active
        } else {
            FlyMode::Inactive
        },
        pace: if input.modifiers.shift {
            Pace::Fast
        } else if input.modifiers.ctrl {
            Pace::Slow
        } else {
            Pace::Normal
        },
        seconds: input.stable_dt,
        size: Vec2::new(rect.width(), rect.height()),
        reset: if double_clicked || (focused && input.key_pressed(Key::F)) {
            Reset::Asked
        } else {
            Reset::No
        },
    })
}

/// The key that flies `key`'s way.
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

/// Session-scoped 3D fly speed multiplier kept in egui memory across meshes.
#[derive(Debug, Clone, Copy)]
struct FlyMemory {
    mesh: usize,
    fly_speed: f32,
}

fn fly_memory_id() -> egui::Id {
    egui::Id::unique("ddon_gui_view3d_fly_speed")
}

/// Applies the session's remembered fly speed when switching to a newly shown mesh.
fn sync_fly_speed(ctx: &egui::Context, mesh: usize, orbit: &mut Orbit) {
    ctx.data_mut(|data| {
        let id = fly_memory_id();
        match data.get_temp::<FlyMemory>(id) {
            Some(saved) if saved.mesh != mesh => {
                orbit.set_fly_speed(saved.fly_speed);
                data.insert_temp(
                    id,
                    FlyMemory {
                        mesh,
                        fly_speed: orbit.fly_speed,
                    },
                );
            }
            None => {
                data.insert_temp(
                    id,
                    FlyMemory {
                        mesh,
                        fly_speed: orbit.fly_speed,
                    },
                );
            }
            Some(_) => {}
        }
    });
}

/// Records the current fly speed multiplier in egui memory for the session.
fn store_fly_speed(ctx: &egui::Context, mesh: usize, fly_speed: f32) {
    ctx.data_mut(|data| {
        data.insert_temp(fly_memory_id(), FlyMemory { mesh, fly_speed });
    });
}

/// Formats a fly speed in world units per second with scale-appropriate precision.
fn format_fly_speed(units_per_second: f32) -> String {
    if units_per_second >= 100.0 {
        format!("{units_per_second:.0} u/s")
    } else if units_per_second >= 10.0 {
        format!("{units_per_second:.1} u/s")
    } else if units_per_second >= 0.1 {
        format!("{units_per_second:.2} u/s")
    } else {
        format!("{units_per_second:.3} u/s")
    }
}

/// The fly speed multiplier control and live speed readout.
fn fly_speed_controls(orbit: &mut Orbit, ui: &mut Ui) {
    ui.separator();
    ui.label("Fly speed");
    let mut speed = orbit.fly_speed;
    let response = ui
        .add(
            egui::DragValue::new(&mut speed)
                .range(Orbit::FLY_SPEED.0..=Orbit::FLY_SPEED.1)
                .speed(0.05)
                .max_decimals(2)
                .suffix("x"),
        )
        .on_hover_text(
            "Fly speed multiplier (scroll wheel while holding right mouse button to adjust)",
        );
    if response.changed() {
        orbit.set_fly_speed(speed);
    }
    ui.label(format!(
        "({})",
        format_fly_speed(orbit.fly_units_per_second())
    ));
    if (orbit.fly_speed - Orbit::DEFAULT_FLY_SPEED).abs() > 1.0e-3
        && ui
            .small_button("1x")
            .on_hover_text("Reset fly speed multiplier to 1x")
            .clicked()
    {
        orbit.set_fly_speed(Orbit::DEFAULT_FLY_SPEED);
    }
}

/// The frame-all button, shading toggles, and fly speed readout; the orbit that frames the
/// mesh, where the button was pressed.
fn controls(
    look: &mut ddon_render::Look,
    orbit: Option<&mut Orbit>,
    mesh: &Mesh,
    ui: &mut Ui,
) -> Option<Orbit> {
    let mut framed = None;
    ui.horizontal(|ui| {
        if ui.button("Frame all").clicked() {
            let mut reset = Orbit::fitting(mesh.framing());
            if let Some(current) = orbit.as_deref() {
                reset.set_fly_speed(current.fly_speed);
            }
            framed = Some(reset);
        }
        let mut wireframe = look.fill == Fill::Edges;
        if ui.checkbox(&mut wireframe, "Wireframe").changed() {
            look.fill = if wireframe { Fill::Edges } else { Fill::Faces };
        }
        let mut normals = look.shading == Shading::Normals;
        if ui.checkbox(&mut normals, "Normal shading").changed() {
            look.shading = if normals {
                Shading::Normals
            } else {
                Shading::Lit
            };
        }
        if let Some(orbit) = orbit {
            fly_speed_controls(orbit, ui);
        }
        match mesh.kind {
            Kind::Collision => {
                ui.separator();
                ui.label("Each part in a colour of its own");
            }
            Kind::Stage => {
                ui.separator();
                ui.label("Click a place to pick it");
            }
            Kind::Model => {}
        }
    });
    framed
}
