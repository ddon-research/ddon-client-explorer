//! The window drawn: the menu bar, toolbar, docked tree and content tabs, status bar, command
//! palette and shortcuts help. Every input widget carries an accessible name.

use crate::changes_view;
use crate::edit::{BuiltArchivesBundle, EditKey, ModFolderBundle, ReplaceArchivePlan};
use crate::export_io::{ExportPayload, ImportRequest};
use crate::objects_view;
use crate::pick;
use crate::state::{Opening, Repaint, Spawn, State, Translating};
use crate::tabs::{self, Family};
use crate::tree::Row;
use crate::ux::{
    self, Debounce, ErrorBanner, Look3dSettings, Settings, Severity, ShortcutsHelp, ThemeMode,
    View2dSettings, WgpuBackend, WindowGeometry, views,
};
use crate::view2d::{self, Upload};
use crate::view3d::{self, Drawing};
use crate::viewsound;
use eframe::egui::{self, Key, ScrollArea, TextEdit, Ui};
use egui_dock::{DockArea, DockState, TabViewer};
use launcher::PaletteShown;
pub(crate) use launcher::export_bar_3d;
use serde::{Deserialize, Serialize};
use std::time::Duration;

mod launcher;

/// Default search debounce in seconds when no custom delay is configured.
const DEFAULT_DEBOUNCE_SECS: f64 = 0.01;

/// UI scale presets offered in the View menu.
const SCALE_PRESETS: [(f32, &str); 4] =
    [(0.75, "75%"), (1.0, "100%"), (1.25, "125%"), (1.5, "150%")];

/// A pane of the dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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
    /// Staged in-memory edits, diffs, validation findings, and save/build actions.
    Changes,
}

impl Pane {
    /// The pane's title on its tab.
    pub const fn title(self) -> &'static str {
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
            Self::Changes => "Changes",
        }
    }
}

/// What the window asks of the composition root.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Pick a client folder and open it.
    OpenFolder,
    /// Pick one archive and open it.
    OpenArchive,
    /// Pick a translation's CSV and name the Text tab's messages with it.
    OpenTranslation,
    /// Open a known path (for example from Recent clients).
    OpenPath(String),
    /// Pick a separate output folder and write `mod.json` plus edited documents.
    SaveMod(ModFolderBundle),
    /// Pick a separate output folder and write atomically verified modded `.arc` files.
    BuildModdedArchives(BuiltArchivesBundle),
    /// Overwrite one client archive on disk after explicit confirmation modal approval.
    ReplaceInArchive(ReplaceArchivePlan),
    /// Pick an edited document or raw file to stage in memory for `key`.
    ImportEditFile {
        /// Target entry key.
        key: EditKey,
        /// Entry class name.
        class: &'static str,
    },
    /// Save an exported single file, multi-file folder bundle, or offscreen 3D screenshot.
    Export(ExportPayload),
    /// Pick external media or interchange files to convert and stage into the edit buffer.
    Import(ImportRequest),
}

/// The window.
pub struct Explorer {
    dock: DockState<Pane>,
    /// What the window holds.
    pub state: State,
    /// Persisted window preferences and recent clients.
    pub settings: Settings,
    palette: Option<PaletteShown>,
    request: Option<Request>,
    upload: Upload,
    drawing: Drawing,
    /// The family the content tabs are arranged for: the selected file's, `None` with none
    /// selected (every content tab, as the dock starts).
    tabs_for: Option<Family>,
    /// The stage the 3D tab shows, by its number, as of the last frame.
    stage_drawn: Option<u32>,
    /// Whether the Tree's Search field takes the cursor in the next frame.
    find_path: bool,
    /// Whether the keyboard shortcuts cheat sheet window is open.
    pub show_shortcuts_help: bool,
    search_debounce: Debounce,
    theme_applied: Option<ThemeMode>,
    scale_applied: Option<f32>,
    last_opened_name: Option<String>,
}

impl Explorer {
    /// The window, its jobs run by `spawn`, their results asking `repaint` for a frame.
    ///
    /// # Errors
    ///
    /// The archives' cipher does not key.
    pub fn new(spawn: Spawn, repaint: Repaint) -> Result<Self, String> {
        Self::with_settings(spawn, repaint, Settings::default())
    }

