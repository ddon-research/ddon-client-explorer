//! A map chosen in the Objects pane, drawn whole in the 2D tab: its plan, the floor shown, each
//! tile's image as it is decoded, and the mark picked.

use super::{Message, State};
use crate::field_map::{self, MapPlan};
use crate::pick::Choices;
use crate::picture::{Rgba, View};
use std::sync::Arc;

/// What the 2D tab shows: the file selected, or the map chosen in the Objects pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Flat {
    /// The file selected.
    #[default]
    File,
    /// The map chosen.
    Map,
}

/// A tile's image: `None` until it is decoded, then the image or why there is none.
pub type TileImage = Option<Result<Arc<Rgba>, String>>;

/// A target pin overlaid on the 2D map.
#[derive(Debug, Clone, PartialEq)]
pub struct MapFocusPin {
    /// Horizontal position in map pixels.
    pub map_pos_x: f32,
    /// Vertical position in map pixels.
    pub map_pos_y: f32,
    /// Display label drawn beside the target reticle.
    pub label: String,
}

/// A map chosen, drawn whole in the 2D tab.
pub struct MapView {
    /// What it draws.
    pub plan: Arc<MapPlan>,
    /// The floor shown, by its place in the plan's floors.
    pub floor: usize,
    /// The floor picker's choices.
    pub floors: Choices,
    /// Each floor's tiles' images, in the plan's order.
    pub images: Vec<Vec<TileImage>>,
    /// The mark picked, by its place in the plan's marks.
    pub picked: Option<usize>,
    /// Whether spot and field-point markers are rendered and interactive in the 2D view.
    pub show_markers: bool,
    /// Optional target pin overlaid on the 2D map.
    pub focus_pin: Option<MapFocusPin>,
    /// Whether the view should center/frame [`Self::focus_pin`] on the next layout pass.
    pub focus_pending: bool,
    /// The zoom and pan.
    pub view: View,
    /// Whether the view was fitted to the map once.
    pub fitted: bool,
}

impl MapView {
    /// The view of `plan`, its first floor shown and no tile decoded.
    pub fn new(plan: MapPlan) -> Self {
        let floors = Choices::new(plan.floors.iter().map(field_map::Floor::label).collect());
        let images = plan
            .floors
            .iter()
            .map(|floor| vec![None; floor.tiles.len()])
            .collect();
        Self {
            plan: Arc::new(plan),
            floor: 0,
            floors,
            images,
            picked: None,
            show_markers: true,
            focus_pin: None,
            focus_pending: false,
            view: View::default(),
            fitted: false,
        }
    }

    /// Sets [`Self::focus_pin`] and schedules centering the map view on it.
    pub fn focus_on(&mut self, pin: MapFocusPin) {
        self.focus_pin = Some(pin);
        self.focus_pending = true;
    }

    /// Clears any active [`Self::focus_pin`].
    pub fn clear_focus_pin(&mut self) {
        self.focus_pin = None;
        self.focus_pending = false;
    }
}

impl State {
    /// Applies rich-panel focus and Area/Warp 2D map pin pre-planning after choosing `object`.
    pub(super) fn after_choose_object(&mut self, object: &crate::objects::Object) {
        if !crate::objects_panel::supports_rich_panel(object.kind) {
            return;
        }
        self.game.pending_focus = super::PendingTabFocus::ObjectDetails;
        if object.kind == crate::objects::Kind::Area
            && let Some(records) = &self.records
            && let Ok(detail) = crate::objects_panel::data_areas::load_area_warp(
                records,
                &self.tree,
                self.game.catalogue.as_deref(),
                object,
            )
            && let (Some(map_id), Some(x), Some(y)) =
                (detail.map_id, detail.map_pos_x, detail.map_pos_y)
        {
            let pin = MapFocusPin {
                map_pos_x: x,
                map_pos_y: y,
                label: detail.label,
            };
            self.plan_map_with_pin(map_id, detail.map_stages, Some(pin), false);
        }
    }

    /// Focuses `pin` on `map_id` in the 2D tab, planning the map first if needed.
    pub fn focus_area_on_map(&mut self, map_id: String, stages: Vec<u32>, pin: MapFocusPin) {
        if self
            .game
            .map
            .as_ref()
            .is_some_and(|m| m.plan.name == map_id)
        {
            self.focus_map_pin(pin);
            self.view_map();
        } else {
            self.plan_map_with_pin(map_id, stages, Some(pin), true);
        }
    }

