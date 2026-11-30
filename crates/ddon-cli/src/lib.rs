//! `ddon-client-explorer`'s commands, run over arguments and an output so the binary only
//! forwards: data goes to the output (stdout), diagnostics to stderr.

mod extract;
mod verify;

use clap::{Parser, Subcommand};
use ddon_explorer::ClientFolder;
use ddon_schema::Layout;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;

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
    /// Inflate every archive entry under a folder into another, one folder per archive.
    Extract(extract::ExtractArgs),
    /// Read, write back and compare every archive under a folder; a report per format.
    Verify(verify::VerifyArgs),
}

/// Why a run did not finish.
#[derive(Debug)]
pub enum Failure {
    /// The arguments did not parse, or asked for help or the version: clap prints it and
    /// picks the exit code.
    Usage(clap::Error),
    /// Writing the output failed.
    Output(io::Error),
    /// A file or folder of the run could not be read or written.
    Files {
        /// Which one.
        path: PathBuf,
        /// Why.
        error: io::Error,
    },
    /// The container layer refused its own setup (the cipher key).
    Container(ddon_container::ContainerError),
    /// The run finished and found this many problems, which its output lists.
    Findings(usize),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Usage(error) => write!(f, "{error}"),
            Self::Output(error) => write!(f, "writing the output failed: {error}"),
            Self::Files { path, error } => write!(f, "{}: {error}", path.display()),
            Self::Container(error) => write!(f, "{error}"),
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
        Command::Verify(args) => verify::run(&args, out)?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Context, Failure, run};
    use ddon_explorer::{ClientFolder, Unavailable};
    use rstest::rstest;
    use std::path::{Path, PathBuf};

    const CLIENT: &str = "D:/client";

    fn context() -> Context {
        Context {
            client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
            is_dir: |path| path == Path::new(CLIENT),
        }
    }

    fn output(args: &[&str], context: &Context) -> String {
        let mut out = Vec::new();
        let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
        assert!(run(argv, context, &mut out).is_ok(), "{args:?} failed");
        String::from_utf8(out).expect("the output is UTF-8")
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
    #[case::unknown_command(&["texture"])]
    #[case::help(&["--help"])]
    fn other_arguments_are_left_to_clap(#[case] args: &[&str]) {
        let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
        let mut out = Vec::new();
        assert!(matches!(
            run(argv, &context(), &mut out),
            Err(Failure::Usage(_))
        ));
        assert_eq!(out, Vec::<u8>::new());
    }
}
