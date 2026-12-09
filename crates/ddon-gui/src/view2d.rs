//! The 2D tab drawn: the picture's pickers and toggles (a screen's frame slider), then its image over an alpha
//! checkerboard, zoomed with the wheel and panned by dragging, a font's glyph boxes over it.
//! The image is uploaded once and again only when what it shows changes.

use crate::edit::IoNotice;
use crate::export_io;
use crate::pick::{self, Choices};
use crate::picture::{self, Channels, Filtering, Picture, Rgba, View, texels};
use crate::state::{Flat, State};
use crate::ui::Request;
use crate::ux::{ErrorBanner, Severity};
use eframe::egui::accesskit::Role;
use eframe::egui::{
    self, Color32, ColorImage, Key, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui, Vec2, WidgetInfo,
};
use std::sync::Arc;

/// What the uploaded texture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shown {
    /// The decoded level's images, by their allocation.
    images: usize,
    layer: usize,
    channels: Channels,
    filtering: Filtering,
}

/// The texture the tab draws, and how many times one was uploaded.
#[derive(Default)]
pub(crate) struct Upload {
    shown: Option<Shown>,
    handle: Option<TextureHandle>,
    count: usize,
    /// The map's tiles.
    tiles: crate::map2d::Tiles,
}

impl Upload {
    /// How many images were uploaded.
    pub(crate) const fn count(&self) -> usize {
        self.count + self.tiles.count()
    }

    /// The texture of `image` as `shown` asks, uploaded where it is not yet.
    fn texture(&mut self, ui: &Ui, shown: Shown, image: &Rgba) -> TextureHandle {
        if let (Some(handle), true) = (&self.handle, self.shown == Some(shown)) {
            return handle.clone();
        }
        let shown_image = shown.channels.apply(image);
        let size = [
            usize::try_from(shown_image.width).unwrap_or(0),
            usize::try_from(shown_image.height).unwrap_or(0),
        ];
        let colour = ColorImage::from_rgba_unmultiplied(size, &shown_image.pixels);
        let options = match shown.filtering {
            Filtering::Nearest => TextureOptions::NEAREST,
            Filtering::Linear => TextureOptions::LINEAR,
        };
        let handle = ui.ctx().load_texture("2d", colour, options);
        self.count += 1;
        self.shown = Some(shown);
        self.handle = Some(handle.clone());
        handle
    }
}

/// The 2D tab.
pub(crate) fn tab(
    state: &mut State,
    upload: &mut Upload,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
    if state.game.flat == Flat::Map && crate::map2d::tab(state, &mut upload.tiles, ui) {
        return;
    }
    let Some(selected) = &state.selected else {
        ui.label("No record selected");
        return;
    };
    let class = selected.entry.class;
    if !picture::shows(class) {
        ui.label(format!(
            "No 2D view of {class}: it shows {}",
            picture::CLASSES.join(", ")
        ));
        return;
    }
    state.want_picture();
    let picture: Arc<Picture> = match &state.picture {
        None | Some(None) => {
            ui.spinner();
            return;
        }
        Some(Some(Err(why))) => {
            ErrorBanner::show(ui, Severity::Error, &format!("Refused: {why}"));
            return;
        }
        Some(Some(Ok(picture))) => Arc::clone(picture),
    };
    ui.label(picture.summary());
    let images = match &state.images {
        Some((_, Ok(images))) => Some(Arc::clone(images)),
        Some((_, Err(why))) => {
            let why = why.clone();
            let _ = controls(state, &picture, 0, None, request, ui);
            ErrorBanner::show(ui, Severity::Error, &format!("Refused: {why}"));
            return;
        }
        None => None,
    };
    let count = images.as_ref().map_or(0, |images| images.len());
    let fit = controls(state, &picture, count, images.as_deref(), request, ui);
    let Some(images) = images else {
        ui.spinner();
        return;
    };
    let Some(image) = images.get(state.view.layer) else {
        ui.label("No such layer");
        return;
    };
    let shown = Shown {
        images: Arc::as_ptr(&images).addr(),
        layer: state.view.layer,
        channels: state.view.channels,
        filtering: state.view.filtering,
    };
    let texture = upload.texture(ui, shown, image);
    canvas(&mut state.view, &picture, image, &texture, fit, ui);
}