    /// Plans the map `name` on a worker, its spots those of `stages`; then decodes its tiles,
    /// each sent as it is decoded.
    pub(super) fn plan_map(&mut self, name: String, stages: Vec<u32>) {
        self.plan_map_with_pin(name, stages, None, true);
    }

    pub(super) fn plan_map_with_pin(
        &mut self,
        name: String,
        stages: Vec<u32>,
        pin: Option<MapFocusPin>,
        show_2d: bool,
    ) {
        let Some(records) = self.records.clone() else {
            return;
        };
        let tree = Arc::clone(&self.tree);
        let choice = self.game.choice;
        let repaint = Arc::clone(&self.repaint);
        let cancel = self.client_cancel.clone();
        if show_2d {
            self.game.flat = Flat::Map;
        }
        self.run(move |sender| {
            let plan = match field_map::plan(&records, &tree, &name, &stages) {
                Ok(plan) => plan,
                Err(why) => {
                    if show_2d {
                        let _ = sender.send(Message::ObjectFiles(choice, Err(why.clone())));
                    }
                    let _ = sender.send(Message::MapPlanned(choice, Err(why)));
                    repaint();
                    return;
                }
            };
            if show_2d {
                let _ = sender.send(Message::ObjectFiles(choice, Ok(plan.files.clone())));
            }
            let tiles: Vec<(usize, usize, field_map::Tile)> = plan
                .floors
                .iter()
                .enumerate()
                .flat_map(|(floor, each)| {
                    each.tiles
                        .iter()
                        .enumerate()
                        .map(move |(tile, found)| (floor, tile, found.clone()))
                })
                .collect();
            let _ = sender.send(Message::MapPlanned(choice, Ok(Box::new(plan))));
            if let Some(pin) = pin {
                let _ = sender.send(Message::FocusMapPin(choice, pin));
            }
            repaint();
            for (floor, at, tile) in tiles {
                if cancel.is_cancelled() {
                    break;
                }
                let image = field_map::tile_image(&records, &tile).map(Arc::new);
                let _ = sender.send(Message::MapTile(choice, floor, at, image));
                repaint();
            }
        });
    }

    /// Shows the map chosen in the 2D tab again, in place of the file selected.
    pub fn view_map(&mut self) {
        if self.game.map.is_some() {
            self.game.flat = Flat::Map;
        }
    }

    /// Shows the floor `at` of the map's floors.
    pub fn show_floor(&mut self, at: usize) {
        if let Some(map) = &mut self.game.map
            && at < map.plan.floors.len()
        {
            map.floor = at;
            map.picked = None;
        }
    }

    /// Picks the mark `at` of the map's marks.
    pub fn pick_mark(&mut self, at: Option<usize>) {
        if let Some(map) = &mut self.game.map {
            map.picked = at;
        }
    }

    /// Sets the focus pin on the active map and schedules centering the view on it.
    pub fn focus_map_pin(&mut self, pin: MapFocusPin) {
        if let Some(map) = &mut self.game.map {
            map.focus_on(pin);
        }
    }

    /// Takes in a message of the map chosen; whether it was one.
    pub(super) fn take_map(&mut self, message: Message) -> Option<Message> {
        match message {
            Message::MapPlanned(choice, plan) => {
                if choice == self.game.choice {
                    match plan {
                        Ok(plan) => self.game.map = Some(MapView::new(*plan)),
                        Err(why) => self.game.map_refused = Some(why),
                    }
                }
            }
            Message::MapTile(choice, floor, tile, image) => {
                if choice == self.game.choice
                    && let Some(map) = &mut self.game.map
                    && let Some(slot) = map
                        .images
                        .get_mut(floor)
                        .and_then(|images| images.get_mut(tile))
                {
                    *slot = Some(image);
                }
            }
            Message::FocusMapPin(choice, pin) => {
                if choice == self.game.choice
                    && let Some(map) = &mut self.game.map
                {
                    map.focus_on(pin);
                }
            }
            other => return Some(other),
        }
        None
    }
}
