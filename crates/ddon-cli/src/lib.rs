//! `ddon-client-explorer`'s commands, run over arguments and an output so the binary only
//! forwards: data goes to the output (stdout), diagnostics to stderr.

mod archive_input;
mod enemy;
mod event;
mod export;
mod extract;
mod find;
mod font;
mod gui;
mod index;
mod inputs;
mod map;
mod navmesh;
mod npc;
mod pack;
mod render;
mod savedata;
mod shader;
mod sound;
mod stage;
mod text_form;
mod texture;

use clap::{Args, Parser, Subcommand};
use ddon_client::container::Recompression;
use ddon_client::{BuildNumber, ClientBuild, Layout};
use ddon_client_fs::ClientFolder;
use ddon_client_fs::verify::{self, Entries, Files, VerifyError};
use ddon_export::scene;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;

/// Shared optional `--client` flag: absent, bare (`DDON_CLIENT_DIR`), or a folder.
#[derive(Args, Clone, Debug, Default)]
pub(crate) struct ClientFlag {
    /// Looks an entry path that is not a local file up in the client's archives: the client
    /// folder (its native folder or `rom`), or without a value the one `DDON_CLIENT_DIR` names.
    #[arg(short = 'c', long, num_args = 0..=1, visible_alias = "rom")]
    #[expect(
        clippy::option_option,
        reason = "clap's form of a flag with an optional value: absent, bare, or a folder"
    )]
    pub(crate) client: Option<Option<PathBuf>>,
}

impl ClientFlag {
    pub(crate) fn as_ref(&self) -> Option<&Option<PathBuf>> {
        self.client.as_ref()
    }

    pub(crate) fn is_some(&self) -> bool {
        self.client.is_some()
    }

    pub(crate) fn is_none(&self) -> bool {
        self.client.is_none()
    }
}

mod camera;
mod catalog;
mod collision;
mod names;
use ddon_export::document;
mod fields;
mod modding;
mod model;
mod motion;

const GROUPED_HELP: &str = "\
Modding:
  mod        Build, initialize, update, check, or diff a mod
  extract    Inflate archive entries into folders and manifests for `pack`
  pack       Write an archive from an extracted folder and its manifest
  replace    Write an archive with one entry's content replaced by a file's
  export     Export schema-readable files as JSON or YAML documents
  import     Write exported JSON or YAML documents back to binary files
  check      Validate exported JSON or YAML documents in memory

3D & Scenes:
  model      Convert models to glTF and back
  render     Draw a model or glTF document into a PNG image
  motion     Convert motion lists to glTF animations and back
  camera     Convert camera lists to glTF cameras and back
  collision  Convert collision meshes and object collisions to glTF and back
  navmesh    Convert navigation meshes to glTF and back
  stage      Inspect, export, or import a stage through the client's archives
  npc        Export an NPC as the game draws it, from the client's archives
  enemy      Export an enemy with its motions, from the client's archives
  event      List, resolve, or export client events

2D, GUI & Audio:
  texture    Convert rTexture files to DDS or PNG, and back
  font       Convert GUI and browser fonts to BMFont descriptors with PNG pages, and back
  gui        Inspect, render, export, or import GUI screens
  map        Export stitched 2D floor maps to PNG with optional markers
  sound      Convert sound waves to WAV or FLAC, and back
  shader     Extract, pack, replace, or translate shader package programs

Inspection & Server:
  find       Search the client's archive index for matching entries [aliases: list]
  client     Print the client folder this run would read, or why there is none
  layouts    Print the client layouts every reader and writer takes
  fields     Print each class's field table from the schema
  catalog    Export or check the server's catalogue of static tables
  names      Export or compare the names of the client's ids
  index      Index every archive's table under the client's `rom` folder
  verify     Read, write back, and compare loose files and archives
  help       Print this message or the help of the given subcommand(s)";

