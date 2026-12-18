//! Regression tests for review fixes: atomic disk archive replacement with preserved `.bak`,
//! relative path traversal rejection, draft/selection refresh on `ReplaceCompleted` without
//! cache, loose-file isolation in `prepare_save_mod`, and validation findings surfacing.

use crate::common::{BUILD, at_once, client_of, counted, no_repaint};
use ddon_client::catalog::ResourceId;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::dti::type_id_of_class;
use ddon_client::stage_layout::{Info, NEED_NUMS, SetInfo, SetInfos, StageLayout, set_info::Npc};
use ddon_client::tbl2::types::F32;
use ddon_client::tbl2::{AdjustParam, CAdjustParam, Tbl2Body};
use ddon_client::{BuildNumber, Layout};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_export::document::{self, TextForm};
use ddon_export::modding::archive::read_resource_archive;
use ddon_export::modding::validate::sha256_hex;
use ddon_gui::client::CacheState;
use ddon_gui::edit::EditKey;
use ddon_gui::state::{LOOSE, State};

#[expect(
    dead_code,
    reason = "unit tests exercise platform disk helpers directly without spawning GUI pickers"
)]
#[path = "../../src/platform.rs"]
pub(crate) mod platform;

const ARCHIVE: &str = "obj/pack.arc";
const ADJUST_ENTRY: &str = "param/adjust.ajp";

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

