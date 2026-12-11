//! A map chosen in the Objects pane drawn in the 2D tab: its floor picker and zoom, then the
//! floor's tiles, each uploaded once as it is decoded, and its spots as markers named by their
//! messages; hovering a marker shows its record, clicking it picks it, and the mark picked
//! shows its record and its file.

use crate::field_map::{MapPlan, TILE_SIDE};
use crate::objects::File;
use crate::pick;
use crate::picture::Rgba;
use crate::state::{MapView, State};
use ddon_export::map_stitch::MarkerKind;
use eframe::egui::accesskit::Role;
use eframe::egui::{
    self, Align2, Color32, ColorImage, FontId, Pos2, Rect, Sense, Stroke, TextureHandle,
    TextureOptions, TextureWrapMode, Ui, Vec2, WidgetInfo,
};
use std::collections::HashMap;
use std::sync::Arc;

/// The zoom at and above which each marker's name is drawn beside it.
const NAMED_ZOOM: f32 = 0.25;
/// A marker's radius, in screen pixels.
const MARKER: f32 = 5.0;
/// Minimum zoom used when centering the map onto a focus pin.
const FOCUS_MIN_ZOOM: f32 = 0.5;

/// The tiles uploaded, by their plan id, floor and place; and how many were.
#[derive(Default)]
pub(crate) struct Tiles {
    uploaded: HashMap<(u64, usize, usize), TextureHandle>,
    plan: u64,
    count: usize,
}

impl Tiles {
    /// How many tiles were uploaded.
    pub(crate) const fn count(&self) -> usize {
        self.count
    }

    /// The texture of `image`, tile `tile` of floor `floor` of the plan `plan`, uploaded
    /// where it is not yet; a plan's tiles drop another's.
    fn texture(
        &mut self,
        ui: &Ui,
        plan: u64,
        (floor, tile): (usize, usize),
        image: &Rgba,
    ) -> TextureHandle {
        if self.plan != plan {
            self.uploaded.clear();
            self.plan = plan;
        }
        if let Some(handle) = self.uploaded.get(&(plan, floor, tile)) {
            return handle.clone();
        }
        let size = [
            usize::try_from(image.width).unwrap_or(0),
            usize::try_from(image.height).unwrap_or(0),
        ];
        let colour = ColorImage::from_rgba_unmultiplied(size, &image.pixels);
        let options = TextureOptions {
            wrap_mode: TextureWrapMode::ClampToEdge,
            ..TextureOptions::LINEAR
        };
        let handle =
            ui.ctx()
                .load_texture(format!("map tile {plan} {floor} {tile}"), colour, options);
        self.count += 1;
        self.uploaded.insert((plan, floor, tile), handle.clone());
        handle
    }
}

/// The map chosen in the 2D tab; whether there is one to show.
pub(crate) fn tab(state: &mut State, tiles: &mut Tiles, ui: &mut Ui) -> bool {
    if let Some(why) = &state.game.map_refused {
        ui.label(format!("Map not drawn: {why}"));
        return true;
    }
    let Some(map) = &mut state.game.map else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Planning the map");
        });
        return true;
    };
    let plan = Arc::clone(&map.plan);
    let (floor_picked, fit) = controls(map, &plan, ui);
    if let Some(at) = floor_picked {
        state.show_floor(at);
    }
    let Some(map) = &mut state.game.map else {
        return true;
    };
    let open = picked(map, &plan, ui);
    match canvas(map, &plan, tiles, fit, ui) {
        Some(Click::Mark(at)) => state.pick_mark(Some(at)),
        Some(Click::Empty) => state.pick_mark(None),
        None => {}
    }
    if let Some(entry) = open {
        state.reveal(entry);
        state.select(entry);
        state.view_map();
    }
    true
}

/// The floor picker, the zoom, and what was not found; the floor picked, and whether the map
/// is to fit the canvas.
fn controls(map: &mut MapView, plan: &MapPlan, ui: &mut Ui) -> (Option<usize>, bool) {
    let mut fit = false;
    let mut floor = None;
    ui.horizontal(|ui| {
        ui.strong(&plan.name);
        if plan.floors.len() > 1 {
            let shown = plan
                .floors
                .get(map.floor)
                .map_or_else(String::new, crate::field_map::Floor::label);
            floor = pick::combo(ui, "Floor", &shown, &map.floors);
        }
        if ui.button("1:1").clicked() {
            map.view.zoom = 1.0;
            map.view.pan = [0.0; 2];
        }
        fit = ui.button("Fit").clicked();
        ui.label(format!("{:.0}%", map.view.zoom * 100.0));
        ui.label(format!(
            "{} on this floor",
            crate::field_map::counted(plan.marks_on(map.floor).len(), "mark")
        ));
        ui.checkbox(&mut map.show_markers, "Show Markers");
    });
    if let Some(note) = plan
        .floors
        .get(map.floor)
        .and_then(crate::field_map::Floor::note)
    {
        ui.weak(note);
    }
    if !plan.lines.is_empty() {
        egui::CollapsingHeader::new(format!(
            "{} not found",
            crate::field_map::counted(plan.lines.len(), "part")
        ))
        .id_salt("map lines")
        .show(ui, |ui| {
            for line in &plan.lines {
                ui.label(line);
            }
        });
    }
    (floor, fit || !map.fitted)
}

