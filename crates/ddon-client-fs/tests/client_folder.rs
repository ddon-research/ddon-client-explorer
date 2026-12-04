//! The client folder a variable or argument names: its native folder and its `rom` folder, the
//! effect file in it, and why there is none; the build its `dlinfo/versionlist` records.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::{BuildNumber, ClientBuild, Platform};
use ddon_client_fs::{ClientDirs, ClientFolder, Unavailable, VersionList};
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

/// What reading the versionlist gives: its bytes, or an error of a kind.
#[derive(Debug, Clone, Copy)]
enum Listed {
    /// The file holds these bytes.
    Bytes(&'static [u8]),
    /// The file is not there.
    Absent,
    /// The file is there and does not read.
    Denied,
}

/// The read of `listed`, which checks it is asked for the install folder's versionlist.
fn reader(listed: Listed) -> impl FnOnce(&Path) -> std::io::Result<Vec<u8>> {
    move |path: &Path| {
        assert_eq!(path, Path::new("D:/client/dlinfo/versionlist"));
        match listed {
            Listed::Bytes(bytes) => Ok(bytes.to_vec()),
            Listed::Absent => Err(std::io::ErrorKind::NotFound.into()),
            Listed::Denied => Err(std::io::ErrorKind::PermissionDenied.into()),
        }
    }
}

fn number(digits: &str) -> BuildNumber {
    digits.parse().expect("eight digits")
}

#[rstest]
#[case::recorded(Listed::Bytes(b"02030004"), VersionList::Recorded(number("02030004")))]
#[case::recorded_with_a_line_end(
    Listed::Bytes(b"02020005\r\n"),
    VersionList::Recorded(number("02020005"))
)]
#[case::absent(Listed::Absent, VersionList::Absent)]
#[case::seven_digits(Listed::Bytes(b"0203004"), VersionList::Malformed("build number `0203004` is not exactly eight digits".to_owned()))]
#[case::not_digits(Listed::Bytes(b"2.3.0.4\n"), VersionList::Malformed("build number `2.3.0.4` is not exactly eight digits".to_owned()))]
#[case::empty(Listed::Bytes(b""), VersionList::Malformed("build number `` is not exactly eight digits".to_owned()))]
#[case::unreadable(Listed::Denied, VersionList::Malformed("permission denied".to_owned()))]
fn the_versionlist_records_a_build_number(#[case] listed: Listed, #[case] expected: VersionList) {
    let dirs = ClientDirs {
        native: PathBuf::from("D:/client/nativePC"),
        rom: PathBuf::from("D:/client/nativePC/rom"),
    };
    assert_eq!(dirs.version_list(reader(listed)), expected);
}

#[rstest]
#[case::recorded_alone("nativePC", Listed::Bytes(b"02030004"), None, Ok((Platform::Pc, Some("02030004"))))]
#[case::recorded_and_given_alike("nativePC", Listed::Bytes(b"02030004"), Some("02030004"), Ok((Platform::Pc, Some("02030004"))))]
#[case::recorded_and_given_unlike(
    "nativePC",
    Listed::Bytes(b"02030004"),
    Some("01000000"),
    Err(
        "the build given, 01000000, disagrees with the client folder's dlinfo/versionlist, 02030004"
    )
)]
#[case::absent_and_given("nativePC", Listed::Absent, Some("01000000"), Ok((Platform::Pc, Some("01000000"))))]
#[case::absent_alone("nativePC", Listed::Absent, None, Ok((Platform::Pc, None)))]
#[case::malformed_and_given("nativePC", Listed::Bytes(b"x"), Some("02030004"), Ok((Platform::Pc, Some("02030004"))))]
#[case::malformed_alone(
    "nativePC",
    Listed::Bytes(b"x"),
    None,
    Err("dlinfo/versionlist: build number `x` is not exactly eight digits")
)]
#[case::the_ps4_client("nativePS4", Listed::Bytes(b"02020005"), None, Ok((Platform::Ps4, Some("02020005"))))]
fn the_folder_s_build_is_its_platform_and_its_number(
    #[case] native: &str,
    #[case] listed: Listed,
    #[case] given: Option<&str>,
    #[case] expected: Result<(Platform, Option<&str>), &str>,
) {
    let folder = available(&format!("D:/client/{native}"), "D:/client/rom");
    let built = folder
        .build(reader(listed), given.map(number))
        .map_err(|error| error.to_string());
    let expected = expected
        .map(|(platform, digits)| {
            Some(ClientBuild {
                platform,
                number: digits.map(number),
            })
        })
        .map_err(str::to_owned);
    assert_eq!(built, expected);
}

#[test]
fn no_folder_gives_no_build() {
    let folder = ClientFolder::Unavailable(Unavailable::NotNamed);
    let built = folder.build(|_| Ok(b"02030004".to_vec()), None);
    assert_eq!(built, Ok(None));
}
