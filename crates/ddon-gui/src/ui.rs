//! The window drawn: the menu bar, toolbar, docked tree and content tabs, status bar, command
//! palette and shortcuts help. Every input widget carries an accessible name.

use crate::changes_view;
use crate::edit::{BuiltArchivesBundle, EditKey, ModFolderBundle, ReplaceArchivePlan};
use crate::export_io::{ExportPayload, ImportRequest};
use crate::handlers::{self, HandlerState};
use crate::objects_view;
use crate::pick;
use crate::state::{Opening, Repaint, Spawn, State, Translating};
use crate::tabs;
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
    /// Interactive message, parameter, or XFS spreadsheet view.
    Table,
    /// Dedicated shader, material, or effect inspector.
    Inspector,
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
            Self::Table => "Table",
            Self::Inspector => "Inspector",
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
    /// Specialized format handler state (tables, shader/material/effect inspectors, 3D players).
    pub handlers: HandlerState,
    /// Persisted window preferences and recent clients.
    pub settings: Settings,
    palette: Option<PaletteShown>,
    request: Option<Request>,
    upload: Upload,
    drawing: Drawing,
    /// The class key the content tabs are arranged for (`None` with none selected).
    tabs_for: Option<String>,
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
            handlers: HandlerState::default(),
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
        if let Some(rs) = render_state {
            self.drawing = view3d::attach(rs);
        }
    }

    /// Whether the 3D tab draws, on which adapter, or why not.
    pub const fn drawing(&self) -> &Drawing {
        &self.drawing
    }

    /// How many images the 2D tab uploaded.
    pub const fn uploads(&self) -> usize {
        self.upload.count()
    }

    /// What the window asks of the composition root since the last call.
    pub fn take_request(&mut self) -> Option<Request> {
        self.request.take()
    }

    /// Draws one frame into `ui`.
    pub fn ui(&mut self, ui: &mut Ui) {
        self.state.receive();
        self.apply_appearance(ui.ctx());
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
            handlers: &mut self.handlers,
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
        let class_key: Option<&str> = if self.state.game.stage_shown().is_some() {
            Some("rModel")
        } else {
            self.state.selected.as_ref().map(|s| s.entry.class)
        };
        if self.tabs_for.as_deref() != class_key {
            tabs::arrange_for_class(&mut self.dock, class_key);
            self.tabs_for = class_key.map(str::to_owned);
        }
        let stage = self.state.game.stage_shown().map(|stage| stage.plan.number);
        if stage.is_some()
            && stage != self.stage_drawn
            && let Some(found) = self.dock.find_tab(&Pane::Model)
        {
            let _ = self.dock.set_active_tab(found);
        }
        self.stage_drawn = stage;
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            self.file_menu(ui);
            self.export_menu(ui);
            self.view_menu(ui);
            ui.menu_button("Help", |ui| {
                if ui.button("Keyboard shortcuts").clicked() {
                    self.show_shortcuts_help = true;
                    ui.close();
                }
            });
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
            for (label, req) in [
                ("Open client folder...", Request::OpenFolder),
                ("Open archive...", Request::OpenArchive),
                ("Open translation...", Request::OpenTranslation),
            ] {
                if ui.button(label).clicked() {
                    self.request = Some(req);
                    ui.close();
                }
            }
            ui.separator();
            ui.menu_button("Recent clients", |ui| {
                if self.settings.recent_clients.is_empty() {
                    ui.label("No recent clients");
                    return;
                }
                for path in self.settings.recent_clients.clone() {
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
            });
            ui.separator();
            if ui.button("Rescan client folder").clicked() {
                self.state.rescan();
                ui.close();
            }
            ui.separator();
            let has_dirty = self.state.edits.stack.dirty_count() > 0;
            let save_btn = egui::Button::new("Save Mod...");
            if ui.add_enabled(has_dirty, save_btn).clicked() {
                self.finish_mod_action(self.state.prepare_save_mod().map(Request::SaveMod));
                ui.close();
            }
            let has_archives = !self.state.edits.dirty_archives().is_empty();
            let build_btn = egui::Button::new("Build Modded Archives...");
            if ui.add_enabled(has_archives, build_btn).clicked() {
                let res = self.state.build_modded_archives();
                self.finish_mod_action(res.map(Request::BuildModdedArchives));
                ui.close();
            }
        });
    }

    fn finish_mod_action(&mut self, result: Result<Request, Vec<String>>) {
        match result {
            Ok(req) => self.request = Some(req),
            Err(errors) => {
                self.state.edits.last_io_notice = Some(crate::edit::IoNotice {
                    is_error: true,
                    message: errors.join("; "),
                });
            }
        }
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
            menu_choices(
                ui,
                "Theme",
                &mut self.settings.theme,
                &ThemeMode::ALL,
                ThemeMode::label,
            );
            ui.separator();
            ui.label("UI scale");
            ui.horizontal(|ui| {
                for (scale, label) in SCALE_PRESETS {
                    if ui
                        .selectable_label((self.settings.ui_scale - scale).abs() < 0.01, label)
                        .clicked()
                    {
                        self.settings.ui_scale = scale;
                        ui.close();
                    }
                }
            });
            ui.separator();
            menu_choices(
                ui,
                "Graphics backend (next launch)",
                &mut self.settings.wgpu_backend,
                &WgpuBackend::ALL,
                WgpuBackend::label,
            );
            ui.separator();
            if ui.button("Reset layout").clicked() {
                self.reset_layout();
                ui.close();
            }
        });
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let back = ui.add_enabled(self.state.history.can_back(), egui::Button::new("Back"));
            if back
                .on_hover_text("Previous selection (Alt+Left)")
                .clicked()
            {
                self.state.select_back();
            }
            let fwd = ui.add_enabled(
                self.state.history.can_forward(),
                egui::Button::new("Forward"),
            );
            if fwd.on_hover_text("Next selection (Alt+Right)").clicked() {
                self.state.select_forward();
            }
            ui.separator();
            for (label, req) in [
                ("Open client folder", Request::OpenFolder),
                ("Open archive", Request::OpenArchive),
                ("Open translation", Request::OpenTranslation),
            ] {
                if ui.button(label).clicked() {
                    self.request = Some(req);
                }
            }
            if ui.button("Command palette").clicked() {
                self.show_palette();
            }
            match &self.state.opening {
                Opening::Nothing => drop(ui.label("No client open")),
                Opening::Indexing(name) => {
                    ui.spinner();
                    ui.label(format!("Indexing {name}"));
                }
                Opening::Open(name) => drop(ui.label(name.as_str())),
                Opening::Failed(why) => {
                    ErrorBanner::show(ui, Severity::Error, &format!("Not opened: {why}"));
                }
            }
        });
    }
}

