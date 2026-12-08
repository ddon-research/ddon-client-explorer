//! The window's state, apart from drawing it: the client open, its tree and filters, the record
//! selected and what each tab shows of it. Every read runs as a job on a worker, which sends
//! its result back; [`State::receive`] takes the results in at the start of each frame.

use crate::client::{self, BuildShown, CacheState, Client, Indexed};
use crate::content::{self, Dependency, Records, Selected};
use crate::model3d::{self, Mesh, Orbit};
use crate::objects::{Catalogue, Files};
use crate::pick::Choices;
use crate::picture::{self, Decoded, Picture, View};
use crate::sound::{self, Audio, Clip, Player};
use crate::stage_scene::StagePlan;
use crate::tree::{Filter, Folders, Row, Tree};
pub use game::{Game, StageView, Viewing};
pub use map::{Flat, MapView, TileImage};

mod game;
mod map;
use ddon_client::container::Cipher;
use ddon_client::deps::{self, Named, Reading};
use ddon_client::enrich::Translation;
use ddon_client::index::ClientBuild;
use ddon_client::{Layout, Platform};
use ddon_render::Look;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// Where a loose file's selection says it is held, in place of an archive's name.
pub const LOOSE: &str = "the native folder";

/// Where what a tab asks of the selected record stands: its mesh, its sounds.
#[derive(Debug, Clone, Default)]
pub enum Asked<T> {
    /// The tab has not asked for it.
    #[default]
    No,
    /// A worker makes it.
    Building,
    /// Made: `None` for a class the tab does not show, else what it shows or why it is
    /// refused.
    Built(Option<Result<Arc<T>, String>>),
}

/// A job a worker runs.
pub type Job = Box<dyn FnOnce() + Send>;
/// Runs a job: on a thread of its own in the window, at once in a test.
pub type Spawn = Arc<dyn Fn(Job) + Send + Sync>;
/// Asks for another frame once a job's result is sent.
pub type Repaint = Arc<dyn Fn() + Send + Sync>;

/// A job's result.
pub enum Message {
    /// A client to open, from the composition root.
    Open(Box<Client>),
    /// The client's index.
    Indexed(u64, std::io::Result<Indexed>),
    /// The client's index after a rescan.
    Rescanned(u64, std::io::Result<Indexed>),
    /// The records a filter keeps, and the rows they make.
    Filtered(u64, Result<Laid, String>),
    /// The record selected, read.
    Read(u64, Box<Selected>),
    /// The selected record's text, by the ask it answers.
    Text(u64, Result<String, String>),
    /// A dependency's references, by its path of child places from the root.
    Children(u64, Vec<usize>, Result<Vec<Dependency>, String>),
    /// A translation to name messages with, from the composition root.
    Translation(Translating),
    /// The selected record's picture; `None` for a class the 2D tab does not show.
    Picture(u64, Option<Result<Arc<Picture>, String>>),
    /// The images of one level of the selected record's picture.
    Level(u64, u32, Decoded),
    /// The selected record's mesh; `None` for a class the 3D tab does not show.
    Mesh(u64, Option<Result<Arc<Mesh>, String>>),
    /// The selected record's sounds; `None` for a class the sound tab does not play.
    Sounds(u64, Option<Result<Arc<Vec<Clip>>, String>>),
    /// The client's game objects.
    Catalogue(u64, Box<Catalogue>),
    /// The files of the object chosen, by the choice it answers.
    ObjectFiles(u64, Result<Files, String>),
    /// What the stage chosen draws.
    StagePlanned(u64, Result<Box<StagePlan>, String>),
    /// One file of the stage chosen, by its place in the plan, built.
    StageBuilt(u64, usize, Result<Arc<ddon_render::Scene>, String>),
    /// The stage's mesh, combined from the places shown.
    StageMesh(u64, Result<Arc<Mesh>, String>),
    /// What the map chosen draws.
    MapPlanned(u64, Result<Box<crate::field_map::MapPlan>, String>),
    /// One tile of the map chosen, by its floor's place and its own, decoded.
    MapTile(u64, usize, usize, Result<Arc<picture::Rgba>, String>),
}

