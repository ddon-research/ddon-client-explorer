//! The command palette, a launcher of actions and objects: the window's actions, the command
//! lines that act on the selection, the game objects by their names and the tree's paths,
//! matched by a part of their name. An action that does not apply to the selection is listed
//! with the reason, and does not run.
//!
//! A query beginning with `>` lists the actions alone, and one beginning with `＠` (or `@`)
//! the game objects alone. The items run most recently come first, then those whose name
//! begins with the query, then the shorter names.

use crate::objects::Kind;
use crate::tabs::{self, Family};
use crate::ui::Pane;

/// A command line the palette copies, acting on the selection through the client's folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cli {
    /// `fields <class>`: the selected file's class's field table.
    Fields,
    /// `gui deps <path>`: the selected screen's dependency tree.
    GuiDeps,
    /// `stage deps <number>`: the chosen stage's dependency tree.
    StageDeps,
    /// `stage export <number>`: the chosen stage as one glTF scene.
    StageExport,
    /// `enemy export <id>`: the chosen enemy as the game draws it.
    EnemyExport,
    /// `npc export <id>`: the chosen NPC's first look.
    NpcExport,
}

/// An export action run from the command palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportAction {
    /// Extract the selected record's raw bytes.
    Raw,
    /// Export the selected record as an enriched JSON document.
    Json,
    /// Export the selected record as an enriched YAML document.
    Yaml,
    /// Export the selected texture's active mip level as PNG.
    TexturePng,
    /// Export the selected texture as a DDS container.
    TextureDds,
    /// Export the selected GUI or browser font as BMFont + PNG pages.
    FontBmfont,
    /// Export the selected GUI screen's active frame as PNG.
    ScreenPng,
    /// Export the active 3D model, collision, stage, NPC, or enemy as glTF + sidecar.
    ModelGltf,
    /// Export the active 3D model or collision as GLB + sidecar.
    ModelGlb,
    /// Render the active 3D viewport shot offscreen to a PNG screenshot.
    Screenshot3d,
    /// Export the active sound clip as 16-bit WAV.
    SoundWav,
    /// Export the active sound clip as 16-bit FLAC.
    SoundFlac,
    /// Export the selected shader package or effect file as HLSL.
    ShaderHlsl,
    /// Export the selected shader package's programs as WGSL.
    ShaderWgsl,
    /// Export the open client's full name tables as `names.tsv`.
    NamesTsv,
    /// Export the loaded game-object catalogue as `catalogue.tsv`.
    CatalogueTsv,
}

impl ExportAction {
    /// Every export action, in palette order.
    pub const ALL: [Self; 16] = [
        Self::Raw,
        Self::Json,
        Self::Yaml,
        Self::TexturePng,
        Self::TextureDds,
        Self::FontBmfont,
        Self::ScreenPng,
        Self::ModelGltf,
        Self::ModelGlb,
        Self::Screenshot3d,
        Self::SoundWav,
        Self::SoundFlac,
        Self::ShaderHlsl,
        Self::ShaderWgsl,
        Self::NamesTsv,
        Self::CatalogueTsv,
    ];