fn menu_choices<T: Copy + PartialEq>(
    ui: &mut Ui,
    heading: &str,
    slot: &mut T,
    all: &[T],
    label: fn(T) -> &'static str,
) {
    ui.label(heading);
    for &item in all {
        if ui.selectable_label(*slot == item, label(item)).clicked() {
            *slot = item;
            ui.close();
        }
    }
}

/// Draws the panes over the state.
struct Viewer<'a> {
    state: &'a mut State,
    handlers: &'a mut HandlerState,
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
            Pane::Tree => self.tree_pane(ui),
            Pane::Objects => objects_view::tab(self.state, self.request, ui),
            Pane::Text => changes_view::text_tab(self.state, self.request, ui),
            Pane::Table => handlers::table_tab(self.state, self.handlers, ui),
            Pane::Inspector => handlers::inspector_tab(self.state, self.handlers, ui),
            Pane::Picture => view2d::tab(
                self.state,
                self.upload,
                &mut self.handlers.view2d_extra,
                self.request,
                ui,
            ),
            Pane::Model => view3d::tab(
                self.state,
                &mut self.handlers.scene3d,
                self.drawing,
                self.request,
                ui,
            ),
            Pane::Sound => viewsound::tab(self.state, self.request, ui),
            Pane::Fields => views::fields(self.state, ui),
            Pane::Hex => views::hex(self.state, ui),
            Pane::Dependencies => views::dependencies(self.state, ui),
            Pane::Changes => changes_view::changes_tab(self.state, self.request, ui),
        }
    }
}

