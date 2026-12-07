//! The window drawn: the menu, the docked tree and content tabs, the status bar and the
//! command palette. Every input widget carries an accessible name.

use crate::client::BuildShown;
use crate::content::{self, Dependency};
use crate::objects_view;
use crate::palette::{self, Command, Match, Scope};
use crate::pick;
use crate::state::{Opening, Repaint, Spawn, State, Translating};
use crate::tabs::{self, Family};
use crate::tree::Row;
use crate::view2d::{self, Upload};
use crate::view3d::{self, Drawing};
use crate::viewsound;
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, ScrollArea, TextEdit, Ui};
use egui_dock::{DockArea, DockState, NodeIndex, TabViewer};

/// A pane of the dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    /// The resource tree and its filters.
    Tree,
    /// The game objects by their names, and the files of the one chosen.
    Objects,
    /// The selected record as text.
    Text,
    /// Its image: a texture's levels and layers, a font's pages.
    Picture,
    /// Its mesh: a model's or a collision's, seen through an orbit camera.
    Model,
    /// Its sounds: a wave's, a stream's or a bank's waves, played.
    Sound,
    /// Its class's fields.
    Fields,
    /// Its bytes.
    Hex,
    /// The resources it names.
    Dependencies,
}

impl Pane {
    const fn title(self) -> &'static str {
        match self {
            Self::Tree => "Tree",
            Self::Objects => "Objects",
            Self::Text => "Text",
            Self::Picture => "2D",
            Self::Model => "3D",
            Self::Sound => "Sound",
            Self::Fields => "Fields",
            Self::Hex => "Hex",
            Self::Dependencies => "Dependencies",
        }
    }
}

/// What the window asks of the composition root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Pick a client folder and open it.
    OpenFolder,
    /// Pick one archive and open it.
    OpenArchive,
    /// Pick a translation's CSV and name the Text tab's messages with it.
    OpenTranslation,
}

/// The palette's state while it is shown.
struct PaletteShown {
    scope: Scope,
    query: String,
}

/// The window.
pub struct Explorer {
    dock: DockState<Pane>,
    /// What the window holds.
    pub state: State,
    palette: Option<PaletteShown>,
    request: Option<Request>,
    upload: Upload,
    drawing: Drawing,
    /// The family the content tabs are arranged for: the selected file's, `None` with none
    /// selected (every content tab, as the dock starts).
    tabs_for: Option<Family>,
    /// The stage the 3D tab shows, by its number, as of the last frame.
    stage_drawn: Option<u32>,
}

impl Explorer {
    /// The window, its jobs run by `spawn`, their results asking `repaint` for a frame.
    ///
    /// # Errors
    ///
    /// The archives' cipher does not key.
    pub fn new(spawn: Spawn, repaint: Repaint) -> Result<Self, String> {
        let mut dock = DockState::new(vec![
            Pane::Text,
            Pane::Picture,
            Pane::Model,
            Pane::Sound,
            Pane::Fields,
            Pane::Hex,
            Pane::Dependencies,
        ]);
        let surface = dock.main_surface_mut();
        surface.split_left(NodeIndex::root(), 0.35, vec![Pane::Tree, Pane::Objects]);
        Ok(Self {
            dock,
            state: State::new(spawn, repaint)?,
            palette: None,
            request: None,
            upload: Upload::default(),
            drawing: Drawing::default(),
            tabs_for: None,
            stage_drawn: None,
        })
    }

    /// Draws the 3D tab with the window's graphics device, where it has one.
    pub fn attach_device(&mut self, render_state: Option<&eframe::egui_wgpu::RenderState>) {
        if let Some(render_state) = render_state {
            self.drawing = view3d::attach(render_state);
        }
    }

    /// Whether the 3D tab draws, on which adapter, or why not.
    pub const fn drawing(&self) -> &Drawing {
        &self.drawing
    }

    /// How many images the 2D tab uploaded: one a picture shown, and one more each time its
    /// level, layer, channels or filtering change.
    pub const fn uploads(&self) -> usize {
        self.upload.count()
    }

    /// What the window asks of the composition root since the last call.
    pub const fn take_request(&mut self) -> Option<Request> {
        self.request.take()
    }

