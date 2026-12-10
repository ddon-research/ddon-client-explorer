//! The 2D tab drawn: the picture's pickers and toggles (a screen's sequence/frame/node-visibility
//! controls, a font's interactive glyph inspector and sample-text preview), then its image over
//! an alpha checkerboard, zoomed with the wheel and panned by dragging. The image is uploaded
//! once and again only when what it shows changes.

use crate::edit::IoNotice;
use crate::export_io::{self, Coverage};
use crate::handlers::View2dExtra;
use crate::handlers::gui_overlay::{
    GuiWidgetCache, checkerboard, draw_widget_inspector, paint_glyph_boxes, paint_widget_boxes,
};
use crate::pick::{self, Choices};
use crate::picture::{
    self, Channels, Filtering, GlyphBox, Page, Picture, Rgba, ScreenView, View, render_sample_text,
    texels,
};
use crate::state::{Flat, State};
use crate::ui::Request;
use crate::ux::jobs::AsyncJob;
use crate::ux::{ErrorBanner, Severity};
use eframe::egui::accesskit::Role;
use eframe::egui::{
    self, Color32, ColorImage, Key, Pos2, Rect, ScrollArea, Sense, TextureHandle, TextureOptions,
    Ui, Vec2, WidgetInfo,
};
use std::sync::Arc;

/// Cache/job key for custom-rendered `rGUI` frames.
type CustomScreenKey = (usize, String, u32, Vec<String>, Option<String>);

/// What the uploaded texture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shown {
    /// The decoded level's images, by their allocation.
    images: usize,
    layer: usize,
    channels: Channels,
    filtering: Filtering,
}

/// Cached sample-text font preview texture.
struct SamplePreview {
    key: (usize, String),
    handle: Option<TextureHandle>,
    size: Vec2,
}

/// The texture the tab draws, and how many times one was uploaded.
#[derive(Default)]
pub(crate) struct Upload {
    shown: Option<Shown>,
    handle: Option<TextureHandle>,
    count: usize,
    /// The map's tiles.
    tiles: crate::map2d::Tiles,
    custom_screen: AsyncJob<CustomScreenKey, Result<Arc<Vec<Rgba>>, String>>,
    sample_preview: Option<SamplePreview>,
    gui_widgets: GuiWidgetCache,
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

    #[expect(
        clippy::too_many_arguments,
        reason = "custom rGUI raster request keyed by screen parameters"
    )]
    fn screen_frame(
        &mut self,
        state: &State,
        pic_addr: usize,
        screen: &ScreenView,
        sequence: &str,
        frame: u32,
        hidden: &[String],
        language: Option<&str>,
    ) -> Result<Option<Arc<Vec<Rgba>>>, String> {
        let key = (
            pic_addr,
            sequence.to_owned(),
            frame,
            hidden.to_vec(),
            language.map(str::to_owned),
        );
        let render = Arc::clone(&screen.render);
        let result = self.custom_screen.get_or_spawn(&key, |cancel, sender| {
            let seq = sequence.to_owned();
            let hidden = hidden.to_vec();
            let lang = language.map(str::to_owned);
            let job_key = (pic_addr, seq.clone(), frame, hidden.clone(), lang.clone());
            state.spawn_screen_raster(cancel, move || {
                let rendered =
                    render(&seq, frame, &hidden, lang.as_deref()).map(|img| Arc::new(vec![img]));
                let _ = sender.send((job_key, rendered));
            });
        });
        match result {
            Some(Ok(images)) => Ok(Some(Arc::clone(images))),
            Some(Err(why)) => Err(why.clone()),
            None => Ok(None),
        }
    }

    fn font_sample(
        &mut self,
        ui: &Ui,
        pic_addr: usize,
        pages: &[Page],
        text: &str,
    ) -> Option<(TextureHandle, Vec2)> {
        let key = (pic_addr, text.to_owned());
        if let Some(cached) = &self.sample_preview
            && cached.key == key
        {
            return cached.handle.clone().map(|h| (h, cached.size));
        }
        let built = render_sample_text(pages, text).map(|img| {
            let size = [
                usize::try_from(img.width).unwrap_or(0),
                usize::try_from(img.height).unwrap_or(0),
            ];
            let colour = ColorImage::from_rgba_unmultiplied(size, &img.pixels);
            let handle = ui
                .ctx()
                .load_texture("font_sample", colour, TextureOptions::LINEAR);
            let dims = Vec2::new(texels(img.width), texels(img.height));
            (handle, dims)
        });
        let (handle, dims) = match built {
            Some((h, d)) => (Some(h), d),
            None => (None, Vec2::ZERO),
        };
        self.sample_preview = Some(SamplePreview {
            key,
            handle: handle.clone(),
            size: dims,
        });
        handle.map(|h| (h, dims))
    }
}

