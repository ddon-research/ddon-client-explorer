//! Conformance of `gui export` and `gui import` on the real client folder:
//! - `title_00` (`launcher/ui/l_uGUITitle.arc`) exports with `--sprites` across its atlases and
//!   re-imports byte-identical through JSON and YAML.
//! - `gauge_exp` (`ui/uGUIGaugeExp.arc`) exports, applies both value edits (`PosX` +10 on
//!   `f_exp`, `VertexColor` on `base_color`) and count-changing edits (adding a key to `f_exp`
//!   and an object to `bak`), and re-imports to valid `.gui` screens.

use crate::support::{rom, run_cli};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::gui::Gui;

#[test]
fn title_screen_exports_with_sprites_and_imports_byte_identical() {
    let Some(rom) = rom() else {
        return;
    };
    let rom = rom.to_str().expect("UTF-8");
    let dir = tempfile::tempdir().expect("tempdir");

    for (yaml, ext) in [(false, "json"), (true, "yaml")] {
        let out_dir = dir.path().join(format!("title_{ext}"));
        let mut args = vec![
            "gui",
            "export",
            "ui/05_title/title_00",
            "--client",
            rom,
            "--archive",
            "launcher/ui/l_uGUITitle.arc",
            "--out",
            out_dir.to_str().expect("UTF-8"),
            "--sprites",
        ];
        if yaml {
            args.push("--yaml");
        }
        let (result, output) = run_cli(&args);
        assert!(result.is_ok(), "{result:?}\n{output}");

        let sprites_json: serde_json::Value = serde_json::from_slice(
            &std::fs::read(out_dir.join("sprites/sprites.json")).expect("sprites.json"),
        )
        .expect("json");
        let sprites = sprites_json["sprites"].as_array().expect("sprites array");
        assert!(!sprites.is_empty(), "expected cut sprites for title_00");
        assert!(
            sprites_json["note"]
                .as_str()
                .is_some_and(|s| s.contains("ignores")),
            "{sprites_json:?}"
        );

        let src = rom_path(rom, "launcher/ui/l_uGUITitle/ui/05_title/title_00.gui");
        let doc = out_dir.join(format!("title_00.gui.{ext}"));
        let reimported = dir.path().join(format!("title_00_{ext}.gui"));
        let (imp_res, imp_out) = run_cli(&[
            "gui",
            "import",
            src.to_str().expect("UTF-8"),
            doc.to_str().expect("UTF-8"),
            "-o",
            reimported.to_str().expect("UTF-8"),
        ]);
        assert!(imp_res.is_ok(), "{imp_res:?}\n{imp_out}");
        assert!(imp_out.contains("\tidentical\n"), "{imp_out}");
        assert_eq!(
            std::fs::read(&reimported).expect("reads"),
            std::fs::read(&src).expect("reads"),
            "{ext}"
        );
    }
}

fn walk_edit(
    node: &mut serde_json::Value,
    edited_f_exp: &mut bool,
    edited_base_color: &mut bool,
) {
    let name = node["name"].as_str().unwrap_or_default().to_owned();
    if name == "f_exp"
        && let Some(params) = node.get_mut("init_params").and_then(|v| v.as_array_mut())
    {
        for p in params {
            if p["name"] == "PosX"
                && let Some(v) = p["value"].as_f64()
            {
                p["value"] = serde_json::json!(v + 10.0);
                *edited_f_exp = true;
            }
        }
    }
    if name == "base_color"
        && let Some(params) = node.get_mut("init_params").and_then(|v| v.as_array_mut())
    {
        for p in params {
            if p["name"] == "VertexColorUp" || p["name"] == "VertexColorDown" {
                p["value"] = serde_json::json!([255.0, 128.0, 64.0, 255.0]);
                *edited_base_color = true;
            }
        }
    }
    if let Some(children) = node.get_mut("children").and_then(|v| v.as_array_mut()) {
        for child in children {
            walk_edit(child, edited_f_exp, edited_base_color);
        }
    }
}