    /// The window initialized from persisted `settings`.
    ///
    /// # Errors
    ///
    /// The archives' cipher does not key.
    pub fn with_settings(
        spawn: Spawn,
        repaint: Repaint,
        mut settings: Settings,
    ) -> Result<Self, String> {
        settings.clamp();
        let dock = settings
            .dock
            .as_ref()
            .map_or_else(tabs::default_dock, ux::restore_dock);
        let mut state = State::new(spawn, repaint)?;
        state.open_folders.clone_from(&settings.open_folders);
        settings.view_2d.apply_to(&mut state.view);
        state.look = settings.look_3d.to_look();
        Ok(Self {
            dock,
            state,
            settings,
            palette: None,
            request: None,
            upload: Upload::default(),
            drawing: Drawing::default(),
            tabs_for: None,
            stage_drawn: None,
            find_path: false,
            show_shortcuts_help: false,
            search_debounce: Debounce::new(DEFAULT_DEBOUNCE_SECS),
            theme_applied: None,
            scale_applied: None,
            last_opened_name: None,
        })
    }

    /// Sets the tree search debounce delay in seconds.
    pub const fn set_search_debounce(&mut self, delay_secs: f64) {
        self.search_debounce.set_delay(delay_secs);
    }

    /// Captures the live window, dock and viewer state into a serializable [`Settings`].
    pub fn snapshot_settings(&self, window: Option<WindowGeometry>) -> Settings {
        let mut out = self.settings.clone();
        if let Some(geometry) = window {
            out.window = geometry;
        }
        out.dock = ux::capture_dock(&self.dock);
        out.open_folders.clone_from(&self.state.open_folders);
        out.view_2d = View2dSettings::from_view(&self.state.view);
        out.look_3d = Look3dSettings::from_look(self.state.look);
        if let Translating::Loaded { name, .. } = &self.state.translating {
            out.last_translation = Some(name.clone());
        }
        out.clamp();
        out
    }

    /// Restores the default dock split and tab arrangement.
    pub fn reset_layout(&mut self) {
        self.dock = tabs::default_dock();
        self.tabs_for = None;
    }

    /// Shared access to the dock layout.
    pub const fn dock(&self) -> &DockState<Pane> {
        &self.dock
    }

    /// Mutable access to the dock layout.
    pub const fn dock_mut(&mut self) -> &mut DockState<Pane> {
        &mut self.dock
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
    pub fn take_request(&mut self) -> Option<Request> {
        self.request.take()
    }

    /// Draws one frame into `ui`.
    pub fn ui(&mut self, ui: &mut Ui) {
        self.apply_appearance(ui.ctx());
        self.state.receive();
        self.note_opened_client();
        self.poll_search_debounce(ui);
        self.shortcuts(ui);
        self.edit_shortcuts(ui);
        egui::Panel::top("menu").show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("status")
            .show(ui, |ui| views::status(&mut self.state, &self.drawing, ui));
        self.palette_window(ui);
        changes_view::replace_modal(&mut self.state, &mut self.request, ui);
        ShortcutsHelp::show(ui.ctx(), &mut self.show_shortcuts_help);
        self.sync_tabs();
        let tree_keys = self.palette.is_none()
            && !self.show_shortcuts_help
            && self.state.edits.pending_replace.is_none();
        let mut viewer = Viewer {
            state: &mut self.state,
            request: &mut self.request,
            upload: &mut self.upload,
            drawing: &self.drawing,
            find_path: &mut self.find_path,
            search_debounce: &mut self.search_debounce,
            tree_keys,
        };
        DockArea::new(&mut self.dock)
            .show_close_buttons(false)
            .show_add_buttons(false)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_inside(ui, &mut viewer);
    }

    fn apply_appearance(&mut self, ctx: &egui::Context) {
        if self.theme_applied != Some(self.settings.theme) {
            if self.theme_applied.is_some() || self.settings.theme != ThemeMode::System {
                ctx.set_theme(self.settings.theme.preference());
            }
            self.theme_applied = Some(self.settings.theme);
        }
        if self.scale_applied != Some(self.settings.ui_scale) {
            if (ctx.zoom_factor() - self.settings.ui_scale).abs() > f32::EPSILON {
                ctx.set_zoom_factor(self.settings.ui_scale);
            }
            self.scale_applied = Some(self.settings.ui_scale);
        }
    }

    fn note_opened_client(&mut self) {
        if let Opening::Open(name) = &self.state.opening
            && self.last_opened_name.as_deref() != Some(name.as_str())
        {
            self.settings.remember_client(name);
            self.last_opened_name = Some(name.clone());
        }
    }

    fn poll_search_debounce(&mut self, ui: &Ui) {
        let now = ui.input(|input| input.time);
        if self.search_debounce.poll(now) {
            self.state.lay_out();
            ui.ctx().request_repaint();
        } else if let Some(remaining) = self.search_debounce.remaining(now) {
            if self.search_debounce.delay() <= 0.02 {
                ui.ctx().request_repaint();
            } else {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(remaining));
            }
        }
    }