    /// Draws one frame into `ui`.
    pub fn ui(&mut self, ui: &mut Ui) {
        self.state.receive();
        self.shortcuts(ui);
        egui::Panel::top("menu").show(ui, |ui| self.menu(ui));
        egui::Panel::bottom("status").show(ui, |ui| status(&mut self.state, ui));
        self.palette_window(ui);
        let family = if self.state.game.stage_shown().is_some() {
            Some(Family::Mesh)
        } else {
            self.state
                .selected
                .as_ref()
                .map(|selected| Family::of(selected.entry.class))
        };
        if self.tabs_for != family {
            tabs::arrange(&mut self.dock, family);
            self.tabs_for = family;
        }
        let stage = self.state.game.stage_shown().map(|stage| stage.plan.number);
        if stage.is_some() && stage != self.stage_drawn {
            // A stage newly shown brings the 3D tab forward.
            if let Some(found) = self.dock.find_tab(&Pane::Model) {
                let _ = self.dock.set_active_tab(found);
            }
        }
        self.stage_drawn = stage;
        let mut viewer = Viewer {
            state: &mut self.state,
            upload: &mut self.upload,
            drawing: &self.drawing,
        };
        DockArea::new(&mut self.dock)
            .show_close_buttons(false)
            .show_add_buttons(false)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_inside(ui, &mut viewer);
    }

    fn shortcuts(&mut self, ui: &Ui) {
        let everything = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::P);
        let paths = KeyboardShortcut::new(Modifiers::COMMAND, Key::P);
        let (all, only) = ui.input_mut(|input| {
            (
                input.consume_shortcut(&everything),
                input.consume_shortcut(&paths),
            )
        });
        if all {
            self.show_palette(Scope::Everything);
        } else if only {
            self.show_palette(Scope::Paths);
        }
    }

    fn show_palette(&mut self, scope: Scope) {
        self.palette = Some(PaletteShown {
            scope,
            query: String::new(),
        });
    }

    fn menu(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui.button("Open client folder").clicked() {
                self.request = Some(Request::OpenFolder);
            }
            if ui.button("Open archive").clicked() {
                self.request = Some(Request::OpenArchive);
            }
            if ui.button("Open translation").clicked() {
                self.request = Some(Request::OpenTranslation);
            }
            if ui.button("Command palette").clicked() {
                self.show_palette(Scope::Everything);
            }
            match &self.state.opening {
                Opening::Nothing => ui.label("No client open"),
                Opening::Indexing(name) => ui.label(format!("Indexing {name}")),
                Opening::Open(name) => ui.label(name.as_str()),
                Opening::Failed(why) => ui.label(format!("Not opened: {why}")),
            };
        });
    }

    fn palette_window(&mut self, ui: &Ui) {
        let Some(shown) = &mut self.palette else {
            return;
        };
        let mut chosen = None;
        let mut close = false;
        egui::Window::new("Command palette")
            .collapsible(false)
            .show(ui.ctx(), |ui| {
                let edit = ui.add(
                    TextEdit::singleline(&mut shown.query).hint_text("Type a command or a path"),
                );
                edit.clone().accessible_name("Palette query");
                edit.request_focus();
                if ui.input(|input| input.key_pressed(Key::Escape)) {
                    close = true;
                }
                let tree = &self.state.tree;
                let names = tree
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(at, entry)| (at, entry.path.as_str()));
                let found = palette::matches(&shown.query, shown.scope, names, 20);
                let first = found.first().cloned();
                for item in found {
                    let label = match &item {
                        Match::Command(command) => command.name().to_owned(),
                        Match::Path(at) => tree
                            .entries
                            .get(*at)
                            .map_or_else(String::new, crate::tree::Entry::slashed),
                    };
                    if ui.button(label).clicked() {
                        chosen = Some(item);
                    }
                }
                if ui.input(|input| input.key_pressed(Key::Enter)) {
                    chosen = chosen.clone().or(first);
                }
            });
        if let Some(item) = chosen {
            self.palette = None;
            self.run(&item);
        } else if close {
            self.palette = None;
        }
    }

    fn run(&mut self, item: &Match) {
        match item {
            Match::Path(at) => {
                self.state.reveal(*at);
                self.state.select(*at);
            }
            Match::Command(command) => self.command(*command),
        }
    }

    fn command(&mut self, command: Command) {
        let pane = match command {
            Command::OpenFolder => {
                self.request = Some(Request::OpenFolder);
                return;
            }
            Command::OpenArchive => {
                self.request = Some(Request::OpenArchive);
                return;
            }
            Command::Rescan => {
                self.state.rescan();
                return;
            }
            Command::ClearFilters => {
                self.state.filter = crate::tree::Filter::default();
                self.state.lay_out();
                return;
            }
            Command::ShowText => Pane::Text,
            Command::ShowFields => Pane::Fields,
            Command::ShowHex => Pane::Hex,
            Command::ShowDependencies => Pane::Dependencies,
        };
        if let Some(found) = self.dock.find_tab(&pane) {
            let _ = self.dock.set_active_tab(found);
        }
    }
}

