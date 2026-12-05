//! `gui render`'s refusals: a size or a background that does not parse, and a screen no archive
//! holds. Its drawing is the library's (`ddon-client`'s `gui_scene` tests, `ddon-export`'s
//! `gui_raster` tests) and the EXP gauge's conformance row.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client_fs::ClientFolder;
use ddon_client_fs::verify::Files;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::gui_screen::ScreenBuilder;
use rstest::rstest;
use std::path::Path;

/// `gui render` over a fake client holding one empty screen, with `flags`: its failure.
fn render(flags: &[&str]) -> Option<String> {
    let client = SyntheticClient::pc(None).archive(
        "ui/uGUIGauge.arc",
        &[ArchiveEntry {
            path: "ui\\01_hud\\gauge",
            class: "rGUI",
            bytes: ScreenBuilder::new().bytes(),
        }],
    );
    let root = tempfile::tempdir().expect("a temporary folder");
    for file in client.install_files() {
        let path = root.path().join(&file.path);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("the folder is made");
        std::fs::write(path, file.bytes).expect("it writes");
    }
    let context = Context {
        client_from_env: ClientFolder::resolve(
            Some(root.path().join("nativePC/rom").into_os_string()),
            Path::is_dir,
        ),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let out = root.path().join("out.png");
    let mut args: Vec<String> = ["ddon-client-explorer", "gui", "render"]
        .map(str::to_owned)
        .to_vec();
    args.extend(flags.iter().map(|flag| (*flag).to_owned()));
    args.extend(["--out".to_owned(), out.to_string_lossy().into_owned()]);
    match run(args, &context, &mut Vec::new()) {
        Ok(()) => None,
        Err(Failure::Refused(why)) => Some(why),
        Err(Failure::Usage(error)) => Some(error.kind().to_string()),
        Err(other) => Some(format!("{other:?}")),
    }
}

#[rstest]
#[case::a_size_without_x(&["ui/01_hud/gauge", "--size", "1280"], "invalid value")]
#[case::a_side_of_zero(&["ui/01_hud/gauge", "--size", "0x720"], "invalid value")]
#[case::a_short_background(&["ui/01_hud/gauge", "--background", "fff"], "invalid value")]
#[case::a_background_not_hex(&["ui/01_hud/gauge", "--background", "gg00ff00"], "invalid value")]
#[case::no_such_screen(&["ui/01_hud/none"], "no screen ui\\01_hud\\none.gui in the client's archives")]
#[case::no_effect_file(&["ui/01_hud/gauge"], "DDOShaderPackage.mfx")]
fn a_render_is_refused(#[case] flags: &[&str], #[case] why: &str) {
    let refusal = render(flags).expect("a refusal");
    assert!(refusal.contains(why), "{refusal}");
}
