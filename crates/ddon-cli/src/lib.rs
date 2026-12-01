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

mod export;
mod extract;
mod inputs;
mod pack;
mod sound;
mod texture;

use clap::{Parser, Subcommand};
use ddon_container::Recompression;
use ddon_explorer::ClientFolder;
use ddon_schema::Layout;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;

pub mod docs_check;
pub mod document;
pub mod fields;
pub mod verify;

/// Reads, writes and exports the files of a Dragon's Dogma Online client folder.
#[derive(Parser, Debug)]
#[command(name = "ddon-client-explorer", version)]
struct Cli {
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
    /// Convert sound waves to WAV or FLAC; then list the converted files per encoding and each
    /// that failed.
    Sound(sound::SoundArgs),
    /// Print each class's field table from the schema: each field's record, name, type, offset
    /// and width in both layouts, its order in the file and the source it is cited to.
    Fields(fields::FieldsArgs),
    /// Compare each class's field table with the client docs' class pages, both ways, and
    /// report each disagreement with the side the declaring header supports. Exits 1
    /// when it finds a disagreement or a page it cannot read.
    DocsCheck(docs_check::DocsCheckArgs),
    /// Read, write back and compare every loose file of each class the schema knows and every
    /// archive, and report per class and per archive format: files, read, round-tripped, the
    /// first failure; then the archives' entries and what each check found. Exits 1 when a
    /// file did not round-trip or an archive has a finding.
    Verify {
        /// The client's `nativePC/rom` folder, or any folder under it.
        rom: PathBuf,
        /// The layout the files are in.
        #[arg(long, default_value = "pc")]
        layout: Layout,
        /// Also deflate every archive entry's content again and count the entries whose
        /// stored stream comes back; the others are listed as `kept`.
        #[arg(long)]
        recompress: bool,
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
    Container(ddon_container::ContainerError),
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
    match cli.command {
        Command::Client { dir } => {
            let folder = match dir {
                Some(dir) => ClientFolder::resolve(Some(dir.into_os_string()), context.is_dir),
                None => context.client_from_env.clone(),
            };
            match folder {
                ClientFolder::Available(path) => writeln!(out, "available {}", path.display())?,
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
        Command::Texture(args) => texture::run(&args, out)?,
        Command::Export(args) => export::export(&args, out)?,
        Command::Import(args) => export::import(&args, out)?,
        Command::Check(args) => export::check(&args, out)?,
        Command::Sound(args) => sound::run(&args, out)?,
        Command::Fields(args) => fields::run(&args, out)?,
        Command::DocsCheck(args) => docs_check::run(&args, &context.files, out)?,
        Command::Verify {
            rom,
            layout,
            recompress,
        } => {
            let recompression = if recompress {
                Recompression::Measure
            } else {
                Recompression::Skip
            };
            let report = verify::report(&rom, layout, recompression, &context.files)?;
            verify::print(&report, out)?;
            match report.failures() {
                0 => {}
                failures => return Err(Failure::Findings(failures)),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Context, Failure, run};
    use crate::verify::Files;
    use ddon_explorer::{ClientFolder, Unavailable};
    use ddon_schema::Layout;
    use ddon_schema::core::Resource;
    use ddon_schema::tbl2::{Achievement, CAchievementData, Tbl2Body};
    use ddon_schema::xfs::{AiFsm, Class, Xfs, XfsFile};
    use rstest::rstest;
    use std::io;
    use std::path::{Path, PathBuf};

    const CLIENT: &str = "D:/client";
    const ROM: &str = "D:/rom";
    /// A folder whose every file round-trips.
    const GOOD: &str = "D:/good";
    /// The client docs: rMsgSet's page.
    const DOCS: &str = "D:/docs";
    /// rMsgSet's page: `cMsgGroup`'s members in memory's order, not the file's, and no
    /// `cMsgData`.
    const MSG_SET_PAGE: &str = r"# rMsgSet

| | |
| --- | --- |
| Header | `src/rMsgSet.h` |

#### `rMsgSet::cMsgGroup`

| Offset | Field | Type |
| --- | --- | --- |
| 0x8 | `mGroupSerial` | `u32` |
| 0xc | `mGroupType` | `u32` |
| 0x10 | `mNpcId` | `u32` |
| 0x14 | `mGroupNameSerial` | `u32` |
| 0x18 | `mNameDispOff` | `bool` |
";
    const MSG_SET_HEADER: &str = r"class rMsgSet : public cResource
{
    class cMsgData : public MtObject
    {
    };
};
";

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
            Some(DOCS) => &["reference/rMsgSet.md", "notes.txt"],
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
            Some("rMsgSet.md") => return Ok(MSG_SET_PAGE.as_bytes().to_vec()),
            Some("rMsgSet.h") => return Ok(MSG_SET_HEADER.as_bytes().to_vec()),
            _ => return Err(io::Error::other("unreadable")),
        };
        Ok(bytes.expect("the fake file writes"))
    }

    #[rstest]
    #[case::the_header("class\tformat\tfiles\tread\tround trip\tfirst failure")]
    #[case::a_class_with_a_refused_file(
        "rAchievement\trTbl2\t2\t1\t1\ta/bad.acv: rAchievement at byte 0x0 runs past the end"
    )]
    #[case::an_xfs_class("rAIFSM\tXFS\t1\t1\t1\t-")]
    #[case::an_unreadable_file("rBitTable\trTbl2\t1\t0\t0\tunread.btb: not read: unreadable")]
    #[case::a_class_with_no_file("rAdjustParam\trTbl2\t0\t0\t0\t-")]
    #[case::the_totals("total\t-\t4\t2\t2\t-")]
    fn verify_reports_each_class(#[case] line: &str) {
        let (_, report) = outcome(&["verify", ROM], &context());
        assert!(report.lines().any(|found| found == line), "{report}");
    }

    #[rstest]
    #[case::every_file_round_trips(GOOD, None, "total\t-\t2\t2\t2\t-")]
    #[case::two_files_fail(ROM, Some(2), "total\t-\t4\t2\t2\t-")]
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
    #[case::client_dir(&["client", "--dir", CLIENT], "available D:/client\n")]
    #[case::client_not_a_dir(&["client", "--dir", "D:/none"], "unavailable: D:/none is not a directory\n")]
    fn a_command_prints_its_data(#[case] args: &[&str], #[case] expected: &str) {
        assert_eq!(output(args, &context()), expected);
    }

    #[test]
    fn without_dir_the_environment_folder_is_used() {
        let context = Context {
            client_from_env: ClientFolder::Available(PathBuf::from(CLIENT)),
            ..context()
        };
        assert_eq!(output(&["client"], &context), "available D:/client\n");
    }

    #[rstest]
    #[case::no_command(&[])]
    #[case::unknown_command(&["sound"])]
    #[case::texture_without_target(&["texture", "a.tex", "--out", "b"])]
    #[case::export_without_target(&["export", "a.ajp", "--out", "b"])]
    #[case::import_without_out(&["import", "a.ajp.json"])]
    #[case::sound_without_target(&["sound", "a.xsew", "--out", "b"])]
    #[case::help(&["--help"])]
    #[case::docs_check_without_docs(&["docs-check"])]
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

    #[rstest]
    #[case::the_order(
        "| order | `cMsgGroup` | mGroupSerial, mNpcId, mGroupNameSerial, mGroupType, mNameDispOff | mGroupSerial, mGroupType, mNpcId, mGroupNameSerial, mNameDispOff | schema |"
    )]
    #[case::a_record_no_page_lists(
        "| record missing | `cMsgData` | members mMsgSerial, mGmdIndex, mMsgType, mJumpGroupSerial, mDispType, mDispTime, mSetMotion, mVoiceReqNo, mTalkFaceType | no member list | schema |"
    )]
    #[case::the_count("| Classes compared | 1 |")]
    fn docs_check_reports_each_disagreement(#[case] line: &str) {
        let args = [
            "docs-check",
            "rMsgSet",
            "--docs",
            DOCS,
            "--sources",
            "D:/data",
        ];
        let (result, out) = outcome(&args, &context());
        assert!(matches!(result, Err(Failure::Findings(2))), "{result:?}");
        assert!(out.lines().any(|found| found == line), "{out}");
    }

    #[test]
    fn docs_check_writes_json_and_leaves_out_xfs_classes() {
        let args = [
            "docs-check",
            "rMsgSet",
            "rAIFSM",
            "--docs",
            DOCS,
            "--format",
            "json",
        ];
        let (result, out) = outcome(&args, &context());
        assert!(matches!(result, Err(Failure::Findings(2))), "{result:?}");
        let report: serde_json::Value = serde_json::from_str(&out).expect("JSON");
        assert_eq!(report["classes"], 1);
        assert_eq!(report["xfs"], 1);
        assert_eq!(report["findings"][0]["side"], "unresolved");
    }

    #[test]
    fn docs_check_of_a_folder_it_cannot_list_fails() {
        let (result, out) = outcome(&["docs-check", "--docs", "D:/none"], &context());
        assert!(matches!(result, Err(Failure::Input(_))), "{result:?}");
        assert_eq!(out, "");
    }
}