/// The status bar: the build, the counts and the cache.
fn status(state: &mut State, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(state.build.to_string());
        if let BuildShown::Absent(name) = &mut state.build {
            ui.label("Build name");
            ui.add(TextEdit::singleline(name).desired_width(120.0))
                .accessible_name("Build name");
        }
        if let Some(records) = &state.records {
            ui.separator();
            ui.label(format!(
                "{} records in {} archives",
                records.index.records(),
                records.index.archives().len()
            ));
        }
        if let Some(cache) = &state.cache {
            ui.separator();
            ui.label(cache.to_string());
        }
        if state.rescanning {
            ui.separator();
            ui.label("rescanning");
        }
        if !matches!(state.translating, Translating::None) {
            ui.separator();
            ui.label(state.translating.to_string());
        }
    });
}

/// Draws the panes over the state.
struct Viewer<'a> {
    state: &'a mut State,
    upload: &'a mut Upload,
    drawing: &'a Drawing,
}

impl TabViewer for Viewer<'_> {
    type Tab = Pane;

    fn title(&mut self, tab: &mut Pane) -> egui::WidgetText {
        tab.title().into()
    }

    fn id(&mut self, tab: &mut Pane) -> egui::Id {
        egui::Id::unique(tab.title())
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut Pane) {
        match tab {
            Pane::Tree => tree(self.state, ui),
            Pane::Objects => objects_view::tab(self.state, ui),
            Pane::Text => text(self.state, ui),
            Pane::Picture => view2d::tab(self.state, self.upload, ui),
            Pane::Model => view3d::tab(self.state, self.drawing, ui),
            Pane::Sound => viewsound::tab(self.state, ui),
            Pane::Fields => fields(self.state, ui),
            Pane::Hex => hex(self.state, ui),
            Pane::Dependencies => dependencies(self.state, ui),
        }
    }
}

fn tree(state: &mut State, ui: &mut Ui) {
    if let Opening::Indexing(name) = &state.opening {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(format!("Indexing {name}"));
        });
        return;
    }
    let mut changed = filters(state, ui);
    if let Some(why) = &state.filter_error {
        ui.label(format!("Glob refused: {why}"));
    }
    if !state.tree.skipped.is_empty() {
        let skipped: Vec<String> = state
            .tree
            .skipped
            .iter()
            .map(|(extension, count)| format!("{extension} {count}"))
            .collect();
        ui.label(format!("Not shown, no class: {}", skipped.join(", ")));
    }
    ui.label(format!(
        "{} of {} records",
        state.matching.len(),
        state.tree.entries.len()
    ));
    let height = ui.text_style_height(&egui::TextStyle::Body);
    let mut toggled = None;
    let mut chosen = None;
    let selected = state
        .selected
        .as_ref()
        .map(|selected| selected.entry.held.clone());
    ScrollArea::vertical().auto_shrink(false).show_rows(
        ui,
        height,
        state.rows.len(),
        |ui, range| {
            for row in &state.rows[range] {
                match row {
                    Row::Folder { path, depth, open } => {
                        let name = path.rsplit('\\').next().unwrap_or(path);
                        let mark = if *open { "v" } else { ">" };
                        let label = format!("{}{mark} {name}", "  ".repeat(*depth));
                        if ui.selectable_label(false, label).clicked() {
                            toggled = Some(path.clone());
                        }
                    }
                    Row::Entry { entry, depth } => {
                        let Some(found) = state.tree.entries.get(*entry) else {
                            continue;
                        };
                        let label = format!("{}{}", "  ".repeat(*depth), found.name());
                        let is_selected = selected.as_ref() == Some(&found.held);
                        if ui.selectable_label(is_selected, label).clicked() {
                            chosen = Some(*entry);
                        }
                    }
                }
            }
        },
    );
    if let Some(path) = toggled {
        state.toggle(&path);
        changed = false;
    }
    if changed {
        state.lay_out();
    }
    if let Some(entry) = chosen {
        state.select(entry);
    }
}