fn add_key_f_exp(node: &mut serde_json::Value) -> bool {
    if node["name"].as_str() == Some("f_exp") {
        let keys = node["sequences"][0]["params"][0]["keys"]
            .as_array_mut()
            .expect("keys");
        keys.push(serde_json::json!({
            "frame": 120,
            "mode": "linear",
            "value": -200.0
        }));
        return true;
    }
    if let Some(children) = node.get_mut("children").and_then(|v| v.as_array_mut()) {
        for child in children {
            if add_key_f_exp(child) {
                return true;
            }
        }
    }
    false
}

#[test]
fn gauge_exp_applies_value_and_count_changing_edits() {
    let Some(rom) = rom() else {
        return;
    };
    let rom = rom.to_str().expect("UTF-8");
    let dir = tempfile::tempdir().expect("tempdir");
    let out_dir = dir.path().join("gauge");
    let (res, out) = run_cli(&[
        "gui",
        "export",
        "ui/01_hud/gauge_exp",
        "--client",
        rom,
        "--archive",
        "ui/uGUIGaugeExp.arc",
        "--loaded",
        "ui/gui_cmn.arc",
        "--out",
        out_dir.to_str().expect("UTF-8"),
    ]);
    assert!(res.is_ok(), "{res:?}\n{out}");

    let src = rom_path(rom, "ui/uGUIGaugeExp/ui/01_hud/gauge_exp.gui");
    let doc_path = out_dir.join("gauge_exp.gui.json");
    let mut doc: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&doc_path).expect("reads")).expect("json");

    let mut edited_f_exp = false;
    let mut edited_base_color = false;
    for anim in doc["animations"].as_array_mut().expect("animations") {
        for root in anim["objects"].as_array_mut().expect("objects") {
            walk_edit(root, &mut edited_f_exp, &mut edited_base_color);
        }
    }
    assert!(edited_f_exp && edited_base_color);

    let val_doc = dir.path().join("gauge_values.gui.json");
    std::fs::write(&val_doc, serde_json::to_vec_pretty(&doc).expect("json")).expect("writes");
    let val_gui = dir.path().join("gauge_values.gui");
    let (res, out) = run_cli(&[
        "gui",
        "import",
        src.to_str().expect("UTF-8"),
        val_doc.to_str().expect("UTF-8"),
        "-o",
        val_gui.to_str().expect("UTF-8"),
    ]);
    assert!(res.is_ok(), "{res:?}\n{out}");
    assert!(out.contains("\tvalues-edited\n"), "{out}");

    // Count-changing edit: add a key to `f_exp`'s DEFAULT `PosX` and an object to `bak`.
    assert!(add_key_f_exp(&mut doc["animations"][0]["objects"][0]));
    doc["animations"][1]["objects"][0]["children"]
        .as_array_mut()
        .expect("children")
        .push(serde_json::json!({
            "id": 999,
            "name": "added_marker",
            "class": "cGUIObjNull"
        }));

    let count_doc = dir.path().join("gauge_counts.gui.json");
    std::fs::write(&count_doc, serde_json::to_vec_pretty(&doc).expect("json")).expect("writes");
    let count_gui = dir.path().join("gauge_counts.gui");
    let (res, out) = run_cli(&[
        "gui",
        "import",
        src.to_str().expect("UTF-8"),
        count_doc.to_str().expect("UTF-8"),
        "-o",
        count_gui.to_str().expect("UTF-8"),
    ]);
    assert!(res.is_ok(), "{res:?}\n{out}");
    assert!(out.contains("\trebuilt\n"), "{out}");
    let re_screen = match Gui::read(&std::fs::read(&count_gui).expect("reads"), Layout::Pc)
        .expect("valid gui")
    {
        Gui::V21f13(screen) => Some(screen),
        Gui::Unknown { .. } => None,
    }
    .expect("expected V21f13");
    assert_eq!(re_screen.sections.animations[1].object_num, 10);
}

fn rom_path(rom: &str, rel: &str) -> std::path::PathBuf {
    std::path::Path::new(rom).join(rel)
}
