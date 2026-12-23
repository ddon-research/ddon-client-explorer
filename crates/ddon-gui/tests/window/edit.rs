//! Headless lifecycle tests for the in-memory edit buffer, live read overlay, undo/redo,
//! structured JSON Pointer validation, missing reference warnings, out-of-place Save Mod and
//! Build Modded Archives, and guarded Replace in Archive modal with `.bak` backup and rescan.

use crate::common::{BUILD, MemoryCache, at_once, client_of, counted, no_repaint, texture_id};
use ddon_client::catalog::{AnyResource, ResourceId};
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::dti::type_id_of_class;
use ddon_client::tbl2::types::F32;
use ddon_client::tbl2::{AdjustParam, CAdjustParam, Tbl2Body};
use ddon_client::{BuildNumber, Layout};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{ArchiveEntry, material_file, texture};
use ddon_export::document::{self, TextForm};
use ddon_export::mod_manifest::ModManifest;
use ddon_export::modding::archive::read_resource_archive;
use ddon_export::modding::validate::sha256_hex;
use ddon_gui::edit::{EditKey, InterchangeMetadata, key_of_selected};
use ddon_gui::state::State;
use ddon_gui::ui::{Explorer, Request};
use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::Path;
use std::sync::Arc;

const ARCHIVE: &str = "obj/pack.arc";
const ADJUST_ENTRY: &str = "param/adjust.ajp";
const MATERIAL_ENTRY: &str = "obj/m01/m01.mrl";

fn adjust_bytes(param: f32) -> Vec<u8> {
    AdjustParam::V256(Tbl2Body {
        head: (),
        records: vec![CAdjustParam { param: F32(param) }],
    })
    .write(Layout::Pc)
    .expect("adjust param writes")
}

fn adjust_json(param: f32) -> String {
    let exported = document::export(
        &ResourceId::AdjustParam.info(),
        &adjust_bytes(param),
        Layout::Pc,
        TextForm::Json,
        "pixels",
    )
    .expect("adjust param exports");
    String::from_utf8(exported.document).expect("UTF-8")
}

fn editable_client() -> SyntheticClient {
    editable_client_for(BuildNumber::new(BUILD))
}

fn editable_client_for(build: Option<BuildNumber>) -> SyntheticClient {
    let tex_id = texture_id();
    let textures = [(tex_id, "obj\\m01\\m01_BM")];
    SyntheticClient::pc(build).archive(
        ARCHIVE,
        &[
            ArchiveEntry {
                path: "param\\adjust",
                class: "rAdjustParam",
                bytes: adjust_bytes(1.5),
            },
            ArchiveEntry {
                path: "obj\\m01\\m01",
                class: "rMaterial",
                bytes: material_file(&textures),
            },
            ArchiveEntry {
                path: "obj\\m01\\m01_BM",
                class: "rTexture",
                bytes: texture(),
            },
        ],
    )
}

fn open_state(cache: Option<&MemoryCache>) -> State {
    open_state_with_client(
        &editable_client(),
        BuildNumber::new(BUILD),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        cache,
    )
}

fn open_state_with_client(
    synthetic: &SyntheticClient,
    build_number: Option<BuildNumber>,
    version: VersionList,
    cache: Option<&MemoryCache>,
) -> State {
    let mut state = State::new(at_once(), no_repaint()).expect("state builds");
    let source = counted(synthetic);
    let mut client = client_of(source, version, cache);
    client.build.number = build_number;
    state.open(client);
    state.receive();
    state
}