/// The mark picked: its name, record and file; the record of the file opened.
fn picked(map: &MapView, plan: &MapPlan, ui: &mut Ui) -> Option<usize> {
    let mark = map.picked.and_then(|at| plan.marks.get(at))?;
    ui.label(format!("Picked: {}", mark.name));
    ui.label(&mark.record);
    file_button(&mark.file, ui)
}

/// A button opening `file`'s record, or a line saying it is missing; the record opened.
fn file_button(file: &File, ui: &mut Ui) -> Option<usize> {
    if let Some(entry) = file.entry {
        return ui.button(&file.label).clicked().then_some(entry);
    }
    ui.label(format!("missing: {}", file.label));
    None
}

/// What a click on the map did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    /// It picked a mark.
    Mark(usize),
    /// It fell on no mark.
    Empty,
}

/// Where the map lies on the screen: its top left corner, and screen pixels a map pixel.
#[derive(Debug, Clone, Copy)]
struct Placing {
    origin: Pos2,
    zoom: f32,
}

impl Placing {
    /// The screen point of the map's pixel `point`.
    fn on_screen(self, point: [f32; 2]) -> Pos2 {
        self.origin + Vec2::new(point[0], point[1]) * self.zoom
    }

    /// The map's pixel under the screen point `at`.
    fn on_map(self, at: Pos2) -> [f32; 2] {
        let point = (at - self.origin) / self.zoom;
        [point.x, point.y]
    }
}

/// The floor's tiles and its marks, zoomed and panned; what a click did.
fn canvas(
    map: &mut MapView,
    plan: &MapPlan,
    tiles: &mut Tiles,
    fit: bool,
    ui: &mut Ui,
) -> Option<Click> {
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "Map"));
    let size = plan.size();
    if fit && rect.width() > 0.0 {
        map.view.fit(
            (
                plan.setting.texture_num_x.saturating_mul(TILE_SIDE),
                plan.setting.texture_num_y.saturating_mul(TILE_SIDE),
            ),
            [rect.width(), rect.height()],
        );
        map.fitted = true;
    }
    if map.focus_pending
        && rect.width() > 0.0
        && rect.height() > 0.0
        && let Some(pin) = &map.focus_pin
    {
        map.view.zoom = map.view.zoom.max(FOCUS_MIN_ZOOM);
        let zoom = map.view.zoom;
        map.view.pan = [
            (size[0] * 0.5 - pin.map_pos_x) * zoom,
            (size[1] * 0.5 - pin.map_pos_y) * zoom,
        ];
        map.fitted = true;
        map.focus_pending = false;
    }
    if response.dragged() {
        let delta = response.drag_delta();
        map.view.pan = [map.view.pan[0] + delta.x, map.view.pan[1] + delta.y];
    }
    if response.hovered() {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll != 0.0 {
            map.view.zoom_by((scroll / 200.0).exp());
        }
    }
    let zoom = map.view.zoom;
    let placing = Placing {
        origin: rect.center() + Vec2::new(map.view.pan[0], map.view.pan[1])
            - Vec2::new(size[0], size[1]) * zoom * 0.5,
        zoom,
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::from_gray(24));
    draw_tiles(map, plan, tiles, placing, (&painter, rect), ui);
    let hovered = if map.show_markers {
        response.hover_pos().and_then(|at| {
            let map_pt = placing.on_map(at);
            plan.mark_at(map.floor, map_pt, MARKER * 2.0 / zoom)
                .or_else(|| {
                    plan.mark_at(map.floor, [map_pt[0], map_pt[1] - 24.0], 14.0 / zoom)
                        .filter(|&idx| {
                            plan.marks
                                .get(idx)
                                .is_some_and(|mark| mark.kind == MarkerKind::Spot)
                        })
                })
        })
    } else {
        None
    };
    if map.show_markers {
        draw_marks(map, plan, placing, hovered, (&painter, rect));
    }
    draw_focus_pin(map, placing, (&painter, rect));
    if let Some(mark) = hovered.and_then(|at| plan.marks.get(at)) {
        response.clone().on_hover_ui_at_pointer(|ui| {
            ui.strong(&mark.name);
            ui.label(&mark.record);
            ui.label(&mark.file.label);
        });
    }
    response
        .clicked()
        .then_some(hovered.map_or(Click::Empty, Click::Mark))
}

