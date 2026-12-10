//! The command palette's window, the shortcuts of its actions, and what each item does when
//! it runs.

use super::io_dispatch;
use super::{Explorer, Pane, Request};
use crate::palette::{
    self, Action, ExportAction, FileShown, ImportAction, Item, Line, Searched, Selection,
    StageShown,
};
use crate::state::State;
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, ScrollArea, TextEdit, Ui};

/// How many lines the palette lists.
const LISTED: usize = 50;

/// The palette's state while it is shown.
pub(super) struct PaletteShown {
    query: String,
    /// The lines listed, and what they were listed for: the query, the tree's and the
    /// catalogue's sizes.
    lines: Option<((String, usize, usize), Vec<Line>)>,
    /// The line Enter runs, by its place in the lines.
    highlight: usize,
    /// Whether the query input should take focus on the next frame (set once on open).
    needs_focus: bool,
}

impl PaletteShown {
    /// A freshly opened palette requesting input focus once.
    pub(super) const fn open() -> Self {
        Self {
            query: String::new(),
            lines: None,
            highlight: 0,
            needs_focus: true,
        }
    }

    /// The lines of the query: listed again where the query, the tree or the catalogue
    /// changed, each action's refusal taken anew.
    fn list(&mut self, state: &State) {
        let key = (
            self.query.clone(),
            state.tree.entries.len(),
            state
                .game
                .catalogue
                .as_ref()
                .map_or(0, |found| found.objects.len()),
        );
        let selection = selection(state);
        if self
            .lines
            .as_ref()
            .is_none_or(|(for_key, _)| *for_key != key)
        {
            let objects = state.game.catalogue.iter().flat_map(|catalogue| {
                catalogue.objects.iter().enumerate().map(|(at, object)| {
                    (at, format!("{}: {}", object.kind.title(), object.label()))
                })
            });
            let paths = state
                .tree
                .entries
                .iter()
                .enumerate()
                .map(|(at, entry)| (at, entry.slashed()));
            let searched = Searched { objects, paths };
            let lines = palette::matches(&self.query, &selection, searched, &state.recent, LISTED);
            self.lines = Some((key, lines));
            self.highlight = 0;
        }
        for line in self.lines.iter_mut().flat_map(|(_, lines)| lines) {
            if let Item::Action(action) = line.item {
                line.refused = action.refusal(&selection);
            }
        }
    }
}

/// What the palette's actions act on, read from `state`.
fn selection(state: &State) -> Selection<'_> {
    let game = &state.game;
    let object = game
        .chosen
        .and_then(|at| game.catalogue.as_ref()?.objects.get(at))
        .map(|object| (object.kind, object.id.as_str()));
    Selection {
        client: state.client_shown(),
        file: state.selected.as_ref().map(|selected| FileShown {
            class: selected.entry.class,
            path: &selected.entry.path,
            archive: &selected.archive,
        }),
        object,
        stage: if game.stage_shown().is_some() {
            StageShown::Shown
        } else if game.stage.is_some() {
            StageShown::Chosen
        } else {
            StageShown::None
        },
        filtered: !state.filter.is_empty(),
        text_read: matches!(state.text, Some(Ok(_))),
    }
}

/// The keys of `shortcut`, where egui names its key.
fn keys(shortcut: palette::Shortcut) -> Option<KeyboardShortcut> {
    let mut modifiers = Modifiers::NONE;
    if shortcut.command {
        modifiers |= Modifiers::COMMAND;
    }
    if shortcut.shift {
        modifiers |= Modifiers::SHIFT;
    }
    if shortcut.alt {
        modifiers |= Modifiers::ALT;
    }
    Key::from_name(shortcut.key).map(|key| KeyboardShortcut::new(modifiers, key))
}