/// The 2D tab.
pub(crate) fn tab(
    state: &mut State,
    upload: &mut Upload,
    extra: &mut View2dExtra,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
    if state.game.flat == Flat::Map && crate::map2d::tab(state, &mut upload.tiles, ui) {
        return;
    }
    let Some(selected) = state.selected.clone() else {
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
    extra.sync_selection(&selected);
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
    if !matches!(picture.as_ref(), Picture::Screen(_)) {
        upload.custom_screen.cancel();
    }
    let (fit, resolved) = resolve_and_draw_controls(state, upload, &picture, extra, request, ui);
    let ResolvedImages::Ready(images) = resolved else {
        if matches!(resolved, ResolvedImages::Loading) {
            sync_screen_and_font_overlays(state, &selected, &picture, upload, extra, ui);
            ui.spinner();
        }
        return;
    };
    sync_screen_and_font_overlays(state, &selected, &picture, upload, extra, ui);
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
    canvas(
        &mut state.view,
        &picture,
        image,
        &texture,
        fit,
        extra,
        &upload.gui_widgets,
        ui,
    );
}

enum ResolvedImages {
    Failed,
    Loading,
    Ready(Arc<Vec<Rgba>>),
}

fn resolve_and_draw_controls(
    state: &mut State,
    upload: &mut Upload,
    picture: &Arc<Picture>,
    extra: &mut View2dExtra,
    request: &mut Option<Request>,
    ui: &mut Ui,
) -> (bool, ResolvedImages) {
    let custom_before = custom_screen_key(state, picture, extra);
    match resolve_screen_images(state, upload, picture, extra) {
        Ok(Some(imgs)) => {
            let fit = controls(state, picture, extra, imgs.len(), Some(&imgs), request, ui);
            if custom_screen_key(state, picture, extra) != custom_before {
                ui.ctx().request_repaint();
            }
            (fit, ResolvedImages::Ready(imgs))
        }
        Ok(None) => {
            let fit = controls(state, picture, extra, 0, None, request, ui);
            if custom_screen_key(state, picture, extra) != custom_before {
                ui.ctx().request_repaint();
            }
            (fit, ResolvedImages::Loading)
        }
        Err(why) => {
            let _ = controls(state, picture, extra, 0, None, request, ui);
            if custom_screen_key(state, picture, extra) != custom_before {
                ui.ctx().request_repaint();
            }
            ErrorBanner::show(ui, Severity::Error, &format!("Refused: {why}"));
            (false, ResolvedImages::Failed)
        }
    }
}

fn sync_screen_and_font_overlays(
    state: &mut State,
    selected: &crate::content::Selected,
    picture: &Arc<Picture>,
    upload: &mut Upload,
    extra: &mut View2dExtra,
    ui: &mut Ui,
) {
    if matches!(picture.as_ref(), Picture::Screen(_)) {
        let hidden: Vec<String> = extra.gui_hidden.iter().cloned().collect();
        upload
            .gui_widgets
            .sync(selected, &extra.gui_sequence, state.view.level, &hidden);
        draw_widget_inspector(state, selected, &mut upload.gui_widgets, extra, ui);
    }
    if let Picture::Font(pages) = picture.as_ref() {
        draw_font_inspector(
            ui,
            upload,
            Arc::as_ptr(picture).addr(),
            pages,
            state.view.layer,
            extra,
        );
    }
}

fn custom_screen_key(
    state: &State,
    picture: &Arc<Picture>,
    extra: &View2dExtra,
) -> Option<CustomScreenKey> {
    let Picture::Screen(screen) = picture.as_ref() else {
        return None;
    };
    if !screen_uses_custom_render(screen, extra) {
        return None;
    }
    let hidden: Vec<String> = extra.gui_hidden.iter().cloned().collect();
    let max_frames = screen
        .sequences
        .iter()
        .find(|(n, _)| n == &extra.gui_sequence)
        .map_or(0, |(_, f)| *f);
    let frame = state.view.level.min(max_frames);
    Some((
        Arc::as_ptr(picture).addr(),
        extra.gui_sequence.clone(),
        frame,
        hidden,
        extra.gui_language.clone(),
    ))
}

fn resolve_screen_images(
    state: &State,
    upload: &mut Upload,
    picture: &Arc<Picture>,
    extra: &View2dExtra,
) -> Result<Option<Arc<Vec<Rgba>>>, String> {
    if let Picture::Screen(screen) = picture.as_ref()
        && screen_uses_custom_render(screen, extra)
    {
        let hidden: Vec<String> = extra.gui_hidden.iter().cloned().collect();
        let max_frames = screen
            .sequences
            .iter()
            .find(|(n, _)| n == &extra.gui_sequence)
            .map_or(0, |(_, f)| *f);
        let frame = state.view.level.min(max_frames);
        return upload.screen_frame(
            state,
            Arc::as_ptr(picture).addr(),
            screen,
            &extra.gui_sequence,
            frame,
            &hidden,
            extra.gui_language.as_deref(),
        );
    }
    match &state.images {
        Some((_, Ok(images))) => Ok(Some(Arc::clone(images))),
        Some((_, Err(why))) => Err(why.clone()),
        None => Ok(None),
    }
}

fn screen_uses_custom_render(screen: &ScreenView, extra: &View2dExtra) -> bool {
    extra.gui_sequence != screen.layered.format
        || !extra.gui_hidden.is_empty()
        || extra.gui_language.is_some()
}

/// Screen playback frame interval (30 frames per second).
const SCREEN_FRAME_DT: f32 = 1.0 / 30.0;

fn controls(
    state: &mut State,
    picture: &Picture,
    extra: &mut View2dExtra,
    layers: usize,
    images: Option<&Vec<Rgba>>,
    request: &mut Option<Request>,
    ui: &mut Ui,
) -> bool {
    let mut level = state.view.level;
    let mut fit = false;
    let screen_levels = tick_screen_playback(state, picture, extra, &mut level, ui);
    ui.horizontal_wrapped(|ui| {
        draw_level_controls(state, picture, extra, screen_levels, &mut level, ui);
        if layers > 1 {
            let view = &mut state.view;
            let names = Choices::new((0..layers).map(|at| picture.layer_name(at)).collect());
            if let Some(at) = pick::combo(ui, "Layer", &picture.layer_name(view.layer), &names) {
                view.layer = at;
                extra.selected_glyph = None;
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
        if matches!(picture, Picture::Screen(_)) {
            ui.checkbox(&mut extra.show_gui_boxes, "Widget boxes");
        }
        ui.separator();
        if ui.button("1:1").clicked() {
            view.zoom = 1.0;
            view.pan = [0.0; 2];
        }
        fit = images.is_some() && ui.button("Fit").clicked();
        ui.label(format!("{:.0}%", view.zoom * 100.0));
    });
    if let Picture::Screen(screen) = picture
        && !screen.nodes.is_empty()
    {
        draw_gui_nodes(ui, screen, extra);
    }
    if level != state.view.level {
        if matches!(picture, Picture::Screen(screen) if screen_uses_custom_render(screen, extra)) {
            state.view.level = level;
        } else {
            state.show_level(level);
        }
    }
    export_controls(state, picture, extra, request, ui);
    fit
}

fn tick_screen_playback(
    state: &mut State,
    picture: &Picture,
    extra: &View2dExtra,
    level: &mut u32,
    ui: &Ui,
) -> u32 {
    let screen_levels = match picture {
        Picture::Screen(screen) => screen
            .sequences
            .iter()
            .find(|(n, _)| n == &extra.gui_sequence)
            .map_or(picture.levels(), |(_, f)| f.saturating_add(1)),
        _ => picture.levels(),
    };
    if matches!(picture, Picture::Screen(_)) && screen_levels > 1 {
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
                if *level + 1 < screen_levels {
                    *level += 1;
                } else if extra.gui_loop {
                    *level = 0;
                } else {
                    state.view_state.screen_playing = false;
                }
            }
            ui.ctx().request_repaint();
        }
    }
    screen_levels
}

fn draw_level_controls(
    state: &mut State,
    picture: &Picture,
    extra: &mut View2dExtra,
    screen_levels: u32,
    level: &mut u32,
    ui: &mut Ui,
) {
    if let Picture::Screen(screen) = picture {
        if !screen.sequences.is_empty() {
            let names = Choices::new(
                screen
                    .sequences
                    .iter()
                    .map(|(n, f)| format!("{n} ({f}f)"))
                    .collect(),
            );
            if let Some(at) = pick::combo(ui, "Sequence", &extra.gui_sequence, &names)
                && let Some((seq_name, _)) = screen.sequences.get(at)
            {
                extra.gui_sequence.clone_from(seq_name);
                *level = 0;
            }
        }
        let mut languages = vec!["default".to_owned()];
        languages.extend(
            ddon_client::deps::LANGUAGE_SHORT_NAMES
                .iter()
                .map(|&name| name.to_owned()),
        );
        let lang_choices = Choices::new(languages);
        let shown_lang = extra.gui_language.as_deref().unwrap_or("default");
        if let Some(at) = pick::combo(ui, "Language", shown_lang, &lang_choices) {
            extra.gui_language = at
                .checked_sub(1)
                .and_then(|idx| ddon_client::deps::LANGUAGE_SHORT_NAMES.get(idx))
                .map(|&name| name.to_owned());
        }
        let last = screen_levels.saturating_sub(1);
        *level = (*level).min(last);
        if screen_levels > 1 {
            let button = if state.view_state.screen_playing {
                "Pause"
            } else {
                "Play"
            };
            if ui.button(button).clicked() {
                state.view_state.screen_playing = !state.view_state.screen_playing;
                state.view_state.screen_elapsed = 0.0;
            }
            ui.checkbox(&mut extra.gui_loop, "Loop");
        }
        ui.add(egui::Slider::new(level, 0..=last).text("Frame"));
    } else if picture.levels() > 1 {
        let levels = Choices::new((0..picture.levels()).map(|at| at.to_string()).collect());
        if let Some(at) = pick::combo(ui, "Level", &level.to_string(), &levels) {
            *level = u32::try_from(at).unwrap_or(*level);
        }
    }
}

fn draw_gui_nodes(ui: &mut Ui, screen: &ScreenView, extra: &mut View2dExtra) {
    ui.collapsing(
        format!(
            "GUI Nodes ({} total, {} hidden)",
            screen.nodes.len(),
            extra.gui_hidden.len()
        ),
        |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut extra.gui_node_filter)
                        .hint_text("Filter nodes")
                        .desired_width(160.0),
                );
                if !extra.gui_hidden.is_empty() && ui.small_button("Show all").clicked() {
                    extra.gui_hidden.clear();
                }
            });
            let q = extra.gui_node_filter.trim().to_lowercase();
            ScrollArea::vertical()
                .id_salt("gui_nodes_scroll")
                .max_height(120.0)
                .show(ui, |ui| {
                    for node in &screen.nodes {
                        if !q.is_empty() && !node.to_lowercase().contains(&q) {
                            continue;
                        }
                        let mut visible = !extra.gui_hidden.contains(node);
                        if ui.checkbox(&mut visible, node).changed() {
                            if visible {
                                extra.gui_hidden.remove(node);
                            } else {
                                extra.gui_hidden.insert(node.clone());
                            }
                        }
                    }
                });
        },
    );
}