    fn sync_tabs(&mut self) {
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
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            self.file_menu(ui);
            self.export_menu(ui);
            self.view_menu(ui);
            self.help_menu(ui);
        });
        ui.separator();
        self.toolbar(ui);
        if let Some(why) = self.state.cache_warning.clone()
            && ErrorBanner::show_dismissible(
                ui,
                Severity::Warning,
                &format!("Cache not written: {why}"),
            )
        {
            self.state.cache_warning = None;
        }
    }

    fn file_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("File", |ui| {
            if ui.button("Open client folder...").clicked() {
                self.request = Some(Request::OpenFolder);
                ui.close();
            }
            if ui.button("Open archive...").clicked() {
                self.request = Some(Request::OpenArchive);
                ui.close();
            }
            if ui.button("Open translation...").clicked() {
                self.request = Some(Request::OpenTranslation);
                ui.close();
            }
            ui.separator();
            ui.menu_button("Recent clients", |ui| {
                if self.settings.recent_clients.is_empty() {
                    ui.label("No recent clients");
                } else {
                    let recent = self.settings.recent_clients.clone();
                    for path in recent {
                        if ui.button(&path).clicked() {
                            self.request = Some(Request::OpenPath(path));
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button("Clear recent clients").clicked() {
                        self.settings.recent_clients.clear();
                        ui.close();
                    }
                }
            });
            ui.separator();
            if ui.button("Rescan client folder").clicked() {
                self.state.rescan();
                ui.close();
            }
            ui.separator();
            let has_dirty = self.state.edits.stack.dirty_count() > 0;
            if ui
                .add_enabled(has_dirty, egui::Button::new("Save Mod..."))
                .clicked()
            {
                match self.state.prepare_save_mod() {
                    Ok(bundle) => self.request = Some(Request::SaveMod(bundle)),
                    Err(errors) => {
                        self.state.edits.last_io_notice = Some(crate::edit::IoNotice {
                            is_error: true,
                            message: errors.join("; "),
                        });
                    }
                }
                ui.close();
            }
            if ui
                .add_enabled(
                    !self.state.edits.dirty_archives().is_empty(),
                    egui::Button::new("Build Modded Archives..."),
                )
                .clicked()
            {
                match self.state.build_modded_archives() {
                    Ok(bundle) => self.request = Some(Request::BuildModdedArchives(bundle)),
                    Err(errors) => {
                        self.state.edits.last_io_notice = Some(crate::edit::IoNotice {
                            is_error: true,
                            message: errors.join("; "),
                        });
                    }
                }
                ui.close();
            }
        });
    }

    fn edit_shortcuts(&mut self, ui: &Ui) {
        if self.palette.is_some() || ui.ctx().text_edit_focused() {
            return;
        }
        let undo = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, Key::Z);
        let redo_y = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, Key::Y);
        let redo_z =
            egui::KeyboardShortcut::new(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, Key::Z);
        if ui.input_mut(|i| i.consume_shortcut(&redo_z) || i.consume_shortcut(&redo_y)) {
            self.state.redo_edit();
        } else if ui.input_mut(|i| i.consume_shortcut(&undo)) {
            self.state.undo_edit();
        }
    }

    fn view_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("View", |ui| {
            ui.label("Theme");
            for mode in ThemeMode::ALL {
                if ui
                    .selectable_label(self.settings.theme == mode, mode.label())
                    .clicked()
                {
                    self.settings.theme = mode;
                    ui.close();
                }
            }
            ui.separator();
            ui.label("UI scale");
            ui.horizontal(|ui| {
                for (scale, label) in SCALE_PRESETS {
                    let active = (self.settings.ui_scale - scale).abs() < 0.01;
                    if ui.selectable_label(active, label).clicked() {
                        self.settings.ui_scale = scale;
                        ui.close();
                    }
                }
            });
            ui.separator();
            ui.label("Graphics backend (next launch)");
            for backend in WgpuBackend::ALL {
                if ui
                    .selectable_label(self.settings.wgpu_backend == backend, backend.label())
                    .clicked()
                {
                    self.settings.wgpu_backend = backend;
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Reset layout").clicked() {
                self.reset_layout();
                ui.close();
            }
        });
    }

    fn help_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Help", |ui| {
            if ui.button("Keyboard shortcuts").clicked() {
                self.show_shortcuts_help = true;
                ui.close();
            }
        });
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.state.history.can_back(), egui::Button::new("Back"))
                .on_hover_text("Previous selection (Alt+Left)")
                .clicked()
            {
                self.state.select_back();
            }
            if ui
                .add_enabled(
                    self.state.history.can_forward(),
                    egui::Button::new("Forward"),
                )
                .on_hover_text("Next selection (Alt+Right)")
                .clicked()
            {
                self.state.select_forward();
            }
            ui.separator();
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
                self.show_palette();
            }
            match &self.state.opening {
                Opening::Nothing => {
                    ui.label("No client open");
                }
                Opening::Indexing(name) => {
                    ui.spinner();
                    ui.label(format!("Indexing {name}"));
                }
                Opening::Open(name) => {
                    ui.label(name.as_str());
                }
                Opening::Failed(why) => {
                    ErrorBanner::show(ui, Severity::Error, &format!("Not opened: {why}"));
                }
            }
        });
    }
}

