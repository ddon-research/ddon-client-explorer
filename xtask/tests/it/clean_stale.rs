//! `clean-stale` over a planted target folder: the profile folders it finds, the outputs it
//! judges stale by their last use, and what it leaves.

use std::fs::{File, FileTimes};
use std::path::Path;
use std::time::{Duration, SystemTime};

use rstest::rstest;
use xtask::clean_stale::{profiles, remove, stale};

const DAY: Duration = Duration::from_hours(24);

/// A fixed "now", far from the epoch.
fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + 20_000 * DAY
}

/// Writes `bytes` at `path` under `root`, its folders made, read and written `days` days
/// before [`now`].
#[expect(clippy::expect_used, reason = "a test helper: a failure is the test's")]
fn plant(root: &Path, path: &str, bytes: usize, days: u32) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("the folders");
    std::fs::write(&path, vec![0_u8; bytes]).expect("the file");
    let when = now() - DAY * days;
    let times = FileTimes::new().set_accessed(when).set_modified(when);
    File::options()
        .write(true)
        .open(&path)
        .expect("the file opens")
        .set_times(times)
        .expect("its times");
}

/// A target folder with a debug profile in Cargo's older layout, a profile two levels down in its
/// build-folder layout, and folders that are not profiles; each output dated by its days.
#[expect(clippy::expect_used, reason = "a test helper: a failure is the test's")]
fn target() -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("a folder");
    let dir = root.path();
    for (path, days) in [
        ("debug/.fingerprint/syn-old/lib-syn", 30),
        ("debug/.fingerprint/syn-new/lib-syn", 1),
        ("debug/build/syn-00000000000000aa/output", 30),
        ("debug/deps/libsyn-old.rlib", 30),
        ("debug/deps/libsyn-new.rlib", 1),
        ("debug/incremental/cli-old/s-1/query", 30),
        ("debug/ddon-cli.exe", 30),
        ("debug/.cargo-lock", 1),
        ("llvm-cov-target/debug/.cargo-lock", 1),
        (
            "llvm-cov-target/debug/build/quote/0123456789abcdef/fingerprint/lib-quote",
            30,
        ),
        (
            "llvm-cov-target/debug/build/quote/fedcba9876543210/out/lib.rlib",
            1,
        ),
        ("llvm-cov-target/debug/incremental/cli-older/s-1/query", 30),
        ("coverage/summary.json", 30),
        ("doc/index.html", 30),
    ] {
        plant(dir, path, 10, days);
    }
    root
}

#[test]
fn a_profile_is_a_folder_with_cargos_lock_at_any_depth_up_to_three() {
    let root = target();
    let found: Vec<_> = profiles(root.path())
        .expect("listed")
        .into_iter()
        .map(|path| path.strip_prefix(root.path()).expect("under").to_path_buf())
        .collect();
    assert_eq!(
        found,
        [
            Path::new("debug").to_path_buf(),
            Path::new("llvm-cov-target").join("debug"),
        ]
    );
}

#[rstest]
#[case::none_past_a_long_age(60, &[])]
#[case::the_old_past_a_week(
    7,
    &[
        "debug/.fingerprint/syn-old",
        "debug/build/syn-00000000000000aa",
        "debug/deps/libsyn-old.rlib",
        "debug/incremental/cli-old",
        "llvm-cov-target/debug/build/quote/0123456789abcdef",
        "llvm-cov-target/debug/incremental/cli-older",
    ],
)]
#[case::every_output_at_age_0(
    0,
    &[
        "debug/.fingerprint/syn-new",
        "debug/.fingerprint/syn-old",
        "debug/build/syn-00000000000000aa",
        "debug/deps/libsyn-new.rlib",
        "debug/deps/libsyn-old.rlib",
        "debug/incremental/cli-old",
        "llvm-cov-target/debug/build/quote/0123456789abcdef",
        "llvm-cov-target/debug/build/quote/fedcba9876543210",
        "llvm-cov-target/debug/incremental/cli-older",
    ],
)]
fn an_output_unused_past_the_age_is_stale(#[case] days: u32, #[case] expected: &[&str]) {
    let root = target();
    let found = stale(root.path(), now(), DAY * days).expect("swept");
    let mut names: Vec<String> = found
        .paths
        .iter()
        .map(|path| {
            path.strip_prefix(root.path())
                .expect("under")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    names.sort();
    assert_eq!(names, expected);
    assert_eq!(
        found.bytes,
        10 * u64::try_from(expected.len()).expect("small")
    );
}

#[test]
fn removing_the_stale_leaves_the_rest() {
    let root = target();
    let found = stale(root.path(), now(), DAY * 7).expect("swept");
    remove(&found).expect("removed");
    for gone in &found.paths {
        assert!(!gone.exists(), "{}", gone.display());
    }
    for kept in [
        "debug/.fingerprint/syn-new/lib-syn",
        "debug/deps/libsyn-new.rlib",
        "debug/ddon-cli.exe",
        "debug/.cargo-lock",
        "llvm-cov-target/debug/build/quote/fedcba9876543210/out/lib.rlib",
        "coverage/summary.json",
        "doc/index.html",
    ] {
        assert!(root.path().join(kept).is_file(), "{kept}");
    }
}
