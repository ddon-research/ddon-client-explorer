//! The Objects pane's state: the client's game objects once read, the kind and search shown,
//! the object chosen and its files, and a chosen stage drawn whole in the 3D tab. Each read
//! runs as a job, as the window's others do.

use super::{Message, State};
use crate::model3d::{self, Mesh};
use crate::objects::{self, Catalogue, Files, Kind};
use crate::orbit::Orbit;
use crate::pick::Choices;
use crate::stage_scene::{self, Showing, StagePlan};
use ddon_export::stage::Layer;
use ddon_render::Scene;
use std::collections::BTreeSet;
use std::sync::Arc;

/// What the 3D tab shows: the file selected, or the stage chosen in the Objects pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Viewing {
    /// The file selected.
    #[default]
    File,
    /// The stage chosen.
    Stage,
}

/// A stage chosen, drawn whole in the 3D tab.
pub struct StageView {
    /// What it draws, each file's scene as it is built.
    pub plan: StagePlan,
    /// The layers and the layout shown.
    pub showing: Showing,
    /// The layout picker's choices: every layout, then each layout by path.
    pub layouts: Choices,
    /// The mesh of the places shown, once combined, or why there is none.
    pub mesh: Option<Result<Arc<Mesh>, String>>,
    /// The camera the 3D tab looks at it through.
    pub orbit: Option<Orbit>,
    /// The place picked in the view, by its place in the plan's places.
    pub picked: Option<usize>,
    /// The layers whose files are asked for.
    asked: BTreeSet<Layer>,
    /// Whether a file was built, or the showing changed, since the mesh was combined.
    stale: bool,
    /// Whether a job combines the mesh.
    combining: bool,
    /// Whether the camera framed the stage's ground, its scroll collision built.
    grounded: bool,
}

/// The Objects pane's state.
#[derive(Default)]
pub struct Game {
    /// The client's game objects, once read.
    pub catalogue: Option<Arc<Catalogue>>,
    /// The kind listed.
    pub kind: Option<Kind>,
    /// The search over the kind's objects.
    pub query: String,
    /// The objects listed, by their place in the catalogue, and the kind and search they are
    /// for.
    listed: Option<(Kind, String, Arc<Vec<usize>>)>,
    /// The object chosen, by its place in the catalogue.
    pub chosen: Option<usize>,
    pub(super) choice: u64,
    /// Its files, once found, or why they are not.
    pub files: Option<Result<Files, String>>,
    /// The stage chosen.
    pub stage: Option<StageView>,
    /// Why the stage chosen is not drawn, where it is not.
    pub stage_refused: Option<String>,
    /// What the 3D tab shows.
    pub viewing: Viewing,
    /// The map chosen.
    pub map: Option<super::map::MapView>,
    /// Why the map chosen is not drawn, where it is not.
    pub map_refused: Option<String>,
    /// What the 2D tab shows.
    pub flat: super::map::Flat,
}

impl Game {
    /// The kind listed: the one picked, else the first.
    pub fn kind(&self) -> Kind {
        self.kind.unwrap_or(Kind::Stage)
    }

    /// The objects of the kind listed that the search keeps, by their place in the
    /// catalogue.
    pub fn listed(&mut self) -> Arc<Vec<usize>> {
        let kind = self.kind();
        let Some(catalogue) = &self.catalogue else {
            return Arc::default();
        };
        if let Some((for_kind, for_query, listed)) = &self.listed
            && *for_kind == kind
            && *for_query == self.query
        {
            return Arc::clone(listed);
        }
        let query = self.query.to_lowercase();
        let listed: Arc<Vec<usize>> = Arc::new(
            catalogue
                .objects
                .iter()
                .enumerate()
                .filter(|(_, object)| object.kind == kind && object.matches(&query))
                .map(|(at, _)| at)
                .collect(),
        );
        self.listed = Some((kind, self.query.clone(), Arc::clone(&listed)));
        listed
    }

