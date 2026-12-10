//! The command palette's window, the shortcuts of its actions, and what each item does when
//! it runs.

use super::{Explorer, Pane, Request};
use crate::edit::{IoNotice, key_of_selected};
use crate::export_io::{
    self, Coverage, ModelContainer, ModelStatusPreset, ShaderFormat, SoundFormat,
};
use crate::handlers::View2dExtra;
use crate::palette::{
    self, Action, ExportAction, FileShown, ImportAction, Item, Line, Searched, Selection,
    StageShown,
};
use crate::pick::{self, Choices};
use crate::state::{Asked, State};
use ddon_export::document::TextForm;
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, ScrollArea, TextEdit, Ui};
use std::sync::Arc;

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
            Action::Export(export) => run_export(
                &mut self.state,
                &mut self.request,
                &self.handlers.view2d_extra,
                export,
            ),
            Action::Import(import) => run_import(
                &mut self.state,
                &mut self.request,
                &self.handlers.view2d_extra,
                import,
            ),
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
            dispatch_io_action(
                &mut self.state,
                &mut self.request,
                &self.handlers.view2d_extra,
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

/// Dispatches an export or import [`Action`] directly against `state`, storing any resulting
/// [`Request`] or recording an [`IoNotice`] error banner on failure.
pub(super) fn dispatch_io_action(
    state: &mut State,
    request: &mut Option<Request>,
    extra: &View2dExtra,
    action: Action,
) {
    match action {
        Action::Export(export) => run_export(state, request, extra, export),
        Action::Import(import) => run_import(state, request, extra, import),
        _ => {}
    }
}

/// Context menu items for a resource tree entry of `class`.
pub(super) fn entry_context_menu(
    class: &str,
    entry: usize,
    chosen: &mut Option<(usize, Action)>,
    ui: &mut Ui,
) {
    const COMMON: [(&str, Action); 4] = [
        ("Extract Raw...", Action::Export(ExportAction::Raw)),
        ("Export JSON...", Action::Export(ExportAction::Json)),
        ("Export YAML...", Action::Export(ExportAction::Yaml)),
        (
            "Import JSON / YAML...",
            Action::Import(ImportAction::Document),
        ),
    ];
    for &(label, action) in &COMMON {
        if ui.button(label).clicked() {
            *chosen = Some((entry, action));
            ui.close();
        }
    }
    let extra = class_context_items(class);
    if !extra.is_empty() {
        ui.separator();
        for &(label, action) in extra {
            if ui.button(label).clicked() {
                *chosen = Some((entry, action));
                ui.close();
            }
        }
    }
}

fn class_context_items(class: &str) -> &'static [(&'static str, Action)] {
    match class {
        "rTexture" => &[
            ("Export PNG...", Action::Export(ExportAction::TexturePng)),
            ("Export DDS...", Action::Export(ExportAction::TextureDds)),
            ("Import PNG / DDS...", Action::Import(ImportAction::Texture)),
        ],
        "rGUIFont" | "rBrowserFont" => &[
            (
                "Export BMFont + PNG Pages...",
                Action::Export(ExportAction::FontBmfont),
            ),
            ("Import BMFont...", Action::Import(ImportAction::FontBmfont)),
        ],
        "rGUI" => &[(
            "Export Screen PNG...",
            Action::Export(ExportAction::ScreenPng),
        )],
        "rModel" => &[
            (
                "Export glTF + Sidecar...",
                Action::Export(ExportAction::ModelGltf),
            ),
            (
                "Export GLB + Sidecar...",
                Action::Export(ExportAction::ModelGlb),
            ),
            (
                "Import glTF + Sidecar...",
                Action::Import(ImportAction::ModelGltf),
            ),
        ],
        "rCollision" | "rObjCollision" => &[
            ("Export glTF...", Action::Export(ExportAction::ModelGltf)),
            ("Export GLB...", Action::Export(ExportAction::ModelGlb)),
            (
                "Import glTF / GLB...",
                Action::Import(ImportAction::CollisionGltf),
            ),
        ],
        "rShaderPackage" => &[
            ("Export HLSL...", Action::Export(ExportAction::ShaderHlsl)),
            ("Export WGSL...", Action::Export(ExportAction::ShaderWgsl)),
        ],
        "rShader2" => &[("Export HLSL...", Action::Export(ExportAction::ShaderHlsl))],
        "rSoundSourceMSADPCM" | "rSoundSourceOggVorbis" => &[
            ("Export WAV...", Action::Export(ExportAction::SoundWav)),
            ("Export FLAC...", Action::Export(ExportAction::SoundFlac)),
            (
                "Import WAV / FLAC / OGG...",
                Action::Import(ImportAction::Sound),
            ),
        ],
        c if crate::sound::plays(c) => &[
            ("Export WAV...", Action::Export(ExportAction::SoundWav)),
            ("Export FLAC...", Action::Export(ExportAction::SoundFlac)),
        ],
        _ => &[],
    }
}

