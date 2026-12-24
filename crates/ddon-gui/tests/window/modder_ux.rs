//! Unit and integration tests for global content search, virtualized multiline tables,
//! CSV/TSV bulk import, `rLayout` table editing, batch tree export, non-class tree files,
//! and text document search and pointer jumps.

use crate::common::{BUILD, at_once, client_of, counted, no_repaint, records_of};
use ddon_client::core::Resource;
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::item_list::{ItemList, ItemParam, Items};
use ddon_client::msg_set::{Groups, MsgData, MsgGroup, MsgSet, Slot};
use ddon_client::quest_text::{QuestText, TextData, Texts};
use ddon_client::stage_layout::set_info::{Coord, GeneralPoint, Npc, Om};
use ddon_client::stage_layout::{Info, NEED_NUMS, SetInfo, SetInfos, StageLayout};
use ddon_client::tbl2::types::{Array, Bool, F32, List};
use ddon_client::{BuildNumber, ClientBuild, Layout, Platform, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{ArchiveEntry, texture};
use ddon_export::document::{self, TextForm};
use ddon_gui::edit::key_of_selected;
use ddon_gui::export_io::{
    self, BatchExportKind, ExportPayload, ImportRequest, export_batch, export_table_delimited,
    import_table_delimited_bytes,
};
use ddon_gui::handlers::table::{self, DelimitedFormat, TableData};
use ddon_gui::handlers::{self, LedgerBadge};
use ddon_gui::palette::{self, Action, Mode};
use ddon_gui::search::{ContentIndex, ContentIndexProgress, ContentIndexState};
use ddon_gui::state::State;
use ddon_gui::tabs::{self, Family};
use ddon_gui::tree::{Filter, OTHER_CLASS};
use ddon_gui::ui::Pane;
use ddon_gui::ux::{CancelToken, jobs, text_nav};
use rstest::rstest;
use std::sync::Arc;

fn build_gmd(package_name: &str, messages: &[&str], keys: &[(&str, u32)]) -> Vec<u8> {
    let pkg = Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from(package_name),
        hash_table: None,
        indices: keys
            .iter()
            .map(|(name, index)| Index {
                index: *index,
                same_hash_different_name: None,
                hash_a: None,
                hash_b: None,
                name: Text::from(*name),
                link: None,
            })
            .collect(),
        messages: messages.iter().map(|s| Text::from(*s)).collect(),
    };
    GuiMessage::V10302(pkg).write(Layout::Pc).expect("gmd")
}

fn build_mss(npc_id: u32, gmd_index: u32) -> Vec<u8> {
    MsgSet::V3(Groups {
        groups: vec![Slot(Some(MsgGroup {
            group_serial: 10,
            npc_id,
            group_name_serial: 0,
            group_type: 1,
            name_disp_off: Bool(false),
            messages: vec![Slot(Some(MsgData {
                msg_serial: 77,
                gmd_index,
                msg_type: 0,
                jump_group_serial: 0,
                disp_type: 0,
                disp_time: 90,
                set_motion: 0,
                voice_req_no: -1,
                talk_face_type: 0,
            }))],
        }))],
    })
    .write(Layout::Pc)
    .expect("mss")
}

fn build_qtd(entries: &[(u32, u32)]) -> Vec<u8> {
    QuestText::V2(Texts {
        texts: entries
            .iter()
            .map(|&(kind, msg_gmd_idx)| TextData { kind, msg_gmd_idx })
            .collect(),
    })
    .write(Layout::Pc)
    .expect("qtd")
}