/// The floor's tiles: each decoded tile's image, a dark square for one still decoding, a red
/// one for one that did not decode.
fn draw_tiles(
    map: &MapView,
    plan: &MapPlan,
    tiles: &mut Tiles,
    placing: Placing,
    (painter, rect): (&egui::Painter, Rect),
    ui: &Ui,
) {
    let Some(floor) = plan.floors.get(map.floor) else {
        return;
    };
    for (at, tile) in floor.tiles.iter().enumerate() {
        let [min, max] = tile.corners();
        let placed = Rect::from_min_max(placing.on_screen(min), placing.on_screen(max));
        if !placed.intersects(rect) {
            continue;
        }
        match map.images.get(map.floor).and_then(|images| images.get(at)) {
            Some(Some(Ok(image))) => {
                let texture = tiles.texture(ui, plan.plan_id, (map.floor, at), image);
                painter.image(
                    texture.id(),
                    placed,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            Some(Some(Err(_))) => {
                painter.rect_filled(placed, 0.0, Color32::from_rgb(80, 24, 24));
            }
            _ => {
                painter.rect_filled(placed, 0.0, Color32::from_gray(48));
            }
        }
    }
}

/// Draws the active focus pin target reticle and label if set.
fn draw_focus_pin(map: &MapView, placing: Placing, (painter, rect): (&egui::Painter, Rect)) {
    let Some(pin) = &map.focus_pin else {
        return;
    };
    let centre = placing.on_screen([pin.map_pos_x, pin.map_pos_y]);
    if !rect.expand(24.0).contains(centre) {
        return;
    }
    let accent = Color32::from_rgb(255, 96, 48);
    let outline = Stroke::new(3.0, Color32::BLACK);
    let ring = Stroke::new(2.0, accent);
    let radius = 11.0;
    let tick = 5.0;
    painter.circle_stroke(centre, radius, outline);
    painter.circle_stroke(centre, radius, ring);
    for dir in [
        Vec2::new(1.0, 0.0),
        Vec2::new(-1.0, 0.0),
        Vec2::new(0.0, 1.0),
        Vec2::new(0.0, -1.0),
    ] {
        let start = centre + dir * (radius - 3.0);
        let end = centre + dir * (radius + tick);
        painter.line_segment([start, end], outline);
        painter.line_segment([start, end], ring);
    }
    painter.circle_filled(centre, 3.5, accent);
    if !pin.label.is_empty() {
        let font = FontId::proportional(13.0);
        painter.text(
            centre + Vec2::new(radius + tick + 4.0, 0.0),
            Align2::LEFT_CENTER,
            &pin.label,
            font,
            Color32::from_rgb(255, 224, 160),
        );
    }
}

/// The floor's marks: field points as dots with labels when zoomed/hovered/picked, and map
/// spots as centered text labels at `y + 24` with no pin dot (`uGUIMap`).
fn draw_marks(
    map: &MapView,
    plan: &MapPlan,
    placing: Placing,
    hovered: Option<usize>,
    (painter, rect): (&egui::Painter, Rect),
) {
    let font = FontId::proportional(12.0);
    for at in plan.marks_on(map.floor) {
        let Some(mark) = plan.marks.get(at) else {
            continue;
        };
        let is_picked = map.picked == Some(at);
        let is_hovered = hovered == Some(at);
        match mark.kind {
            MarkerKind::Spot => {
                if mark.name.is_empty() {
                    continue;
                }
                let label_pos = placing.on_screen([mark.at[0], mark.at[1] + 24.0]);
                if !rect.expand(48.0).contains(label_pos) {
                    continue;
                }
                let text_color = if is_picked {
                    Color32::from_rgb(255, 208, 64)
                } else if is_hovered {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(255, 250, 238)
                };
                let galley = painter.layout_no_wrap(mark.name.clone(), font.clone(), text_color);
                let text_rect = Align2::CENTER_CENTER.anchor_size(label_pos, galley.size());
                let pill_rect = text_rect.expand2(Vec2::new(5.0, 2.0));
                painter.rect_filled(
                    pill_rect,
                    3.0,
                    Color32::from_rgba_unmultiplied(12, 14, 18, 190),
                );
                if is_picked || is_hovered {
                    painter.rect_stroke(
                        pill_rect,
                        3.0,
                        Stroke::new(1.0, text_color),
                        egui::StrokeKind::Outside,
                    );
                }
                painter.galley(text_rect.min, galley, text_color);
            }
            MarkerKind::FieldPoint => {
                let centre = placing.on_screen(mark.at);
                if !rect.contains(centre) {
                    continue;
                }
                let colour = if is_picked {
                    Color32::from_rgb(255, 200, 40)
                } else if is_hovered {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(255, 195, 50)
                };
                painter.circle(centre, MARKER, colour, Stroke::new(1.0, Color32::BLACK));
                if placing.zoom >= NAMED_ZOOM || is_hovered || is_picked {
                    painter.text(
                        centre + Vec2::new(MARKER + 2.0, 0.0),
                        Align2::LEFT_CENTER,
                        &mark.name,
                        font.clone(),
                        Color32::WHITE,
                    );
                }
            }
        }
    }
}