fn run_export(
    state: &mut State,
    request: &mut Option<Request>,
    extra: &View2dExtra,
    action: ExportAction,
) {
    let coverage = selected_coverage(state, extra);
    let result = match action {
        ExportAction::Raw => state
            .selected
            .as_ref()
            .ok_or_else(|| "no record is selected".to_owned())
            .and_then(export_io::export_raw),
        ExportAction::Json => export_io::export_document(state, TextForm::Json),
        ExportAction::Yaml => export_io::export_document(state, TextForm::Yaml),
        ExportAction::TexturePng => export_io::export_texture_png_with(state, coverage),
        ExportAction::TextureDds => export_io::export_texture_dds(state),
        ExportAction::FontBmfont => export_io::export_font_bmfont(state),
        ExportAction::ScreenPng => export_io::export_screen_png_with(state, extra),
        ExportAction::ModelGltf => export_io::export_active_3d(state, ModelContainer::Gltf),
        ExportAction::ModelGlb => export_io::export_active_3d(state, ModelContainer::Glb),
        ExportAction::Screenshot3d => active_3d_screenshot(state),
        ExportAction::SoundWav => export_io::export_selected_sound(state, SoundFormat::Wav, false),
        ExportAction::SoundFlac => {
            export_io::export_selected_sound(state, SoundFormat::Flac, false)
        }
        ExportAction::ShaderHlsl => export_io::export_shader(state, ShaderFormat::Hlsl),
        ExportAction::ShaderWgsl => export_io::export_shader(state, ShaderFormat::Wgsl),
        ExportAction::NamesTsv => export_io::export_names_tsv(state),
        ExportAction::CatalogueTsv => export_io::export_catalogue_tsv(state),
    };
    match result {
        Ok(payload) => *request = Some(Request::Export(payload)),
        Err(message) => {
            state.edits.last_io_notice = Some(IoNotice {
                is_error: true,
                message,
            });
        }
    }
}

fn active_3d_screenshot(state: &State) -> Result<export_io::ExportPayload, String> {
    if let Some(stage) = state.game.stage_shown()
        && let (Some(Ok(mesh)), Some(orbit)) = (&stage.mesh, &stage.orbit)
    {
        let stem = format!("st{:04}", stage.plan.number);
        let combined = if mesh.scene.draws.is_empty() && stage.instanced.is_some() {
            Some(Arc::new(crate::stage_scene::combine(
                &stage.plan,
                &stage.showing,
            )?))
        } else {
            None
        };
        let target_mesh = combined.as_deref().unwrap_or(mesh);
        return Ok(export_io::screenshot_3d(
            target_mesh,
            orbit,
            state.look,
            1280,
            720,
            &stem,
        ));
    }
    if let (Asked::Built(Some(Ok(mesh))), Some(orbit)) = (&state.mesh, &state.orbit) {
        let stem = state.selected.as_ref().map_or_else(
            || "viewport".to_owned(),
            |sel| export_io::stem_of(&sel.entry.path),
        );
        return Ok(export_io::screenshot_3d(
            mesh, orbit, state.look, 1280, 720, &stem,
        ));
    }
    Err("no 3D mesh is loaded yet".to_owned())
}

fn run_import(
    state: &mut State,
    request: &mut Option<Request>,
    extra: &View2dExtra,
    action: ImportAction,
) {
    if action == ImportAction::Document {
        if let Some(selected) = &state.selected {
            *request = Some(Request::ImportEditFile {
                key: key_of_selected(selected),
                class: selected.entry.class,
            });
        } else {
            state.edits.last_io_notice = Some(IoNotice {
                is_error: true,
                message: "no record is selected".to_owned(),
            });
        }
        return;
    }
    let coverage = selected_coverage(state, extra);
    let result = match action {
        ImportAction::Document => unreachable_document(),
        ImportAction::Texture => export_io::prepare_texture_import_with(state, coverage),
        ImportAction::FontBmfont => export_io::prepare_font_import(state),
        ImportAction::ModelGltf => export_io::prepare_model_import(state),
        ImportAction::CollisionGltf => export_io::prepare_collision_import(state),
        ImportAction::Sound => export_io::prepare_sound_import(state),
    };
    match result {
        Ok(import_req) => *request = Some(Request::Import(import_req)),
        Err(message) => {
            state.edits.last_io_notice = Some(IoNotice {
                is_error: true,
                message,
            });
        }
    }
}