fn build_lot() -> Vec<u8> {
    let om = Om {
        warp_point_id: 301,
        coord: Coord {
            name: Text::from("Portcrystal"),
            unit_id: 55,
            position: Array([F32(10.0), F32(20.5), F32(-5.0)]),
            angle: Array([F32(0.0), F32(90.0), F32(0.0)]),
            scale: Array([F32(1.0), F32(1.0), F32(1.0)]),
            area_hit_no: 3,
        },
        ..Default::default()
    };
    let npc = Npc {
        npc_id: 42,
        coord: Coord {
            name: Text::from("Arisen Guide"),
            position: Array([F32(1.0), F32(2.0), F32(3.0)]),
            ..Default::default()
        },
        ..Default::default()
    };
    let pt = GeneralPoint {
        object_id: 999,
        coord: Coord {
            name: Text::from("SpawnPoint"),
            ..Default::default()
        },
        ..Default::default()
    };

    let mut need_nums = [0; NEED_NUMS];
    need_nums[1] = 1;
    need_nums[2] = 1;
    need_nums[3] = 1;
    StageLayout::V117(SetInfos {
        need_nums,
        records: vec![
            SetInfo {
                id: 100,
                info: Info::Om(om),
            },
            SetInfo {
                id: 101,
                info: Info::Npc(npc),
            },
            SetInfo {
                id: 102,
                info: Info::GeneralPoint(pt),
            },
        ],
    })
    .write(Layout::Pc)
    .expect("lot")
}

fn wave_bytes() -> Vec<u8> {
    let mut fmt = Vec::new();
    fmt.extend(1u16.to_le_bytes());
    fmt.extend(1u16.to_le_bytes());
    fmt.extend(8_000u32.to_le_bytes());
    fmt.extend(16_000u32.to_le_bytes());
    fmt.extend(2u16.to_le_bytes());
    fmt.extend(16u16.to_le_bytes());
    let data: Vec<u8> = [0i16, 1200, -1200, 0]
        .iter()
        .flat_map(|s| s.to_le_bytes())
        .collect();
    let mut body = b"WAVE".to_vec();
    for (id, chunk) in [(*b"fmt ", fmt), (*b"data", data)] {
        body.extend(id);
        body.extend(u32::try_from(chunk.len()).expect("len").to_le_bytes());
        body.extend(chunk);
    }
    let mut out = b"RIFF".to_vec();
    out.extend(u32::try_from(body.len()).expect("len").to_le_bytes());
    out.extend(body);
    out
}

fn sample_item_list() -> Vec<u8> {
    ItemList::V58(Items {
        items: vec![ItemParam {
            item_id: 500,
            name_id: 0,
            category2: 0,
            price: 100,
            sort_no: 1,
            name_sort_no: 1,
            attack_status: 0,
            is_use_job: 0,
            flag: 0,
            icon_no: 1,
            is_use_lv: 1,
            category: 1,
            stack_max: 99,
            rank: 0,
            grade: 0,
            icon_col_no: 0,
            params: List(vec![]),
            vs_enemy: List(vec![]),
            weapon: None,
            protector: None,
        }],
    })
    .write(Layout::Pc)
    .expect("ipa")
}

