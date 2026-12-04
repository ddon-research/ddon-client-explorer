//! `ddon-client-explorer`'s commands, run over arguments and an output so the binary only
//! forwards: data goes to the output (stdout), diagnostics to stderr.

// Test code fails by panicking; these leave with the tests when they move to `tests/`.
#![cfg_attr(
    test,
    expect(
        clippy::unreachable,
        clippy::unwrap_in_result,
        reason = "test code fails by panicking"
    )
)]

mod enemy;
mod event;
mod export;
mod extract;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod font;
mod gltf_builder;
mod gltf_read;
mod index;
mod inputs;
mod npc;
mod pack;
mod render;
mod scene;
mod shader;
mod sound;
mod stage;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod texture;

use crate::verify::Entries;
use clap::{Parser, Subcommand};
use ddon_client::container::Recompression;
use ddon_client::{BuildNumber, ClientBuild, Layout};
use ddon_client_fs::ClientFolder;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;

#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod camera;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod collision;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod document;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod fields;
pub mod modding;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod model;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod motion;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod verify;

/// Reads, writes and exports the files of a Dragon's Dogma Online client folder.
#[derive(Parser, Debug)]
#[command(name = "ddon-client-explorer", version)]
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
    /// Print the client folder this run would read, or why there is none.
    Client {
        /// The folder; without it, the `DDON_CLIENT_DIR` environment variable's.
        #[arg(long)]
        dir: Option<PathBuf>,
    },
    /// Print the client layouts every reader and writer takes, one per line.
    Layouts,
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
    /// Build a mod's archives from its edited files, check the built archives against the
    /// mod and the client, or write the mod that rebuilds edited archives.
    Mod(modding::ModArgs),
    /// Convert rTexture files to DDS, or to PNG with the channel transform MT's own formats
    /// need; then list the converted files per format and each that failed.
    Texture(texture::TextureArgs),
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
    /// Convert GUI and browser fonts to BMFont descriptors with PNG pages, and back.
    #[command(subcommand)]
    Font(font::FontCommand),
    /// Convert models to glTF.
    #[command(subcommand)]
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
    /// A stage's dependency tree through the client's archives.
    #[command(subcommand)]
    Stage(stage::StageCommand),
    /// Export a non-player character as the game draws it, from the client's archives alone.
    #[command(subcommand)]
    Npc(npc::NpcCommand),
    /// Export an enemy as the game draws it when it appears, with its motions, from the
    /// client's archives alone.
    #[command(subcommand)]
    Enemy(enemy::EnemyCommand),
    /// List the client's events and their archives.
    #[command(subcommand)]
    Event(event::EventCommand),
    /// Convert sound waves to WAV or FLAC; then list the converted files per encoding and each
    /// that failed.
    Sound(sound::SoundArgs),
    /// A shader package's programs as files, with their constants and disassembly, and back.
    Shader(shader::ShaderArgs),
    /// Print each class's field table from the schema: each field's record, name, type, offset
    /// and width in both layouts, its order in the file and the source it is cited to.
    Fields(fields::FieldsArgs),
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
    /// The files `verify` reads.
    pub files: verify::Files,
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
        Command::Texture(args) => texture::run(&args, out)?,
        Command::Export(args) => export::export(&args, given, out)?,
        Command::Import(args) => export::import(&args, out)?,
        Command::Check(args) => export::check(&args, out)?,
        Command::Sound(args) => sound::run(&args, out)?,
        Command::Shader(args) => shader::run(&args, out)?,
        Command::Font(command) => font::run(&command, out)?,
        Command::Model(command) => model::run(&command, context, out)?,
        Command::Render(args) => render::run(&args, context, out)?,
        Command::Motion(command) => motion::run(&command, out)?,
        Command::Camera(command) => camera::run(&command, out)?,
        Command::Collision(command) => collision::run(&command, out)?,
        Command::Event(command) => event::run(&command, context, out)?,
        Command::Stage(command) => stage::run(&command, context, given, out)?,
        Command::Npc(command) => npc::run(&command, context, out)?,
        Command::Enemy(command) => enemy::run(&command, context, out)?,
        Command::Fields(args) => fields::run(&args, out)?,
        Command::Index(args) => index::run(&args, context, out)?,
        Command::Verify {
            rom,
            layout,
            recompress,
            entries,
        } => {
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
            let folder = match ClientFolder::resolve(Some(rom.clone().into()), context.is_dir) {
                ClientFolder::Available(dirs) => dirs.native,
                ClientFolder::Unavailable(_) => rom,
            };
            let report = verify::report(&folder, layout, recompression, entries, &context.files)?;
            verify::print(&report, out)?;
            match report.failures() {
                0 => {}
                failures => return Err(Failure::Findings(failures)),
            }
        }
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::{Context, Failure, run};
    use crate::verify::Files;
    use ddon_client::Layout;
    use ddon_client::core::Resource;
    use ddon_client::tbl2::{Achievement, CAchievementData, Tbl2Body};
    use ddon_client::xfs::{AiFsm, Class, Xfs, XfsFile};
    use ddon_client_fs::{ClientFolder, Unavailable};
    use rstest::rstest;
    use std::io;
    use std::path::{Path, PathBuf};

    const CLIENT: &str = "D:/client/rom";
    const ROM: &str = "D:/rom";
    /// A folder whose every file round-trips.
    const GOOD: &str = "D:/good";
    fn context() -> Context {
        Context {
            client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
            is_dir: |path| path == Path::new(CLIENT),
            files: Files {
                walk: fake_walk,
                read: fake_read,
            },
        }
    }

    /// The fake client folder: one file of each outcome, and files no class reads.
    fn fake_walk(root: &Path) -> io::Result<Vec<PathBuf>> {
        let files: &[&str] = match root.to_str() {
            Some(ROM) => &[
                "b/good.acv",
                "a/bad.acv",
                "q.fsm",
                "unread.btb",
                "notes.txt",
                "noext",
            ],
            Some(GOOD) => &["b/good.acv", "q.fsm", "notes.txt"],
            _ => return Err(io::Error::new(io::ErrorKind::NotFound, "no such folder")),
        };
        Ok(files.iter().map(|file| root.join(file)).collect())
    }

    fn fake_read(path: &Path) -> io::Result<Vec<u8>> {
        let achievement = Achievement::V2(Tbl2Body {
            head: (),
            records: vec![CAchievementData {
                id: 5,
                target_num: 1,
                message_index: 0,
                category: 1,
                trophy: 4,
            }],
        });
        let xfs = AiFsm(XfsFile::V15(Xfs {
            minor_version: 3,
            max_object_id: 0,
            reserved: 0,
            objects: vec![],
            root: Class::Null { inst: false, id: 0 },
        }));
        let bytes = match path.file_name().and_then(|name| name.to_str()) {
            Some("good.acv") => achievement.write(Layout::Pc),
            Some("q.fsm") => xfs.write(Layout::Pc),
            Some("bad.acv") => Ok(vec![2, 0, 0, 0]),
            _ => return Err(io::Error::other("unreadable")),
        };
        Ok(bytes.expect("the fake file writes"))
    }

    #[rstest]
    #[case::the_header("class\tformat\tfiles\tread\tround trip\tlevel\tcarried\tfirst failure")]
    #[case::a_class_with_a_refused_file(
        "rAchievement\trTbl2\t2\t1\t1\tload-deep\t0\ta/bad.acv: rAchievement at byte 0x0 runs past the end"
    )]
    #[case::an_xfs_class("rAIFSM\tXFS\t1\t1\t1\tload-deep\t0\t-")]
    #[case::an_unreadable_file("rBitTable\trTbl2\t1\t0\t0\t-\t0\tunread.btb: not read: unreadable")]
    #[case::a_class_with_no_file("rAdjustParam\trTbl2\t0\t0\t0\t-\t0\t-")]
    #[case::the_totals("total\t-\t4\t2\t2\t-\t0\t-")]
    fn verify_reports_each_class(#[case] line: &str) {
        let (_, report) = outcome(&["verify", ROM], &context());
        assert!(report.lines().any(|found| found == line), "{report}");
    }

    #[rstest]
    #[case::every_file_round_trips(GOOD, None, "total\t-\t2\t2\t2\t-\t0\t-")]
    #[case::two_files_fail(ROM, Some(2), "total\t-\t4\t2\t2\t-\t0\t-")]
    fn verify_fails_when_a_file_does_not_round_trip(
        #[case] rom: &str,
        #[case] findings: Option<usize>,
        #[case] totals: &str,
    ) {
        let (result, report) = outcome(&["verify", rom], &context());
        let found = match result {
            Ok(()) => None,
            Err(Failure::Findings(found)) => Some(found),
            Err(other) => unreachable!("verify failed otherwise: {other}"),
        };
        assert_eq!(found, findings);
        assert!(report.lines().any(|found| found == totals), "{report}");
    }

    #[test]
    fn verify_of_a_folder_it_cannot_list_fails() {
        let argv = [
            "ddon-client-explorer",
            "verify",
            "D:/none",
            "--layout",
            "ps4",
        ];
        let mut out = Vec::new();
        let failed = run(argv, &context(), &mut out);
        assert!(matches!(failed, Err(Failure::Input(_))), "{failed:?}");
        assert_eq!(out, Vec::<u8>::new());
    }

    fn outcome(args: &[&str], context: &Context) -> (Result<(), Failure>, String) {
        let mut out = Vec::new();
        let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
        let result = run(argv, context, &mut out);
        (result, String::from_utf8(out).expect("the output is UTF-8"))
    }

    fn output(args: &[&str], context: &Context) -> String {
        let (result, out) = outcome(args, context);
        assert!(result.is_ok(), "{args:?} failed: {result:?}");
        out
    }

    #[rstest]
    #[case::layouts(&["layouts"], "pc\nps4\n")]
    #[case::client_unset(&["client"], "unavailable: DDON_CLIENT_DIR is not set\n")]
    #[case::client_dir(&["client", "--dir", CLIENT], "available D:/client/rom (native folder D:/client)\n")]
    #[case::client_not_a_dir(&["client", "--dir", "D:/none"], "unavailable: D:/none is not a directory\n")]
    fn a_command_prints_its_data(#[case] args: &[&str], #[case] expected: &str) {
        assert_eq!(output(args, &context()), expected);
    }

    #[test]
    fn without_dir_the_environment_folder_is_used() {
        let context = Context {
            client_from_env: ClientFolder::resolve(Some(CLIENT.into()), |path| {
                path == Path::new(CLIENT)
            }),
            ..context()
        };
        assert_eq!(
            output(&["client"], &context),
            "available D:/client/rom (native folder D:/client)\n"
        );
    }

    #[rstest]
    #[case::no_command(&[])]
    #[case::unknown_command(&["sound"])]
    #[case::texture_without_target(&["texture", "a.tex", "--out", "b"])]
    #[case::export_without_target(&["export", "a.ajp", "--out", "b"])]
    #[case::import_without_out(&["import", "a.ajp.json"])]
    #[case::sound_without_target(&["sound", "a.xsew", "--out", "b"])]
    #[case::help(&["--help"])]
    #[case::fields_in_another_form(&["fields", "--format", "csv"])]
    fn other_arguments_are_left_to_clap(#[case] args: &[&str]) {
        let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
        let mut out = Vec::new();
        assert!(matches!(
            run(argv, &context(), &mut out),
            Err(Failure::Usage(_))
        ));
        assert_eq!(out, Vec::<u8>::new());
    }

    #[rstest]
    #[case::a_member_cited_to_dwarf(
        &["fields", "rMsgSet"],
        "| 6 | `cMsgGroup` | `mGroupSerial` | `u32` | 0x0 | 4 | 0x8 | DWARF |"
    )]
    #[case::a_field_of_the_reader(
        &["fields", "rMsgSet"],
        "| 1 | `rMsgSet` | `MAGIC` | `u32` | 0x0 | 4 |  | reader |"
    )]
    #[case::a_width_per_layout(
        &["fields", "rGUIMessage"],
        "| 20 | `INDEX` | `offset` | `u32` / `u64` | 0xc / 0x10 | 4 / 8 | 0x10 | DWARF |"
    )]
    #[case::a_field_of_one_layout_after_its_neighbour(
        &["fields", "rGUIMessage"],
        "| 19 | `INDEX` | `padding` | `-` / `u32` | - / 0xc | - / 4 | 0xc | DWARF |"
    )]
    #[case::every_class(&["fields"], "## rAchievement (rTbl2)")]
    #[case::the_json_form(&["fields", "rMsgSet", "--format", "json"], "    \"class\": \"rMsgSet\",")]
    fn fields_prints_each_class_table(#[case] args: &[&str], #[case] line: &str) {
        let out = output(args, &context());
        assert!(out.lines().any(|found| found == line), "{out}");
    }

    #[test]
    fn fields_refuses_a_class_the_schema_does_not_read() {
        let (result, out) = outcome(&["fields", "rMsgSet", "rNone"], &context());
        assert!(
            matches!(&result, Err(Failure::UnknownClass(name)) if name == "rNone"),
            "{result:?}"
        );
        assert_eq!(out, "");
    }
}