/// The translation the Text tab names messages with.
#[derive(Debug, Clone, Default)]
pub enum Translating {
    /// None is loaded.
    #[default]
    None,
    /// The translation in the file `name`.
    Loaded {
        /// The file's name.
        name: String,
        /// Its messages.
        translation: Arc<Translation>,
    },
    /// The file `name` did not read as a translation, and why.
    Refused {
        /// The file's name.
        name: String,
        /// Why.
        why: String,
    },
}

impl Translating {
    /// The translation loaded, if any.
    pub fn translation(&self) -> Option<&Translation> {
        match self {
            Self::Loaded { translation, .. } => Some(translation),
            Self::None | Self::Refused { .. } => None,
        }
    }

    /// The translation `bytes` hold, read from the file `name`.
    pub fn read(name: &str, bytes: &[u8]) -> Self {
        match Translation::read(bytes) {
            Ok(translation) => Self::Loaded {
                name: name.to_owned(),
                translation: Arc::new(translation),
            },
            Err(error) => Self::Refused {
                name: name.to_owned(),
                why: error.to_string(),
            },
        }
    }
}

impl std::fmt::Display for Translating {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => f.write_str("no translation"),
            Self::Loaded { name, translation } => {
                write!(f, "translation {name}: {} messages", translation.len())
            }
            Self::Refused { name, why } => write!(f, "translation {name} refused: {why}"),
        }
    }
}

/// The records a filter keeps and the rows they make.
pub struct Laid {
    /// The records, by their place in the tree's entries.
    pub matching: Vec<usize>,
    /// The rows.
    pub rows: Vec<Row>,
}

/// Where opening a client stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opening {
    /// No client is open.
    Nothing,
    /// The index is being built.
    Indexing(String),
    /// The client is open.
    Open(String),
    /// The client did not open, and why.
    Failed(String),
}

/// What the window holds, apart from its docking.
pub struct State {
    spawn: Spawn,
    repaint: Repaint,
    cipher: Arc<Cipher>,
    sender: Sender<Message>,
    receiver: Receiver<Message>,
    generation: u64,
    client: Option<Arc<Client>>,
    /// Where opening stands.
    pub opening: Opening,
    /// The open client's records.
    pub records: Option<Records>,
    /// The tree.
    pub tree: Arc<Tree>,
    /// Where the index's tables came from.
    pub cache: Option<CacheState>,
    /// Whether a rescan runs.
    pub rescanning: bool,
    /// The client's build as the status bar names it.
    pub build: BuildShown,
    client_build: ClientBuild,
    /// The tree's filter.
    pub filter: Filter,
    /// The folders open while no filter is set.
    pub open_folders: BTreeSet<String>,
    /// The records the filter keeps.
    pub matching: Vec<usize>,
    /// The tree's rows.
    pub rows: Vec<Row>,
    /// Why the filter does not apply, where it does not.
    pub filter_error: Option<String>,
    laid: u64,
    /// The record selected.
    pub selected: Option<Selected>,
    selection: u64,
    /// The selected record's text, once read.
    pub text: Option<Result<String, String>>,
    text_asked: bool,
    text_ask: u64,
    /// The hex tab's page.
    pub hex_page: usize,
    /// The selected record's dependencies.
    pub dependencies: Option<Dependency>,
    /// The selected record's picture for the 2D tab, once read; `None` inside for a class
    /// the tab does not show.
    pub picture: Option<Option<Result<Arc<Picture>, String>>>,
    picture_asked: bool,
    /// The images of the level shown, by level, once decoded.
    pub images: Option<(u32, Decoded)>,
    /// How the 2D tab views the picture.
    pub view: View,
    /// The selected record's mesh for the 3D tab.
    pub mesh: Asked<Mesh>,
    /// The camera the 3D tab looks through, once a mesh is read.
    pub orbit: Option<Orbit>,
    /// How the 3D tab draws the mesh.
    pub look: Look,
    /// The selected record's sounds for the sound tab.
    pub sounds: Asked<Vec<Clip>>,
    /// The sound tab's player.
    pub player: Player,
    /// The translation the Text tab names messages with.
    pub translating: Translating,
    /// The Objects pane.
    pub game: Game,
    /// The palette's items run most recently.
    pub recent: crate::palette::Recent,
    /// The Class filter's choices: any, then each class of the tree.
    pub class_choices: Choices,
    /// The Archive filter's choices: any, then each archive of the tree.
    pub archive_choices: Choices,
}