#[test]
fn prepare_save_mod_uses_02030010_and_refuses_missing_build() {
    let key = EditKey::new(
        ARCHIVE,
        ADJUST_ENTRY,
        type_id_of_class("rAdjustParam").expect("id"),
    );

    let b10 = BuildNumber::new(2_030_010).expect("build");
    let mut s10 = open_state_with_client(
        &editable_client_for(Some(b10)),
        Some(b10),
        VersionList::Recorded(b10),
        None,
    );
    s10.stage_document_edit(
        key.clone(),
        "rAdjustParam",
        &adjust_json(9.25),
        TextForm::Json,
    )
    .expect("document edit stages");
    let bundle = s10
        .prepare_save_mod()
        .expect("02030010 mod bundle prepares");
    assert_eq!(bundle.manifest.client, "02030010");

    let mut absent =
        open_state_with_client(&editable_client_for(None), None, VersionList::Absent, None);
    absent
        .stage_document_edit(key, "rAdjustParam", &adjust_json(9.25), TextForm::Json)
        .expect("document edit stages");
    let err = absent
        .prepare_save_mod()
        .expect_err("missing versionlist must be refused");
    assert!(
        err.iter()
            .any(|m| m.contains("no client build is recorded")),
        "{err:?}"
    );

    let mut malformed = open_state_with_client(
        &editable_client_for(None),
        None,
        VersionList::Malformed("bad".to_owned()),
        None,
    );
    malformed
        .stage_document_edit(
            EditKey::new(
                ARCHIVE,
                ADJUST_ENTRY,
                type_id_of_class("rAdjustParam").expect("id"),
            ),
            "rAdjustParam",
            &adjust_json(9.25),
            TextForm::Json,
        )
        .expect("document edit stages");
    let err = malformed
        .prepare_save_mod()
        .expect_err("malformed versionlist must be refused");
    assert!(
        err.iter()
            .any(|m| m.contains("no client build is recorded")),
        "{err:?}"
    );
}

fn find_entry_index(state: &State, slashed: &str) -> usize {
    state
        .tree
        .entries
        .iter()
        .position(|entry| entry.slashed() == slashed)
        .expect("entry in tree")
}

fn selected_bytes(state: &State) -> Vec<u8> {
    state
        .selected
        .as_ref()
        .expect("selected")
        .bytes
        .as_ref()
        .expect("bytes ok")
        .as_ref()
        .clone()
}

fn write_relative(root: &Path, rel: &str, bytes: &[u8]) -> Result<(), String> {
    let dest = root.join(rel);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&dest, bytes).map_err(|e| e.to_string())
}

#[test]
fn edit_buffer_overlays_live_reads_across_selections() {
    let mut state = open_state(None);
    let adjust_idx = find_entry_index(&state, ADJUST_ENTRY);
    let mrl_idx = find_entry_index(&state, MATERIAL_ENTRY);

    state.select(adjust_idx);
    state.receive();
    state.want_text();
    state.receive();
    assert!(
        state
            .text
            .as_ref()
            .expect("text")
            .as_ref()
            .expect("ok")
            .contains("1.5")
    );

    let key = key_of_selected(state.selected.as_ref().expect("selected"));
    assert_eq!(
        key.as_tuple(),
        (
            ARCHIVE,
            ADJUST_ENTRY,
            type_id_of_class("rAdjustParam").expect("id")
        )
    );

    state.start_text_edit().expect("draft starts");
    state.edits.draft.as_mut().expect("draft").text = adjust_json(4.25);
    let validation = state.validate_draft().expect("validation runs");
    assert!(validation.is_valid(), "{validation:?}");
    assert_eq!(
        validation.round_trip_summary.as_deref(),
        Some("document identical")
    );
    state.apply_draft().expect("draft applies");

    assert!(state.edits.stack.is_dirty(&key));
    assert_eq!(state.edits.stack.dirty_count(), 1);
    assert_eq!(selected_bytes(&state), adjust_bytes(4.25));
    state.want_text();
    state.receive();
    assert!(
        state
            .text
            .as_ref()
            .expect("reloaded text")
            .as_ref()
            .expect("ok")
            .contains("4.25")
    );

    state.select(mrl_idx);
    state.receive();
    state.select(adjust_idx);
    state.receive();
    assert_eq!(selected_bytes(&state), adjust_bytes(4.25));
}