/// Draws the panes over the state.
struct Viewer<'a> {
    state: &'a mut State,
    request: &'a mut Option<Request>,
    upload: &'a mut Upload,
    drawing: &'a Drawing,
    find_path: &'a mut bool,
    search_debounce: &'a mut Debounce,
    tree_keys: bool,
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
            Pane::Tree => tree_pane(
                self.state,
                self.request,
                self.find_path,
                self.search_debounce,
                self.tree_keys,
                ui,
            ),
            Pane::Objects => objects_view::tab(self.state, self.request, ui),
            Pane::Text => changes_view::text_tab(self.state, self.request, ui),
            Pane::Picture => view2d::tab(self.state, self.upload, self.request, ui),
            Pane::Model => view3d::tab(self.state, self.drawing, self.request, ui),
            Pane::Sound => viewsound::tab(self.state, self.request, ui),
            Pane::Fields => views::fields(self.state, ui),
            Pane::Hex => views::hex(self.state, ui),
            Pane::Dependencies => views::dependencies(self.state, ui),
            Pane::Changes => changes_view::changes_tab(self.state, self.request, ui),
        }
    }
}

fn tree_pane(
    state: &mut State,
    request: &mut Option<Request>,
    find_path: &mut bool,
    search_debounce: &mut Debounce,
    tree_keys: bool,
    ui: &mut Ui,
) {
    if let Opening::Indexing(name) = &state.opening {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(format!("Indexing {name}"));
        });
        return;
    }
    let mut changed = filters(state, find_path, search_debounce, ui);
    if let Some(why) = &state.filter_error {
        ErrorBanner::show(ui, Severity::Error, &format!("Glob refused: {why}"));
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
    let outcome = if tree_keys && !ui.ctx().text_edit_focused() {
        views::handle_tree_keys(state, ui)
    } else {
        views::TreeKeyOutcome {
            moved: false,
            toggled: None,
            chosen: None,
        }
    };
    let mut toggled = outcome.toggled;
    let mut chosen = outcome.chosen;
    let mut context_act = None;
    let clicked_row = tree_rows(
        state,
        outcome.moved,
        &mut toggled,
        &mut chosen,
        &mut context_act,
        ui,
    );
    if let Some(row_index) = clicked_row {
        state.view_state.tree_cursor = Some(row_index);
    }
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
    launcher::apply_tree_context(state, request, context_act);
}