fn rich_client() -> SyntheticClient {
    let item_list = sample_item_list();
    let item_gmd = build_gmd(
        "item_name",
        &["Potion of Awakening", "Salubrious Brew"],
        &[("ITEM_NAME_500", 0), ("ITEM_NAME_501", 1)],
    );
    let dialog_gmd = build_gmd(
        "dialog_01",
        &[
            "Greetings, Arisen!\nWelcome to Lestania.",
            "Seek the White Dragon in the temple.",
        ],
        &[("DLG_HELLO", 0), ("DLG_DRAGON", 1)],
    );
    SyntheticClient::pc(BuildNumber::new(BUILD))
        .archive(
            "ui/gui_cmn.arc",
            &[
                ArchiveEntry {
                    path: "ui\\00_message\\common\\item_name",
                    class: "rGUIMessage",
                    bytes: item_gmd,
                },
                ArchiveEntry {
                    path: "ui\\00_common\\Item\\icon_item000001_ID",
                    class: "rTexture",
                    bytes: texture(),
                },
            ],
        )
        .archive(
            "game/data.arc",
            &[
                ArchiveEntry {
                    path: "etc\\itemlist",
                    class: "rItemList",
                    bytes: item_list,
                },
                ArchiveEntry {
                    path: "ui\\dialog_01",
                    class: "rGUIMessage",
                    bytes: dialog_gmd,
                },
                ArchiveEntry {
                    path: "ui\\npc_talk",
                    class: "rMsgSet",
                    bytes: build_mss(42, 1),
                },
                ArchiveEntry {
                    path: "quest\\q001",
                    class: "rQuestTextData",
                    bytes: build_qtd(&[(2, 1)]),
                },
                ArchiveEntry {
                    path: "stage\\st01\\lot",
                    class: "rLayout",
                    bytes: build_lot(),
                },
                ArchiveEntry {
                    path: "sound\\chime",
                    class: "rSoundSourceMSADPCM",
                    bytes: wave_bytes(),
                },
                ArchiveEntry {
                    path: "obj\\m01\\skipped",
                    class: "rArchive",
                    bytes: vec![1, 2, 3, 4],
                },
            ],
        )
        .loose("notes/readme.txt", b"Hello modders\nLine 2".to_vec())
        .loose("notes/items.tags", b"tag_a,tag_b".to_vec())
        .loose("media/preview.dds", b"DDS test".to_vec())
        .loose("media/intro.wmv", vec![0x30, 0x26, 0xb2, 0x75])
        .loose("help/manual.hlp", b"Help text".to_vec())
        .loose("extra/custom.msg", b"Custom msg line\n".to_vec())
        .loose("extra/custom.qtx", b"Custom qtx line\n".to_vec())
}

#[test]
fn content_index_scans_messages_names_and_supports_cancellation() {
    let client = rich_client();
    let (records, tree) = records_of(&client);
    let build = ClientBuild {
        platform: Platform::Pc,
        number: BuildNumber::new(BUILD),
    };
    let cancel = CancelToken::new();
    let progress = ContentIndexProgress::default();
    let index = ContentIndex::build(&records, &tree, build, None, None, &cancel, Some(&progress));
    assert_ne!(index.len(), 0);
    assert!(index.scanned_files >= 4);

    let gmd_hits = index.search("lestania", 10);
    assert_eq!(gmd_hits.len(), 1);
    assert_eq!(gmd_hits[0].entry_path, "ui/dialog_01.gmd");
    assert_eq!(gmd_hits[0].row_index, Some(0));
    assert!(gmd_hits[0].key_or_index.contains("DLG_HELLO"));

    let mss_hits = index.search("group_serial 10", 10);
    assert_eq!(mss_hits.len(), 1);
    assert_eq!(mss_hits[0].entry_path, "ui/npc_talk.mss");
    assert_eq!(mss_hits[0].row_index, Some(0));

    let qtd_hits = index.search("gmd_index 1", 10);
    assert!(qtd_hits.iter().any(|h| h.entry_path == "quest/q001.qtd"));

    let custom_msg_hits = index.search("custom msg", 10);
    assert_eq!(custom_msg_hits.len(), 1);
    assert_eq!(custom_msg_hits[0].entry_path, "extra/custom.msg");

    let custom_qtx_hits = index.search("custom qtx", 10);
    assert_eq!(custom_qtx_hits.len(), 1);
    assert_eq!(custom_qtx_hits[0].entry_path, "extra/custom.qtx");

    let enriched_hits = index.search("awakening", 10);
    assert_ne!(enriched_hits.len(), 0);
    assert!(
        enriched_hits
            .iter()
            .any(|h| h.entry_path.contains("item_name.gmd"))
    );

    assert_eq!(index.search("   ", 10).len(), 0);
    assert_eq!(index.search("dragon", 0).len(), 0);

    let pre_cancelled = CancelToken::new();
    pre_cancelled.cancel();
    let aborted = ContentIndex::build(&records, &tree, build, None, None, &pre_cancelled, None);
    assert_eq!(aborted.len(), 0);

    assert_eq!(palette::mode("? dragon"), (Mode::Content, "dragon"));
    assert_eq!(
        Action::SearchContent
            .shortcut()
            .map(palette::Shortcut::text),
        Some("Ctrl+Shift+F".to_owned())
    );
}

