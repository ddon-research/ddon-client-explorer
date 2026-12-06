//! The one global `--client-build`, checked against the client folder's `dlinfo/versionlist`
//! before any command runs: refused by name where the two disagree.

use ddon_cli::{Context, Failure, run};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientDirs, ClientFolder, Unavailable};
use rstest::rstest;
use std::io;
use std::path::{Path, PathBuf};

/// A client folder whose versionlist records `02030004`.
fn recorded(path: &Path) -> io::Result<Vec<u8>> {
    if path == Path::new("D:/client/dlinfo/versionlist") {
        Ok(b"02030004\n".to_vec())
    } else {
        Err(io::ErrorKind::NotFound.into())
    }
}

/// A client folder with no versionlist.
fn absent(_: &Path) -> io::Result<Vec<u8>> {
    Err(io::ErrorKind::NotFound.into())
}

//// A client folder whose versionlist holds no build number.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a read of the context, whose type returns a result"
)]
fn malformed(_: &Path) -> io::Result<Vec<u8>> {
    Ok(b"two point three".to_vec())
}

fn folder() -> ClientFolder {
    ClientFolder::Available(ClientDirs {
        native: PathBuf::from("D:/client/nativePC"),
        rom: PathBuf::from("D:/client/nativePC/rom"),
    })
}

/// `client` run with `args` before it, over `folder` whose files `read` reads.
fn run_with(
    folder: ClientFolder,
    read: fn(&Path) -> io::Result<Vec<u8>>,
    args: &[&str],
) -> Result<(), Failure> {
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: folder,
        is_dir: |_| false,
        files: Files {
            walk: ddon_client_fs::walk,
            read,
        },
    };
    let argv = std::iter::once("ddon-client-explorer")
        .chain(args.iter().copied())
        .chain(["client"]);
    let mut out = Vec::new();
    run(argv, &context, &mut out)
}

#[rstest]
#[case::no_flag(folder(), recorded, &[], None)]
#[case::the_flag_agreeing(folder(), recorded, &["--client-build", "02030004"], None)]
#[case::the_flag_disagreeing(
    folder(),
    recorded,
    &["--client-build", "01000000"],
    Some("--client-build 01000000 disagrees with the client folder's dlinfo/versionlist, 02030004")
)]
#[case::the_flag_without_a_versionlist(folder(), absent, &["--client-build", "01000000"], None)]
#[case::the_flag_over_a_malformed_versionlist(folder(), malformed, &["--client-build", "01000000"], None)]
#[case::the_flag_without_a_folder(
    ClientFolder::Unavailable(Unavailable::NotNamed),
    recorded,
    &["--client-build", "01000000"],
    None
)]
fn the_flag_is_refused_where_the_folder_records_another_build(
    #[case] folder: ClientFolder,
    #[case] read: fn(&Path) -> io::Result<Vec<u8>>,
    #[case] args: &[&str],
    #[case] refused: Option<&str>,
) {
    let result = run_with(folder, read, args);
    let refusal = match result {
        Ok(()) => None,
        Err(Failure::Refused(why)) => Some(why),
        Err(other) => Some(format!("{other:?}")),
    };
    assert_eq!(refusal.as_deref(), refused);
}

#[test]
fn a_flag_of_other_than_eight_digits_is_a_usage_error() {
    let result = run_with(folder(), recorded, &["--client-build", "2.3"]);
    assert!(matches!(result, Err(Failure::Usage(_))), "{result:?}");
}