/// Reads, writes and exports the files of a Dragon's Dogma Online client folder.
#[derive(Parser, Debug)]
#[command(
    name = "ddon-client-explorer",
    version,
    help_template = "{before-help}{about-with-newline}\n{usage-heading} {usage}\n\n{after-help}\n\nOptions:\n{options}",
    after_help = GROUPED_HELP
)]
struct Cli {
    /// The client build the files are of, as the client folder's `dlinfo/versionlist` records
    /// it (`02030004`): refused where it disagrees with the client folder's.
    #[arg(long, global = true)]
    client_build: Option<BuildNumber>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Build a mod's archives from its edited files, initialize or update a mod manifest, check
    /// the built archives against the mod and the client, or write the mod that rebuilds edited
    /// archives.
    #[command(next_help_heading = "Modding")]
    Mod(modding::ModArgs),
    /// Inflate every archive entry under a folder, or of one archive, into another folder:
    /// one folder per archive, and beside it the archive's manifest for `pack`.
    Extract(extract::ExtractArgs),
    /// Write an archive from an extracted folder and its manifest: each entry's file
    /// compressed the client's way, the archive laid out again under the manifest's cipher.
    /// Lists each entry it cannot build and each file no entry lists, and exits 1 on any.
    Pack(pack::PackArgs),
    /// Write an archive with one entry's content replaced by a file's, laid out again under
    /// its own cipher.
    Replace(pack::ReplaceArgs),
    /// Write each file of a class the schema reads as a JSON or YAML document naming its class
    /// and layout (a texture's pixels in a sidecar file); then list the documents per class
    /// and each file that failed.
    Export(export::ExportArgs),
    /// Write each document `export` wrote back to its file, byte for byte; then list the files
    /// per class and each document that failed.
    Import(export::ImportArgs),
    /// Read each document and write its file in memory only, through every check the writer
    /// makes; then print how many documents are clean, and each problem with the place in the
    /// document it is at. Exits 1 when a document has one.
    Check(export::CheckArgs),

    /// Convert models to glTF.
    #[command(subcommand, next_help_heading = "3D & Scenes")]
    Model(model::ModelCommand),
    /// Draw a model or a glTF document into a PNG image, through a camera fitted to its bounds.
    Render(render::RenderArgs),
    /// Convert motion lists to glTF animations and back.
    #[command(subcommand)]
    Motion(motion::MotionCommand),
    /// Convert camera lists to glTF cameras and back.
    #[command(subcommand)]
    Camera(camera::CameraCommand),
    /// Convert collision meshes and object collisions to glTF.
    #[command(subcommand)]
    Collision(collision::CollisionCommand),
    /// Convert navigation meshes to glTF and back.
    #[command(subcommand)]
    Navmesh(navmesh::NavmeshCommand),
    /// A stage's dependency tree through the client's archives.
    #[command(subcommand)]
    Stage(stage::StageCommand),
    /// Export a non-player character as the game draws it, from the client's archives alone.
    #[command(subcommand)]
    Npc(npc::NpcCommand),
    /// Write the PC client's local save files as JSON documents and back.
    #[command(subcommand)]
    Savedata(savedata::SavedataCommand),
    /// Export an enemy as the game draws it when it appears, with its motions, from the
    /// client's archives alone.
    #[command(subcommand)]
    Enemy(enemy::EnemyCommand),
    /// List the client's events and their archives, or resolve an event's dependencies.
    #[command(subcommand)]
    Event(event::EventCommand),

    /// Convert rTexture files to DDS, or to PNG with the channel transform MT's own formats
    /// need; then list the converted files per format and each that failed.
    #[command(next_help_heading = "2D, GUI & Audio")]
    Texture(texture::TextureArgs),
    /// Convert GUI and browser fonts to BMFont descriptors with PNG pages, and back.
    #[command(subcommand)]
    Font(font::FontCommand),
    /// A screen's dependency tree through the client's archives.
    #[command(subcommand)]
    Gui(gui::GuiCommand),
    /// Export stitched 2D floor maps to PNG with optional spot and point markers.
    #[command(subcommand)]
    Map(map::MapCommand),
    /// Convert sound waves to WAV or FLAC; then list the converted files per encoding and each
    /// that failed.
    Sound(sound::SoundArgs),
    /// A shader package's programs as files, with their constants and disassembly, and back.
    Shader(shader::ShaderArgs),

