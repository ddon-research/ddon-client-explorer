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
            report["unread"]["object cGUIObjMessage"],
            serde_json::json!(3),
            "frame {frame}: the gauge's three messages, not read here"
        );
        let image = image::open(&out).expect("the PNG reads").to_rgba8();
        assert_eq!(fill(&image), (columns, edge), "frame {frame}");
    }
}