impl Explorer {
    /// Toggles the palette on Ctrl+Shift+P, handles navigation and Escape shortcuts, and runs
    /// any matching action shortcut where it applies.
    pub(super) fn shortcuts(&mut self, ui: &Ui) {
        let toggle_palette = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::P);
        if ui.input_mut(|input| input.consume_shortcut(&toggle_palette)) {
            if self.palette.is_some() {
                self.palette = None;
            } else {
                self.show_palette();
            }
        }
        if self.palette.is_none() {
            self.navigation_shortcuts(ui);
        }
        // A shortcut matches with more modifiers held than it names, so those naming more
        // are taken first.
        let mut bound: Vec<(Action, KeyboardShortcut)> = Action::all()
            .into_iter()
            .filter_map(|action| Some((action, keys(action.shortcut()?)?)))
            .collect();
        bound.sort_by_key(|(_, keys)| {
            std::cmp::Reverse(u8::from(keys.modifiers.shift) + u8::from(keys.modifiers.alt))
        });
        for (action, keys) in bound {
            if ui.input_mut(|input| input.consume_shortcut(&keys))
                && action.refusal(&selection(&self.state)).is_none()
            {
                self.run(Item::Action(action), ui.ctx());
            }
        }
    }

    pub(super) fn edit_shortcuts(&mut self, ui: &Ui) {
        if self.palette.is_some()
            || self.show_shortcuts_help
            || self.state.edits.pending_replace.is_some()
            || self.state.edits.pending_stage_import.is_some()
        {
            return;
        }
        let save = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
        if ui.input_mut(|i| i.consume_shortcut(&save)) {
            if self.state.edits.draft.is_some() {
                let _ = self.state.apply_draft();
            } else if self.state.edits.stack.dirty_count() > 0 {
                self.finish_mod_action(self.state.prepare_save_mod().map(Request::SaveMod));
            }
            return;
        }
        if ui.ctx().text_edit_focused() {
            return;
        }
        let undo = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
        let redo_y = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);
        let redo_z = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
        if ui.input_mut(|i| i.consume_shortcut(&redo_z) || i.consume_shortcut(&redo_y)) {
            self.state.redo_edit();
        } else if ui.input_mut(|i| i.consume_shortcut(&undo)) {
            self.state.undo_edit();
        }
    }

    fn navigation_shortcuts(&mut self, ui: &Ui) {
        let back = KeyboardShortcut::new(Modifiers::ALT, Key::ArrowLeft);
        if ui.input_mut(|input| input.consume_shortcut(&back)) {
            self.state.select_back();
        }
        let forward = KeyboardShortcut::new(Modifiers::ALT, Key::ArrowRight);
        if ui.input_mut(|input| input.consume_shortcut(&forward)) {
            self.state.select_forward();
        }
        if ui.input(|input| input.key_pressed(Key::Escape)) {
            if self.show_shortcuts_help {
                self.show_shortcuts_help = false;
            } else if !self.state.filter.is_empty() {
                self.clear_filters();
            }
        }
    }

    pub(super) fn show_palette(&mut self) {
        self.palette = Some(PaletteShown::open());
    }

    pub(super) fn clear_filters(&mut self) {
        self.state.filter = crate::tree::Filter::default();
        self.search_debounce.cancel();
        self.state.lay_out();
    }

    pub(super) fn palette_window(&mut self, ui: &Ui) {
        let Some(shown) = &mut self.palette else {
            return;
        };
        let mut chosen = None;
        let mut close = false;
        shown.list(&self.state);
        let PaletteShown {
            query,
            lines,
            highlight,
            needs_focus,
        } = shown;
        let lines: &[Line] = lines.as_ref().map_or(&[], |(_, lines)| lines);
        let (up, down, enter, escape) = ui.input(|input| {
            (
                input.key_pressed(Key::ArrowUp),
                input.key_pressed(Key::ArrowDown),
                input.key_pressed(Key::Enter),
                input.key_pressed(Key::Escape),
            )
        });
        let moved = up || down;
        if down && *highlight + 1 < lines.len() {
            *highlight += 1;
        }
        if up {
            *highlight = highlight.saturating_sub(1);
        }
        let highlight = *highlight;
        egui::Window::new("Command palette")
            .collapsible(false)
            .show(ui.ctx(), |ui| {
                let edit = ui.add(
                    TextEdit::singleline(query).hint_text("A path, > an action, @ a game object"),
                );
                edit.clone().accessible_name("Palette query");
                if *needs_focus {
                    edit.request_focus();
                    *needs_focus = false;
                }
                if lines.is_empty() {
                    ui.label("Nothing matches");
                } else {
                    ScrollArea::vertical()
                        .id_salt("palette_results")
                        .max_height(360.0)
                        .show(ui, |ui| {
                            for (at, line) in lines.iter().enumerate() {
                                let mut name = line.name.clone();
                                if let Some(shortcut) = &line.shortcut {
                                    name = format!("{name}    {shortcut}");
                                }
                                let response = ui
                                    .add_enabled_ui(line.refused.is_none(), |ui| {
                                        ui.selectable_label(at == highlight, name)
                                    })
                                    .inner;
                                if moved && at == highlight {
                                    response.scroll_to_me(None);
                                }
                                if let Some(why) = &line.refused {
                                    ui.weak(format!("    {why}"));
                                }
                                if response.clicked() {
                                    chosen = Some(line.item);
                                }
                            }
                        });
                }
                if enter
                    && chosen.is_none()
                    && let Some(line) = lines.get(highlight)
                    && line.refused.is_none()
                {
                    chosen = Some(line.item);
                }
                close = escape;
            });
        if let Some(item) = chosen {
            self.palette = None;
            self.run(item, ui.ctx());
        } else if close {
            self.palette = None;
        }
    }

    /// Runs `item`, and takes it as the latest run.
    fn run(&mut self, item: Item, ctx: &egui::Context) {
        self.state.recent.ran(item);
        match item {
            Item::Path(at) => {
                self.state.reveal(at);
                self.state.select(at);
            }
            Item::Object(at) => {
                self.state.choose(at);
                self.show_pane(Pane::Objects);
            }
            Item::Action(action) => self.act(action, ctx),
        }
    }

    fn act(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::OpenFolder => self.request = Some(Request::OpenFolder),
            Action::OpenArchive => self.request = Some(Request::OpenArchive),
            Action::OpenTranslation => self.request = Some(Request::OpenTranslation),
            Action::Rescan => self.state.rescan(),
            Action::ClearFilters => self.clear_filters(),
            Action::FindPath => {
                self.show_pane(Pane::Tree);
                self.find_path = true;
            }
            Action::Show(pane) => self.show_pane(pane),
            Action::ShowStage => {
                self.state.view_stage();
                self.show_pane(Pane::Model);
            }
            Action::CopyText => {
                if let Some(Ok(text)) = &self.state.text {
                    ctx.copy_text(text.clone());
                }
            }
            Action::Copy(cli) => {
                if let Ok(line) = cli.line(&selection(&self.state)) {
                    ctx.copy_text(line);
                }
            }
            Action::Export(_) | Action::Import(_) => {
                io_dispatch::dispatch_io_action(
                    &mut self.state,
                    &mut self.request,
                    &self.handlers,
                    action,
                );
            }
        }
    }

    /// Top-bar `Export` menu covering raw, document, 2D, 3D, sound, shader, and catalogue I/O.
    pub(super) fn export_menu(&mut self, ui: &mut Ui) {
        let mut run = None;
        {
            let sel = selection(&self.state);
            ui.menu_button("Export", |ui| {
                for action in ExportAction::ALL {
                    let enabled = action.refusal(&sel).is_none();
                    if ui
                        .add_enabled(enabled, egui::Button::new(action.name()))
                        .clicked()
                    {
                        run = Some(Action::Export(action));
                        ui.close();
                    }
                }
                ui.separator();
                for action in ImportAction::ALL {
                    let enabled = action.refusal(&sel).is_none();
                    if ui
                        .add_enabled(enabled, egui::Button::new(action.name()))
                        .clicked()
                    {
                        run = Some(Action::Import(action));
                        ui.close();
                    }
                }
            });
        }
        if let Some(action) = run {
            io_dispatch::dispatch_io_action(
                &mut self.state,
                &mut self.request,
                &self.handlers,
                action,
            );
        }
    }

    fn show_pane(&mut self, pane: Pane) {
        if let Some(found) = self.dock.find_tab(&pane) {
            let _ = self.dock.set_active_tab(found);
        }
    }
}