fn draw_font_inspector(
    ui: &mut Ui,
    upload: &mut Upload,
    pic_addr: usize,
    pages: &[Page],
    layer: usize,
    extra: &mut View2dExtra,
) {
    if let Some(glyph) = extra
        .selected_glyph
        .and_then(|idx| pages.get(layer)?.glyphs.get(idx))
    {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Selected glyph:");
            ui.monospace(format_glyph(glyph));
        });
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Sample text");
        ui.add(egui::TextEdit::singleline(&mut extra.sample_text).desired_width(220.0))
            .accessible_name("Sample text");
        if let Some((handle, size)) = upload.font_sample(ui, pic_addr, pages, &extra.sample_text) {
            let scaled = if size.y > 36.0 {
                size * (36.0 / size.y)
            } else {
                size
            };
            ui.image((handle.id(), scaled));
        }
    });
}

fn format_glyph(glyph: &GlyphBox) -> String {
    let ch = char::from_u32(glyph.code)
        .filter(|c| !c.is_control())
        .map_or_else(|| "?".to_owned(), |c| format!("'{c}'"));
    format!(
        "{ch} U+{:04X} (x={}, y={}, {}x{})",
        glyph.code, glyph.x, glyph.y, glyph.width, glyph.height
    )
}

fn export_controls(
    state: &mut State,
    picture: &Picture,
    extra: &mut View2dExtra,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
    let mut export = None;
    let mut import = None;
    ui.horizontal_wrapped(|ui| match picture {
        Picture::Texture(layered) => {
            if layered.format.starts_with("BCX_YCCA") {
                let choices = Choices::new(vec!["Colour".to_owned(), "Alpha".to_owned()]);
                let shown = match extra.texture_coverage {
                    Coverage::Colour => "Colour",
                    Coverage::Alpha => "Alpha",
                };
                if let Some(at) = pick::combo(ui, "Coverage", shown, &choices) {
                    extra.texture_coverage = if at == 1 {
                        Coverage::Alpha
                    } else {
                        Coverage::Colour
                    };
                }
            }
            if ui.button("Export PNG...").clicked() {
                export = Some(export_io::export_texture_png_with(
                    state,
                    extra.texture_coverage,
                ));
            }
            if ui.button("Export DDS...").clicked() {
                export = Some(export_io::export_texture_dds(state));
            }
            if ui.button("Import PNG / DDS...").clicked() {
                import = Some(export_io::prepare_texture_import_with(
                    state,
                    extra.texture_coverage,
                ));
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
            screen_export_controls(state, extra, &mut export, &mut import, ui);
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

fn screen_export_controls(
    state: &State,
    extra: &mut View2dExtra,
    export: &mut Option<Result<export_io::ExportPayload, String>>,
    import: &mut Option<Result<export_io::ImportRequest, String>>,
    ui: &mut Ui,
) {
    if ui.button("Export Screen PNG...").clicked() {
        *export = Some(export_io::export_screen_png_with(state, extra));
    }
    if ui.button("Export GUI JSON...").clicked() {
        *export = Some(export_io::export_gui_document(
            state,
            ddon_export::document::TextForm::Json,
            extra.gui_export_sprites,
        ));
    }
    if ui.button("Export GUI YAML...").clicked() {
        *export = Some(export_io::export_gui_document(
            state,
            ddon_export::document::TextForm::Yaml,
            extra.gui_export_sprites,
        ));
    }
    ui.checkbox(&mut extra.gui_export_sprites, "Cut Sprites");
    if ui.button("Import GUI Document...").clicked() {
        *import = Some(export_io::prepare_gui_import(state));
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "2D canvas rendering parameters and optional GUI widget overlay"
)]
fn canvas(
    view: &mut View,
    picture: &Picture,
    image: &Rgba,
    texture: &TextureHandle,
    fit: bool,
    extra: &mut View2dExtra,
    gui_widgets: &GuiWidgetCache,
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
    let glyphs = picture.glyphs(view.layer);
    let pointer = response.hover_pos();
    let hovered_glyph = paint_glyph_boxes(
        &painter,
        glyphs,
        placed,
        view.zoom,
        pointer,
        extra,
        view.glyph_boxes,
    );
    if let Some((idx, glyph)) = hovered_glyph {
        if response.clicked() {
            extra.selected_glyph = Some(idx);
        }
        response.on_hover_text(format_glyph(glyph));
    } else if matches!(picture, Picture::Screen(_)) {
        paint_widget_boxes(
            &painter,
            &response,
            placed,
            view.zoom,
            &gui_widgets.widgets,
            extra,
        );
    }
}