#[test]
fn edit_buffer_supports_resource_staging_undo_redo_and_revert() {
    let mut state = open_state(None);
    let adjust_idx = find_entry_index(&state, ADJUST_ENTRY);
    state.select(adjust_idx);
    state.receive();
    let key = key_of_selected(state.selected.as_ref().expect("selected"));

    state
        .stage_document_edit(
            key.clone(),
            "rAdjustParam",
            &adjust_json(4.25),
            TextForm::Json,
        )
        .expect("doc edit");
    let res = AnyResource::AdjustParam(AdjustParam::V256(Tbl2Body {
        head: (),
        records: vec![CAdjustParam { param: F32(7.5) }],
    }));
    state
        .stage_resource_edit(key.clone(), "rAdjustParam", res)
        .expect("resource edit");
    assert_eq!(selected_bytes(&state), adjust_bytes(7.5));

    assert!(state.undo_edit());
    assert_eq!(selected_bytes(&state), adjust_bytes(4.25));
    assert!(state.undo_edit());
    assert_eq!(selected_bytes(&state), adjust_bytes(1.5));
    assert!(state.redo_edit());
    assert_eq!(selected_bytes(&state), adjust_bytes(4.25));

    assert!(state.revert_entry(&key));
    assert!(state.edits.stack.is_empty());
    assert!(state.undo_edit());
    assert_eq!(state.edits.stack.len(), 1);
    assert!(state.revert_all());
    assert!(state.edits.stack.is_empty());
    assert!(state.undo_edit());
    assert_eq!(state.edits.stack.len(), 1);
}

#[test]
fn validation_reports_json_pointer_errors_and_missing_reference_warnings() {
    let mut state = open_state(None);
    let adjust_idx = find_entry_index(&state, ADJUST_ENTRY);
    state.select(adjust_idx);
    state.receive();
    state.want_text();
    state.receive();

    state.start_text_edit().expect("draft starts");
    let mut bad_doc: serde_json::Value =
        serde_json::from_str(&adjust_json(1.5)).expect("valid json");
    bad_doc["data"]["tbl2"]["adjust_param"]["V256"]["records"][0]["param"] =
        serde_json::json!("oops");
    state.edits.draft.as_mut().expect("draft").text =
        serde_json::to_string_pretty(&bad_doc).expect("json");
    let draft_check = state.validate_draft().expect("validates");
    assert!(!draft_check.is_valid());
    assert_eq!(
        draft_check.errors[0].pointer.as_deref(),
        Some("/data/tbl2/adjust_param/V256/records/0/param")
    );
    assert!(state.apply_draft().is_err());
    state.cancel_text_edit();
    assert!(state.edits.draft.is_none());

    let mrl_key = EditKey::new(
        ARCHIVE,
        MATERIAL_ENTRY,
        type_id_of_class("rMaterial").expect("rMaterial id"),
    );
    let mrl_with_missing = material_file(&[
        (texture_id(), "obj\\m01\\m01_BM"),
        (texture_id(), "obj\\m01\\ghost_tex"),
    ]);
    state
        .stage_raw_edit(
            mrl_key.clone(),
            "rMaterial",
            mrl_with_missing,
            Some(InterchangeMetadata {
                document_name: "m01.mrl".to_owned(),
                sidecar: None,
                notes: vec!["raw upload".to_owned()],
            }),
        )
        .expect("raw edit stages");
    let staged = state.edits.entries().get(&mrl_key).expect("staged");
    assert!(staged.validation.is_valid());
    assert_eq!(staged.validation.warning_count(), 1);
    assert!(staged.validation.reference_warnings[0].contains("ghost_tex"));
    assert!(state.revalidate_entry(&mrl_key).is_some());
}

