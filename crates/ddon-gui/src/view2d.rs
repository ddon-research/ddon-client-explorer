//! The 2D tab drawn: the picture's pickers and toggles (a screen's sequence/frame/node-visibility
//! controls, a font's interactive glyph inspector and sample-text preview), then its image over
//! an alpha checkerboard, zoomed with the wheel and panned by dragging. The image is uploaded
//! once and again only when what it shows changes.

mod controls;
mod logic;

use crate::handlers::View2dExtra;
use crate::handlers::gui_overlay::{
    GuiWidgetCache, checkerboard, draw_widget_inspector, paint_glyph_boxes, paint_widget_boxes,
};
use crate::picture::{
    self, Filtering, Page, Picture, Rgba, ScreenView, View, render_sample_text, texels,
};
use crate::state::{Flat, State};
use crate::ui::Request;
use crate::ux::jobs::AsyncJob;
use crate::ux::{ErrorBanner, Severity};
use controls::{controls, draw_font_inspector};
use eframe::egui::accesskit::Role;
use eframe::egui::{
    Color32, ColorImage, Pos2, Rect, Sense, TextureHandle, TextureOptions, Ui, Vec2, WidgetInfo,
};
use logic::{
    CustomScreenKey, Shown, custom_screen_key, format_glyph, screen_max_frames,
    screen_uses_custom_render,
};
use std::sync::Arc;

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
    let custom_before = custom_screen_key(state.view.level, picture, extra);
    match resolve_screen_images(state, upload, picture, extra) {
        Ok(Some(imgs)) => {
            let fit = controls(state, picture, extra, imgs.len(), Some(&imgs), request, ui);
            if custom_screen_key(state.view.level, picture, extra) != custom_before {
                ui.ctx().request_repaint();
            }
            (fit, ResolvedImages::Ready(imgs))
        }
        Ok(None) => {
            let fit = controls(state, picture, extra, 0, None, request, ui);
            if custom_screen_key(state.view.level, picture, extra) != custom_before {
                ui.ctx().request_repaint();
            }
            (fit, ResolvedImages::Loading)
        }
        Err(why) => {
            let _ = controls(state, picture, extra, 0, None, request, ui);
            if custom_screen_key(state.view.level, picture, extra) != custom_before {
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
        let max_frames = screen_max_frames(screen, &extra.gui_sequence);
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