impl Viewer<'_> {
    fn tree_pane(&mut self, ui: &mut Ui) {
        if let Opening::Indexing(name) = &self.state.opening {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!("Indexing {name}"));
            });
            return;
        }
        let mut changed = self.filters(ui);
        if let Some(why) = &self.state.filter_error {
            ErrorBanner::show(ui, Severity::Error, &format!("Glob refused: {why}"));
        }
        if !self.state.tree.skipped.is_empty() {
            let skipped: Vec<String> = self
                .state
                .tree
                .skipped
                .iter()
                .map(|(ext, count)| format!("{ext} {count}"))
                .collect();
            ui.label(format!("Not shown, no class: {}", skipped.join(", ")));
        }
        ui.label(format!(
            "{} of {} records",
            self.state.matching.len(),
            self.state.tree.entries.len()
        ));
        let outcome = if self.tree_keys && !ui.ctx().text_edit_focused() {
            views::handle_tree_keys(self.state, ui)
        } else {
            views::TreeKeyOutcome {
                moved: false,
                toggled: None,
                chosen: None,
            }
        };
        let (mut toggled, mut chosen, mut context_act) = (outcome.toggled, outcome.chosen, None);
        let clicked = tree_rows(
            self.state,
            outcome.moved,
            &mut toggled,
            &mut chosen,
            &mut context_act,
            ui,
        );
        if let Some(row_index) = clicked {
            self.state.view_state.tree_cursor = Some(row_index);
        }
        if let Some(path) = toggled {
            self.state.toggle(&path);
            changed = false;
        }
        if changed {
            self.state.lay_out();
        }
        if let Some(entry) = chosen {
            self.state.select(entry);
        }
        launcher::apply_tree_context(self.state, self.request, context_act);
    }

    /// The four filters; whether one changed immediately. Search edits are debounced via
    /// `search_debounce`, with an inline clear button and immediate flush on Enter.
    fn filters(&mut self, ui: &mut Ui) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            let f = &mut self.state.filter;
            changed |= combo_filter(ui, "Class", &mut f.class, &self.state.class_choices);
            changed |= combo_filter(ui, "Archive", &mut f.archive, &self.state.archive_choices);
        });
        ui.horizontal(|ui| {
            ui.label("Glob");
            changed |= ui
                .add(TextEdit::singleline(&mut self.state.filter.glob).desired_width(140.0))
                .accessible_name("Glob")
                .changed();
            ui.label("Search");
            let search = ui
                .add(TextEdit::singleline(&mut self.state.filter.text).desired_width(140.0))
                .accessible_name("Search");
            if *self.find_path {
                search.request_focus();
                *self.find_path = false;
            }
            if search.changed() {
                if self.search_debounce.delay() == 0.0 {
                    changed = true;
                } else {
                    self.search_debounce.edit(ui.input(|i| i.time));
                    ui.ctx().request_repaint();
                }
            }
            if search.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                self.search_debounce.cancel();
                changed = true;
            }
            if !self.state.filter.text.is_empty()
                && ui.small_button("×").on_hover_text("Clear search").clicked()
            {
                self.state.filter.text.clear();
                self.search_debounce.cancel();
                changed = true;
            }
        });
        changed
    }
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
    let selected = state.selected.as_ref().map(|s| &s.entry.held);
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
                        let resp = ui.selectable_label(
                            is_cursor,
                            format!("{}{mark} {name}", "  ".repeat(*depth)),
                        );
                        if cursor_moved && is_cursor {
                            resp.scroll_to_me(None);
                        }
                        if resp.clicked() {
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
                        let key = EditKey::new(archive, found.slashed(), found.type_id);
                        let mark = if state.edits.stack.is_dirty(&key) {
                            "* "
                        } else {
                            ""
                        };
                        let label = format!("{}{mark}{}", "  ".repeat(*depth), found.name());
                        let resp =
                            ui.selectable_label(is_cursor || selected == Some(&found.held), label);
                        if cursor_moved && is_cursor {
                            resp.scroll_to_me(None);
                        }
                        if resp.clicked() {
                            clicked_row = Some(row_index);
                            *chosen = Some(*entry);
                        }
                        resp.context_menu(|ui| {
                            launcher::entry_context_menu(found.class, *entry, context_act, ui);
                        });
                    }
                }
            }
        },
    );
    clicked_row
}

fn combo_filter(
    ui: &mut Ui,
    label: &str,
    slot: &mut Option<String>,
    choices: &crate::pick::Choices,
) -> bool {
    let shown = slot.as_deref().unwrap_or("any");
    if let Some(at) = pick::combo(ui, label, shown, choices) {
        *slot = choices.label(at).filter(|_| at > 0).map(str::to_owned);
        return true;
    }
    false
}
