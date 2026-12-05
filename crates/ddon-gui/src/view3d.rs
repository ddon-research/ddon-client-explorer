//! The 3D tab drawn: the mesh's summary, the frame-all button and the wireframe and normal
//! shading toggles, then the mesh seen through the orbit camera, which a drag turns and the
//! wheel zooms. The window's own graphics device draws it, through a paint callback: the
//! scene is put on the device once a mesh, and each frame is encoded into a target of the
//! canvas's size, then drawn into the window's pass.

use crate::model3d::{self, Kind, Mesh, Orbit};
use crate::state::{Asked, State};
use ddon_render::{Blit, Fill, Renderer, Shading, Shot, Target, Uploaded, View};
use eframe::egui::accesskit::Role;
use eframe::egui::{self, Sense, Ui, WidgetInfo};
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor, wgpu};
use std::sync::Arc;

/// Whether the window has a graphics device to draw the 3D tab with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drawing {
    /// The window's device, by its adapter's name.
    Device(String),
    /// None, and why.
    Unavailable(String),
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
            let name = renderer.adapter().to_owned();
            let blit = Blit::new(&renderer, render_state.target_format);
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
                });
            Drawing::Device(name)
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
        let key = Arc::as_ptr(&paint.mesh).addr();
        if self.uploaded.as_ref().is_none_or(|(at, _)| *at != key) {
            self.uploaded = self
                .renderer
                .upload(&paint.mesh.scene)
                .ok()
                .map(|uploaded| (key, uploaded));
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
            self.target = self.renderer.target(width, height).ok();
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
            ui.label(format!("Refused: {why}"));
            return;
        }
        Asked::Built(Some(Ok(mesh))) => Arc::clone(mesh),
    };
    ui.label(&mesh.summary);
    controls(state, &mesh, ui);
    if let Drawing::Unavailable(why) = drawing {
        ui.label(format!("Not drawn: {why}"));
    }
    let Some(orbit) = state.orbit.as_mut() else {
        return;
    };
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "3D view"));
    if response.dragged() {
        let delta = response.drag_delta();
        orbit.rotate(delta.x, delta.y);
    }
    if response.hovered() {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll != 0.0 {
            orbit.zoom((-scroll / 200.0).exp());
        }
    }
    if matches!(drawing, Drawing::Device(_)) && rect.is_positive() {
        let shot = Shot {
            camera: orbit.camera(rect.width() / rect.height()),
            look: state.look,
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
}

/// The frame-all button and the wireframe and normal shading toggles.
fn controls(state: &mut State, mesh: &Mesh, ui: &mut Ui) {
    ui.horizontal(|ui| {
        if ui.button("Frame all").clicked() {
            state.orbit = Some(Orbit::framing(mesh.bounds));
        }
        let mut wireframe = state.look.fill == Fill::Edges;
        if ui.checkbox(&mut wireframe, "Wireframe").changed() {
            state.look.fill = if wireframe { Fill::Edges } else { Fill::Faces };
        }
        let mut normals = state.look.shading == Shading::Normals;
        if ui.checkbox(&mut normals, "Normal shading").changed() {
            state.look.shading = if normals {
                Shading::Normals
            } else {
                Shading::Lit
            };
        }
        if mesh.kind == Kind::Collision {
            ui.separator();
            ui.label("Each part in a colour of its own");
        }
    });
}