/// The four filters; whether one changed.
fn filters(state: &mut State, ui: &mut Ui) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let shown = state.filter.class.as_deref().unwrap_or("any");
        if let Some(at) = pick::combo(ui, "Class", shown, &state.class_choices) {
            let class = state.class_choices.label(at).filter(|_| at > 0);
            state.filter.class = class.map(str::to_owned);
            changed = true;
        }
        let shown = state.filter.archive.as_deref().unwrap_or("any");
        if let Some(at) = pick::combo(ui, "Archive", shown, &state.archive_choices) {
            let archive = state.archive_choices.label(at).filter(|_| at > 0);
            state.filter.archive = archive.map(str::to_owned);
            changed = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label("Glob");
        changed |= ui
            .add(TextEdit::singleline(&mut state.filter.glob).desired_width(140.0))
            .accessible_name("Glob")
            .changed();
        ui.label("Search");
        changed |= ui
            .add(TextEdit::singleline(&mut state.filter.text).desired_width(140.0))
            .accessible_name("Search")
            .changed();
    });
    changed
}

fn nothing_selected(ui: &mut Ui) {
    ui.label("No record selected");
}

fn text(state: &mut State, ui: &mut Ui) {
    if state.selected.is_none() {
        nothing_selected(ui);
        return;
    }
    state.want_text();
    match &state.text {
        None => {
            ui.spinner();
        }
        Some(Ok(text)) => {
            if ui.button("Copy text").clicked() {
                ui.ctx().copy_text(text.clone());
            }
            ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                ui.monospace(text.as_str());
            });
        }
        Some(Err(why)) => {
            ui.label(format!("Refused: {why}"));
        }
    }
}

fn fields(state: &State, ui: &mut Ui) {
    let Some(selected) = &state.selected else {
        nothing_selected(ui);
        return;
    };
    let rows = content::fields(selected);
    ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        egui::Grid::new("fields").striped(true).show(ui, |ui| {
            for heading in ["record", "field", "kind", "offset", "width"] {
                ui.strong(heading);
            }
            ui.end_row();
            for row in rows {
                ui.label(row.record);
                ui.label(row.name);
                ui.label(row.kind);
                ui.label(row.offset.map_or_else(String::new, |at| at.to_string()));
                ui.label(
                    row.width
                        .map_or_else(String::new, |width| width.to_string()),
                );
                ui.end_row();
            }
        });
    });
}

fn hex(state: &mut State, ui: &mut Ui) {
    let Some(selected) = &state.selected else {
        nothing_selected(ui);
        return;
    };
    let bytes = match &selected.bytes {
        Ok(bytes) => bytes.clone(),
        Err(why) => {
            ui.label(format!("Not read: {why}"));
            return;
        }
    };
    let pages = content::pages(bytes.len()).max(1);
    ui.label(format!(
        "{} stored bytes, {} decoded bytes in {}",
        selected.stored(),
        bytes.len(),
        selected.archive
    ));
    ui.horizontal(|ui| {
        if ui.button("Previous page").clicked() {
            state.hex_page = state.hex_page.saturating_sub(1);
        }
        ui.label(format!("page {} of {pages}", state.hex_page + 1));
        if ui.button("Next page").clicked() && state.hex_page + 1 < pages {
            state.hex_page += 1;
        }
    });
    ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        ui.monospace(content::hex_page(&bytes, state.hex_page));
    });
}

fn dependencies(state: &mut State, ui: &mut Ui) {
    let Some(root) = &state.dependencies else {
        nothing_selected(ui);
        return;
    };
    let mut expand = None;
    ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        dependency(root, &mut Vec::new(), &mut expand, ui);
    });
    if let Some(path) = expand {
        state.expand(&path);
    }
}

fn dependency(
    node: &Dependency,
    path: &mut Vec<usize>,
    expand: &mut Option<Vec<usize>>,
    ui: &mut Ui,
) {
    let line = format!(
        "{} {} [{:?}] {}",
        node.edge(),
        node.node.key,
        node.status(),
        node.completeness()
    );
    match &node.children {
        None => {
            if ui.button(format!("+ {line}")).clicked() {
                *expand = Some(path.clone());
            }
        }
        Some(Err(why)) => {
            ui.label(format!("{line}: {why}"));
        }
        Some(Ok(children)) => {
            ui.label(line);
            ui.indent(path.clone(), |ui| {
                for (at, child) in children.iter().enumerate() {
                    path.push(at);
                    dependency(child, path, expand, ui);
                    path.pop();
                }
            });
        }
    }
}