    /// Display name in the command palette.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Raw => "Extract Raw...",
            Self::Json => "Export JSON...",
            Self::Yaml => "Export YAML...",
            Self::TexturePng => "Export PNG...",
            Self::TextureDds => "Export DDS...",
            Self::FontBmfont => "Export BMFont + PNG Pages...",
            Self::ScreenPng => "Export Screen PNG...",
            Self::ModelGltf => "Export glTF + Sidecar...",
            Self::ModelGlb => "Export GLB + Sidecar...",
            Self::Screenshot3d => "Save 3D Screenshot PNG...",
            Self::SoundWav => "Export WAV...",
            Self::SoundFlac => "Export FLAC...",
            Self::ShaderHlsl => "Export HLSL...",
            Self::ShaderWgsl => "Export WGSL...",
            Self::NamesTsv => "Export Names TSV...",
            Self::CatalogueTsv => "Export Catalogue TSV...",
        }
    }

    /// Why this export does not apply to `selection`; `None` when applicable.
    pub fn refusal(self, selection: &Selection<'_>) -> Option<String> {
        let refused = |why: &str| Some(why.to_owned());
        match self {
            Self::Raw | Self::Json | Self::Yaml => selection
                .file
                .is_none()
                .then(|| "no file is selected".to_owned()),
            Self::TexturePng | Self::TextureDds => {
                require_class(selection, &["rTexture"], "rTexture")
            }
            Self::FontBmfont => require_class(
                selection,
                &["rGUIFont", "rBrowserFont"],
                "rGUIFont or rBrowserFont",
            ),
            Self::ScreenPng => require_class(selection, &["rGUI"], "rGUI"),
            Self::ModelGltf | Self::ModelGlb => {
                if selection.stage == StageShown::Shown
                    || matches!(
                        selection.object,
                        Some((Kind::Stage | Kind::Npc | Kind::Enemy, _))
                    )
                {
                    None
                } else {
                    require_class(
                        selection,
                        &["rModel", "rCollision", "rObjCollision"],
                        "rModel, rCollision, or a Stage/NPC/Enemy",
                    )
                }
            }
            Self::Screenshot3d => {
                if selection.stage == StageShown::Shown {
                    None
                } else {
                    require_class(
                        selection,
                        &crate::model3d::CLASSES,
                        "an active 3D model, collision, or stage",
                    )
                }
            }
            Self::SoundWav | Self::SoundFlac => match &selection.file {
                None => refused("no file is selected"),
                Some(file) if crate::sound::plays(file.class) => None,
                Some(file) => Some(format!(
                    "sound export applies to sound resources, not {}",
                    file.class
                )),
            },
            Self::ShaderHlsl => require_class(
                selection,
                &["rShaderPackage", "rShader2"],
                "rShaderPackage or rShader2",
            ),
            Self::ShaderWgsl => require_class(selection, &["rShaderPackage"], "rShaderPackage"),
            Self::NamesTsv | Self::CatalogueTsv => selection
                .client
                .is_none()
                .then(|| "no client is open".to_owned()),
        }
    }
}

/// An import action staging external media or documents into the edit buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportAction {
    /// Import a JSON or YAML document into the edit buffer.
    Document,
    /// Import a PNG or DDS image into the selected `rTexture`.
    Texture,
    /// Import a BMFont descriptor + sidecar + PNG pages into `rGUIFont` or `rBrowserFont`.
    FontBmfont,
    /// Import a glTF/GLB + sidecar into the selected `rModel`.
    ModelGltf,
    /// Import a glTF/GLB document into the selected `rCollision` or `rObjCollision`.
    CollisionGltf,
    /// Import a WAV, FLAC, or OGG file into the selected wave or stream.
    Sound,
}

impl ImportAction {
    /// Every import action, in palette order.
    pub const ALL: [Self; 6] = [
        Self::Document,
        Self::Texture,
        Self::FontBmfont,
        Self::ModelGltf,
        Self::CollisionGltf,
        Self::Sound,
    ];

    /// Display name in the command palette.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Document => "Import JSON / YAML into Edit Buffer...",
            Self::Texture => "Import PNG / DDS...",
            Self::FontBmfont => "Import BMFont...",
            Self::ModelGltf => "Import glTF + Sidecar...",
            Self::CollisionGltf => "Import Collision glTF / GLB...",
            Self::Sound => "Import WAV / FLAC / OGG...",
        }
    }

    /// Why this import does not apply to `selection`; `None` when applicable.
    pub fn refusal(self, selection: &Selection<'_>) -> Option<String> {
        match self {
            Self::Document => selection
                .file
                .is_none()
                .then(|| "no file is selected".to_owned()),
            Self::Texture => require_class(selection, &["rTexture"], "rTexture"),
            Self::FontBmfont => require_class(
                selection,
                &["rGUIFont", "rBrowserFont"],
                "rGUIFont or rBrowserFont",
            ),
            Self::ModelGltf => require_class(selection, &["rModel"], "rModel"),
            Self::CollisionGltf => require_class(
                selection,
                &["rCollision", "rObjCollision"],
                "rCollision or rObjCollision",
            ),
            Self::Sound => require_class(
                selection,
                &["rSoundSourceMSADPCM", "rSoundSourceOggVorbis"],
                "rSoundSourceMSADPCM or rSoundSourceOggVorbis",
            ),
        }
    }
}