#[test]
fn state_ensure_content_index_and_active_jobs_report_progress() {
    let mut state = State::new(at_once(), no_repaint()).expect("state");
    state.open(client_of(
        counted(&rich_client()),
        VersionList::Absent,
        None,
    ));
    state.receive();
    assert!(matches!(state.content_index, ContentIndexState::Idle));

    let progress = Arc::new(ContentIndexProgress::default());
    progress
        .total
        .store(10, std::sync::atomic::Ordering::Release);
    progress.done.store(4, std::sync::atomic::Ordering::Release);
    state.content_index = ContentIndexState::Building(progress);
    let active = jobs::active_jobs(&state, false);
    assert!(active.iter().any(|j| j.summary() == "Content index (4/10)"));

    state.content_index = ContentIndexState::Idle;
    state.ensure_content_index();
    state.receive();
    assert!(matches!(
        &state.content_index,
        ContentIndexState::Ready(idx) if !idx.is_empty()
    ));
}

#[test]
fn large_table_has_no_500_row_cap_and_round_trips_multiline_csv_and_tsv() {
    let messages: Vec<String> = (0..1200)
        .map(|i| {
            if i == 0 {
                "Line one\nLine two, with \"quotes\"".to_owned()
            } else {
                format!("Message row {i}")
            }
        })
        .collect();
    let doc = serde_json::json!({
        "data": {
            "class": {
                "gui_message": {
                    "V10302": {
                        "language_id": 0,
                        "update_time": 0,
                        "package_name": "bulk_test",
                        "indices": [{ "index": 0, "name": "MSG_0" }],
                        "messages": messages,
                    }
                }
            }
        }
    });
    let td = TableData::from_json("rGUIMessage", "ui/bulk_test.gmd", doc, None);
    assert_eq!(td.rows.len(), 1200);
    let visible = td.visible_rows("", &[], None);
    assert_eq!(visible.len(), 1200);

    let csv_text = td.to_delimited_raw(&visible, DelimitedFormat::Csv);
    let edited_csv = csv_text
        .replacen("Message row 900", "\"Edited row 900\nMultiline\"", 1)
        .replacen("Message row 1199", "\"Edited \"\"final\"\" row\"", 1);
    let outcome = table::apply_delimited_import(&td, "bulk_test.csv", edited_csv.as_bytes())
        .expect("csv imports");
    assert_eq!(outcome.updated_cells, 2);
    assert_eq!(outcome.updated_rows, 2);
    let updated_val: serde_json::Value =
        serde_json::from_str(&outcome.updated_json).expect("valid json");
    assert_eq!(
        updated_val
            .pointer("/data/class/gui_message/V10302/messages/900")
            .and_then(|v| v.as_str()),
        Some("Edited row 900\nMultiline")
    );
    assert_eq!(
        updated_val
            .pointer("/data/class/gui_message/V10302/messages/1199")
            .and_then(|v| v.as_str()),
        Some("Edited \"final\" row")
    );

    let tsv_text = td.to_delimited_raw(&[0, 500], DelimitedFormat::Tsv);
    let edited_tsv = tsv_text.replacen("Message row 500", "\"TSV edited\twith tab\"", 1);
    let tsv_outcome = table::apply_delimited_import(&td, "bulk_test.tsv", edited_tsv.as_bytes())
        .expect("tsv imports");
    assert_eq!(tsv_outcome.updated_cells, 1);
}

