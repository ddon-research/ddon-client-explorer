//! The command palette's window, the shortcuts of its actions, and what each item does when
//! it runs.

use super::{Explorer, Pane, Request};
use crate::palette::{self, Action, FileShown, Item, Line, Searched, Selection, StageShown};
use crate::state::State;
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, TextEdit, Ui};

/// How many lines the palette lists.
const LISTED: usize = 20;

/// The palette's state while it is shown.
#[derive(Default)]
pub(super) struct PaletteShown {
    query: String,
    /// The lines listed, and what they were listed for: the query, the tree's and the
    /// catalogue's sizes.
    lines: Option<((String, usize, usize), Vec<Line>)>,
    /// The line Enter runs, by its place in the lines.
    highlight: usize,
}

impl PaletteShown {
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
    /// Opens the palette on Ctrl+Shift+P, and runs the action whose shortcut is pressed where
    /// it applies.
    pub(super) fn shortcuts(&mut self, ui: &Ui) {
        let open = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::P);
        if ui.input_mut(|input| input.consume_shortcut(&open)) {
            self.show_palette();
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

    pub(super) fn show_palette(&mut self) {
        self.palette = Some(PaletteShown::default());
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
                edit.request_focus();
                if lines.is_empty() {
                    ui.label("Nothing matches");
                }
                for (at, line) in lines.iter().enumerate() {
                    let mut name = line.name.clone();
                    if let Some(shortcut) = &line.shortcut {
                        name = format!("{name}    {shortcut}");
                    }
                    let clicked = ui
                        .add_enabled_ui(line.refused.is_none(), |ui| {
                            ui.selectable_label(at == highlight, name)
                        })
                        .inner
                        .clicked();
                    if let Some(why) = &line.refused {
                        ui.weak(format!("    {why}"));
                    }
                    if clicked {
                        chosen = Some(line.item);
                    }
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
            Action::ClearFilters => {
                self.state.filter = crate::tree::Filter::default();
                self.state.lay_out();
            }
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
        }
    }

    fn show_pane(&mut self, pane: Pane) {
        if let Some(found) = self.dock.find_tab(&pane) {
            let _ = self.dock.set_active_tab(found);
        }
    }
}