impl State {
    /// An empty window whose jobs `spawn` runs and whose results ask `repaint` for a frame.
    ///
    /// # Errors
    ///
    /// The archives' cipher does not key.
    pub fn new(spawn: Spawn, repaint: Repaint) -> Result<Self, String> {
        let cipher = Cipher::pc().map_err(|error| error.to_string())?;
        let (sender, receiver) = channel();
        Ok(Self {
            spawn,
            repaint,
            cipher: Arc::new(cipher),
            sender,
            receiver,
            generation: 0,
            client: None,
            opening: Opening::Nothing,
            records: None,
            tree: Arc::new(Tree::default()),
            cache: None,
            rescanning: false,
            build: BuildShown::Absent(String::new()),
            client_build: ClientBuild {
                platform: Platform::Pc,
                number: None,
            },
            filter: Filter::default(),
            open_folders: BTreeSet::new(),
            matching: Vec::new(),
            rows: Vec::new(),
            filter_error: None,
            laid: 0,
            selected: None,
            selection: 0,
            text: None,
            text_asked: false,
            text_ask: 0,
            hex_page: 0,
            dependencies: None,
            picture: None,
            picture_asked: false,
            images: None,
            view: View::default(),
            mesh: Asked::No,
            orbit: None,
            look: Look::default(),
            sounds: Asked::No,
            player: Player::default(),
            translating: Translating::None,
            game: Game::default(),
            recent: crate::palette::Recent::default(),
            class_choices: Choices::default(),
            archive_choices: Choices::default(),
        })
    }