    /// The stage shown in the 3D tab, where it shows one.
    pub fn stage_shown(&self) -> Option<&StageView> {
        self.stage
            .as_ref()
            .filter(|_| self.viewing == Viewing::Stage)
    }
}

impl State {
    /// Reads the client's game objects on a worker.
    pub(super) fn read_catalogue(&mut self) {
        let (Some(records), tree) = (self.records.clone(), Arc::clone(&self.tree)) else {
            return;
        };
        self.game = Game::default();
        let generation = self.generation;
        self.run(move |sender| {
            let catalogue = objects::catalogue(&records, &tree);
            let _ = sender.send(Message::Catalogue(generation, Box::new(catalogue)));
        });
    }

    /// Chooses the object `at` of the catalogue: its files are found on a worker, and a
    /// stage's plan made, then shown in the 3D tab.
    pub fn choose(&mut self, at: usize) {
        let (Some(records), Some(catalogue)) = (self.records.clone(), self.game.catalogue.clone())
        else {
            return;
        };
        let Some(object) = catalogue.objects.get(at).cloned() else {
            return;
        };
        self.game.choice += 1;
        self.game.chosen = Some(at);
        self.game.files = None;
        self.game.stage = None;
        self.game.stage_refused = None;
        self.game.map = None;
        self.game.map_refused = None;
        let choice = self.game.choice;
        let tree = Arc::clone(&self.tree);
        if object.kind == Kind::Map {
            let stages = catalogue
                .map_stages
                .get(&object.id)
                .cloned()
                .unwrap_or_default();
            self.plan_map(object.id, stages);
            return;
        }
        if object.kind != Kind::Stage {
            self.run(move |sender| {
                let files = objects::files(&records, &tree, &object);
                let _ = sender.send(Message::ObjectFiles(choice, files));
            });
            return;
        }
        self.game.viewing = Viewing::Stage;
        self.run(move |sender| {
            let effect = model3d::effect(&records).ok();
            match stage_scene::plan(&records, &tree, effect.as_ref(), &object.id) {
                Ok((plan, files)) => {
                    let _ = sender.send(Message::ObjectFiles(choice, Ok(files)));
                    let _ = sender.send(Message::StagePlanned(choice, Ok(Box::new(plan))));
                }
                Err(why) => {
                    let _ = sender.send(Message::ObjectFiles(choice, Err(why.clone())));
                    let _ = sender.send(Message::StagePlanned(choice, Err(why)));
                }
            }
        });
    }

    /// Shows the stage chosen in the 3D tab again, in place of the file selected.
    pub fn view_stage(&mut self) {
        if self.game.stage.is_some() {
            self.game.viewing = Viewing::Stage;
        }
    }

    /// Shows the layer `layer` of the stage, or hides it.
    pub fn show_layer(&mut self, layer: Layer, shown: bool) {
        let Some(stage) = &mut self.game.stage else {
            return;
        };
        if shown {
            stage.showing.layers.insert(layer);
        } else {
            stage.showing.layers.remove(&layer);
        }
        stage.stale = true;
        stage.picked = None;
        self.build_layers();
    }

    /// Draws only the objects of the layout picked `at` (0 for every layout).
    pub fn show_layout(&mut self, at: usize) {
        let Some(stage) = &mut self.game.stage else {
            return;
        };
        stage.showing.layout = at
            .checked_sub(1)
            .and_then(|layout| stage.plan.layouts.get(layout).cloned());
        stage.stale = true;
        stage.picked = None;
    }

    /// Picks the place `at` of the stage's places.
    pub fn pick_place(&mut self, at: Option<usize>) {
        if let Some(stage) = &mut self.game.stage {
            stage.picked = at;
        }
    }

