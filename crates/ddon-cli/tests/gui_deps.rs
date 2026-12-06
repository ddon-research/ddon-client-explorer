//! `gui deps` over a fake client folder: a screen in its own archive naming a texture held in
//! two archives with other content, a font whose pages another archive holds, and (per row) a
//! texture no archive holds or a render target. Each row gives its lines and its exit with
//! `--strict` and `--strict-applied`; an unknown language and an absent screen are refused.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client_fs::ClientFolder;
use ddon_client_fs::verify::Files;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::gui::{self, Named};
use rstest::rstest;
use std::path::Path;

const SCREEN: &str = "ui\\01_hud\\gauge";

/// What the screen names beside its texture and its font.
#[derive(Clone, Copy, Debug)]
enum Extra {
    /// Nothing.
    Nothing,
    /// A texture no archive holds.
    Absent,
    /// A render target its own archive holds.
    RenderTarget,
}

fn entry(path: &'static str, class: &'static str, bytes: &[u8]) -> ArchiveEntry<'static> {
    ArchiveEntry {
        path,
        class,
        bytes: bytes.to_vec(),
    }
}

/// `gui deps` of the fake screen naming `extra`, with `flags`: its result and its lines.
fn deps(extra: Extra, flags: &[&str]) -> (Result<(), Failure>, Vec<String>) {
    let mut named = vec![
        Named::Texture {
            rtype: 0,
            path: Some("ui\\01_hud\\hud00_ID"),
        },
        Named::Font(Some("ui\\00_font\\vivi")),
    ];
    match extra {
        Extra::Nothing => {}
        Extra::Absent => named.push(Named::Texture {
            rtype: 0,
            path: Some("ui\\gone"),
        }),
        Extra::RenderTarget => named.push(Named::Texture {
            rtype: 1,
            path: Some("ui\\rt"),
        }),
    }
    let client = SyntheticClient::pc(None)
        .archive(
            "ui/uGUIGauge.arc",
            &[
                entry(SCREEN, "rGUI", &gui::screen(&named)),
                entry("ui\\rt", "rRenderTargetTexture", b"rt"),
            ],
        )
        .archive(
            "ui/gui_cmn.arc",
            &[
                entry("ui\\01_hud\\hud00_ID", "rTexture", b"common"),
                entry(
                    "ui\\00_font\\vivi",
                    "rGUIFont",
                    &gui::font("ui\\00_font\\vivi", 1),
                ),
                entry("ui\\00_font\\vivi_00_ID_HQ", "rTexture", b"page"),
            ],
        )
        .archive(
            "launcher/ui/title.arc",
            &[entry("ui\\01_hud\\hud00_ID", "rTexture", b"launcher")],
        );
    let root = tempfile::tempdir().expect("a temporary folder");
    for file in client.install_files() {
        let path = root.path().join(&file.path);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("the folder is made");
        std::fs::write(path, file.bytes).expect("it writes");
    }
    let context = Context {
        renderer: ddon_render::Renderer::new,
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
    let mut args: Vec<String> = ["ddon-client-explorer", "gui", "deps", "ui/01_hud/gauge.gui"]
        .map(str::to_owned)
        .to_vec();
    args.extend(flags.iter().map(|flag| (*flag).to_owned()));
    let mut output = Vec::new();
    let result = run(args, &context, &mut output);
    let lines = String::from_utf8(output)
        .expect("UTF-8")
        .lines()
        .map(str::to_owned)
        .collect();
    (result, lines)
}

#[rstest]
#[case::loaded_first(&["--loaded", "ui/gui_cmn.arc"], "ui/gui_cmn.arc\tlauncher/ui/title.arc")]
#[case::the_fixed_order(&[], "launcher/ui/title.arc\tui/gui_cmn.arc")]
fn the_tree_names_the_holder_taken_and_those_that_differ(
    #[case] flags: &[&str],
    #[case] differing: &str,
) {
    let (result, lines) = deps(Extra::Nothing, flags);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(
        lines,
        [
            "gui\tui\\01_hud\\gauge.gui\tui/uGUIGauge.arc".to_owned(),
            format!("differing\tgui texture 0\tui\\01_hud\\hud00_ID.tex\t{differing}"),
            "completeness\t4 resolved, 0 missing (0 run-time only), 0 not applied".to_owned(),
        ]
    );
}

/// A result as a row states it: `clean`, `<n> findings`, or the failure.
fn outcome(result: Result<(), Failure>) -> String {
    match result {
        Ok(()) => "clean".to_owned(),
        Err(Failure::Findings(count)) => format!("{count} findings"),
        Err(Failure::Refused(why)) => format!("refused: {why}"),
        Err(other) => format!("{other:?}"),
    }
}

#[rstest]
#[case::complete_lenient(Extra::Nothing, &[], "clean")]
#[case::complete_strict(Extra::Nothing, &["--strict"], "clean")]
#[case::complete_strict_applied(Extra::Nothing, &["--strict-applied"], "clean")]
#[case::absent_lenient(Extra::Absent, &[], "clean")]
#[case::absent_strict(Extra::Absent, &["--strict"], "1 findings")]
#[case::absent_strict_applied(Extra::Absent, &["--strict-applied"], "1 findings")]
#[case::render_target_strict(Extra::RenderTarget, &["--strict"], "clean")]
fn strict_counts_the_missing(#[case] extra: Extra, #[case] flags: &[&str], #[case] expected: &str) {
    assert_eq!(outcome(deps(extra, flags).0), expected);
}

#[rstest]
#[case::an_unknown_language(&["--language", "xyz"], "refused: --language xyz")]
#[case::an_archive_without_the_screen(&["--archive", "ui/gui_cmn.arc"], "refused: no screen")]
fn a_request_the_client_cannot_answer_is_refused(#[case] flags: &[&str], #[case] why: &str) {
    let found = outcome(deps(Extra::Nothing, flags).0);
    assert!(found.starts_with(why), "{found}");
}