    /// The client open, as the palette's actions see it.
    pub fn client_shown(&self) -> Option<crate::palette::ClientShown<'_>> {
        self.client
            .as_ref()
            .map(|client| crate::palette::ClientShown {
                rom: client.rom.as_deref(),
            })
    }

    /// Where a client to open is sent from, a thread of the composition root's included.
    pub fn opener(&self) -> Opener {
        Opener {
            sender: self.sender.clone(),
            repaint: Arc::clone(&self.repaint),
        }
    }

    /// Plays the sound tab's sounds through `audio`, once the composition root opened it.
    pub fn set_audio(&mut self, audio: Audio) {
        self.player.set_audio(audio);
    }

    /// Replaces the repaint, once the window's context is known.
    pub fn set_repaint(&mut self, repaint: Repaint) {
        self.repaint = repaint;
    }

    fn run(&self, job: impl FnOnce(&Sender<Message>) + Send + 'static) {
        let sender = self.sender.clone();
        let repaint = Arc::clone(&self.repaint);
        (self.spawn)(Box::new(move || {
            job(&sender);
            repaint();
        }));
    }

    /// Opens `client`: its index is built on a worker.
    pub fn open(&mut self, client: Client) {
        self.generation += 1;
        let generation = self.generation;
        self.opening = Opening::Indexing(client.name.clone());
        self.build = BuildShown::of(&client.version);
        self.client_build = client.build;
        self.records = None;
        self.tree = Arc::new(Tree::default());
        self.cache = None;
        self.rescanning = false;
        self.matching.clear();
        self.rows.clear();
        self.game = Game::default();
        self.recent.forget_client();
        self.clear_selection();
        let client = Arc::new(client);
        self.client = Some(Arc::clone(&client));
        let cipher = Arc::clone(&self.cipher);
        self.run(move |sender| {
            let _ = sender.send(Message::Indexed(generation, client::open(&client, &cipher)));
        });
    }

    /// Lists the client's archives again on a worker, the cache's tables taken where their
    /// archives did not change.
    pub fn rescan(&mut self) {
        let Some(client) = self.client.clone() else {
            return;
        };
        if self.records.is_none() || client.cache.is_none() || self.rescanning {
            return;
        }
        self.start_rescan(client, None);
    }

    fn start_rescan(&mut self, client: Arc<Client>, cache: Option<ddon_client::index::TableCache>) {
        self.rescanning = true;
        let generation = self.generation;
        let cipher = Arc::clone(&self.cipher);
        self.run(move |sender| {
            let _ = sender.send(Message::Rescanned(
                generation,
                client::rescan(&client, &cipher, cache),
            ));
        });
    }

    /// Takes in every result sent since the last frame.
    pub fn receive(&mut self) {
        while let Ok(message) = self.receiver.try_recv() {
            if let Some(message) = self.take_game(message)
                && let Some(message) = self.take_map(message)
            {
                self.take(message);
            }
        }
        self.combine_stage();
    }

    fn take(&mut self, message: Message) {
        match message {
            Message::Open(client) => self.open(*client),
            Message::Indexed(generation, indexed) if generation == self.generation => {
                self.indexed(indexed, false);
            }
            Message::Rescanned(generation, indexed) if generation == self.generation => {
                self.rescanning = false;
                self.indexed(indexed, true);
            }
            Message::Filtered(laid, result) if laid == self.laid => match result {
                Ok(laid) => {
                    self.matching = laid.matching;
                    self.rows = laid.rows;
                    self.filter_error = None;
                }
                Err(why) => self.filter_error = Some(why),
            },
            Message::Read(selection, selected) if selection == self.selection => {
                let key = content::key_of(&selected.entry);
                self.dependencies = self
                    .records
                    .as_ref()
                    .map(|records| Dependency::root(records, key));
                self.selected = Some(*selected);
                self.expand(&[]);
            }
            Message::Text(ask, text) if ask == self.text_ask => {
                self.text = Some(text);
            }
            Message::Children(selection, path, children) if selection == self.selection => {
                if let Some(dependency) = self
                    .dependencies
                    .as_mut()
                    .and_then(|root| at_path(root, &path))
                {
                    content::expanded(dependency, children);
                }
            }
            Message::Translation(translating) => {
                self.translating = translating;
                // The text is asked again, named with the translation now loaded.
                self.forget_text();
            }
            Message::Picture(selection, picture) if selection == self.selection => {
                self.picture = Some(picture);
            }
            Message::Level(selection, level, images)
                if selection == self.selection && level == self.view.level =>
            {
                self.images = Some((level, images));
            }
            Message::Mesh(selection, mesh) if selection == self.selection => {
                self.orbit = match &mesh {
                    Some(Ok(mesh)) => Some(Orbit::fitting(mesh.framing())),
                    Some(Err(_)) | None => None,
                };
                self.mesh = Asked::Built(mesh);
            }
            Message::Sounds(selection, sounds) if selection == self.selection => {
                self.sounds = Asked::Built(sounds);
            }
            _ => {}
        }
    }

    fn indexed(&mut self, indexed: std::io::Result<Indexed>, rescanned: bool) {
        // A result of the current generation belongs to the client opened with it.
        let Some(client) = self.client.clone() else {
            return;
        };
        let indexed = match indexed {
            Ok(indexed) => indexed,
            Err(error) => {
                if !rescanned {
                    self.opening = Opening::Failed(format!("{}: {error}", client.name));
                }
                return;
            }
        };
        self.opening = Opening::Open(client.name.clone());
        self.tree = Arc::new(Tree::of(&indexed.index));
        self.records = Some(Records {
            index: Arc::clone(&indexed.index),
            source: Arc::clone(&client.source),
            cipher: Arc::clone(&self.cipher),
        });
        self.cache = Some(indexed.state);
        let mut classes = vec!["any".to_owned()];
        classes.extend(self.tree.classes().into_iter().map(str::to_owned));
        self.class_choices = Choices::new(classes);
        let mut archives = vec!["any".to_owned()];
        archives.extend(self.tree.archives.iter().cloned());
        self.archive_choices = Choices::new(archives);
        if !rescanned {
            self.read_catalogue();
        }
        self.lay_out();
        if let Some(cache) = indexed.rescan_from {
            self.start_rescan(client, Some(cache));
        }
    }

    /// Applies the filter and the open folders on a worker.
    pub fn lay_out(&mut self) {
        self.laid += 1;
        let laid = self.laid;
        let tree = Arc::clone(&self.tree);
        let filter = self.filter.clone();
        let folders = if filter.is_empty() {
            Folders::Open(self.open_folders.clone())
        } else {
            Folders::AllOpen
        };
        self.run(move |sender| {
            let result = tree
                .matching(&filter)
                .map(|matching| Laid {
                    rows: tree.rows(&matching, &folders),
                    matching,
                })
                .map_err(|error| error.to_string());
            let _ = sender.send(Message::Filtered(laid, result));
        });
    }

    /// Opens the folder `path` where it is closed, and closes it where it is open.
    pub fn toggle(&mut self, path: &str) {
        if !self.open_folders.remove(path) {
            self.open_folders.insert(path.to_owned());
        }
        self.lay_out();
    }

    /// Opens every folder above the record `entry`, so its row shows.
    pub fn reveal(&mut self, entry: usize) {
        let Some(found) = self.tree.entries.get(entry) else {
            return;
        };
        let parts: Vec<&str> = found.path.split('\\').collect();
        for depth in 1..parts.len() {
            self.open_folders.insert(parts[..depth].join("\\"));
        }
        self.lay_out();
    }

    fn clear_selection(&mut self) {
        self.selection += 1;
        self.selected = None;
        self.forget_text();
        self.hex_page = 0;
        self.dependencies = None;
        self.picture = None;
        self.picture_asked = false;
        self.images = None;
        self.view = View::default();
        self.mesh = Asked::No;
        self.orbit = None;
        self.sounds = Asked::No;
        self.player.choose(0);
    }

    /// Drops the text shown and any text a worker still makes, so it is asked again.
    fn forget_text(&mut self) {
        self.text_ask += 1;
        self.text = None;
        self.text_asked = false;
    }

    /// Selects the record `entry`: its bytes are read once, on a worker.
    pub fn select(&mut self, entry: usize) {
        let (Some(records), Some(found)) =
            (self.records.clone(), self.tree.entries.get(entry).cloned())
        else {
            return;
        };
        self.clear_selection();
        self.game.viewing = Viewing::File;
        self.game.flat = Flat::File;
        let selection = self.selection;
        let archive = found.archive.map_or_else(
            || LOOSE.to_owned(),
            |archive| self.tree.archives.get(archive).cloned().unwrap_or_default(),
        );
        self.run(move |sender| {
            let bytes = records.read_held(&found.held).map(Arc::new);
            let selected = Selected {
                entry: found,
                archive,
                bytes,
            };
            let _ = sender.send(Message::Read(selection, Box::new(selected)));
        });
    }

    /// Asks for the selected record's text, where it is not asked yet.
    pub fn want_text(&mut self) {
        if self.text_asked {
            return;
        }
        let (Some(selected), Some(records)) = (self.selected.clone(), self.records.clone()) else {
            return;
        };
        self.text_asked = true;
        let ask = self.text_ask;
        let build = self.client_build;
        let translating = self.translating.clone();
        self.run(move |sender| {
            let text = content::text(&selected, &records, build, translating.translation());
            let _ = sender.send(Message::Text(ask, text));
        });
    }

    /// Reads the selected record's picture for the 2D tab, where it is not asked yet, and
    /// decodes the level its view shows.
    pub fn want_picture(&mut self) {
        if self.picture_asked {
            return;
        }
        let (Some(selected), Some(records)) = (self.selected.clone(), self.records.clone()) else {
            return;
        };
        self.picture_asked = true;
        let selection = self.selection;
        let level = self.view.level;
        self.run(move |sender| {
            let picture = picture::of(&selected, &records).map(|read| read.map(Arc::new));
            let images = match &picture {
                Some(Ok(picture)) => Some(picture.images(level).map(Arc::new)),
                Some(Err(_)) | None => None,
            };
            let _ = sender.send(Message::Picture(selection, picture));
            if let Some(images) = images {
                let _ = sender.send(Message::Level(selection, level, images));
            }
        });
    }

    /// Builds the selected record's mesh for the 3D tab on a worker, where it is not asked
    /// yet.
    pub fn want_mesh(&mut self) {
        if !matches!(self.mesh, Asked::No) {
            return;
        }
        let (Some(selected), Some(records)) = (self.selected.clone(), self.records.clone()) else {
            return;
        };
        self.mesh = Asked::Building;
        let selection = self.selection;
        self.run(move |sender| {
            let mesh = model3d::of(&selected, &records).map(|built| built.map(Arc::new));
            let _ = sender.send(Message::Mesh(selection, mesh));
        });
    }

    /// Decodes the selected record's sounds for the sound tab on a worker, where they are
    /// not asked yet.
    pub fn want_sounds(&mut self) {
        if !matches!(self.sounds, Asked::No) {
            return;
        }
        let (Some(selected), Some(records)) = (self.selected.clone(), self.records.clone()) else {
            return;
        };
        self.sounds = Asked::Building;
        let selection = self.selection;
        self.run(move |sender| {
            let sounds = sound::of(&selected, &records).map(|read| read.map(Arc::new));
            let _ = sender.send(Message::Sounds(selection, sounds));
        });
    }

    /// Shows level `level` of the picture, decoded on a worker.
    pub fn show_level(&mut self, level: u32) {
        let Some(Some(Ok(picture))) = self.picture.clone() else {
            return;
        };
        if level >= picture.levels() || (level == self.view.level && self.images.is_some()) {
            return;
        }
        self.view.level = level;
        self.images = None;
        let selection = self.selection;
        self.run(move |sender| {
            let images = picture.images(level).map(Arc::new);
            let _ = sender.send(Message::Level(selection, level, images));
        });
    }

    /// Reads the references of the dependency at `path` (child places from the root) on a
    /// worker. The root's come from the selected record's bytes; any other's from one read
    /// of its file.
    pub fn expand(&mut self, path: &[usize]) {
        let (Some(records), Some(root)) = (self.records.clone(), self.dependencies.as_ref()) else {
            return;
        };
        let Some(dependency) = at_path_ref(root, path) else {
            return;
        };
        if dependency.children.is_some() {
            return;
        }
        let key = dependency.node.key.clone();
        let selection = self.selection;
        let path = path.to_vec();
        let bytes = if path.is_empty() {
            self.selected
                .as_ref()
                .and_then(|selected| selected.bytes.clone().ok())
        } else {
            None
        };
        self.run(move |sender| {
            let children = match bytes {
                Some(bytes) => root_references(&records, &key, &bytes),
                None => content::references(&records, &key),
            };
            let _ = sender.send(Message::Children(selection, path, children));
        });
    }
}