fn tree_rows(
    state: &State,
    cursor_moved: bool,
    toggled: &mut Option<String>,
    chosen: &mut Option<usize>,
    context_act: &mut Option<(usize, crate::palette::Action)>,
    ui: &mut Ui,
) -> Option<usize> {
    let height = ui.text_style_height(&egui::TextStyle::Body);
    let selected = state
        .selected
        .as_ref()
        .map(|selected| selected.entry.held.clone());
    let cursor = state.view_state.tree_cursor;
    let mut clicked_row = None;
    ScrollArea::vertical().auto_shrink(false).show_rows(
        ui,
        height,
        state.rows.len(),
        |ui, range| {
            for row_index in range {
                let Some(row) = state.rows.get(row_index) else {
                    continue;
                };
                let is_cursor = cursor == Some(row_index);
                match row {
                    Row::Folder { path, depth, open } => {
                        let name = path.rsplit('\\').next().unwrap_or(path);
                        let mark = if *open { "v" } else { ">" };
                        let label = format!("{}{mark} {name}", "  ".repeat(*depth));
                        let response = ui.selectable_label(is_cursor, label);
                        if cursor_moved && is_cursor {
                            response.scroll_to_me(None);
                        }
                        if response.clicked() {
                            clicked_row = Some(row_index);
                            *toggled = Some(path.clone());
                        }
                    }
                    Row::Entry { entry, depth } => {
                        let Some(found) = state.tree.entries.get(*entry) else {
                            continue;
                        };
                        let archive = found.archive.map_or_else(
                            || crate::state::LOOSE.to_owned(),
                            |idx| state.tree.archives.get(idx).cloned().unwrap_or_default(),
                        );
                        let dirty = state.edits.stack.is_dirty(&EditKey::new(
                            archive,
                            found.slashed(),
                            found.type_id,
                        ));
                        let mark = if dirty { "* " } else { "" };
                        let label = format!("{}{mark}{}", "  ".repeat(*depth), found.name());
                        let is_selected = is_cursor || selected.as_ref() == Some(&found.held);
                        let response = ui.selectable_label(is_selected, label);
                        if cursor_moved && is_cursor {
                            response.scroll_to_me(None);
                        }
                        if response.clicked() {
                            clicked_row = Some(row_index);
                            *chosen = Some(*entry);
                        }
                        response.context_menu(|ui| {
                            launcher::entry_context_menu(found.class, *entry, context_act, ui);
                        });
                    }
                }
            }
        },
    );
    clicked_row
}

/// The four filters; whether one changed immediately. Search edits are debounced via
/// `search_debounce`, with an inline clear button and immediate flush on Enter.
fn filters(
    state: &mut State,
    find_path: &mut bool,
    search_debounce: &mut Debounce,
    ui: &mut Ui,
) -> bool {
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
        let search = ui
            .add(TextEdit::singleline(&mut state.filter.text).desired_width(140.0))
            .accessible_name("Search");
        if *find_path {
            search.request_focus();
            *find_path = false;
        }
        if search.changed() {
            if search_debounce.delay() == 0.0 {
                changed = true;
            } else {
                search_debounce.edit(ui.input(|input| input.time));
                ui.ctx().request_repaint();
            }
        }
        if search.has_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
            search_debounce.cancel();
            changed = true;
        }
        if !state.filter.text.is_empty()
            && ui.small_button("×").on_hover_text("Clear search").clicked()
        {
            state.filter.text.clear();
            search_debounce.cancel();
            changed = true;
        }
    });
    changed
}