fn open_state() -> State {
    let client = SyntheticClient::pc(BuildNumber::new(BUILD)).archive(
        ARCHIVE,
        &[ArchiveEntry {
            path: "param\\adjust",
            class: "rAdjustParam",
            bytes: adjust_bytes(1.5),
        }],
    );
    let mut state = State::new(at_once(), no_repaint()).expect("state builds");
    state.open(client_of(
        counted(&client),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    state.receive();
    state
}

#[test]
fn platform_replace_preserves_existing_bak_and_writes_atomically() {
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("pack.arc");
    let backup = dir.path().join("pack.arc.bak");
    let state = open_state();
    let orig_arc_bytes = state
        .records
        .as_ref()
        .expect("records")
        .source
        .read(&ddon_client::index::SourceName::Archive(ARCHIVE.to_owned()))
        .expect("orig arc bytes");
    std::fs::write(&target, &orig_arc_bytes).expect("seed target");

    let key = EditKey::new(
        ARCHIVE,
        ADJUST_ENTRY,
        type_id_of_class("rAdjustParam").expect("id"),
    );
    let mut state1 = open_state();
    state1
        .stage_document_edit(
            key.clone(),
            "rAdjustParam",
            &adjust_json(3.0),
            TextForm::Json,
        )
        .expect("stage 1");
    let mut confirm1 = ddon_export::modding::archive::build_replace_confirmation(
        ARCHIVE,
        &dir.path().display().to_string(),
        &[state1.edits.entries().get(&key).expect("staged 1")],
        Ok::<_, String>(orig_arc_bytes.clone()),
        &Cipher::pc().expect("cipher"),
        Layout::Pc,
    );
    confirm1.target_path = target.display().to_string();
    let plan1 = confirm1.into_plan().expect("plan 1");

    let outcome1 = platform::replace_archive_plan_on_disk(&plan1).expect("first replace");
    assert_eq!(outcome1.entries_replaced, 1);
    assert_eq!(std::fs::read(&backup).expect("bak 1"), orig_arc_bytes);
    let patched1 = std::fs::read(&target).expect("target 1");
    assert_ne!(patched1, orig_arc_bytes);

    let entry_bytes = read_resource_archive(&patched1, &Cipher::pc().expect("cipher"))
        .expect("patched1 reads")
        .entries[0]
        .inflate()
        .expect("inflates")
        .data;
    let plan2 = ddon_gui::edit::ReplaceArchivePlan {
        archive: ARCHIVE.to_owned(),
        target_path: target.display().to_string(),
        create_backup: true,
        layout: Layout::Pc,
        entries: vec![ddon_gui::edit::ReplaceEntryPayload {
            entry: ADJUST_ENTRY.to_owned(),
            expected_base_sha256: sha256_hex(&entry_bytes),
            new_bytes: adjust_bytes(7.0),
        }],
    };
    let outcome2 = platform::replace_archive_plan_on_disk(&plan2).expect("second replace");
    assert_eq!(outcome2.entries_replaced, 1);
    assert_eq!(
        std::fs::read(&backup).expect("bak preserved"),
        orig_arc_bytes,
        "repeat replace must preserve the original .bak"
    );
    let patched2 = std::fs::read(&target).expect("target 2");
    assert_ne!(patched2, patched1);

    let has_tmp = std::fs::read_dir(dir.path())
        .expect("read_dir")
        .filter_map(Result::ok)
        .any(|e| e.file_name().to_string_lossy().contains(".tmp."));
    assert!(!has_tmp);
}

#[rstest::rstest]
#[case::parent_traversal("../outside.txt")]
#[case::nested_parent_traversal("obj/../../outside.txt")]
#[case::unix_absolute("/etc/passwd")]
#[case::windows_rooted("\\Windows\\evil.txt")]
#[case::windows_drive_relative("C:evil.txt")]
#[case::windows_drive_absolute("C:\\evil.txt")]
#[case::unc_path("\\\\server\\share\\evil.txt")]
#[case::empty("")]
fn platform_write_relative_rejects_escaping_paths(#[case] relative: &str) {
    let dir = tempfile::tempdir().expect("tempdir");
    let err = platform::write_relative(dir.path(), relative, b"evil")
        .expect_err("escaping path must be rejected");
    assert_ne!(err, "");
}

#[test]
fn platform_write_relative_writes_nested_relative_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    platform::write_relative(dir.path(), "obj/pack/param/adjust.ajp.json", b"{}")
        .expect("valid relative path writes");
    assert_eq!(
        std::fs::read(dir.path().join("obj/pack/param/adjust.ajp.json")).expect("read"),
        b"{}"
    );
}

#[test]
fn replace_completed_clears_archive_draft_refreshes_selection_and_rescans_without_cache() {
    let mut state = open_state();
    let adjust_idx = state
        .tree
        .entries
        .iter()
        .position(|entry| entry.slashed() == ADJUST_ENTRY)
        .expect("entry in tree");
    state.select(adjust_idx);
    state.receive();
    state.want_text();
    state.receive();

    state.start_text_edit().expect("draft starts");
    assert!(state.edits.draft.is_some());

    let outcome = ddon_gui::edit::ReplaceOutcome {
        archive: ARCHIVE.to_owned(),
        entries_replaced: 1,
        backup_written: true,
    };
    state
        .opener()
        .replace_completed(ARCHIVE.to_owned(), Ok(outcome));
    state.receive();

    assert!(state.edits.draft.is_none());
    assert!(matches!(state.cache, Some(CacheState::Rescanned { .. })));
    assert_eq!(
        state
            .selected
            .as_ref()
            .map(|selected| selected.entry.slashed()),
        Some(ADJUST_ENTRY.to_owned())
    );
}

#[test]
fn prepare_save_mod_ignores_loose_file_edits_when_archive_edits_exist() {
    let client = SyntheticClient::pc(BuildNumber::new(BUILD))
        .archive(
            ARCHIVE,
            &[ArchiveEntry {
                path: "param\\adjust",
                class: "rAdjustParam",
                bytes: adjust_bytes(1.5),
            }],
        )
        .loose("param/loose_adj.ajp", adjust_bytes(1.5));
    let mut state = State::new(at_once(), no_repaint()).expect("state builds");
    state.open(client_of(
        counted(&client),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    state.receive();

    let archive_key = EditKey::new(
        ARCHIVE,
        ADJUST_ENTRY,
        type_id_of_class("rAdjustParam").expect("id"),
    );
    state
        .stage_document_edit(
            archive_key,
            "rAdjustParam",
            &adjust_json(5.0),
            TextForm::Json,
        )
        .expect("archive edit stages");

    let loose_key = EditKey::new(
        LOOSE,
        "param/loose_adj.ajp",
        type_id_of_class("rAdjustParam").expect("id"),
    );
    state
        .stage_raw_edit(loose_key, "rAdjustParam", adjust_bytes(2.0), None)
        .expect("loose edit stages");

    let bundle = state
        .prepare_save_mod()
        .expect("loose edit must not abort saving archive edits");
    assert_eq!(bundle.manifest.files.len(), 1);
    assert_eq!(bundle.manifest.files[0].archive, ARCHIVE);
}

#[test]
fn imported_file_notice_surfaces_findings_when_errors_empty() {
    let lot = |reserved: u32| {
        let mut need_nums = [0; NEED_NUMS];
        need_nums[1] = reserved;
        StageLayout::V117(SetInfos {
            need_nums,
            records: vec![SetInfo {
                id: 1,
                info: Info::Npc(Npc::default()),
            }],
        })
        .write(Layout::Pc)
        .expect("layout writes")
    };
    let over_json = document::export(
        &ResourceId::StageLayout.info(),
        &lot(0),
        Layout::Pc,
        TextForm::Json,
        "pixels",
    )
    .expect("exports")
    .document;
    let client = SyntheticClient::pc(BuildNumber::new(BUILD)).archive(
        "stage/st01.arc",
        &[ArchiveEntry {
            path: "stage\\st01\\lot",
            class: "rLayout",
            bytes: lot(1),
        }],
    );
    let mut state = State::new(at_once(), no_repaint()).expect("state builds");
    state.open(client_of(
        counted(&client),
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    state.receive();

    let key = EditKey::new(
        "stage/st01.arc",
        "stage/st01/lot.lot",
        type_id_of_class("rLayout").expect("id"),
    );
    state
        .opener()
        .imported_edit(key, "rLayout", "over.lot.json".to_owned(), over_json);
    state.receive();

    let notice = state.edits.last_io_notice.as_ref().expect("notice");
    assert!(notice.is_error, "{notice:?}");
    assert!(
        notice.message.contains("reserves") || notice.message.contains("mSetInfoNeedNums"),
        "expected findings detail in notice, got: {}",
        notice.message
    );
}
