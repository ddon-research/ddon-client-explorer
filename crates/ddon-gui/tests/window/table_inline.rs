//! Tests for inline enrichment extraction (`<key>_name`, `_names`, `_text`, `_path`,
//! `_area_name`, `_command`, `_description`, `_japanese`, `_english`) into GUI table cells
//! and `cResPath` jump targets.

use ddon_client::{
    deps::ResourceKey,
    dti::{ResPathId, type_id_of_class},
};
use ddon_gui::handlers::table::TableData;

#[test]
fn flat_and_array_elements_extract_inline_badges_and_res_path_jumps() {
    let model_type = type_id_of_class("rModel").expect("rModel");
    let model_res = ResPathId::of(model_type, b"obj\\m01").0;
    let flat_doc = serde_json::json!({
        "enriched": true,
        "data": {
            "stage_id": 100,
            "stage_id_name": "White Dragon",
            "stage_id_name_japanese": "白竜",
            "stage_id_name_english": "White Dragon",
            "res": model_res,
            "res_path": "obj\\m01",
            "stages": [200, 300],
            "stages_name": ["Lestania", null],
            "stages_name_japanese": ["レスタニア", null],
            "stages_name_english": ["Lestania", null]
        }
    });
    let flat = TableData::from_json("rTable", "param/test", flat_doc, None);
    let paths: Vec<&str> = flat
        .rows
        .iter()
        .filter_map(|r| r.cells.first().map(|c| c.raw.as_str()))
        .collect();
    assert!(paths.contains(&"data.stage_id"), "{paths:?}");
    assert!(paths.contains(&"data.res"), "{paths:?}");
    assert!(paths.contains(&"data.stages[0]"), "{paths:?}");
    assert!(!paths.iter().any(|p| p.contains("_name")), "{paths:?}");
    assert!(!paths.iter().any(|p| p.contains("_path")), "{paths:?}");

    let stage_row = flat
        .rows
        .iter()
        .find(|r| r.cells[0].raw == "data.stage_id")
        .expect("stage row");
    assert_eq!(
        stage_row.cells[2].badge.as_deref(),
        Some("White Dragon (白竜)")
    );

    let res_row = flat
        .rows
        .iter()
        .find(|r| r.cells[0].raw == "data.res")
        .expect("res row");
    assert_eq!(res_row.cells[2].badge.as_deref(), Some("obj\\m01"));
    let jump = res_row.cells[1].jump.as_ref().expect("inline res jump");
    assert_eq!(jump.label, "obj\\m01 (rModel)");
    assert_eq!(
        jump.key,
        ResourceKey::Path {
            type_id: model_type,
            path: "obj\\m01".to_owned()
        }
    );

    let list_stage_row = flat
        .rows
        .iter()
        .find(|r| r.cells[0].raw == "data.stages[0]")
        .expect("list stage row");
    assert_eq!(
        list_stage_row.cells[2].badge.as_deref(),
        Some("Lestania (レスタニア)")
    );
}

#[test]
fn item_array_table_extracts_inline_badges_jpen_and_hides_helper_columns() {
    let model_type = type_id_of_class("rModel").expect("rModel");
    let model_res = ResPathId::of(model_type, b"obj\\m01").0;
    let array_doc = serde_json::json!({
        "enriched": true,
        "data": {
            "tbl2": {
                "item_list": {
                    "V58": {
                        "records": [{
                            "item_id": 34,
                            "item_id_name": "Healing Potion",
                            "item_id_name_japanese": "回復薬",
                            "item_id_name_english": "Healing Potion",
                            "item_id_description": "Recovers health.",
                            "name_id": 0,
                            "name_id_text": "Healing Potion",
                            "flag": 5,
                            "flag_names": ["FLAG_TYPE_SELL", "FLAG_TYPE_UNUSE_LOBBY"],
                            "stage_no": 200,
                            "stage_no_name": "Lestania",
                            "stage_no_area_name": "Mysree",
                            "msg_idx": 1,
                            "msg_idx_text": "Slash",
                            "msg_idx_command": "Press Square",
                            "res": model_res,
                            "res_path": "obj\\m01"
                        }]
                    }
                }
            }
        }
    });
    let tbl = TableData::from_json("rItemList", "base/etc/itemlist.ipa", array_doc, None);
    assert_eq!(
        tbl.columns,
        vec![
            "#", "flag", "item_id", "msg_idx", "name_id", "res", "stage_no"
        ]
    );
    let cells = &tbl.rows[0].cells;
    assert_eq!(
        cells[1].badge.as_deref(),
        Some("FLAG_TYPE_SELL / FLAG_TYPE_UNUSE_LOBBY")
    );
    assert_eq!(
        cells[2].badge.as_deref(),
        Some("Healing Potion (回復薬) — Recovers health.")
    );
    assert_eq!(cells[3].badge.as_deref(), Some("Slash / Press Square"));
    assert_eq!(cells[4].badge.as_deref(), Some("Healing Potion"));
    assert_eq!(cells[5].badge.as_deref(), Some("obj\\m01"));
    assert_eq!(
        cells[5].jump.as_ref().map(|j| j.label.as_str()),
        Some("obj\\m01 (rModel)")
    );
    assert_eq!(cells[6].badge.as_deref(), Some("Lestania / Mysree"));
}

#[test]
fn specialized_msg_set_and_quest_text_extract_inline_badges() {
    let mss_doc = serde_json::json!({
        "enriched": true,
        "data": {
            "class": {
                "msg_set": {
                    "V3": {
                        "groups": [{
                            "group_serial": 1,
                            "npc_id": 10,
                            "npc_id_name": "Joseph",
                            "npc_id_name_japanese": "ジョゼフ",
                            "npc_id_name_english": "Joseph",
                            "messages": [{
                                "msg_serial": 2,
                                "gmd_index": 3,
                                "gmd_index_text": "Welcome",
                                "gmd_index_text_japanese": "ようこそ",
                                "gmd_index_text_english": "Welcome",
                                "msg_type": 0,
                                "voice_req_no": 0
                            }]
                        }]
                    }
                }
            }
        }
    });
    let mss = TableData::from_json("rMsgSet", "ui/npc_talk.mss", mss_doc, None);
    assert_eq!(
        mss.rows[0].cells[2].badge.as_deref(),
        Some("Joseph (ジョゼフ)")
    );
    assert_eq!(
        mss.rows[0].cells[5].badge.as_deref(),
        Some("Welcome (ようこそ)")
    );

    let qtd_doc = serde_json::json!({
        "enriched": true,
        "data": {
            "class": {
                "quest_text": {
                    "V2": {
                        "texts": [{
                            "kind": 0,
                            "msg_gmd_idx": 1,
                            "msg_gmd_idx_text": "Go to the gate"
                        }]
                    }
                }
            }
        }
    });
    let qtd = TableData::from_json("rQuestTextData", "quest/q001.qtd", qtd_doc, None);
    assert_eq!(
        qtd.rows[0].cells[2].badge.as_deref(),
        Some("Go to the gate")
    );
}
