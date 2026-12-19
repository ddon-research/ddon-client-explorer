//! The window drawn: the menu bar, toolbar, docked tree and content tabs, status bar, command
//! palette and shortcuts help. Every input widget carries an accessible name.

use crate::changes_view;
use crate::handlers::{self, HandlerState};
use crate::objects_panel::{self, RichPanelState};
use crate::objects_view::{self, IconCache};
use crate::state::{Flat, Opening, PendingTabFocus, Repaint, Spawn, State, Translating};
use crate::tabs::{self, ContentMode};
use crate::ux::{
    self, Debounce, ErrorBanner, Look3dSettings, Settings, Severity, ShortcutsHelp, ThemeMode,
    View2dSettings, WgpuBackend, WindowGeometry, views,
};
use crate::view2d::{self, Upload};
use crate::view3d::{self, Drawing};
use crate::viewsound;
use eframe::egui::{self, Ui};
use egui_dock::{DockArea, DockState, TabViewer};
pub(crate) use io_dispatch::export_bar_3d;
use launcher::PaletteShown;
use std::time::Duration;
use types::{MapDrawn, TabsKey};
pub use types::{Pane, Request};

mod io_dispatch;
mod launcher;
mod tree_pane;
mod types;

/// Default search debounce in seconds when no custom delay is configured.
const DEFAULT_DEBOUNCE_SECS: f64 = 0.01;

/// UI scale presets offered in the View menu.
const SCALE_PRESETS: [(f32, &str); 4] =
    [(0.75, "75%"), (1.0, "100%"), (1.25, "125%"), (1.5, "150%")];

