//! `gui render`'s refusals (a size, a background or a text that does not parse, a screen no
//! archive holds, no shader package) and what it writes for an empty screen. Its drawing is the
//! library's (`ddon-client`'s `gui_scene` tests, `ddon-export`'s `gui_raster` tests) and the EXP
//! gauge's conformance row.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client_fs::ClientFolder;
use ddon_client_fs::verify::Files;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::gui_screen::{ScreenBuilder, blend_alpha_effect};
use rstest::rstest;
use std::path::Path;

/// What a render wrote: its output line (the PNG's path as `<out>`), the PNG's size and the
/// report's count of nodes drawn.
#[derive(Debug, PartialEq, Eq)]
struct Written {
    line: String,
    size: (u32, u32),
    drawn: usize,
}

/// A render's outcome.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Refused(String),
    Wrote(Written),
}

/// `gui render` over a fake client holding one empty screen and, where `effect` is given, the
/// shader package, with `flags`.
fn render(flags: &[&str], effect: Option<Vec<u8>>) -> Outcome {
    let client = SyntheticClient::pc(None).archive(
        "ui/uGUIGauge.arc",
        &[ArchiveEntry {
            path: "ui\\01_hud\\gauge",
            class: "rGUI",
            bytes: ScreenBuilder::new().bytes(),
        }],
    );
    let client = match effect {
        Some(bytes) => client.loose("usershader/DDOShaderPackage.mfx", bytes),
        None => client,
    };
    let root = tempfile::tempdir().expect("a temporary folder");
    for file in client.install_files() {
        let path = root.path().join(&file.path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder is made");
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
    let out = root.path().join("out.png");
    let mut args: Vec<String> = ["ddon-client-explorer", "gui", "render"]
        .map(str::to_owned)
        .to_vec();
    args.extend(flags.iter().map(|flag| (*flag).to_owned()));
    args.extend(["--out".to_owned(), out.to_string_lossy().into_owned()]);
    let mut line = Vec::new();
    match run(args, &context, &mut line) {
        Ok(()) => {}
        Err(Failure::Refused(why)) => return Outcome::Refused(why),
        Err(Failure::Usage(error)) => return Outcome::Refused(error.kind().to_string()),
        Err(other) => return Outcome::Refused(format!("{other:?}")),
    }
    let image = image::open(&out).expect("the PNG reads");
    let report: serde_json::Value = serde_json::from_slice(
        &std::fs::read(root.path().join("out.png.report.json")).expect("the report is written"),
    )
    .expect("the report is JSON");
    Outcome::Wrote(Written {
        line: String::from_utf8_lossy(&line).replace(&*out.to_string_lossy(), "<out>"),
        size: (image.width(), image.height()),
        drawn: report["drawn"].as_array().map_or(usize::MAX, Vec::len),
    })
}

#[rstest]
#[case::a_size_without_x(&["ui/01_hud/gauge", "--size", "1280"], "invalid value")]
#[case::a_side_of_zero(&["ui/01_hud/gauge", "--size", "0x720"], "invalid value")]
#[case::a_short_background(&["ui/01_hud/gauge", "--background", "fff"], "invalid value")]
#[case::a_background_not_hex(&["ui/01_hud/gauge", "--background", "gg00ff00"], "invalid value")]
#[case::a_text_without_its_object(&["ui/01_hud/gauge", "--text", "=Lv.42"], "invalid value")]
#[case::a_text_without_equals(&["ui/01_hud/gauge", "--text", "m_lv"], "invalid value")]
#[case::no_such_screen(&["ui/01_hud/none"], "no screen ui\\01_hud\\none.gui in the client's archives")]
#[case::no_effect_file(&["ui/01_hud/gauge"], "DDOShaderPackage.mfx")]
fn a_render_is_refused(#[case] flags: &[&str], #[case] why: &str) {
    let outcome = render(flags, None);
    assert!(
        matches!(&outcome, Outcome::Refused(refusal) if refusal.contains(why)),
        "{outcome:?}"
    );
}

#[rstest]
#[case::its_view_size(&["ui/01_hud/gauge"], (1280, 720))]
#[case::a_size_and_background(&["ui/01_hud/gauge", "--size", "64x32", "--background", "102030ff"], (64, 32))]
#[case::a_text_for_no_object(&["ui/01_hud/gauge", "--text", "m_lv=Lv.42=1"], (1280, 720))]
fn an_empty_screen_writes_its_picture_and_report(#[case] flags: &[&str], #[case] size: (u32, u32)) {
    assert_eq!(
        render(flags, Some(blend_alpha_effect())),
        Outcome::Wrote(Written {
            line: "rendered\t<out>\tdrawn 0\tskipped 0\tunread 0\n".to_owned(),
            size,
            drawn: 0,
        })
    );
}