#[test]
fn save_mod_and_build_modded_archives_write_interoperable_out_of_place_outputs() {
    let mut state = open_state(None);
    let key = EditKey::new(
        ARCHIVE,
        ADJUST_ENTRY,
        type_id_of_class("rAdjustParam").expect("id"),
    );
    state
        .stage_document_edit(key, "rAdjustParam", &adjust_json(9.25), TextForm::Json)
        .expect("document edit stages");

    let mod_bundle = state.prepare_save_mod().expect("mod bundle prepares");
    assert_eq!(mod_bundle.manifest.client, "02030004");
    assert_eq!(mod_bundle.manifest.files.len(), 1);
    assert_eq!(
        mod_bundle.manifest.files[0].base_sha256,
        sha256_hex(&adjust_bytes(1.5))
    );
    let mod_dir = tempfile::tempdir().expect("tempdir");
    assert_eq!(
        mod_bundle
            .write_with(|rel, bytes| write_relative(mod_dir.path(), rel, bytes))
            .expect("mod writes"),
        2
    );
    let parsed_manifest = ModManifest::from_json_slice(
        &std::fs::read(mod_dir.path().join("mod.json")).expect("mod.json"),
    )
    .expect("manifest parses");
    assert_eq!(parsed_manifest, mod_bundle.manifest);

    let built_bundle = state.build_modded_archives().expect("archives build");
    let out_dir = tempfile::tempdir().expect("tempdir");
    assert_eq!(
        built_bundle
            .write_with(|rel, bytes| write_relative(out_dir.path(), rel, bytes))
            .expect("archives write"),
        1
    );
    let cipher = Cipher::pc().expect("cipher");
    let built_arc = read_resource_archive(
        &std::fs::read(out_dir.path().join(ARCHIVE)).expect("built arc"),
        &cipher,
    )
    .expect("archive reads");
    assert_eq!(
        built_arc.entries[0].inflate().expect("inflates").data,
        adjust_bytes(9.25)
    );
}

#[test]
fn guarded_replace_enforces_modal_sha256_backup_and_rescan() {
    let cache = MemoryCache::default();
    let mut state = open_state(Some(&cache));
    let key = EditKey::new(
        ARCHIVE,
        ADJUST_ENTRY,
        type_id_of_class("rAdjustParam").expect("id"),
    );
    state
        .stage_document_edit(key, "rAdjustParam", &adjust_json(9.25), TextForm::Json)
        .expect("document edit stages");

    assert!(state.confirm_replace_in_archive().is_err());
    state
        .prepare_replace_in_archive(ARCHIVE)
        .expect("modal prepares");
    let modal = state.edits.pending_replace.as_ref().expect("modal open");
    assert!(modal.create_backup);
    assert_eq!(modal.preflight_errors.len(), 0);
    assert!(modal.target_path.ends_with(ARCHIVE));
    state.cancel_replace_in_archive();
    assert!(state.edits.pending_replace.is_none());

    state
        .prepare_replace_in_archive(ARCHIVE)
        .expect("modal re-opens");
    let plan = state.confirm_replace_in_archive().expect("plan confirms");
    assert!(state.edits.pending_replace.is_none());

    let disk_dir = tempfile::tempdir().expect("tempdir");
    let target = disk_dir.path().join("pack.arc");
    let backup = disk_dir.path().join("pack.arc.bak");
    let orig_arc_bytes = state
        .records
        .as_ref()
        .expect("records")
        .source
        .read(&ddon_client::index::SourceName::Archive(ARCHIVE.to_owned()))
        .expect("orig arc bytes");
    std::fs::write(&target, &orig_arc_bytes).expect("seed target");

    let cipher = Cipher::pc().expect("cipher");
    let outcome = plan
        .apply_with(
            || std::fs::read(&target).map_err(|e| e.to_string()),
            |orig| std::fs::write(&backup, orig).map_err(|e| e.to_string()),
            |patched| std::fs::write(&target, patched).map_err(|e| e.to_string()),
            &cipher,
        )
        .expect("replace succeeds");
    assert_eq!(outcome.entries_replaced, 1);
    assert!(outcome.backup_written);
    assert_eq!(std::fs::read(&backup).expect("bak"), orig_arc_bytes);
    assert_ne!(std::fs::read(&target).expect("patched"), orig_arc_bytes);

    let second = plan.apply_with(
        || std::fs::read(&target).map_err(|e| e.to_string()),
        |_| Ok(()),
        |_| Ok(()),
        &cipher,
    );
    assert!(second.is_err());

    state
        .opener()
        .replace_completed(ARCHIVE.to_owned(), Ok(outcome));
    state.receive();
    assert!(state.edits.stack.is_empty());
    assert!(
        state
            .edits
            .last_io_notice
            .as_ref()
            .is_some_and(|n| !n.is_error && n.message.contains("backup .bak"))
    );
    assert!(matches!(
        state.cache,
        Some(ddon_gui::client::CacheState::Rescanned { .. })
    ));
}