fn require_class(selection: &Selection<'_>, allowed: &[&str], expected: &str) -> Option<String> {
    match &selection.file {
        None => Some("no file is selected".to_owned()),
        Some(file) if allowed.contains(&file.class) => None,
        Some(file) => Some(format!("requires {expected}, not {}", file.class)),
    }
}

/// An action the palette runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Pick a client folder.
    OpenFolder,
    /// Pick one archive.
    OpenArchive,
    /// Pick a translation.
    OpenTranslation,
    /// List the client's archives again, for those a patch added.
    Rescan,
    /// Clear the tree's filters.
    ClearFilters,
    /// Show the Tree and put the cursor in its Search field.
    FindPath,
    /// Show a pane.
    Show(Pane),
    /// Show the stage chosen in the 3D pane again.
    ShowStage,
    /// Copy the selected file's text.
    CopyText,
    /// Copy a command line acting on the selection.
    Copy(Cli),
    /// Export the selected resource, active view, or client catalogue.
    Export(ExportAction),
    /// Import an external document or media asset into the edit buffer.
    Import(ImportAction),
}

/// A key and the modifiers held with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    /// Ctrl (Cmd on a Mac) held.
    pub command: bool,
    /// Shift held.
    pub shift: bool,
    /// Alt held.
    pub alt: bool,
    /// The key's name: a letter, a digit or `F5`.
    pub key: &'static str,
}

impl Shortcut {
    const fn ctrl(key: &'static str) -> Self {
        Self {
            command: true,
            shift: false,
            alt: false,
            key,
        }
    }

    const fn ctrl_shift(key: &'static str) -> Self {
        Self {
            command: true,
            shift: true,
            alt: false,
            key,
        }
    }

    const fn alt(key: &'static str) -> Self {
        Self {
            command: false,
            shift: false,
            alt: true,
            key,
        }
    }

    const fn alone(key: &'static str) -> Self {
        Self {
            command: false,
            shift: false,
            alt: false,
            key,
        }
    }

    /// The shortcut as the palette writes it: `Ctrl+Shift+O`.
    pub fn text(self) -> String {
        let mut text = String::new();
        for (held, name) in [
            (self.command, "Ctrl+"),
            (self.shift, "Shift+"),
            (self.alt, "Alt+"),
        ] {
            if held {
                text.push_str(name);
            }
        }
        text.push_str(self.key);
        text
    }
}

/// The panes the palette shows, in the order of their Alt shortcuts.
pub const PANES: [Pane; 12] = [
    Pane::Tree,
    Pane::Objects,
    Pane::Text,
    Pane::Picture,
    Pane::Model,
    Pane::Sound,
    Pane::Fields,
    Pane::Hex,
    Pane::Dependencies,
    Pane::Table,
    Pane::Inspector,
    Pane::Changes,
];

const PANE_KEYS: [&str; 12] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "T", "I", "C"];

impl Action {
    /// Every action, in the palette's order.
    pub fn all() -> Vec<Self> {
        let mut all = vec![
            Self::OpenFolder,
            Self::OpenArchive,
            Self::OpenTranslation,
            Self::Rescan,
            Self::ClearFilters,
            Self::FindPath,
        ];
        all.extend(PANES.map(Self::Show));
        all.extend([Self::ShowStage, Self::CopyText]);
        all.extend(
            [
                Cli::Fields,
                Cli::GuiDeps,
                Cli::StageDeps,
                Cli::StageExport,
                Cli::EnemyExport,
                Cli::NpcExport,
            ]
            .map(Self::Copy),
        );
        all.extend(ExportAction::ALL.map(Self::Export));
        all.extend(ImportAction::ALL.map(Self::Import));
        all
    }