#[rstest]
#[case::empty("empty.csv", b"".as_slice(), "empty")]
#[case::bad_utf8("bad.csv", &[0xff, 0xfe], "UTF-8")]
#[case::unterminated_quote("bad.csv", b"Index,Message\n0,\"unclosed", "unterminated")]
#[case::column_mismatch("bad.csv", b"Index,Message\n0", "expected 2 columns")]
#[case::unknown_headers("bad.csv", b"Foo,Bar\n1,2", "do not match")]
#[case::missing_row("bad.csv", b"Index,Message\n99,hello", "does not exist")]
#[case::invalid_index("bad.csv", b"Index,Message\nabc,hello", "invalid row index")]
fn delimited_import_refuses_malformed_inputs(
    #[case] name: &str,
    #[case] bytes: &[u8],
    #[case] expected: &str,
) {
    let doc = serde_json::json!({
        "data": {
            "class": {
                "gui_message": {
                    "V10302": {
                        "language_id": 0,
                        "update_time": 0,
                        "package_name": "p",
                        "indices": [],
                        "messages": ["one"]
                    }
                }
            }
        }
    });
    let td = TableData::from_json("rGUIMessage", "ui/p.gmd", doc, None);
    let err = table::apply_delimited_import(&td, name, bytes).expect_err("refused");
    assert!(err.contains(expected), "got: {err}");
}

fn folder_files(payload: ExportPayload) -> std::collections::BTreeMap<String, Vec<u8>> {
    match payload {
        ExportPayload::Folder { files, .. } => Some(files),
        _ => None,
    }
    .expect("expected Folder export payload")
}

#[test]
fn rlayout_is_routed_to_table_and_edits_round_trip() {
    assert!(handlers::shows_table("rLayout"));
    assert_eq!(Family::of("rLayout"), Family::Table);
    assert_eq!(tabs::main_for_class(Some("rLayout")), Pane::Table);
    assert_eq!(
        handlers::ledger_for_class("rLayout").badge,
        LedgerBadge::Editable
    );

    let lot_bytes = build_lot();
    let exported = document::export(
        &ddon_client::catalog::ResourceId::StageLayout.info(),
        &lot_bytes,
        Layout::Pc,
        TextForm::Json,
        "pixels",
    )
    .expect("lot exports");
    let doc: serde_json::Value = serde_json::from_slice(&exported.document).expect("json");
    let td = TableData::from_json("rLayout", "stage/st01/lot.lot", doc.clone(), None);
    assert_eq!(td.rows.len(), 3);
    assert!(td.columns.contains(&"PosX".to_owned()));
    assert!(td.columns.contains(&"AngleY".to_owned()));
    assert!(td.columns.contains(&"ScaleZ".to_owned()));
    assert!(td.columns.contains(&"ObjectId".to_owned()));

    let csv_raw = td.to_delimited_raw(&[0, 1, 2], DelimitedFormat::Csv);
    let edited_csv = csv_raw
        .replacen("Portcrystal", "Gran Soren Crystal", 1)
        .replacen("10.0", "123.5", 1);
    let (label, updated_json) = import_table_delimited_bytes(
        "rLayout",
        "stage/st01/lot.lot",
        &doc,
        None,
        "lot.csv",
        edited_csv.as_bytes(),
    )
    .expect("lot csv import");
    assert!(
        std::path::Path::new(&label)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
    );

    let no_change_err = import_table_delimited_bytes(
        "rLayout",
        "stage/st01/lot.lot",
        &doc,
        None,
        "lot.csv",
        csv_raw.as_bytes(),
    )
    .expect_err("no changes should refuse");
    assert!(no_change_err.contains("differed"));

    verify_lot_state_round_trip(&td, &updated_json);
}

