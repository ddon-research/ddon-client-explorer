//! The binary itself, which only forwards to `ddon_cli::run`: its exit codes and streams, and
//! the environment variable it reads. One spawn per row; the commands' outputs are the lib's
//! unit tests.

use rstest::rstest;
use std::process::Command;

#[rstest]
#[case::layouts(&["layouts"], Some(0), "pc\nps4\n")]
#[case::client_unset(&["client"], Some(0), "unavailable: DDON_CLIENT_DIR is not set\n")]
#[case::no_command(&[], Some(2), "")]
#[case::verify_of_no_folder(&["verify", "Z:/no/such/folder"], Some(1), "")]
#[case::help(&["--help"], Some(0), "Reads, writes")]
fn the_binary_exits_and_prints_as_the_command_says(
    #[case] args: &[&str],
    #[case] code: Option<i32>,
    #[case] stdout_starts: &str,
) {
    let output = Command::new(env!("CARGO_BIN_EXE_ddon-client-explorer"))
        .args(args)
        .env_remove(ddon_client_fs::CLIENT_DIR_VAR)
        .output()
        .expect("the binary starts");
    assert_eq!(output.status.code(), code, "{args:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with(stdout_starts), "{args:?}: {stdout}");
}

/// `verify` prints its report either way, and exits 1 when a file does not round-trip, so a
/// script sees the failure.
#[rstest]
#[case::every_file_round_trips(&[][..], Some(0))]
#[case::a_file_is_refused(&[("bad.acv", &[2u8, 0, 0, 0][..])][..], Some(1))]
fn verify_exits_with_its_outcome(#[case] files: &[(&str, &[u8])], #[case] code: Option<i32>) {
    let rom = tempfile::tempdir().expect("a temporary folder");
    for (name, bytes) in files {
        std::fs::write(rom.path().join(name), bytes).expect("the file writes");
    }
    let output = Command::new(env!("CARGO_BIN_EXE_ddon-client-explorer"))
        .arg("verify")
        .arg(rom.path())
        .output()
        .expect("the binary starts");
    assert_eq!(output.status.code(), code);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with("class\tformat\t"), "{stdout}");
}