fn open_harness() -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("explorer builds");
    let source: Arc<dyn ddon_client::index::ByteSource> = counted(&editable_client());
    explorer.state.open(client_of(
        source,
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 860.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    harness.run();
    harness
}

#[test]
fn headless_window_drives_text_edit_validate_apply_and_shortcuts() {
    let mut harness = open_harness();
    let adjust_idx = find_entry_index(&harness.state().state, ADJUST_ENTRY);
    harness.state_mut().state.reveal(adjust_idx);
    harness.state_mut().state.select(adjust_idx);
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "Text").click();
    harness.run();

    harness.get_by_label("Edit JSON").click();
    harness.run();
    harness
        .state_mut()
        .state
        .edits
        .draft
        .as_mut()
        .expect("draft open")
        .text = adjust_json(6.5);
    harness.get_by_label("Validate").click();
    harness.run();
    harness.get_by_label("Apply").click();
    harness.run();

    assert!(harness.query_by_label_contains("* adjust.ajp").is_some());
    harness.get_by_label("Import file...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::ImportEditFile { .. })
    ));

    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run();
    assert!(harness.state().state.edits.stack.is_empty());
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Y);
    harness.run();
    assert_eq!(harness.state().state.edits.stack.dirty_count(), 1);
}

#[test]
fn headless_window_drives_changes_tab_save_build_and_replace_modal() {
    let mut harness = open_harness();
    let key = EditKey::new(
        ARCHIVE,
        ADJUST_ENTRY,
        type_id_of_class("rAdjustParam").expect("id"),
    );
    harness
        .state_mut()
        .state
        .stage_document_edit(
            key.clone(),
            "rAdjustParam",
            &adjust_json(6.5),
            TextForm::Json,
        )
        .expect("staged");
    harness.run();

    harness.get_by_role_and_label(Role::Tab, "Changes").click();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("1 modified entries")
            .is_some()
    );
    assert!(
        harness
            .query_by_label_contains("/data/tbl2/adjust_param/V256/records/0/param")
            .is_some()
    );

    harness.get_by_label("Save Mod...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::SaveMod(_))
    ));

    harness.get_by_label("Build Modded Archives...").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::BuildModdedArchives(_))
    ));

    harness.get_by_label("Replace in Archive...").click();
    harness.run();
    assert!(harness.state_mut().take_request().is_none());
    assert!(
        harness
            .query_by_label_contains("Confirm Archive Overwrite")
            .is_some()
    );
    assert!(
        harness
            .query_by_label_contains("Create .bak backup before overwriting")
            .is_some()
    );

    harness.get_by_label("Confirm Overwrite").click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_request(),
        Some(Request::ReplaceInArchive(plan)) if plan.create_backup && plan.archive == ARCHIVE
    ));

    let opener = harness.state().state.opener();
    opener.imported_edit(
        key,
        "rAdjustParam",
        "edited.json".to_owned(),
        adjust_json(8.0).into_bytes(),
    );
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Staged document `edited.json`")
            .is_some()
    );
    opener.edit_io(Ok("Saved mod (2 files)".to_owned()));
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Saved mod (2 files)")
            .is_some()
    );
}