/// Screen playback frame interval (30 frames per second).
const SCREEN_FRAME_DT: f32 = 1.0 / 30.0;

/// The level and layer pickers, filtering, channels, glyph boxes, and the zoom's buttons;
/// whether the image is to fit the canvas.
fn controls(
    state: &mut State,
    picture: &Picture,
    layers: usize,
    images: Option<&Vec<Rgba>>,
    request: &mut Option<Request>,
    ui: &mut Ui,
) -> bool {
    let mut level = state.view.level;
    let mut fit = false;
    if matches!(picture, Picture::Screen(_)) && picture.levels() > 1 {
        if !ui.ctx().text_edit_focused()
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Space))
        {
            state.view_state.screen_playing = !state.view_state.screen_playing;
            state.view_state.screen_elapsed = 0.0;
        }
        if state.view_state.screen_playing {
            let dt = ui.input(|input| input.stable_dt);
            state.view_state.screen_elapsed += dt;
            if state.view_state.screen_elapsed >= SCREEN_FRAME_DT {
                state.view_state.screen_elapsed %= SCREEN_FRAME_DT;
                level = (level + 1) % picture.levels();
            }
            ui.ctx().request_repaint();
        }
    }
    ui.horizontal(|ui| {
        if matches!(picture, Picture::Screen(_)) {
            let last = picture.levels().saturating_sub(1);
            if picture.levels() > 1 {
                let button = if state.view_state.screen_playing {
                    "Pause"
                } else {
                    "Play"
                };
                if ui.button(button).clicked() {
                    state.view_state.screen_playing = !state.view_state.screen_playing;
                    state.view_state.screen_elapsed = 0.0;
                }
            }
            ui.add(egui::Slider::new(&mut level, 0..=last).text("Frame"));
        } else if picture.levels() > 1 {
            let levels = Choices::new((0..picture.levels()).map(|at| at.to_string()).collect());
            if let Some(at) = pick::combo(ui, "Level", &level.to_string(), &levels) {
                level = u32::try_from(at).unwrap_or(level);
            }
        }
        if layers > 1 {
            let view = &mut state.view;
            let names = Choices::new((0..layers).map(|at| picture.layer_name(at)).collect());
            if let Some(at) = pick::combo(ui, "Layer", &picture.layer_name(view.layer), &names) {
                view.layer = at;
            }
        }
        let view = &mut state.view;
        ui.selectable_value(&mut view.filtering, Filtering::Nearest, "Nearest");
        ui.selectable_value(&mut view.filtering, Filtering::Linear, "Linear");
        ui.separator();
        ui.checkbox(&mut view.channels.red, "R");
        ui.checkbox(&mut view.channels.green, "G");
        ui.checkbox(&mut view.channels.blue, "B");
        ui.checkbox(&mut view.channels.alpha, "A");
        if matches!(picture, Picture::Font(_)) {
            ui.checkbox(&mut view.glyph_boxes, "Glyph boxes");
        }
        ui.separator();
        if ui.button("1:1").clicked() {
            view.zoom = 1.0;
            view.pan = [0.0; 2];
        }
        fit = images.is_some() && ui.button("Fit").clicked();
        ui.label(format!("{:.0}%", view.zoom * 100.0));
    });
    if level != state.view.level {
        state.show_level(level);
    }
    export_controls(state, picture, request, ui);
    fit
}

