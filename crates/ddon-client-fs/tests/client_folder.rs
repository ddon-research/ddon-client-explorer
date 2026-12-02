//! The client folder a variable or argument names: its native folder and its `rom` folder, the
//! effect file in it, and why there is none.

use ddon_client_fs::{ClientDirs, ClientFolder, Unavailable};
use rstest::rstest;
use std::path::{Path, PathBuf};

/// The directories the fake file system holds: a native folder with its `rom`, and a folder
/// with neither.
const DIRECTORIES: [&str; 4] = [
    "D:/client/nativePC",
    "D:/client/nativePC/rom",
    "D:/client/nativePC/usershader",
    "D:/other",
];

fn is_dir(path: &Path) -> bool {
    DIRECTORIES.iter().any(|dir| path == Path::new(dir))
}

fn available(native: &str, rom: &str) -> ClientFolder {
    ClientFolder::Available(ClientDirs {
        native: PathBuf::from(native),
        rom: PathBuf::from(rom),
    })
}

#[rstest]
#[case::unset(None, ClientFolder::Unavailable(Unavailable::NotNamed))]
#[case::empty(Some(""), ClientFolder::Unavailable(Unavailable::NotNamed))]
#[case::the_native_folder(
    Some("D:/client/nativePC"),
    available("D:/client/nativePC", "D:/client/nativePC/rom")
)]
#[case::the_rom_folder(
    Some("D:/client/nativePC/rom"),
    available("D:/client/nativePC", "D:/client/nativePC/rom")
)]
#[case::the_rom_folder_with_a_trailing_separator(
    Some("D:/client/nativePC/rom/"),
    available("D:/client/nativePC", "D:/client/nativePC/rom/")
)]
#[case::a_folder_with_neither(
    Some("D:/other"),
    ClientFolder::Unavailable(Unavailable::NoRom {
        child: PathBuf::from("D:/other/rom"),
        named: PathBuf::from("D:/other"),
    })
)]
#[case::not_a_directory(
    Some("D:/client/arc.list"),
    ClientFolder::Unavailable(Unavailable::NotADirectory(PathBuf::from("D:/client/arc.list")))
)]
fn the_named_directory_resolves_to_its_native_and_rom_folders(
    #[case] named: Option<&str>,
    #[case] expected: ClientFolder,
) {
    assert_eq!(
        ClientFolder::resolve(named.map(Into::into), is_dir),
        expected
    );
}

#[rstest]
#[case::the_native_folder("D:/client/nativePC")]
#[case::the_rom_folder("D:/client/nativePC/rom")]
fn the_effect_file_is_in_the_native_folder_whichever_is_named(#[case] named: &str) {
    let folder = ClientFolder::resolve(Some(named.into()), is_dir);
    assert_eq!(
        folder.effect_file(),
        Ok(PathBuf::from(
            "D:/client/nativePC/usershader/DDOShaderPackage.mfx"
        ))
    );
}

#[rstest]
#[case::not_named(None, "DDON_CLIENT_DIR is not set".to_owned())]
#[case::not_a_directory(Some("D:/x"), "D:/x is not a directory".to_owned())]
#[case::neither_folder(
    Some("D:/other"),
    format!(
        "no rom folder: {} is not a directory and D:/other is not named rom",
        Path::new("D:/other").join("rom").display()
    )
)]
fn without_a_folder_the_reason_names_the_paths_tried(
    #[case] named: Option<&str>,
    #[case] text: String,
) {
    let folder = ClientFolder::resolve(named.map(Into::into), is_dir);
    let reason = folder.effect_file().expect_err("no client folder");
    assert_eq!(reason.to_string(), text);
}