fn unreachable_document() -> Result<export_io::ImportRequest, String> {
    Err("document import uses ImportEditFile".to_owned())
}

fn selected_coverage(state: &State, extra: &View2dExtra) -> Coverage {
    let matches_selection = state.selected.as_ref().is_some_and(|sel| {
        extra
            .key
            .as_ref()
            .is_none_or(|key| *key == crate::handlers::SelectionKey::of(sel))
    });
    if matches_selection {
        extra.texture_coverage
    } else {
        Coverage::Colour
    }
}

/// Applies a resource tree right-click context action, selecting the entry first when needed.
pub(super) fn apply_tree_context(
    state: &mut State,
    request: &mut Option<Request>,
    extra: &View2dExtra,
    context_act: Option<(usize, Action)>,
) {
    let Some((entry, action)) = context_act else {
        return;
    };
    let same = state
        .selected
        .as_ref()
        .is_some_and(|sel| Some(&sel.entry.held) == state.tree.entries.get(entry).map(|e| &e.held));
    if !same {
        state.select(entry);
        state.receive();
    }
    dispatch_io_action(state, request, extra, action);
}

/// Export/import and screenshot toolbar rendered inside the 3D viewport tab.
pub(crate) fn export_bar_3d(
    state: &mut State,
    mesh: &crate::model3d::Mesh,
    orbit: Option<crate::orbit::Orbit>,
    size: egui::Vec2,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
    let is_stage_preview = state.game.stage_shown().is_some();
    let selected_class = state.selected.as_ref().map(|sel| sel.entry.class);
    let is_model_file = !is_stage_preview && selected_class == Some("rModel");
    let is_collision_file =
        !is_stage_preview && matches!(selected_class, Some("rCollision" | "rObjCollision"));
    let mut action = None;
    let mut screenshot = false;
    ui.horizontal_wrapped(|ui| {
        if ui.button("Export glTF + Sidecar...").clicked() {
            action = Some(Action::Export(ExportAction::ModelGltf));
        }
        if !is_stage_preview && ui.button("Export GLB + Sidecar...").clicked() {
            action = Some(Action::Export(ExportAction::ModelGlb));
        }
        if is_model_file && ui.button("Import glTF + Sidecar...").clicked() {
            action = Some(Action::Import(ImportAction::ModelGltf));
        }
        if is_collision_file && ui.button("Import glTF / GLB...").clicked() {
            action = Some(Action::Import(ImportAction::CollisionGltf));
        }
        if is_model_file {
            let status_choices = Choices::new(
                ModelStatusPreset::ALL
                    .iter()
                    .map(|preset| preset.label().to_owned())
                    .collect(),
            );
            if let Some(at) = pick::combo(
                ui,
                "Material status",
                state.model_status.label(),
                &status_choices,
            ) && let Some(&preset) = ModelStatusPreset::ALL.get(at)
            {
                state.model_status = preset;
            }
        }
        if ui
            .add_enabled(
                orbit.is_some(),
                egui::Button::new("Save 3D Screenshot PNG..."),
            )
            .clicked()
        {
            screenshot = true;
        }
    });
    if let Some(action) = action {
        dispatch_io_action(state, request, &View2dExtra::default(), action);
    } else if screenshot && let Some(orbit) = orbit {
        let ppp = ui.ctx().pixels_per_point();
        let (width, height) = viewport_pixels(size, ppp);
        let (stem, combined) = if let Some(stage) = state.game.stage_shown() {
            let combined = if mesh.scene.draws.is_empty() && stage.instanced.is_some() {
                crate::stage_scene::combine(&stage.plan, &stage.showing).ok()
            } else {
                None
            };
            (format!("st{:04}", stage.plan.number), combined)
        } else {
            let stem = state.selected.as_ref().map_or_else(
                || "viewport".to_owned(),
                |sel| export_io::stem_of(&sel.entry.path),
            );
            (stem, None)
        };
        let target_mesh = combined.as_ref().unwrap_or(mesh);
        let payload =
            export_io::screenshot_3d(target_mesh, &orbit, state.look, width, height, &stem);
        *request = Some(Request::Export(payload));
    }
}

fn viewport_pixels(size: egui::Vec2, ppp: f32) -> (u32, u32) {
    let to_px = |pts: f32, fallback: u32| -> u32 {
        let px = (pts * ppp).round();
        if px.is_finite() && px >= 32.0 {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "bounded positive viewport size clamped below 4096"
            )]
            let value = px.min(4096.0) as u32;
            value
        } else {
            fallback
        }
    };
    (to_px(size.x, 1280), to_px(size.y, 720))
}
