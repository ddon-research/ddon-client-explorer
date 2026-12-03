//! `check`'s conformance step: the client suites in release for an available client folder,
//! and an `unavailable` line naming why for each way the folder can be missing.

use ddon_client_fs::{ClientDirs, ClientFolder, Unavailable};
use rstest::rstest;
use std::path::{Path, PathBuf};
use xtask::check::{ConformanceStep, conformance_step};

/// The folder `named` resolves to when `c/nativePC` and its `rom` are the only directories.
fn resolved(named: &str) -> ClientFolder {
    let folder = ClientFolder::resolve(Some(named.into()), |path| {
        path == Path::new("c/nativePC") || path == Path::new("c/nativePC/rom")
    });
    assert_eq!(
        folder,
        ClientFolder::Available(ClientDirs {
            native: PathBuf::from("c/nativePC"),
            rom: PathBuf::from("c/nativePC/rom"),
        })
    );
    folder
}

const RELEASE_SUITES: [&str; 11] = [
    "test",
    "--release",
    "--locked",
    "-p",
    "ddon-cli",
    "-p",
    "ddon-client-fs",
    "--test",
    "conformance",
    "--",
    "--nocapture",
];

#[rstest]
#[case::native_folder(resolved("c/nativePC"))]
#[case::rom_folder(resolved("c/nativePC/rom"))]
fn an_available_folder_runs_the_suites_in_release(#[case] folder: ClientFolder) {
    assert_eq!(
        conformance_step(&folder),
        ConformanceStep::Run(RELEASE_SUITES.map(str::to_owned).to_vec())
    );
}

#[rstest]
#[case::not_named(Unavailable::NotNamed, "DDON_CLIENT_DIR is not set")]
#[case::not_a_directory(Unavailable::NotADirectory(PathBuf::from("x")), "x is not a directory")]
#[case::no_rom(
    Unavailable::NoRom { child: PathBuf::from("x/rom"), named: PathBuf::from("x") },
    "no rom folder"
)]
fn an_unavailable_folder_says_why_and_runs_nothing(#[case] reason: Unavailable, #[case] why: &str) {
    let line = match conformance_step(&ClientFolder::Unavailable(reason)) {
        ConformanceStep::Unavailable(line) => line,
        ConformanceStep::Run(args) => format!("ran {args:?}"),
    };
    assert!(line.starts_with("conformance: unavailable ("), "{line}");
    assert!(line.contains(why), "{line}");
    assert!(line.contains("did not run"), "{line}");
}
