//! The EXP gauge (`ui\01_hud\gauge_exp` in `ui/uGUIGaugeExp.arc`, the common screen archive
//! loaded) drawn by `gui render` at 1280x720, sequence `DEFAULT`, frames 0, 60 and 99: the
//! report's drawn list, and the fill's right edge read from the PNG, the last column of the
//! mask's 242-pixel span (x 941 to 1182, row 663) whose blue passes its red (the fill's blue
//! gradient over the base's brown).

use crate::support::{rom, run_cli};

/// The fill's columns within the mask's span on row 663, and the last one's x.
fn fill(image: &image::RgbaImage) -> (usize, Option<u32>) {
    let filled: Vec<u32> = (941..1183)
        .filter(|x| {
            let [red, _, blue, _] = image.get_pixel(*x, 663).0;
            blue > red
        })
        .collect();
    (filled.len(), filled.last().copied())
}

#[test]
fn the_exp_gauge_draws_its_bar_and_its_fill_by_the_frame() {
    let Some(rom) = rom() else {
        return;
    };
    let rom = rom.to_str().expect("a UTF-8 path");
    let folder = tempfile::tempdir().expect("a temporary folder");
    for (frame, columns, edge) in [("0", 0, None), ("60", 146, Some(1086)), ("99", 242, Some(1182))] {
        let out = folder.path().join(format!("gauge_f{frame}.png"));
        let out_text = out.to_str().expect("a UTF-8 path");
        let (result, output) = run_cli(&[
            "gui", "render", "ui/01_hud/gauge_exp", "--client", rom, "--archive",
            "ui/uGUIGaugeExp.arc", "--loaded", "ui/gui_cmn.arc", "--sequence", "DEFAULT",
            "--frame", frame, "--size", "1280x720", "--out", out_text,
        ]);
        assert!(result.is_ok(), "{result:?}\n{output}");
        let report: serde_json::Value = serde_json::from_slice(
            &std::fs::read(format!("{out_text}.report.json")).expect("the report"),
        )
        .expect("the report reads");
        let drawn: Vec<String> = report["drawn"]
            .as_array()
            .expect("a drawn list")
            .iter()
            .map(|drawn| format!("{} {}", drawn["node"].as_str().unwrap_or_default(), drawn["kind"].as_str().unwrap_or_default()))
            .collect();
        let gauge = "Null/PL_gauge00/msg_fix_gauge/Null_exp";
        assert_eq!(
            drawn,
            [
                format!("{gauge}/bak_exp/base_color polygon"),
                format!("{gauge}/bak_exp/bar_l texture"),
                format!("{gauge}/bak_exp/bar_c texture"),
                format!("{gauge}/bak_exp/bar_r texture"),
                format!("{gauge}/mask mask"),
                format!("{gauge}/mask/f_exp texture"),
            ],
            "frame {frame}"
        );
        assert_eq!(
            report["unread"]["text set at run time, none given"],
            serde_json::json!(3),
            "frame {frame}: the gauge's three shown messages, no string given"
        );
        let image = image::open(&out).expect("the PNG reads").to_rgba8();
        assert_eq!(fill(&image), (columns, edge), "frame {frame}");
    }
}

/// The nodes a report drew, counted by kind.
fn kinds(report: &serde_json::Value) -> std::collections::BTreeMap<String, usize> {
    let mut kinds = std::collections::BTreeMap::new();
    for drawn in report["drawn"].as_array().expect("a drawn list") {
        *kinds
            .entry(drawn["kind"].as_str().unwrap_or_default().to_owned())
            .or_default() += 1;
    }
    kinds
}

/// `gui render` with `flags` into a temporary folder: its report and its image.
fn rendered(flags: &[&str]) -> (serde_json::Value, image::RgbaImage) {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let out = folder.path().join("out.png");
    let out_text = out.to_str().expect("a UTF-8 path");
    let mut args = vec!["gui", "render"];
    args.extend_from_slice(flags);
    args.extend(["--out", out_text]);
    let (result, output) = run_cli(&args);
    assert!(result.is_ok(), "{result:?}\n{output}");
    let report = serde_json::from_slice(
        &std::fs::read(format!("{out_text}.report.json")).expect("the report"),
    )
    .expect("the report reads");
    (report, image::open(&out).expect("the PNG reads").to_rgba8())
}

/// The launcher's title screen (`ui\05_title\title_00` in `launcher/ui/l_uGUITitle.arc`) at
/// 1280x720, sequence `DEFAULT`, its black backgrounds `bg00` and `bg01` hidden, over opaque
/// black, the copyright line the title's message package's `title_copyright` (`--message`,
/// `ui/uGUITitle.arc` loaded): its 18 textures and the line's 37 visible glyphs in
/// `ddo_font_vivi`, the version line skipped for want of its string, its font filter listed and
/// its colour adjusts drawn; every pixel opaque, as the display shows it.
#[test]
fn the_title_draws_its_logo_menu_and_copyright_message() {
    let Some(rom) = rom() else {
        return;
    };
    let rom = rom.to_str().expect("a UTF-8 path");
    let (report, image) = rendered(&[
        "ui/05_title/title_00", "--client", rom, "--archive", "launcher/ui/l_uGUITitle.arc",
        "--loaded", "ui/uGUITitle.arc", "--sequence", "DEFAULT", "--frame", "0", "--hide",
        "bg00", "--hide", "bg01", "--background", "000000ff", "--message",
        "m_copyright=ui\\00_message\\ui\\title_menu_win:title_copyright",
    ]);
    assert_eq!(
        kinds(&report),
        [("polygon".to_owned(), 1), ("text".to_owned(), 37), ("texture".to_owned(), 18)]
            .into_iter()
            .collect()
    );
    assert_eq!(report["hidden"], serde_json::json!(["bg01", "bg00"]));
    assert_eq!(
        report["texts"]["Null/Null_all/msg_copyright/m_copyright"],
        serde_json::json!("#CAPCOM CO., LTD. 2015 ALL RIGHTS RESERVED.")
    );
    assert_eq!(report["unread"]["font filter (FontFilter0 3)"], serde_json::json!(1));
    assert!(report["unread"]["object cGUIObjColorAdjust"].is_null());
    assert_eq!(report["unread"]["text set at run time, none given"], serde_json::json!(1));
    assert!(image.pixels().all(|pixel| pixel.0[3] == u8::MAX));
}

/// The EXP gauge at frame 60 with its three shown messages given: twelve glyphs in
/// `ddo_font_rodan_mini` beside the bar.
#[test]
fn the_exp_gauge_draws_its_given_messages() {
    let Some(rom) = rom() else {
        return;
    };
    let rom = rom.to_str().expect("a UTF-8 path");
    let (report, _) = rendered(&[
        "ui/01_hud/gauge_exp", "--client", rom, "--archive", "ui/uGUIGaugeExp.arc", "--loaded",
        "ui/gui_cmn.arc", "--sequence", "DEFAULT", "--frame", "60", "--size", "1280x720",
        "--text", "m_lv=Lv.42", "--text", "m_num01=12345", "--text", "m_xp=XP",
    ]);
    assert_eq!(kinds(&report)["text"], 12);
    assert!(report["unread"]["text set at run time, none given"].is_null());
}