/// The references of the root `key`, from its bytes already read, each looked up.
fn root_references(
    records: &Records,
    key: &ddon_client::deps::ResourceKey,
    bytes: &[u8],
) -> Result<Vec<Dependency>, String> {
    let (Some(type_id), ddon_client::deps::ResourceKey::Path { path, .. }) = (key.type_id(), key)
    else {
        return Ok(Vec::new());
    };
    let named = Named {
        type_id,
        path,
        bytes,
    };
    let reading = Reading {
        layout: Layout::Pc,
        effect: None,
        objects: None,
    };
    let references = deps::references(&named, &reading).map_err(|error| error.to_string())?;
    Ok(content::located(records, references))
}

fn at_path<'a>(root: &'a mut Dependency, path: &[usize]) -> Option<&'a mut Dependency> {
    let mut at = root;
    for &child in path {
        at = at.children.as_mut()?.as_mut().ok()?.get_mut(child)?;
    }
    Some(at)
}

fn at_path_ref<'a>(root: &'a Dependency, path: &[usize]) -> Option<&'a Dependency> {
    let mut at = root;
    for &child in path {
        at = at.children.as_ref()?.as_ref().ok()?.get(child)?;
    }
    Some(at)
}

/// Sends a client to open into the window, from any thread.
#[derive(Clone)]
pub struct Opener {
    sender: Sender<Message>,
    repaint: Repaint,
}

impl Opener {
    /// Opens `client` in the window.
    pub fn open(&self, client: Client) {
        let _ = self.sender.send(Message::Open(Box::new(client)));
        (self.repaint)();
    }

    /// Names the Text tab's messages with `translating`.
    pub fn translate(&self, translating: Translating) {
        let _ = self.sender.send(Message::Translation(translating));
        (self.repaint)();
    }
}