    /// The action's name in the palette.
    pub fn name(self) -> String {
        match self {
            Self::OpenFolder => "Open client folder".to_owned(),
            Self::OpenArchive => "Open archive".to_owned(),
            Self::OpenTranslation => "Open translation".to_owned(),
            Self::Rescan => "Rescan the client folder".to_owned(),
            Self::ClearFilters => "Clear filters".to_owned(),
            Self::FindPath => "Find a path in the tree".to_owned(),
            Self::Show(pane) => format!("Show {}", pane.title()),
            Self::ShowStage => "Show the stage in 3D".to_owned(),
            Self::CopyText => "Copy text".to_owned(),
            Self::Copy(cli) => format!("Copy command: {}", cli.verb()),
            Self::Export(export) => export.name().to_owned(),
            Self::Import(import) => import.name().to_owned(),
        }
    }

    /// The keys that run the action, where it has some.
    pub fn shortcut(self) -> Option<Shortcut> {
        match self {
            Self::OpenFolder => Some(Shortcut::ctrl("O")),
            Self::OpenArchive => Some(Shortcut::ctrl_shift("O")),
            Self::Rescan => Some(Shortcut::alone("F5")),
            Self::FindPath => Some(Shortcut::ctrl("F")),
            Self::CopyText => Some(Shortcut::ctrl_shift("C")),
            Self::Show(pane) => PANES
                .iter()
                .position(|shown| *shown == pane)
                .and_then(|at| PANE_KEYS.get(at))
                .map(|key| Shortcut::alt(key)),
            Self::OpenTranslation
            | Self::ClearFilters
            | Self::ShowStage
            | Self::Copy(_)
            | Self::Export(_)
            | Self::Import(_) => None,
        }
    }

    /// Why the action does not apply to `selection`; `None` where it does.
    pub fn refusal(self, selection: &Selection<'_>) -> Option<String> {
        let refused = |why: &str| Some(why.to_owned());
        match self {
            Self::OpenFolder | Self::OpenArchive | Self::OpenTranslation => None,
            Self::Rescan => match &selection.client {
                None => refused("no client is open"),
                Some(client) if client.rom.is_none() => {
                    refused("one archive is open: there is no folder to rescan")
                }
                Some(_) => None,
            },
            Self::ClearFilters => (!selection.filtered).then(|| "no filter is set".to_owned()),
            Self::FindPath => selection
                .client
                .is_none()
                .then(|| "no client is open".to_owned()),
            Self::Show(pane) => pane_refusal(pane, selection),
            Self::ShowStage => {
                (selection.stage == StageShown::None).then(|| "no stage is chosen".to_owned())
            }
            Self::CopyText => match &selection.file {
                None => refused("no file is selected"),
                Some(_) if !selection.text_read => refused("the file's text is not read yet"),
                Some(_) => None,
            },
            Self::Copy(cli) => cli.line(selection).err(),
            Self::Export(export) => export.refusal(selection),
            Self::Import(import) => import.refusal(selection),
        }
    }
}

/// Why `pane` does not show for `selection`.
fn pane_refusal(pane: Pane, selection: &Selection<'_>) -> Option<String> {
    if pane == Pane::Changes || !tabs::CONTENT.contains(&pane) {
        return None;
    }
    if selection.stage == StageShown::Shown && pane == Pane::Model {
        return None;
    }
    let Some(file) = &selection.file else {
        return Some("no file is selected".to_owned());
    };
    let applicable = if selection.stage == StageShown::Shown {
        tabs::applies(Some(Family::Mesh), pane)
    } else {
        tabs::applies_class(Some(file.class), pane)
    };
    (!applicable).then(|| {
        let shows = match pane {
            Pane::Picture => "textures, fonts and screens",
            Pane::Model => "models, collisions and stages",
            Pane::Sound => "waves, streams and banks",
            Pane::Table => "message, parameter and XFS tables",
            Pane::Inspector => "shaders, materials and effects",
            _ => "other files",
        };
        format!("the {} tab shows {shows}, not {}", pane.title(), file.class)
    })
}