fn verify_lot_state_round_trip(td: &TableData, updated_json: &str) {
    let mut state = State::new(at_once(), no_repaint()).expect("state");
    state.open(client_of(
        counted(&rich_client()),
        VersionList::Absent,
        None,
    ));
    state.receive();
    let lot_idx = state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rLayout")
        .expect("lot in tree");
    state.select(lot_idx);
    state.receive();
    let sel = state.selected.as_ref().expect("selected");
    let (default_name, bytes) = match export_table_delimited(sel, td, &[0], DelimitedFormat::Csv) {
        ExportPayload::SingleFile {
            default_name,
            bytes,
            ..
        } => Some((default_name, bytes)),
        _ => None,
    }
    .expect("expected SingleFile");
    assert_eq!(default_name, "lot.csv");
    assert!(String::from_utf8_lossy(&bytes).contains("Portcrystal"));

    let key = key_of_selected(sel);
    state
        .stage_document_edit(key, "rLayout", updated_json, TextForm::Json)
        .expect("lot stages");
    let overlaid = state
        .selected
        .as_ref()
        .expect("selected")
        .bytes
        .as_ref()
        .expect("bytes");
    let parsed = StageLayout::read(overlaid, Layout::Pc).expect("re-read lot");
    let infos = match parsed {
        StageLayout::V117(infos) => Some(infos),
        StageLayout::V82(_) | StageLayout::Unknown { .. } => None,
    }
    .expect("expected V117");
    let om = match &infos.records[0].info {
        Info::Om(om) => Some(om),
        _ => None,
    }
    .expect("expected Om");
    assert_eq!(
        String::from_utf8_lossy(om.coord.name.as_bytes()),
        "Gran Soren Crystal"
    );
    assert!((om.coord.position.0[0].0 - 123.5).abs() < 0.01);
}

#[test]
fn tree_other_files_filter_and_batch_export_cover_all_formats_and_errors() {
    let client = rich_client();
    let (records, tree) = records_of(&client);
    assert_eq!(tree.skipped.get("arc"), Some(&1));
    assert!(tree.other_entries.iter().any(|e| e.extension == "dds"));
    assert!(tree.other_entries.iter().any(|e| e.extension == "txt"));
    assert!(tree.other_entries.iter().any(|e| e.extension == "tags"));
    assert!(tree.other_entries.iter().any(|e| e.extension == "wmv"));
    assert!(tree.other_entries.iter().any(|e| e.extension == "hlp"));
    assert!(tree.other_entries.iter().all(|e| e.class == OTHER_CLASS));

    let only_class = tree.matching_with(&Filter::default(), false).expect("ok");
    let with_other = tree.matching_with(&Filter::default(), true).expect("ok");
    assert!(with_other.len() > only_class.len());
    assert_eq!(tabs::main_for_class(Some(OTHER_CLASS)), Pane::Hex);

    let folder_entries = tree.entries_under_folder(&with_other, "media");
    assert_eq!(folder_entries.len(), 2);

    let mut state = State::new(at_once(), no_repaint()).expect("state");
    state.open(client_of(counted(&client), VersionList::Absent, None));
    state.receive();

    let all_entries: Vec<usize> = (0..state.tree.total_entries()).collect();
    let raw_files =
        folder_files(export_batch(&state, &all_entries, BatchExportKind::Raw).expect("raw"));
    assert!(raw_files.contains_key("notes/readme.txt"));
    assert!(raw_files.contains_key("media/preview.dds"));
    assert!(raw_files.contains_key("ui/dialog_01.gmd"));

    let json_files =
        folder_files(export_batch(&state, &all_entries, BatchExportKind::Json).expect("json"));
    assert!(json_files.contains_key("ui/dialog_01.gmd.json"));

    let yaml_files =
        folder_files(export_batch(&state, &all_entries, BatchExportKind::Yaml).expect("yaml"));
    assert!(yaml_files.contains_key("stage/st01/lot.lot.yaml"));

    let png_files =
        folder_files(export_batch(&state, &all_entries, BatchExportKind::TexturePng).expect("png"));
    assert!(png_files.contains_key("ui/00_common/Item/icon_item000001_ID.png"));
    assert!(png_files.contains_key("ui/00_common/Item/icon_item000001_ID.png.json"));

    let wav_files =
        folder_files(export_batch(&state, &all_entries, BatchExportKind::SoundWav).expect("wav"));
    assert!(wav_files.contains_key("sound/chime.wav"));

    assert!(export_batch(&state, &[], BatchExportKind::Raw).is_err());
    let lot_idx = state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rLayout")
        .expect("lot");
    assert!(export_batch(&state, &[lot_idx], BatchExportKind::TexturePng).is_err());
    let _ = records;
}