    /// Takes in a message of the Objects pane; whether it was one.
    pub(super) fn take_game(&mut self, message: Message) -> Option<Message> {
        match message {
            Message::Catalogue(generation, catalogue) => {
                if generation == self.generation {
                    self.game.catalogue = Some(Arc::new(*catalogue));
                }
            }
            Message::ObjectFiles(choice, files) => {
                if choice == self.game.choice {
                    self.game.files = Some(files);
                }
            }
            Message::StagePlanned(choice, plan) => {
                if choice == self.game.choice {
                    self.planned(plan);
                }
            }
            Message::StageBuilt(choice, file, scene) => {
                if choice == self.game.choice
                    && let Some(stage) = &mut self.game.stage
                    && let Some(found) = stage.plan.files.get_mut(file)
                {
                    found.built = Some(scene);
                    stage.stale = true;
                }
            }
            Message::StageMesh(choice, mesh) => {
                if choice == self.game.choice
                    && let Some(stage) = &mut self.game.stage
                {
                    stage.combining = false;
                    // The camera frames the stage once, and again when its ground is first
                    // built.
                    let grounded = stage_scene::ground(&stage.plan).is_some();
                    if let Ok(mesh) = &mesh
                        && (stage.orbit.is_none() || (grounded && !stage.grounded))
                    {
                        stage.orbit = Some(Orbit::fitting(mesh.framing()));
                        stage.grounded = grounded;
                    }
                    stage.mesh = Some(mesh);
                }
            }
            other => return Some(other),
        }
        None
    }

    fn planned(&mut self, plan: Result<Box<StagePlan>, String>) {
        let plan = match plan {
            Ok(plan) => *plan,
            Err(why) => {
                self.game.stage_refused = Some(why);
                return;
            }
        };
        let mut labels = vec!["every layout".to_owned()];
        labels.extend(plan.layouts.iter().cloned());
        self.game.stage = Some(StageView {
            plan,
            showing: Showing::default(),
            layouts: Choices::new(labels),
            mesh: None,
            orbit: None,
            picked: None,
            asked: BTreeSet::new(),
            stale: true,
            combining: false,
            grounded: false,
        });
        self.build_layers();
    }

    /// Builds the files of each layer shown whose files are not asked for yet, and the scroll
    /// collision's for the ground the camera frames, a layer at a time, each file sent as it
    /// is built.
    fn build_layers(&mut self) {
        let Some(records) = self.records.clone() else {
            return;
        };
        let Some(stage) = &mut self.game.stage else {
            return;
        };
        let wanted: BTreeSet<Layer> = stage
            .showing
            .layers
            .iter()
            .copied()
            .chain([Layer::ScrollCollision])
            .filter(|layer| !stage.asked.contains(layer))
            .collect();
        let mut jobs = Vec::new();
        for layer in wanted {
            stage.asked.insert(layer);
            let files: Vec<(usize, stage_scene::StageFile)> = stage
                .plan
                .files
                .iter()
                .enumerate()
                .filter(|(_, file)| file.layer == layer && file.built.is_none())
                .map(|(at, file)| (at, file.clone()))
                .collect();
            jobs.push(files);
        }
        let own = stage.plan.own.clone();
        let choice = self.game.choice;
        for files in jobs {
            let (records, own) = (records.clone(), own.clone());
            self.run(move |sender| {
                let effect = model3d::effect(&records).ok();
                for (at, file) in files {
                    let scene: Result<Arc<Scene>, String> =
                        stage_scene::build(&records, &own, effect.as_ref(), &file).map(Arc::new);
                    let _ = sender.send(Message::StageBuilt(choice, at, scene));
                }
            });
        }
    }

    /// Combines the stage's mesh on a worker, where a file was built or the showing changed
    /// since, and no job combines it already.
    pub(super) fn combine_stage(&mut self) {
        let choice = self.game.choice;
        let Some(stage) = &mut self.game.stage else {
            return;
        };
        if !stage.stale || stage.combining {
            return;
        }
        stage.stale = false;
        stage.combining = true;
        let plan = stage.plan.clone();
        let showing = stage.showing.clone();
        self.run(move |sender| {
            let mesh = stage_scene::combine(&plan, &showing).map(Arc::new);
            let _ = sender.send(Message::StageMesh(choice, mesh));
        });
    }
}