impl Cli {
    /// The command, as the palette names it.
    pub const fn verb(self) -> &'static str {
        match self {
            Self::Fields => "fields",
            Self::GuiDeps => "gui deps",
            Self::StageDeps => "stage deps",
            Self::StageExport => "stage export",
            Self::EnemyExport => "enemy export",
            Self::NpcExport => "npc export",
        }
    }

    /// The command line acting on `selection`.
    ///
    /// # Errors
    ///
    /// Why the command does not apply to the selection.
    pub fn line(self, selection: &Selection<'_>) -> Result<String, String> {
        const TOOL: &str = "ddon-client-explorer";
        if self == Self::Fields {
            let file = selection.file.as_ref().ok_or("no file is selected")?;
            return Ok(format!("{TOOL} fields {}", file.class));
        }
        let client = selection.client.as_ref().ok_or("no client is open")?;
        let rom = client
            .rom
            .ok_or("one archive is open: the command reads a client folder")?;
        let folder = format!("--client \"{rom}\"");
        match self {
            Self::Fields => Err("no file is selected".to_owned()),
            Self::GuiDeps => {
                let file = selection.file.as_ref().ok_or("no file is selected")?;
                if file.class != "rGUI" {
                    return Err(format!(
                        "gui deps reads a screen (rGUI), not {}",
                        file.class
                    ));
                }
                Ok(format!(
                    "{TOOL} gui deps \"{}\" --archive \"{}\" {folder}",
                    file.path, file.archive
                ))
            }
            Self::StageDeps | Self::StageExport => {
                let id = selection.object_of(Kind::Stage, "stage")?;
                Ok(if self == Self::StageDeps {
                    format!("{TOOL} stage deps {id} {folder}")
                } else {
                    format!("{TOOL} stage export {id} {folder} --out stage{id}")
                })
            }
            Self::EnemyExport => {
                let id = selection.object_of(Kind::Enemy, "enemy")?;
                Ok(format!("{TOOL} enemy export {id} {folder} --out enemy{id}"))
            }
            Self::NpcExport => {
                let id = selection.object_of(Kind::Npc, "NPC")?;
                Ok(format!("{TOOL} npc export {id} {folder} --out npc{id}"))
            }
        }
    }
}

/// The client open, as the palette's actions see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientShown<'a> {
    /// The client folder's `rom` folder, as the commands' `--client` takes it; `None` for one
    /// archive.
    pub rom: Option<&'a str>,
}

/// The file selected, as the palette's actions see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileShown<'a> {
    /// Its class.
    pub class: &'a str,
    /// Its path in its archive, `\` between folders, without the extension.
    pub path: &'a str,
    /// The archive that holds it.
    pub archive: &'a str,
}

/// The stage chosen, as the palette's actions see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StageShown {
    /// No stage is chosen, or its plan is not made.
    #[default]
    None,
    /// A stage is planned, and the 3D pane shows the file selected.
    Chosen,
    /// The 3D pane shows the stage planned.
    Shown,
}

/// What the palette's actions act on: the client, the file selected, the object chosen and
/// what the window shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection<'a> {
    /// The client open.
    pub client: Option<ClientShown<'a>>,
    /// The file selected.
    pub file: Option<FileShown<'a>>,
    /// The object chosen in the Objects pane: its kind and id.
    pub object: Option<(Kind, &'a str)>,
    /// The stage chosen in the Objects pane, and whether the 3D pane shows it.
    pub stage: StageShown,
    /// Whether a filter of the tree is set.
    pub filtered: bool,
    /// Whether the selected file's text is read.
    pub text_read: bool,
}

impl Selection<'_> {
    /// The id of the object chosen, where it is of `kind` (named `what`).
    fn object_of(&self, kind: Kind, what: &str) -> Result<String, String> {
        match self.object {
            Some((chosen, id)) if chosen == kind => Ok(id.to_owned()),
            Some((chosen, _)) => Err(format!(
                "the command takes one of the {}, and the object chosen is one of the {}",
                kind.title(),
                chosen.title()
            )),
            None => Err(format!("no {what} is chosen in the Objects pane")),
        }
    }
}

/// What a query lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Actions, objects and paths.
    Everything,
    /// Actions alone (`>`).
    Actions,
    /// Game objects alone (`＠` or `@`).
    Objects,
}