/// The window.
pub struct Explorer {
    dock: DockState<Pane>,
    /// What the window holds.
    pub state: State,
    /// Specialized format handler state (tables, shader/material/effect inspectors, 3D players).
    pub handlers: HandlerState,
    rich_panel: RichPanelState,
    item_icons: IconCache,
    /// Persisted window preferences and recent clients.
    pub settings: Settings,
    palette: Option<PaletteShown>,
    request: Option<Request>,
    upload: Upload,
    drawing: Drawing,
    /// The content mode key the content tabs are arranged for.
    tabs_for: Option<TabsKey>,
    /// The stage the 3D tab shows, by its number, as of the last frame.
    stage_drawn: Option<u32>,
    /// The state of the 2D tab when showing `Flat::Map`, as of the last frame.
    map_drawn: MapDrawn,
    /// Whether the Tree's Search field takes the cursor in the next frame.
    find_path: bool,
    /// Whether the keyboard shortcuts cheat sheet window is open.
    pub show_shortcuts_help: bool,
    search_debounce: Debounce,
    theme_applied: Option<ThemeMode>,
    scale_applied: Option<f32>,
    last_opened_name: Option<String>,
    last_client_generation: u64,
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
        let last_client_generation = state.generation();
        Ok(Self {
            dock,
            state,
            handlers: HandlerState::default(),
            rich_panel: RichPanelState::default(),
            item_icons: IconCache::default(),
            settings,
            palette: None,
            request: None,
            upload: Upload::default(),
            drawing: Drawing::default(),
            tabs_for: None,
            stage_drawn: None,
            map_drawn: MapDrawn::None,
            find_path: false,
            show_shortcuts_help: false,
            search_debounce: Debounce::new(DEFAULT_DEBOUNCE_SECS),
            theme_applied: None,
            scale_applied: None,
            last_opened_name: None,
            last_client_generation,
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
        if self.state.game.stage_shown().is_some() {
            self.handlers.shader.replace.clear_for_selection();
        } else {
            self.handlers
                .shader
                .replace
                .sync_selection(self.state.selected.as_ref());
        }
        self.apply_appearance(ui.ctx());
        self.poll_search_debounce(ui);
        self.shortcuts(ui);
        self.edit_shortcuts(ui);
        egui::Panel::top("menu").show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("status")
            .show(ui, |ui| views::status(&mut self.state, &self.drawing, ui));
        if self.state.activity.open {
            egui::Panel::bottom("activity_log")
                .resizable(true)
                .default_size(150.0)
                .show(ui, |ui| {
                    crate::state::activity_log::panel(&mut self.state, ui);
                });
        }
        self.palette_window(ui);
        changes_view::replace_modal(&mut self.state, &mut self.request, ui);
        changes_view::stage_import_modal(&mut self.state, ui);
        ShortcutsHelp::show(ui.ctx(), &mut self.show_shortcuts_help);
        self.sync_tabs();
        let tree_keys = self.palette.is_none()
            && !self.show_shortcuts_help
            && self.state.edits.pending_replace.is_none()
            && self.state.edits.pending_stage_import.is_none();
        let mut jump_to_text = false;
        let mut open_content_search = false;
        let mut viewer = Viewer {
            state: &mut self.state,
            handlers: &mut self.handlers,
            rich_panel: &mut self.rich_panel,
            item_icons: &mut self.item_icons,
            request: &mut self.request,
            upload: &mut self.upload,
            drawing: &self.drawing,
            find_path: &mut self.find_path,
            search_debounce: &mut self.search_debounce,
            tree_keys,
            jump_to_text: &mut jump_to_text,
            open_content_search: &mut open_content_search,
        };
        DockArea::new(&mut self.dock)
            .show_close_buttons(false)
            .show_add_buttons(false)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_inside(ui, &mut viewer);
        if jump_to_text {
            self.show_pane(Pane::Text);
        }
        if open_content_search {
            self.show_content_search_palette();
        }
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
        if self.state.generation() != self.last_client_generation {
            self.item_icons.clear();
            self.last_client_generation = self.state.generation();
        }
        match &self.state.opening {
            Opening::Open(name) => {
                if self.last_opened_name.as_deref() != Some(name.as_str()) {
                    self.item_icons.clear();
                    self.settings.remember_client(name);
                    self.last_opened_name = Some(name.clone());
                }
            }
            Opening::Nothing | Opening::Indexing(_) | Opening::Failed(_) => {
                if !self.item_icons.is_empty() {
                    self.item_icons.clear();
                }
            }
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
        let has_object_details = self
            .state
            .game
            .chosen
            .and_then(|at| {
                self.state
                    .game
                    .catalogue
                    .as_ref()?
                    .objects
                    .get(at)
                    .map(|o| objects_panel::supports_rich_panel(o.kind))
            })
            .unwrap_or(false);
        let has_map = self.state.game.map.is_some();
        let mode = if self.state.game.stage_shown().is_some() {
            ContentMode::StagePreview
        } else if self.state.game.flat == Flat::Map {
            ContentMode::MapPreview
        } else if let Some(selected) = &self.state.selected {
            ContentMode::Record(selected.entry.class)
        } else if has_object_details {
            ContentMode::ObjectDetails
        } else {
            ContentMode::Empty
        };
        let next_key = TabsKey::from_mode(mode, has_object_details, has_map);
        if self.tabs_for.as_ref() != Some(&next_key) {
            let was_empty = matches!(
                self.tabs_for.as_ref().map(|k| &k.mode),
                None | Some(types::TabsMode::Empty)
            );
            tabs::arrange_for_mode_with(&mut self.dock, mode, has_object_details, has_map);
            self.tabs_for = Some(next_key);
            if let ContentMode::Record(cls) = mode {
                self.focus_record_main_if_needed(cls, was_empty);
            }
        }
        self.apply_pending_tab_focus();
        self.sync_stage_and_map_tabs();
    }

    fn focus_record_main_if_needed(&mut self, cls: &str, was_empty: bool) {
        let active = active_primary_tab(&self.dock);
        if matches!(
            cls,
            "rScheduler" | "rAIFSM" | "rScenario" | "rPawnQuestTalk"
        ) && matches!(active, Some(Pane::Text | Pane::Changes))
        {
            self.show_pane(Pane::Inspector);
        } else if cls == "rGUI" && matches!(active, Some(Pane::Text | Pane::Changes)) {
            self.show_pane(Pane::Picture);
        } else if was_empty && active == Some(Pane::Changes) {
            self.show_pane(tabs::main_for_class(Some(cls)));
        }
    }

    fn apply_pending_tab_focus(&mut self) {
        if self.state.game.pending_focus != PendingTabFocus::None {
            let target = match self.state.game.pending_focus {
                PendingTabFocus::ObjectDetails => Some(Pane::ObjectDetails),
                PendingTabFocus::Picture
                    if self.state.selected.is_some() || self.state.game.flat == Flat::Map =>
                {
                    Some(Pane::Picture)
                }
                PendingTabFocus::Model if self.state.selected.is_some() => Some(Pane::Model),
                PendingTabFocus::Inspector if self.state.selected.is_some() => {
                    Some(Pane::Inspector)
                }
                _ => None,
            };
            if let Some(pane) = target
                && self.dock.find_tab(&pane).is_some()
            {
                self.state.game.pending_focus = PendingTabFocus::None;
                self.show_pane(pane);
            }
        }
        if self.state.game.open_inspector == crate::state::InspectorFocus::Activate
            && self
                .state
                .selected
                .as_ref()
                .is_some_and(|sel| handlers::shows_inspector(sel.entry.class))
            && self.dock.find_tab(&Pane::Inspector).is_some()
        {
            self.state.game.open_inspector = crate::state::InspectorFocus::Keep;
            self.show_pane(Pane::Inspector);
        }
    }

    fn sync_stage_and_map_tabs(&mut self) {
        let stage = self.state.game.stage_shown().map(|stage| stage.plan.number);
        if stage.is_some()
            && stage != self.stage_drawn
            && let Some(found) = self.dock.find_tab(&Pane::Model)
        {
            let _ = self.dock.set_active_tab(found);
        }
        self.stage_drawn = stage;
        let map = if self.state.game.flat == Flat::Map {
            MapDrawn::Shown(self.state.game.chosen)
        } else {
            MapDrawn::None
        };
        if matches!(map, MapDrawn::Shown(_))
            && map != self.map_drawn
            && let Some(found) = self.dock.find_tab(&Pane::Picture)
        {
            let _ = self.dock.set_active_tab(found);
        }
        self.map_drawn = map;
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

    pub(super) fn finish_mod_action(&mut self, result: Result<Request, Vec<String>>) {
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
            let mut show_log = self.state.activity.open;
            if ui.checkbox(&mut show_log, "Activity log").changed() {
                self.state.activity.open = show_log;
                if show_log {
                    self.state.activity.mark_seen();
                }
            }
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
            if ui.button("Content search").clicked() {
                self.show_content_search_palette();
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

fn active_primary_tab(dock: &DockState<Pane>) -> Option<Pane> {
    let path = dock
        .find_tab(&Pane::Text)
        .or_else(|| dock.find_tab(&Pane::Changes))?;
    let leaf = dock[path.surface][path.node].get_leaf()?;
    leaf.tabs.get(leaf.active.0).copied()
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
    rich_panel: &'a mut RichPanelState,
    item_icons: &'a mut IconCache,
    request: &'a mut Option<Request>,
    upload: &'a mut Upload,
    drawing: &'a Drawing,
    find_path: &'a mut bool,
    search_debounce: &'a mut Debounce,
    tree_keys: bool,
    jump_to_text: &'a mut bool,
    open_content_search: &'a mut bool,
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
            Pane::Tree => tree_pane::show(
                self.state,
                self.handlers,
                self.request,
                &mut tree_pane::TreePaneUi {
                    find_path: self.find_path,
                    search_debounce: self.search_debounce,
                    tree_keys: self.tree_keys,
                    open_content_search: self.open_content_search,
                },
                ui,
            ),
            Pane::Objects => objects_view::tab(self.state, self.item_icons, self.request, ui),
            Pane::Text => changes_view::text_tab(self.state, self.request, ui),
            Pane::Table => handlers::table_tab(self.state, self.handlers, self.request, ui),
            Pane::Inspector => handlers::inspector_tab(self.state, self.handlers, self.request, ui),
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
            Pane::Changes => {
                if changes_view::changes_tab(self.state, self.request, ui) {
                    *self.jump_to_text = true;
                }
            }
            Pane::ObjectDetails => {
                objects_panel::tab(self.state, self.rich_panel, self.item_icons, ui);
            }
        }
    }
}