    /// Search the client's archive index for matching entries (`<archive>\t<entry>\t<class>\t<size>`).
    #[command(visible_alias = "list", next_help_heading = "Inspection & Server")]
    Find(find::FindArgs),
    /// Print the client folder this run would read, or why there is none.
    Client {
        /// The folder; without it, the `DDON_CLIENT_DIR` environment variable's.
        #[arg(long, visible_alias = "client")]
        dir: Option<PathBuf>,
    },
    /// Print the client layouts every reader and writer takes, one per line.
    Layouts,
    /// Print each class's field table from the schema: each field's record, name, type, offset
    /// and width in both layouts, its order in the file and the source it is cited to.
    Fields(fields::FieldsArgs),
    /// The server's catalogue of the client's static tables, read in place from the archives.
    #[command(subcommand)]
    Catalog(catalog::CatalogCommand),
    /// The names of the client's ids, a row per id with the message that names it.
    #[command(subcommand)]
    Names(names::NamesCommand),
    /// Index every archive's table under the client's `rom` folder, reading each archive's
    /// first bytes only, and print the archives, the records, the records a resource tree
    /// lists (those whose extension a class in the catalog has) and each extension it leaves
    /// out, with its count.
    Index(index::IndexArgs),
    /// Read, write back and compare every loose file of each class the schema knows and every
    /// archive, and report per class and per archive format: files, read, round-tripped, the
    /// first failure; then the archives' entries and what each check found. Exits 1 when a
    /// file did not round-trip or an archive has a finding.
    Verify {
        /// The client's native folder (`nativePC`) or its `rom` folder, either of which walks
        /// the whole native folder: `rom` and the folders beside it (`sa`, `sound`, `system`,
        /// `usershader`, `movie`); or any folder under `rom`, which walks that folder alone.
        rom: PathBuf,
        /// The layout the files are in.
        #[arg(long, default_value = "pc")]
        layout: Layout,
        /// Also deflate every archive entry's content again and count the entries whose
        /// stored stream comes back; the others are listed as `kept`.
        #[arg(long)]
        recompress: bool,
        /// Also read every archive entry by its class, write it back and compare, and report
        /// per class the way the loose files are; the lead numbers then count the entries too.
        #[arg(long)]
        entries: bool,
    },
}

/// Why a run did not finish.
#[derive(Debug)]
pub enum Failure {
    /// The arguments did not parse, or asked for help or the version: clap prints it and
    /// picks the exit code.
    Usage(clap::Error),
    /// Writing the output failed.
    Output(io::Error),
    /// Listing or reading the input folder failed.
    Input(io::Error),
    /// The container layer refused its own setup (the cipher key).
    Container(ddon_client::container::ContainerError),
    /// A class name no class the schema reads has.
    UnknownClass(String),
    /// An input this run cannot use, with the reason: an archive that does not read, an entry
    /// it does not have, a manifest that does not parse.
    Refused(String),
    /// The run finished and found this many problems, which its output lists.
    Findings(usize),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Usage(error) => write!(f, "{error}"),
            Self::Output(error) => write!(f, "writing the output failed: {error}"),
            Self::Input(error) => write!(f, "reading the input failed: {error}"),
            Self::Container(error) => write!(f, "{error}"),
            Self::UnknownClass(name) => write!(f, "no class `{name}` is one the schema reads"),
            Self::Refused(what) => write!(f, "{what}"),
            Self::Findings(count) => write!(f, "{count} findings, listed in the output"),
        }
    }
}

impl From<VerifyError> for Failure {
    fn from(error: VerifyError) -> Self {
        match error {
            VerifyError::Input(error) => Self::Input(error),
            VerifyError::Container(error) => Self::Container(error),
        }
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Output(error)
    }
}