fn export_controls(
    state: &mut State,
    picture: &Picture,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
    let mut export = None;
    let mut import = None;
    ui.horizontal_wrapped(|ui| match picture {
        Picture::Texture(_) => {
            if ui.button("Export PNG...").clicked() {
                export = Some(export_io::export_texture_png(state));
            }
            if ui.button("Export DDS...").clicked() {
                export = Some(export_io::export_texture_dds(state));
            }
            if ui.button("Import PNG / DDS...").clicked() {
                import = Some(export_io::prepare_texture_import(state));
            }
        }
        Picture::Font(_) => {
            if ui.button("Export BMFont + PNG Pages...").clicked() {
                export = Some(export_io::export_font_bmfont(state));
            }
            if ui.button("Import BMFont...").clicked() {
                import = Some(export_io::prepare_font_import(state));
            }
        }
        Picture::Screen(_) => {
            if ui.button("Export Screen PNG...").clicked() {
                export = Some(export_io::export_screen_png(state));
            }
        }
    });
    if let Some(result) = export {
        match result {
            Ok(payload) => *request = Some(Request::Export(payload)),
            Err(message) => {
                state.edits.last_io_notice = Some(IoNotice {
                    is_error: true,
                    message,
                });
            }
        }
    }
    if let Some(result) = import {
        match result {
            Ok(req) => *request = Some(Request::Import(req)),
            Err(message) => {
                state.edits.last_io_notice = Some(IoNotice {
                    is_error: true,
                    message,
                });
            }
        }
    }
}

/// The checkerboard's square, in screen pixels.
const CHECKER: f32 = 8.0;

/// The image over its checkerboard, zoomed and panned, with the glyph boxes of a font's page.
fn canvas(
    view: &mut View,
    picture: &Picture,
    image: &Rgba,
    texture: &TextureHandle,
    fit: bool,
    ui: &mut Ui,
) {
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    if fit {
        view.fit((image.width, image.height), [rect.width(), rect.height()]);
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "Image"));
    if response.dragged() {
        let delta = response.drag_delta();
        view.pan = [view.pan[0] + delta.x, view.pan[1] + delta.y];
    }
    if response.hovered() {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll != 0.0 {
            view.zoom_by((scroll / 200.0).exp());
        }
    }
    let size = Vec2::new(texels(image.width), texels(image.height)) * view.zoom;
    let centre = rect.center() + Vec2::new(view.pan[0], view.pan[1]);
    let placed = Rect::from_center_size(centre, size);
    let painter = ui.painter_at(rect);
    let visible = placed.intersect(rect);
    if visible.is_positive() {
        checkerboard(&painter, visible, placed.min);
    }
    painter.image(
        texture.id(),
        placed,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    if view.glyph_boxes {
        let stroke = Stroke::new(1.0, Color32::from_rgb(255, 64, 160));
        for glyph in picture.glyphs(view.layer) {
            let min = placed.min + Vec2::new(texels(glyph.x), texels(glyph.y)) * view.zoom;
            let size = Vec2::new(texels(glyph.width), texels(glyph.height)) * view.zoom;
            painter.rect_stroke(
                Rect::from_min_size(min, size),
                0.0,
                stroke,
                StrokeKind::Inside,
            );
        }
    }
}

/// Grey squares under `visible`, aligned to the image's corner `origin`.
fn checkerboard(painter: &egui::Painter, visible: Rect, origin: Pos2) {
    let (light, dark) = (Color32::from_gray(200), Color32::from_gray(150));
    painter.rect_filled(visible, 0.0, light);
    let first = |from: f32, to: f32| ((to - from) / CHECKER).floor();
    let (column, row) = (
        first(origin.x, visible.min.x),
        first(origin.y, visible.min.y),
    );
    let odd = |at: f32| at.rem_euclid(2.0) != 0.0;
    let mut y = origin.y + row * CHECKER;
    let mut odd_row = odd(row);
    while y < visible.max.y {
        let mut x = origin.x + column * CHECKER;
        let mut dark_square = odd_row != odd(column);
        while x < visible.max.x {
            if dark_square {
                let square = Rect::from_min_size(Pos2::new(x, y), Vec2::splat(CHECKER));
                painter.rect_filled(square.intersect(visible), 0.0, dark);
            }
            x += CHECKER;
            dark_square = !dark_square;
        }
        y += CHECKER;
        odd_row = !odd_row;
    }
}