/// The mode a query asks for, and the text it searches for.
pub fn mode(query: &str) -> (Mode, &str) {
    let query = query.trim_start();
    if let Some(rest) = query.strip_prefix('>') {
        (Mode::Actions, rest.trim_start())
    } else if let Some(rest) = query.strip_prefix('＠').or_else(|| query.strip_prefix('@')) {
        (Mode::Objects, rest.trim_start())
    } else {
        (Mode::Everything, query)
    }
}

/// One item of the palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// An action.
    Action(Action),
    /// A game object, by its place in the catalogue.
    Object(usize),
    /// A record of the tree, by its place in its entries.
    Path(usize),
}

/// The items run most recently, the latest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recent {
    items: Vec<Item>,
}

impl Recent {
    /// How many items it keeps.
    pub const KEPT: usize = 20;

    /// Takes `item` as run now.
    pub fn ran(&mut self, item: Item) {
        self.items.retain(|kept| *kept != item);
        self.items.insert(0, item);
        self.items.truncate(Self::KEPT);
    }

    /// Forgets the objects and paths, whose places belong to the client that was open.
    pub fn forget_client(&mut self) {
        self.items.retain(|item| matches!(item, Item::Action(_)));
    }

    /// The place of `item` among the recent, `None` for an item not run lately.
    fn place(&self, item: Item) -> Option<usize> {
        self.items.iter().position(|kept| *kept == item)
    }
}

/// One line of the palette: the item, its name, its shortcut, and why it does not run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The item.
    pub item: Item,
    /// Its name.
    pub name: String,
    /// Its shortcut, written out.
    pub shortcut: Option<String>,
    /// Why it does not run, where it does not.
    pub refused: Option<String>,
}

/// What the palette searches through, beside the actions: the game objects' and the paths'
/// names, each with its place.
pub struct Searched<O, P>
where
    O: Iterator<Item = (usize, String)>,
    P: Iterator<Item = (usize, String)>,
{
    /// The game objects, by their place in the catalogue, each with its kind and label.
    pub objects: O,
    /// The paths, `/` between folders and the extension, by their place in the tree's
    /// entries.
    pub paths: P,
}

/// A line's rank: its place among the recent, whether its name does not begin with the
/// query's text, the name's length, and the name in lower case.
type Rank = (usize, bool, usize, String);

/// The lines whose name holds every whitespace-separated term of the query's text in any
/// case, as its mode lists them: the recent first, then those beginning with the first term,
/// then the shorter names, then by name; at most `limit` of them.
pub fn matches<O, P>(
    query: &str,
    selection: &Selection<'_>,
    searched: Searched<O, P>,
    recent: &Recent,
    limit: usize,
) -> Vec<Line>
where
    O: Iterator<Item = (usize, String)>,
    P: Iterator<Item = (usize, String)>,
{
    let (mode, text) = mode(query);
    let text = text.to_lowercase();
    let terms: Vec<&str> = text.split_whitespace().collect();
    let first = terms.first().copied();
    let mut ranked: Vec<(Rank, Item, String)> = Vec::new();
    let mut rank = |name: &str, item: Item| {
        let lower = name.to_lowercase();
        if terms.iter().all(|term| lower.contains(term)) {
            let starts = first.is_none_or(|head| lower.starts_with(head));
            let key = (
                recent.place(item).unwrap_or(usize::MAX),
                !starts,
                lower.len(),
                lower,
            );
            ranked.push((key, item, name.to_owned()));
        }
    };
    if mode != Mode::Objects {
        for action in Action::all() {
            rank(&action.name(), Item::Action(action));
        }
    }
    if mode != Mode::Actions {
        for (at, name) in searched.objects {
            rank(&name, Item::Object(at));
        }
    }
    if mode == Mode::Everything {
        for (at, name) in searched.paths {
            rank(&name, Item::Path(at));
        }
    }
    ranked.sort_by(|a, b| a.0.cmp(&b.0));
    ranked
        .into_iter()
        .take(limit)
        .map(|(_, item, name)| {
            let (shortcut, refused) = match item {
                Item::Action(action) => (
                    action.shortcut().map(Shortcut::text),
                    action.refusal(selection),
                ),
                Item::Object(_) | Item::Path(_) => (None, None),
            };
            Line {
                item,
                name,
                shortcut,
                refused,
            }
        })
        .collect()
}
