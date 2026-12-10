//! Headless `egui_kittest` window tests for global content search, virtualized multiline
//! tables, `rLayout` editing, CSV/TSV UI triggers, tree multi-select & batch export, "Other
//! files" toggle, inline item icon thumbnails, scoped `Ctrl+F` text search, and error jumps.

use crate::common::{BUILD, at_once, client_of, counted, no_repaint};
use crate::drawn::type_into;
use ddon_client::core::Resource;
use ddon_client::gui_message::{GuiMessage, Index, Package};
use ddon_client::item_list::{ItemList, ItemParam, Items};
use ddon_client::stage_layout::set_info::{Coord, Om};
use ddon_client::stage_layout::{Info, NEED_NUMS, SetInfo, SetInfos, StageLayout};
use ddon_client::tbl2::types::{Array, F32, List};
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{ArchiveEntry, texture};
use ddon_gui::edit::{EditPayload, key_of_selected};
use ddon_gui::export_io::{ExportPayload, ImportRequest};
use ddon_gui::ui::{Explorer, Pane, Request};
use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn gmd_bytes(package: &str, messages: &[&str], keys: &[(&str, u32)]) -> Vec<u8> {
    GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from(package),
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
    })
    .write(Layout::Pc)
    .expect("gmd")
}

fn lot_bytes() -> Vec<u8> {
    let om = Om {
        warp_point_id: 12,
        coord: Coord {
            name: Text::from("CrystalGate"),
            unit_id: 7,
            position: Array([F32(10.0), F32(0.0), F32(20.0)]),
            angle: Array([F32(0.0), F32(0.0), F32(0.0)]),
            scale: Array([F32(1.0), F32(1.0), F32(1.0)]),
            area_hit_no: 1,
        },
        ..Default::default()
    };
    let mut need_nums = [0; NEED_NUMS];
    need_nums[3] = 1;
    StageLayout::V117(SetInfos {
        need_nums,
        records: vec![SetInfo {
            id: 1,
            info: Info::Om(om),
        }],
    })
    .write(Layout::Pc)
    .expect("lot")
}

fn sample_item_list_bytes() -> Vec<u8> {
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

fn ui_fixture_client(large_gmd: bool) -> SyntheticClient {
    let item_list = sample_item_list_bytes();
    let item_gmd = gmd_bytes("item_name", &["Silver Herb"], &[("ITEM_NAME_500", 0)]);
    let dialog_msgs: Vec<String> = if large_gmd {
        (0..1200)
            .map(|i| {
                if i == 1150 {
                    "Deep Lestania Lore\nSecond Line".to_owned()
                } else {
                    format!("Row line {i}")
                }
            })
            .collect()
    } else {
        vec![
            "Welcome to Lestania".to_owned(),
            "Beware the White Dragon\nin the ruins".to_owned(),
        ]
    };
    let msg_refs: Vec<&str> = dialog_msgs.iter().map(String::as_str).collect();
    let keys: Vec<(&str, u32)> = if large_gmd {
        vec![("DLG_DEEP", 1150)]
    } else {
        vec![("DLG_WELCOME", 0), ("DLG_DRAGON", 1)]
    };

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
                    path: "ui\\dialog",
                    class: "rGUIMessage",
                    bytes: gmd_bytes("dialog", &msg_refs, &keys),
                },
                ArchiveEntry {
                    path: "stage\\st01\\lot",
                    class: "rLayout",
                    bytes: lot_bytes(),
                },
            ],
        )
        .loose("notes/readme.txt", b"Loose text readme".to_vec())
        .loose("notes/item.tags", b"tag1,tag2".to_vec())
        .loose("media/banner.dds", b"DDS ".to_vec())
        .loose("media/cutscene.wmv", vec![0x30, 0x26, 0xb2, 0x75])
        .loose("help/guide.hlp", b"Guide help".to_vec())
}

fn harness_of(client: &SyntheticClient) -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("cipher");
    explorer
        .state
        .open(client_of(counted(client), VersionList::Absent, None));
    let mut h = Harness::builder()
        .with_size(eframe::egui::vec2(1280.0, 860.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, explorer: &mut Explorer| explorer.ui(ui), explorer);
    h.run_steps(4);
    h
}

#[test]
fn palette_content_search_jumps_to_table_row_in_window() {
    let mut h = harness_of(&ui_fixture_client(false));
    h.get_by_label("Content search").click();
    h.run();
    type_into(&mut h, "Palette query", "lestania");
    h.run_steps(2);
    h.get_by_label_contains("DLG_WELCOME").click();
    h.run_steps(3);
    let sel = h.state().state.selected.as_ref().expect("selected");
    assert_eq!(sel.entry.slashed(), "ui/dialog.gmd");
    assert_eq!(h.state().handlers.table.highlighted_row, Some(0));
}

