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
            view: View::default(),
            fitted: false,
        }
    }
}

impl State {
    /// Plans the map `name` on a worker, its spots those of `stages`; then decodes its tiles,
    /// each sent as it is decoded.
    pub(super) fn plan_map(&mut self, name: String, stages: Vec<u32>) {
        let Some(records) = self.records.clone() else {
            return;
        };
        let tree = Arc::clone(&self.tree);
        let choice = self.game.choice;
        self.game.flat = Flat::Map;
        self.run(move |sender| {
            let plan = match field_map::plan(&records, &tree, &name, &stages) {
                Ok(plan) => plan,
                Err(why) => {
                    let _ = sender.send(Message::ObjectFiles(choice, Err(why.clone())));
                    let _ = sender.send(Message::MapPlanned(choice, Err(why)));
                    return;
                }
            };
            let _ = sender.send(Message::ObjectFiles(choice, Ok(plan.files.clone())));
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
            for (floor, at, tile) in tiles {
                let image = field_map::tile_image(&records, &tile).map(Arc::new);
                let _ = sender.send(Message::MapTile(choice, floor, at, image));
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
            other => return Some(other),
        }
        None
    }
}