#[test]
fn text_nav_finds_matches_maps_pointers_and_extracts_error_lines() {
    let doc = "{\n  \"data\": {\n    \"records\": [\n      {\n        \"name\": \"Dragon\",\n        \"nested~key/slash\": 42\n      },\n      {\n        \"name\": \"dragon scale\"\n      }\n    ]\n  }\n}";
    let matches = text_nav::find_text_matches(doc, "dragon");
    assert_eq!(matches.len(), 2);
    assert_eq!(matches[0].line, 4);
    assert_eq!(matches[1].line, 8);
    assert_eq!(text_nav::find_text_matches(doc, "").len(), 0);

    let unicode = "First line\nCafé DRAGON\nThird";
    let u_matches = text_nav::find_text_matches(unicode, "café");
    assert_eq!(u_matches.len(), 1);
    assert_eq!(u_matches[0].line, 1);

    assert_eq!(text_nav::find_text_matches("İ", "\u{307}"), []);
    let folded_matches = text_nav::find_text_matches("İ", "i\u{307}");
    assert_eq!(folded_matches.len(), 1);
    assert_eq!(folded_matches[0].doc_char_start, 0);
    assert_eq!(folded_matches[0].doc_char_end, 1);

    assert_eq!(
        text_nav::pointer_to_line(doc, "/data/records/0/name"),
        Some(4)
    );
    assert_eq!(
        text_nav::pointer_to_line(doc, "/data/records/0/nested~0key~1slash"),
        Some(5)
    );
    assert_eq!(
        text_nav::pointer_to_line(doc, "/data/records/1/name"),
        Some(8)
    );
    assert_eq!(
        text_nav::pointer_to_line(doc, "/data/records/0/missing"),
        Some(3)
    );
    assert_eq!(
        text_nav::extract_line_from_error("the JSON: invalid value at line 14 column 5"),
        Some(13)
    );
    assert_eq!(text_nav::char_offset_of_line("ab\ncd\nef", 1), 3);
}

#[test]
fn prepare_table_import_and_request_item_icon_work() {
    let mut state = State::new(at_once(), no_repaint()).expect("state");
    state.open(client_of(
        counted(&rich_client()),
        VersionList::Absent,
        None,
    ));
    state.receive();

    state.request_item_icon(1);
    state.receive();
    assert!(matches!(state.game.item_icons.get(&1), Some(Some(_))));

    let gmd_idx = state
        .tree
        .entries
        .iter()
        .position(|e| e.entry_path_or_slashed() == "ui/dialog_01.gmd")
        .expect("dialog gmd");
    state.select(gmd_idx);
    state.receive();

    let sel = state.selected.as_ref().expect("selected");
    let td = table::build(
        sel,
        state.records.as_ref().expect("rec"),
        state.client_build(),
        None,
    )
    .expect("table");
    let req = export_io::prepare_table_import(&state, &td).expect("import req");
    assert!(matches!(
        req,
        ImportRequest::TableDelimited {
            class: "rGUIMessage",
            ..
        }
    ));
}

trait EntrySlashedExt {
    fn entry_path_or_slashed(&self) -> String;
}

impl EntrySlashedExt for ddon_gui::tree::Entry {
    fn entry_path_or_slashed(&self) -> String {
        self.slashed()
    }
}