#[test]
fn virtualized_large_table_multiline_edit_csv_io_and_rlayout_work_in_window() {
    let mut h = harness_of(&ui_fixture_client(true));
    let gmd_idx = h
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.slashed() == "ui/dialog.gmd")
        .expect("dialog");
    h.state_mut().state.select(gmd_idx);
    h.state_mut()
        .handlers
        .table
        .request_row_jump("ui/dialog.gmd".to_owned(), Some(1150));
    h.run_steps(2);
    h.get_by_role_and_label(Role::Tab, "Table").click();
    h.run_steps(2);
    h.get_by_label_contains("(1200 of 1200 shown)");
    h.get_by_label_contains("Deep Lestania Lore").click();
    h.run();
    if let Some(ed) = h.state_mut().handlers.table.editing.as_mut() {
        ed.draft = "Edited Deep Lore\nLine Two".to_owned();
    }
    h.get_by_label("Apply edit").click();
    h.run();
    assert_eq!(h.state().state.edits.stack.dirty_count(), 1);

    h.get_by_label("Export CSV...").click();
    h.run();
    assert!(matches!(
        h.state_mut().take_request(),
        Some(Request::Export(ExportPayload::SingleFile { .. }))
    ));
    h.get_by_label("Export TSV...").click();
    h.run();
    assert!(matches!(
        h.state_mut().take_request(),
        Some(Request::Export(ExportPayload::SingleFile { .. }))
    ));
    h.get_by_label("Import CSV / TSV...").click();
    h.run();
    assert!(matches!(
        h.state_mut().take_request(),
        Some(Request::Import(ImportRequest::TableDelimited { .. }))
    ));

    let lot_idx = h
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rLayout")
        .expect("lot");
    h.state_mut().state.select(lot_idx);
    h.run_steps(2);
    h.get_by_role_and_label(Role::Tab, "Table").click();
    h.run_steps(2);
    h.get_by_label_contains("CrystalGate").click();
    h.run();
    if let Some(ed) = h.state_mut().handlers.table.editing.as_mut() {
        ed.draft = "EditedCrystal".to_owned();
    }
    h.get_by_label("Apply edit").click();
    h.run();
    assert_eq!(h.state().state.edits.stack.dirty_count(), 2);
}

#[test]
fn tree_other_files_toggle_and_multi_select_work_in_window() {
    let mut h = harness_of(&ui_fixture_client(false));
    assert!(h.query_by_label_contains("banner.dds").is_none());

    h.get_by_label("Other files").click();
    h.run_steps(2);
    type_into(&mut h, "Search", "banner");
    h.run_steps(3);
    h.get_by_label_contains("banner.dds").click();
    h.run_steps(2);
    let sel = h.state().state.selected.as_ref().expect("selected");
    assert_eq!(sel.entry.name(), "banner.dds");
    h.get_by_role_and_label(Role::Tab, "Hex").click();
    h.run_steps(2);
    h.get_by_label_contains("00000000");

    h.get_by_label("×").click();
    h.run_steps(2);
    type_into(&mut h, "Search", "readme");
    h.run_steps(3);
    h.get_by_label_contains("readme.txt").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Tab, "Text").click();
    h.run_steps(2);
    h.get_by_label_contains("Loose text readme");

    h.get_by_label("×").click();
    h.run_steps(3);
    type_into(&mut h, "Search", "item");
    h.run_steps(3);
    let first_idx = h.state().state.matching[0];
    let second_idx = h.state().state.matching[1];
    h.state_mut().state.view_state.tree_selection.clear();
    h.state_mut()
        .state
        .view_state
        .tree_selection
        .insert(first_idx);
    h.state_mut()
        .state
        .view_state
        .tree_selection
        .insert(second_idx);
    h.run();
    h.get_by_label_contains("(2 selected)");
}

#[test]
fn objects_items_renders_inline_icon_and_text_search_and_error_jump_work() {
    let mut h = harness_of(&ui_fixture_client(false));
    h.get_by_role_and_label(Role::Tab, "Objects").click();
    h.run_steps(3);
    h.get_by_label_contains("Items 1").click();
    h.run_steps(3);
    assert!(matches!(
        h.state().state.game.item_icons.get(&1),
        Some(Some(_))
    ));
    h.get_by_label_contains("Silver Herb").click();
    h.run_steps(2);

    let lot_idx = h
        .state()
        .state
        .tree
        .entries
        .iter()
        .position(|e| e.class == "rLayout")
        .expect("lot");
    h.state_mut().state.select(lot_idx);
    h.run_steps(2);
    h.get_by_role_and_label(Role::Tab, "Text").click();
    h.run_steps(4);
    h.key_combination_modifiers(Modifiers::COMMAND, &[Key::F]);
    h.run_steps(4);
    type_into(&mut h, "Find in document", "CrystalGate");
    h.run_steps(4);
    h.get_by_label_contains("1 / 1");
    h.get_by_label("Next").click();
    h.run_steps(2);
    h.get_by_label("Prev").click();
    h.run_steps(2);

    h.get_by_label("Edit JSON").click();
    h.run_steps(2);
    if let Some(draft) = h.state_mut().state.edits.draft.as_mut() {
        draft.text = draft.text.replace("\"CrystalGate\"", "\"ModifiedGate\"");
    }
    h.get_by_label("Apply").click();
    h.run_steps(4);

    let key = key_of_selected(h.state().state.selected.as_ref().expect("selected"));
    h.state_mut()
        .state
        .edits
        .stack
        .entries
        .get_mut(&key)
        .expect("edit")
        .validation
        .errors
        .push(ddon_export::modding::validate::ValidationError {
            pointer: Some("/data/class/stage_layout/V117/records/0/info/Om/coord/name".to_owned()),
            message: "synthetic field check".to_owned(),
        });
    let base_text = match h
        .state()
        .state
        .edits
        .entries()
        .get(&key)
        .expect("edit")
        .payload
    {
        EditPayload::Document { ref text, .. } => text.clone(),
        _ => String::new(),
    };
    assert!(base_text.contains("ModifiedGate"));
    h.get_by_role_and_label(Role::Tab, "Changes").click();
    h.run_steps(2);
    h.get_by_label("Jump to field").click();
    h.run_steps(3);
    assert!(h.state().state.view_state.text_highlighted_line.is_some());
    assert_eq!(
        h.state_mut()
            .dock_mut()
            .find_active_focused()
            .map(|(_, p)| *p),
        Some(Pane::Text)
    );
}
