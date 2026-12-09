//! `mod check` conformance over real client quest text (`quest/q00000012.arc`): a valid edit
//! of `q00000012_00.qtd` passes, while an out-of-range message index against `q00000012_00.gmd`
//! is reported cleanly.

use crate::support::{rom, run_cli};
use ddon_cli::Failure;
use ddon_client::Layout;
use ddon_client::catalog::ResourceId;
use ddon_client::container::{Archive, Cipher};
use ddon_client::core::Resource;
use ddon_client::quest_text::QuestText;
use ddon_client_fs::EFFECT_FILE;
use ddon_export::document::{self, TextForm};
use serde_json::json;
use sha2::{Digest, Sha256};

const ARCHIVE: &str = "quest/q00000012.arc";
const ENTRY: &str = "ui/00_param/quest_text/q00000012_00.qtd";

#[test]
fn quest_text_mod_check_catches_stale_gmd_index_on_q00000012() {
    let Some(client_rom) = rom() else {
        return;
    };
    let archive_src = client_rom.join(ARCHIVE);
    let native_src = client_rom.parent().expect("nativePC");
    let effect_src = native_src.join(EFFECT_FILE);

    // Build a minimal isolated client copy containing only quest/q00000012.arc and the shader
    // effect file so `mod check` opens the index in milliseconds.
    let temp = tempfile::tempdir().expect("tempdir");
    let mini_native = temp.path().join("nativePC");
    let mini_rom = mini_native.join("rom");
    std::fs::create_dir_all(mini_rom.join("quest")).expect("mkdir quest");
    std::fs::create_dir_all(mini_native.join("usershader")).expect("mkdir usershader");
    std::fs::copy(&archive_src, mini_rom.join(ARCHIVE)).expect("copy quest arc");
    std::fs::copy(&effect_src, mini_native.join(EFFECT_FILE)).expect("copy effect");

    let cipher = Cipher::pc().expect("PC cipher");
    let arc_bytes = std::fs::read(&archive_src).expect("read quest arc");
    let archive = match Archive::read(&arc_bytes, &cipher).expect("parse quest arc") {
        Archive::Resources(archive) => Some(archive),
        Archive::Ids(_) => None,
    }
    .expect("expected resource archive");
    let qtd_entry = archive
        .entries
        .iter()
        .find(|entry| entry.info().path_text().eq_ignore_ascii_case("ui\\00_param\\quest_text\\q00000012_00"))
        .expect("q00000012_00.qtd entry");
    let base_bytes = qtd_entry.inflate().expect("inflate qtd").data;
    let mut texts = match QuestText::read(&base_bytes, Layout::Pc).expect("parse qtd") {
        QuestText::V2(texts) => Some(texts),
        QuestText::Unknown { .. } => None,
    }
    .expect("expected QuestText V2");
    assert!(!texts.texts.is_empty(), "q00000012_00.qtd has text entries");

    // 1. Valid edit: keep message index 0 (present in q00000012_00.gmd).
    let mut valid = texts.clone();
    valid.texts[0].msg_gmd_idx = 0;
    let valid_bytes = QuestText::V2(valid).write(Layout::Pc).expect("write valid");
    let (res_ok, out_ok) = build_and_check(&mini_rom, &base_bytes, &valid_bytes);
    assert!(res_ok.is_ok(), "{res_ok:?}: {out_ok}");

    // 2. Stale index edit: set an out-of-range message index.
    texts.texts[0].msg_gmd_idx = 99_999;
    let bad_bytes = QuestText::V2(texts).write(Layout::Pc).expect("write bad");
    let (res_bad, out_bad) = build_and_check(&mini_rom, &base_bytes, &bad_bytes);
    assert!(
        matches!(res_bad, Err(Failure::Findings(1))),
        "{res_bad:?}: {out_bad}"
    );
    assert!(
        out_bad.contains("q00000012_00.gmd") && out_bad.contains("message index 99999 is out of range"),
        "{out_bad}"
    );
}

fn build_and_check(
    rom: &std::path::Path,
    base: &[u8],
    edited: &[u8],
) -> (Result<(), Failure>, String) {
    let mod_dir = tempfile::tempdir().expect("mod dir");
    let built_dir = tempfile::tempdir().expect("built dir");
    let doc = document::export(
        &ResourceId::QuestText.info(),
        edited,
        Layout::Pc,
        TextForm::Json,
        "q00000012_00",
    )
    .expect("export qtd");
    std::fs::write(mod_dir.path().join("q00000012_00.qtd.json"), &doc.document).expect("write doc");
    let manifest = json!({
        "client": "02030004",
        "files": [{
            "document": "q00000012_00.qtd.json",
            "archive": ARCHIVE,
            "entry": ENTRY,
            "base_sha256": base16ct::lower::encode_string(&Sha256::digest(base)),
        }]
    });
    std::fs::write(mod_dir.path().join("mod.json"), manifest.to_string()).expect("manifest");
    let rom_str = rom.to_str().expect("UTF-8");
    let mod_str = mod_dir.path().to_str().expect("UTF-8");
    let built_str = built_dir.path().to_str().expect("UTF-8");
    let (build_res, build_out) =
        run_cli(&["mod", "build", mod_str, "--client", rom_str, "--out", built_str]);
    assert!(build_res.is_ok(), "{build_res:?}: {build_out}");
    run_cli(&["mod", "check", mod_str, built_str, "--client", rom_str])
}