/// The client folder a run uses when no `--dir` names one, resolved by the caller so a test
/// never reads the process's environment.
pub struct Context {
    /// The folder `DDON_CLIENT_DIR` names (`ClientFolder::from_env`).
    pub client_from_env: ClientFolder,
    /// How to tell a directory, for `--dir`.
    pub is_dir: fn(&std::path::Path) -> bool,
    /// The files `verify` and the commands that list a folder read.
    pub files: Files,
    /// Opens the renderer `render` draws with (`ddon_render::Renderer::new` on the system's
    /// adapter); its refusal is the command's.
    pub renderer: fn() -> Result<ddon_render::Renderer, ddon_render::Unavailable>,
}

/// Runs the command `args` names (the program name first), writing its data to `out`.
pub fn run<I, T>(args: I, context: &Context, out: &mut impl Write) -> Result<(), Failure>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let cli = Cli::try_parse_from(args).map_err(Failure::Usage)?;
    let given = cli.client_build;
    if given.is_some() {
        folder_build(&context.client_from_env, given, context.files.read)?;
    }
    match cli.command {
        Command::Client { dir } => {
            let folder = match dir {
                Some(dir) => ClientFolder::resolve(Some(dir.into_os_string()), context.is_dir),
                None => context.client_from_env.clone(),
            };
            match folder {
                ClientFolder::Available(dirs) => writeln!(
                    out,
                    "available {} (native folder {})",
                    dirs.rom.display(),
                    dirs.native.display()
                )?,
                ClientFolder::Unavailable(reason) => writeln!(out, "unavailable: {reason}")?,
            }
        }
        Command::Layouts => {
            for layout in Layout::ALL {
                writeln!(out, "{layout}")?;
            }
        }
        Command::Extract(args) => extract::run(&args, out)?,
        Command::Pack(args) => pack::pack(&args, out)?,
        Command::Replace(args) => pack::replace(&args, out)?,
        Command::Mod(args) => modding::run(&args, context, given, out)?,
        Command::Texture(args) => texture::run(&args, context, out)?,
        Command::Export(args) => export::export(&args, given, out)?,
        Command::Import(args) => export::import(&args, out)?,
        Command::Check(args) => export::check(&args, out)?,
        Command::Sound(args) => sound::run(&args, context, out)?,
        Command::Shader(args) => shader::run(&args, context, out)?,
        Command::Font(command) => font::run(&command, context, out)?,
        Command::Model(command) => model::run(&command, context, out)?,
        Command::Render(args) => render::run(&args, context, out)?,
        Command::Motion(command) => motion::run(&command, context, out)?,
        Command::Camera(command) => camera::run(&command, context, out)?,
        Command::Collision(command) => collision::run(&command, out)?,
        Command::Navmesh(command) => navmesh::run(&command, context, out)?,
        Command::Event(command) => event::run(&command, context, out)?,
        Command::Stage(command) => stage::run(&command, context, given, out)?,
        Command::Gui(command) => gui::run(&command, context, out)?,
        Command::Map(command) => map::run(&command, context, out)?,
        Command::Npc(command) => npc::run(&command, context, out)?,
        Command::Savedata(command) => savedata::run(&command, out)?,
        Command::Enemy(command) => enemy::run(&command, context, out)?,
        Command::Fields(args) => fields::run(&args, out)?,
        Command::Find(args) => find::run(&args, context, out)?,
        Command::Index(args) => index::run(&args, context, out)?,
        Command::Catalog(command) => catalog::run(&command, context, out)?,
        Command::Names(command) => names::run(&command, context, out)?,
        Command::Verify {
            rom,
            layout,
            recompress,
            entries,
        } => verify_command(rom, layout, recompress, entries, given, context, out)?,
    }
    Ok(())
}

