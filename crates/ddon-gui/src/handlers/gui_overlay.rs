//! `eframe::egui` 2D canvas bounding-box overlay and property inspector for `rGUI` widgets.

use super::View2dExtra;
use super::gui_edit::{
    GuiWidgetBox, GuiWidgetEdit, apply_gui_widget_edit, extract_gui_widgets, hit_test_widget,
};
use crate::content::Selected;
use crate::edit::{IoNotice, key_of_selected};
use crate::picture::{GlyphBox, texels};
use crate::state::State;
use ddon_export::modding::buffer::InterchangeMetadata;
use eframe::egui::{self, Color32, Pos2, Rect, Response, Stroke, StrokeKind, Ui, Vec2};
use std::sync::Arc;

/// Cached extracted widget boxes and active edit draft for the currently viewed `rGUI` screen.
#[derive(Default)]
pub(crate) struct GuiWidgetCache {
    key: Option<(usize, String, u32, Vec<String>)>,
    pub(crate) widgets: Vec<GuiWidgetBox>,
    draft_for: Option<String>,
    draft: Option<GuiWidgetEdit>,
}

impl GuiWidgetCache {
    /// Refreshes cached widget rectangles if `(selected, sequence, frame, hidden)` changed.
    pub(crate) fn sync(
        &mut self,
        selected: &Selected,
        sequence: &str,
        frame: u32,
        hidden: &[String],
    ) {
        let Ok(bytes) = &selected.bytes else {
            self.widgets.clear();
            return;
        };
        let key = (
            Arc::as_ptr(bytes).addr(),
            sequence.to_owned(),
            frame,
            hidden.to_vec(),
        );
        if self.key.as_ref() == Some(&key) {
            return;
        }
        self.key = Some(key);
        #[expect(
            clippy::cast_precision_loss,
            reason = "GUI frame numbers are small integers exact in f32"
        )]
        let frame_f32 = frame as f32;
        self.widgets = extract_gui_widgets(bytes, sequence, frame_f32, hidden).unwrap_or_default();
        self.draft_for = None;
        self.draft = None;
    }

    fn draft_for(&mut self, widget: &GuiWidgetBox) -> &mut GuiWidgetEdit {
        if self.draft_for.as_deref() != Some(widget.node_path.as_str()) {
            self.draft_for = Some(widget.node_path.clone());
            self.draft = Some(GuiWidgetEdit::from(widget));
        }
        self.draft
            .get_or_insert_with(|| GuiWidgetEdit::from(widget))
    }
}

/// Draws selectable widget bounding boxes over `placed` and updates `extra.selected_gui_widget`
/// when clicked.
pub(crate) fn paint_widget_boxes(
    painter: &egui::Painter,
    response: &Response,
    placed: Rect,
    zoom: f32,
    widgets: &[GuiWidgetBox],
    extra: &mut View2dExtra,
) {
    if !extra.show_gui_boxes || widgets.is_empty() {
        return;
    }
    let pointer = response.hover_pos();
    let hovered_idx = pointer.and_then(|pos| {
        let canvas_pt = [(pos.x - placed.min.x) / zoom, (pos.y - placed.min.y) / zoom];
        hit_test_widget(widgets, canvas_pt)
    });
    let normal = Stroke::new(1.0, Color32::from_rgba_unmultiplied(64, 210, 255, 180));
    let active = Stroke::new(2.0, Color32::from_rgb(255, 220, 60));
    for (idx, w) in widgets.iter().enumerate() {
        let min = placed.min + Vec2::new(w.rect[0], w.rect[1]) * zoom;
        let max = placed.min + Vec2::new(w.rect[2], w.rect[3]) * zoom;
        let wrect = Rect::from_min_max(min, max);
        let is_selected = extra.selected_gui_widget.as_deref() == Some(w.node_path.as_str());
        let is_hovered = hovered_idx == Some(idx);
        painter.rect_stroke(
            wrect,
            0.0,
            if is_selected || is_hovered {
                active
            } else {
                normal
            },
            StrokeKind::Inside,
        );
    }
    if let Some(idx) = hovered_idx
        && let Some(w) = widgets.get(idx)
    {
        if response.clicked() {
            extra.selected_gui_widget = Some(w.node_path.clone());
        }
        response.clone().on_hover_text(format!(
            "{} ({}) [{:.0}, {:.0} .. {:.0}, {:.0}]",
            w.node_path, w.class, w.rect[0], w.rect[1], w.rect[2], w.rect[3]
        ));
    }
}