fn verify_command(
    rom: PathBuf,
    layout: Layout,
    recompress: bool,
    entries: bool,
    given: Option<BuildNumber>,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let recompression = if recompress {
        Recompression::Measure
    } else {
        Recompression::Skip
    };
    let entries = if entries {
        Entries::ReadByClass
    } else {
        Entries::Skip
    };
    let (folder, build) = match ClientFolder::resolve(Some(rom.clone().into()), context.is_dir) {
        ClientFolder::Available(dirs) => {
            let detected = dirs
                .build(context.files.read, given)
                .map_err(|error| Failure::Refused(build_refusal(&error)))?;
            let build = ClientBuild {
                platform: ddon_client::Platform::of(layout),
                number: detected.number,
            };
            (dirs.native, build)
        }
        ClientFolder::Unavailable(_) => (
            rom,
            ClientBuild {
                platform: ddon_client::Platform::of(layout),
                number: given,
            },
        ),
    };
    let ctx = ddon_client::core::ReadContext::new(build);
    let report = if std::ptr::fn_addr_eq(
        context.files.walk,
        ddon_client_fs::walk as fn(&std::path::Path) -> io::Result<Vec<PathBuf>>,
    ) {
        verify::report_with_sizes_in(
            &folder,
            ctx,
            recompression,
            entries,
            &context.files,
            |path| std::fs::metadata(path).map(|meta| meta.len()),
        )?
    } else {
        verify::report_in(&folder, ctx, recompression, entries, &context.files)?
    };
    verify::print(&report, out)?;
    fields::print_editable_with_files(&report, out)?;
    match report.failures() {
        0 => Ok(()),
        failures => Err(Failure::Findings(failures)),
    }
}

/// Whether this program has the command `route` names: its subcommands' names from the top,
/// separated by spaces (`model import`).
pub(crate) fn serves(route: &str) -> bool {
    let mut command = <Cli as clap::CommandFactory>::command();
    let mut names = route.split_whitespace().peekable();
    if names.peek().is_none() {
        return false;
    }
    for name in names {
        match command.find_subcommand(name) {
            Some(subcommand) => command = subcommand.clone(),
            None => return false,
        }
    }
    true
}

/// The build of the client folder `folder`, its `dlinfo/versionlist` read through `read`, with
/// the build `given` by `--client-build`; `None` where no folder is available. Refused, naming
/// the flag, where the two disagree.
pub(crate) fn folder_build(
    folder: &ClientFolder,
    given: Option<BuildNumber>,
    read: fn(&std::path::Path) -> io::Result<Vec<u8>>,
) -> Result<Option<ClientBuild>, Failure> {
    folder
        .build(read, given)
        .map_err(|error| Failure::Refused(build_refusal(&error)))
}

/// The build of the client folder `dirs`, as [`folder_build`] gives it with no build given.
pub(crate) fn client_build(dirs: &ddon_client_fs::ClientDirs) -> Result<ClientBuild, Failure> {
    dirs.build(|path| std::fs::read(path), None)
        .map_err(|error| Failure::Refused(build_refusal(&error)))
}

/// Why a client folder's build is refused, naming `--client-build` where it disagrees.
fn build_refusal(error: &ddon_client_fs::BuildError) -> String {
    match error {
        ddon_client_fs::BuildError::Disagrees { given, recorded } => format!(
            "--client-build {given} disagrees with the client folder's {}, {recorded}",
            ddon_client_fs::VERSION_LIST
        ),
        ddon_client_fs::BuildError::Malformed(_) => error.to_string(),
    }
}

/// The build `--client-build` gives, as a mod's manifest names it; refused, naming the
/// command, without one.
pub(crate) fn required_build(given: Option<BuildNumber>, command: &str) -> Result<String, Failure> {
    given.map(|build| build.to_string()).ok_or_else(|| {
        Failure::Refused(format!(
            "{command} needs --client-build, the build the mod is made for"
        ))
    })
}

/// An archive's name under `rom` as an argument gives its path: its parts joined by `/`.
pub(crate) fn archive_name(path: &std::path::Path) -> String {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}