/// Renders the property inspector for the currently selected `rGUI` widget and stages valid
/// compiled `rGUI` bytes into `state.edits` when applied.
pub(crate) fn draw_widget_inspector(
    state: &mut State,
    selected: &Selected,
    cache: &mut GuiWidgetCache,
    extra: &mut View2dExtra,
    ui: &mut Ui,
) {
    let Some(path) = extra.selected_gui_widget.clone() else {
        return;
    };
    let Some(widget) = cache.widgets.iter().find(|w| w.node_path == path).cloned() else {
        return;
    };
    let draft = cache.draft_for(&widget);
    let mut apply = false;
    let mut clear = false;
    ui.group(|ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Widget: {} ({})", widget.object_name, widget.class));
            if ui.small_button("Apply").clicked() {
                apply = true;
            }
            if ui.small_button("Clear").clicked() {
                clear = true;
            }
        });
        draw_widget_fields(draft, &mut apply, ui);
    });
    if clear {
        extra.selected_gui_widget = None;
        return;
    }
    if apply && let Ok(orig) = &selected.bytes {
        stage_widget_edit(state, selected, orig, &path, &widget.object_name, draft);
    }
}

fn draw_widget_fields(draft: &mut GuiWidgetEdit, apply: &mut bool, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.label("PosX");
        if ui
            .add(egui::DragValue::new(&mut draft.pos[0]).speed(1.0))
            .lost_focus()
        {
            *apply = true;
        }
        ui.label("PosY");
        if ui
            .add(egui::DragValue::new(&mut draft.pos[1]).speed(1.0))
            .lost_focus()
        {
            *apply = true;
        }
        ui.label("W");
        if ui
            .add(egui::DragValue::new(&mut draft.size[0]).speed(1.0))
            .lost_focus()
        {
            *apply = true;
        }
        ui.label("H");
        if ui
            .add(egui::DragValue::new(&mut draft.size[1]).speed(1.0))
            .lost_focus()
        {
            *apply = true;
        }
        if ui.checkbox(&mut draft.visible, "Visible").changed() {
            *apply = true;
        }
        ui.label("Alpha");
        if ui
            .add(
                egui::DragValue::new(&mut draft.alpha)
                    .speed(0.01)
                    .range(0.0..=1.0),
            )
            .lost_focus()
        {
            *apply = true;
        }
    });
    if let Some(txt) = &mut draft.text {
        ui.horizontal(|ui| {
            ui.label("Text");
            if ui.text_edit_singleline(txt).lost_focus() {
                *apply = true;
            }
        });
    }
}

fn stage_widget_edit(
    state: &mut State,
    selected: &Selected,
    orig: &[u8],
    path: &str,
    object_name: &str,
    draft: &GuiWidgetEdit,
) {
    let layout = state.client_build().layout();
    match apply_gui_widget_edit(orig, layout, path, draft) {
        Ok(compiled) => {
            let meta = InterchangeMetadata {
                document_name: format!("gui-widget:{object_name}"),
                sidecar: None,
                notes: Vec::new(),
            };
            if let Err(why) =
                state.stage_raw_edit(key_of_selected(selected), "rGUI", compiled, Some(meta))
            {
                state.edits.last_io_notice = Some(IoNotice {
                    is_error: true,
                    message: why,
                });
            }
        }
        Err(why) => {
            state.edits.last_io_notice = Some(IoNotice {
                is_error: true,
                message: why,
            });
        }
    }
}

const CHECKER: f32 = 8.0;

pub(crate) fn checkerboard(painter: &egui::Painter, visible: Rect, origin: Pos2) {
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

/// Paints glyph bounding boxes when enabled and returns the hovered glyph `(index, box)`.
pub(crate) fn paint_glyph_boxes<'a>(
    painter: &egui::Painter,
    glyphs: &'a [GlyphBox],
    placed: Rect,
    zoom: f32,
    pointer: Option<Pos2>,
    extra: &View2dExtra,
    show_boxes: bool,
) -> Option<(usize, &'a GlyphBox)> {
    if !show_boxes {
        return None;
    }
    let stroke = Stroke::new(1.0, Color32::from_rgb(255, 64, 160));
    let hi_stroke = Stroke::new(2.0, Color32::from_rgb(255, 225, 65));
    let mut hovered_glyph = None;
    for (idx, glyph) in glyphs.iter().enumerate() {
        let min = placed.min + Vec2::new(texels(glyph.x), texels(glyph.y)) * zoom;
        let gsize = Vec2::new(texels(glyph.width), texels(glyph.height)) * zoom;
        let grect = Rect::from_min_size(min, gsize);
        let is_hovered = pointer.is_some_and(|p| grect.contains(p));
        let is_selected = extra.selected_glyph == Some(idx);
        if is_hovered {
            hovered_glyph = Some((idx, glyph));
        }
        painter.rect_stroke(
            grect,
            0.0,
            if is_hovered || is_selected {
                hi_stroke
            } else {
                stroke
            },
            StrokeKind::Inside,
        );
    }
    hovered_glyph
}
