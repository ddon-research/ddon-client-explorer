//! JSON document extractors turning `rGUIMessage`, `rMsgSet`, `rQuestTextData`, `rTbl2`,
//! `rTable`, and standalone XFS documents into spreadsheet columns and rows with inline
//! enriched badges and clickable `cResPath` jump targets.

use super::table::{CellKind, TableCell, TableRow};
use super::{JumpTarget, res_path_key, resource_key_of};
use ddon_client::enrich::Translation;
use serde_json::Value;
use std::collections::BTreeMap;

/// Extracted enrichment entry from the exported document's `"enriched"` object.
#[derive(Debug, Clone)]
pub(crate) struct EnrichedEntry {
    pub badge: String,
    pub jump: Option<JumpTarget>,
}

/// Extracts all enriched annotations from a document JSON's `"enriched"` map.
pub(crate) fn parse_enriched(doc: &Value) -> BTreeMap<String, EnrichedEntry> {
    let mut map = BTreeMap::new();
    let Some(obj) = doc.get("enriched").and_then(Value::as_object) else {
        return map;
    };
    for (dot_path, val) in obj {
        let Some(entry) = val.as_object() else {
            continue;
        };
        let kind = entry
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let name = value_as_text(entry.get("name"));
        let jp = entry.get("japanese").and_then(Value::as_str);
        let en = entry.get("english").and_then(Value::as_str);
        let class = entry.get("class").and_then(Value::as_str);
        let badge = match (en, jp) {
            (Some(en), Some(jp)) if !en.is_empty() && en != jp => format!("{kind}: {en} ({jp})"),
            (Some(en), _) if !en.is_empty() => format!("{kind}: {en}"),
            (_, Some(jp)) if !jp.is_empty() => format!("{kind}: {jp}"),
            _ if !name.is_empty() => format!("{kind}: {name}"),
            _ => kind.clone(),
        };
        let jump = if kind == "resource"
            && let Some(res_class) = class
            && !name.is_empty()
        {
            resource_key_of(res_class, &name).map(|key| JumpTarget {
                label: format!("{name} ({res_class})"),
                key,
            })
        } else {
            None
        };
        map.insert(dot_path.clone(), EnrichedEntry { badge, jump });
    }
    map
}

pub(crate) fn extract_gmd(
    doc: &Value,
    enriched: &BTreeMap<String, EnrichedEntry>,
    slashed_path: &str,
    translation: Option<&Translation>,
) -> (Vec<String>, Vec<TableRow>, String) {
    let Some(v) = doc.pointer("/data/class/gui_message/V10302") else {
        return extract_generic_table(doc, enriched);
    };
    let mut keys_by_index: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    if let Some(indices) = v.get("indices").and_then(Value::as_array) {
        for idx_val in indices {
            let msg_idx = idx_val
                .get("index")
                .and_then(Value::as_u64)
                .and_then(|n| usize::try_from(n).ok());
            let name = value_as_text(idx_val.get("name"));
            if let Some(at) = msg_idx {
                keys_by_index.entry(at).or_default().push(name);
            }
        }
    }
    let messages = v
        .get("messages")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let pkg = value_as_text(v.get("package_name"));
    let columns = vec![
        "Index".to_owned(),
        "Key".to_owned(),
        "Message".to_owned(),
        "Translation".to_owned(),
    ];
    let mut rows = Vec::with_capacity(messages.len());
    for (idx, msg) in messages.iter().enumerate() {
        let raw_msg = value_as_text(Some(msg));
        let key_text = keys_by_index.get(&idx).map_or_default(|k| k.join(", "));
        let translated = u32::try_from(idx).ok().and_then(|msg_id| {
            let tr = translation?;
            let entry = tr
                .text(slashed_path, msg_id)
                .or_else(|| tr.text(&pkg, msg_id))?;
            Some(format!("EN: {} / JP: {}", entry.english, entry.japanese))
        });
        let pointer = if msg.is_string() {
            Some(format!("/data/class/gui_message/V10302/messages/{idx}"))
        } else {
            None
        };
        rows.push(TableRow {
            index: idx,
            cells: vec![
                readonly_cell(idx.to_string()),
                readonly_cell(key_text),
                TableCell {
                    raw: raw_msg,
                    badge: None,
                    jump: None,
                    pointer,
                    kind: CellKind::Text,
                },
                TableCell {
                    raw: translated.clone().unwrap_or_default(),
                    badge: translated,
                    jump: None,
                    pointer: None,
                    kind: CellKind::ReadOnly,
                },
            ],
        });
    }
    let subtitle = format!("Package `{pkg}`: {} messages", rows.len());
    (columns, rows, subtitle)
}

pub(crate) fn extract_msg_set(
    doc: &Value,
    enriched: &BTreeMap<String, EnrichedEntry>,
) -> (Vec<String>, Vec<TableRow>, String) {
    let Some(groups) = doc
        .pointer("/data/class/msg_set/V3/groups")
        .and_then(Value::as_array)
    else {
        return extract_generic_table(doc, enriched);
    };
    let columns = vec![
        "Group".to_owned(),
        "GroupSerial".to_owned(),
        "NpcId".to_owned(),
        "MsgIdx".to_owned(),
        "MsgSerial".to_owned(),
        "GmdIndex".to_owned(),
        "MsgType".to_owned(),
        "VoiceReqNo".to_owned(),
    ];
    let mut rows = Vec::new();
    for (g_idx, group_slot) in groups.iter().enumerate() {
        let Some(group) = group_slot.as_object() else {
            continue;
        };
        let npc_dot = format!("data.class.msg_set.V3.groups[{g_idx}].npc_id");
        let npc_badge = enriched.get(&npc_dot).map(|e| e.badge.clone());
        let msgs = group
            .get("messages")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        for (m_idx, msg_slot) in msgs.iter().enumerate() {
            let Some(msg) = msg_slot.as_object() else {
                continue;
            };
            let base_ptr = format!("/data/class/msg_set/V3/groups/{g_idx}/messages/{m_idx}");
            let gmd_dot =
                format!("data.class.msg_set.V3.groups[{g_idx}].messages[{m_idx}].gmd_index");
            rows.push(TableRow {
                index: rows.len(),
                cells: vec![
                    readonly_cell(g_idx.to_string()),
                    scalar_cell(
                        group.get("group_serial"),
                        Some(format!(
                            "/data/class/msg_set/V3/groups/{g_idx}/group_serial"
                        )),
                        None,
                    ),
                    scalar_cell(
                        group.get("npc_id"),
                        Some(format!("/data/class/msg_set/V3/groups/{g_idx}/npc_id")),
                        npc_badge.clone(),
                    ),
                    readonly_cell(m_idx.to_string()),
                    scalar_cell(
                        msg.get("msg_serial"),
                        Some(format!("{base_ptr}/msg_serial")),
                        None,
                    ),
                    scalar_cell(
                        msg.get("gmd_index"),
                        Some(format!("{base_ptr}/gmd_index")),
                        enriched.get(&gmd_dot).map(|e| e.badge.clone()),
                    ),
                    scalar_cell(
                        msg.get("msg_type"),
                        Some(format!("{base_ptr}/msg_type")),
                        None,
                    ),
                    scalar_cell(
                        msg.get("voice_req_no"),
                        Some(format!("{base_ptr}/voice_req_no")),
                        None,
                    ),
                ],
            });
        }
    }
    let subtitle = format!(
        "{} enabled messages across {} groups",
        rows.len(),
        groups.len()
    );
    (columns, rows, subtitle)
}

pub(crate) fn extract_quest_text(
    doc: &Value,
    enriched: &BTreeMap<String, EnrichedEntry>,
) -> (Vec<String>, Vec<TableRow>, String) {
    let Some(texts) = doc
        .pointer("/data/class/quest_text/V2/texts")
        .and_then(Value::as_array)
    else {
        return extract_generic_table(doc, enriched);
    };
    let columns = vec!["Row".to_owned(), "Type".to_owned(), "GmdIndex".to_owned()];
    let mut rows = Vec::with_capacity(texts.len());
    for (idx, item) in texts.iter().enumerate() {
        let gmd_dot = format!("data.class.quest_text.V2.texts[{idx}].msg_gmd_idx");
        rows.push(TableRow {
            index: idx,
            cells: vec![
                readonly_cell(idx.to_string()),
                scalar_cell(
                    item.get("kind"),
                    Some(format!("/data/class/quest_text/V2/texts/{idx}/kind")),
                    None,
                ),
                scalar_cell(
                    item.get("msg_gmd_idx"),
                    Some(format!("/data/class/quest_text/V2/texts/{idx}/msg_gmd_idx")),
                    enriched.get(&gmd_dot).map(|e| e.badge.clone()),
                ),
            ],
        });
    }
    let subtitle = format!("{} quest text entries", rows.len());
    (columns, rows, subtitle)
}

pub(crate) fn extract_stage_layout(
    doc: &Value,
    enriched: &BTreeMap<String, EnrichedEntry>,
) -> (Vec<String>, Vec<TableRow>, String) {
    let Some(records) = doc
        .pointer("/data/class/stage_layout/V117/records")
        .and_then(Value::as_array)
    else {
        return extract_generic_table(doc, enriched);
    };
    let columns: Vec<String> = [
        "#",
        "Id",
        "Kind",
        "Name",
        "UnitId",
        "ObjectId",
        "PosX",
        "PosY",
        "PosZ",
        "AngleX",
        "AngleY",
        "AngleZ",
        "ScaleX",
        "ScaleY",
        "ScaleZ",
        "AreaHitNo",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let mut rows = Vec::with_capacity(records.len());
    for (idx, record) in records.iter().enumerate() {
        rows.push(build_stage_layout_row(idx, record, enriched));
    }
    let subtitle = format!("{} stage layout records", rows.len());
    (columns, rows, subtitle)
}

fn build_stage_layout_row(
    idx: usize,
    record: &Value,
    enriched: &BTreeMap<String, EnrichedEntry>,
) -> TableRow {
    let rec_ptr = format!("/data/class/stage_layout/V117/records/{idx}");
    let rec_dot = format!("data.class.stage_layout.V117.records[{idx}]");
    let id_cell = scalar_cell(record.get("id"), Some(format!("{rec_ptr}/id")), None);

    let (kind_name, inner_obj) = record
        .get("info")
        .and_then(Value::as_object)
        .and_then(|map| map.iter().next())
        .map_or(("", None), |(k, v)| (k.as_str(), v.as_object()));

    let direct_coord = inner_obj.is_some_and(|obj| obj.contains_key("coord"));
    let (coord, coord_ptr, coord_dot) = if direct_coord {
        (
            inner_obj.and_then(|obj| obj.get("coord")),
            format!("{rec_ptr}/info/{kind_name}/coord"),
            format!("{rec_dot}.info.{kind_name}.coord"),
        )
    } else {
        let om_obj = inner_obj
            .and_then(|obj| obj.get("om"))
            .and_then(Value::as_object);
        (
            om_obj.and_then(|om| om.get("coord")),
            format!("{rec_ptr}/info/{kind_name}/om/coord"),
            format!("{rec_dot}.info.{kind_name}.om.coord"),
        )
    };

    let obj_id_cell =
        stage_layout_object_id_cell(kind_name, inner_obj, &rec_ptr, &rec_dot, enriched);
    let vec_cell = |field: &str, axis: usize| {
        let val = coord
            .and_then(|c| c.get(field))
            .and_then(Value::as_array)
            .and_then(|arr| arr.get(axis));
        scalar_cell(val, Some(format!("{coord_ptr}/{field}/{axis}")), None)
    };
    let name_badge = enriched
        .get(&format!("{coord_dot}.name"))
        .map(|e| e.badge.clone());
    let cells = vec![
        readonly_cell(idx.to_string()),
        id_cell,
        readonly_cell(kind_name.to_owned()),
        scalar_cell(
            coord.and_then(|c| c.get("name")),
            Some(format!("{coord_ptr}/name")),
            name_badge,
        ),
        scalar_cell(
            coord.and_then(|c| c.get("unit_id")),
            Some(format!("{coord_ptr}/unit_id")),
            None,
        ),
        obj_id_cell,
        vec_cell("position", 0),
        vec_cell("position", 1),
        vec_cell("position", 2),
        vec_cell("angle", 0),
        vec_cell("angle", 1),
        vec_cell("angle", 2),
        vec_cell("scale", 0),
        vec_cell("scale", 1),
        vec_cell("scale", 2),
        scalar_cell(
            coord.and_then(|c| c.get("area_hit_no")),
            Some(format!("{coord_ptr}/area_hit_no")),
            None,
        ),
    ];
    TableRow { index: idx, cells }
}

fn stage_layout_object_id_cell(
    kind_name: &str,
    inner: Option<&serde_json::Map<String, Value>>,
    rec_ptr: &str,
    rec_dot: &str,
    enriched: &BTreeMap<String, EnrichedEntry>,
) -> TableCell {
    let field = match kind_name {
        "Npc" => Some(("npc_id", false)),
        "Enemy" => Some(("group", false)),
        "GeneralPoint" => Some(("object_id", false)),
        "OmGather" | "OmTreasureBox" => Some(("item_list_id", false)),
        "OmBoard" => Some(("board_id", false)),
        "OmDoor" | "OmBlock" | "OmEx" => Some(("quest_id", false)),
        "OmCtrl" => Some(("key_item_no", false)),
        "OmBowlOfLife" => Some(("id", false)),
        "Om" => Some(("warp_point_id", false)),
        "" => None,
        _ => Some(("warp_point_id", true)),
    };
    let Some((key, under_om)) = field else {
        return readonly_cell(String::new());
    };
    let val = if under_om {
        inner
            .and_then(|m| m.get("om"))
            .and_then(Value::as_object)
            .and_then(|om| om.get(key))
    } else {
        inner.and_then(|m| m.get(key))
    };
    let (ptr, dot) = if under_om {
        (
            format!("{rec_ptr}/info/{kind_name}/om/{key}"),
            format!("{rec_dot}.info.{kind_name}.om.{key}"),
        )
    } else {
        (
            format!("{rec_ptr}/info/{kind_name}/{key}"),
            format!("{rec_dot}.info.{kind_name}.{key}"),
        )
    };
    let badge = enriched.get(&dot).map(|e| e.badge.clone());
    scalar_cell(val, Some(ptr), badge)
}

pub(crate) fn extract_generic_table(
    doc: &Value,
    enriched: &BTreeMap<String, EnrichedEntry>,
) -> (Vec<String>, Vec<TableRow>, String) {
    let data = doc.get("data").unwrap_or(doc);
    if let Some((ptr_prefix, dot_prefix, array)) = find_primary_array(data, "/data", "data") {
        return build_array_table(&ptr_prefix, &dot_prefix, array, enriched);
    }
    let mut rows = Vec::new();
    flatten_object(data, "/data", "data", enriched, &mut rows, 0);
    let columns = vec!["Path".to_owned(), "Value".to_owned(), "Enriched".to_owned()];
    let subtitle = format!("{} fields", rows.len());
    (columns, rows, subtitle)
}

fn find_primary_array<'a>(
    value: &'a Value,
    ptr: &str,
    dot: &str,
) -> Option<(String, String, &'a [Value])> {
    let mut best: Option<BestArray<'a>> = None;
    search_arrays(value, ptr, dot, 0, &mut best);
    best.map(|found| (found.ptr, found.dot, found.items))
}

struct BestArray<'a> {
    score: usize,
    ptr: String,
    dot: String,
    items: &'a [Value],
}

fn search_arrays<'a>(
    value: &'a Value,
    ptr: &str,
    dot: &str,
    depth: usize,
    best: &mut Option<BestArray<'a>>,
) {
    if depth > 5 {
        return;
    }
    match value {
        Value::Array(items) if !items.is_empty() && items.iter().any(Value::is_object) => {
            let score = items.len();
            if best.as_ref().is_none_or(|found| score > found.score) {
                *best = Some(BestArray {
                    score,
                    ptr: ptr.to_owned(),
                    dot: dot.to_owned(),
                    items: items.as_slice(),
                });
            }
        }
        Value::Object(map) => {
            for (k, v) in map {
                if k == "database" || k == "types" {
                    continue;
                }
                let next_ptr = format!("{ptr}/{}", escape_pointer(k));
                let next_dot = format!("{dot}.{k}");
                search_arrays(v, &next_ptr, &next_dot, depth + 1, best);
            }
        }
        _ => {}
    }
}

fn build_array_table(
    ptr_prefix: &str,
    dot_prefix: &str,
    array: &[Value],
    enriched: &BTreeMap<String, EnrichedEntry>,
) -> (Vec<String>, Vec<TableRow>, String) {
    let mut field_names: Vec<String> = Vec::new();
    for item in array {
        if let Some(obj) = item.as_object() {
            for key in obj.keys() {
                if !field_names.contains(key) {
                    field_names.push(key.clone());
                }
            }
        }
    }
    let mut columns = Vec::with_capacity(field_names.len() + 1);
    columns.push("#".to_owned());
    columns.extend(field_names.iter().cloned());
    let mut rows = Vec::with_capacity(array.len());
    for (idx, item) in array.iter().enumerate() {
        let mut cells = Vec::with_capacity(columns.len());
        cells.push(readonly_cell(idx.to_string()));
        let obj = item.as_object();
        for field in &field_names {
            let val = obj.and_then(|o| o.get(field));
            let ptr = format!("{ptr_prefix}/{idx}/{}", escape_pointer(field));
            let dot = format!("{dot_prefix}[{idx}].{field}");
            cells.push(build_field_cell(field, val, ptr, &dot, enriched));
        }
        rows.push(TableRow { index: idx, cells });
    }
    let subtitle = format!("{} rows at `{dot_prefix}`", rows.len());
    (columns, rows, subtitle)
}

fn build_field_cell(
    field: &str,
    val: Option<&Value>,
    ptr: String,
    dot: &str,
    enriched: &BTreeMap<String, EnrichedEntry>,
) -> TableCell {
    let found = enriched.get(dot);
    let badge = found.map(|e| e.badge.clone());
    let mut jump = found.and_then(|e| e.jump.clone());
    if jump.is_none()
        && let Some(Value::Number(num)) = val
        && let Some(raw_id) = num.as_u64()
        && (field.contains("res_path") || field.starts_with("mr") || field.ends_with("_res"))
        && let Some(key) = res_path_key(raw_id)
    {
        jump = Some(JumpTarget {
            label: format!("0x{raw_id:016x}"),
            key,
        });
    }
    let mut cell = scalar_cell(val, Some(ptr), badge);
    cell.jump = jump;
    cell
}

fn flatten_object(
    value: &Value,
    ptr: &str,
    dot: &str,
    enriched: &BTreeMap<String, EnrichedEntry>,
    rows: &mut Vec<TableRow>,
    depth: usize,
) {
    if depth > 8 || rows.len() >= 2000 {
        return;
    }
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let next_ptr = format!("{ptr}/{}", escape_pointer(k));
                let next_dot = format!("{dot}.{k}");
                if is_scalar(v) {
                    push_kv_row(rows, next_dot, next_ptr, v, enriched);
                } else {
                    flatten_object(v, &next_ptr, &next_dot, enriched, rows, depth + 1);
                }
            }
        }
        Value::Array(items) => {
            for (idx, v) in items.iter().enumerate() {
                let next_ptr = format!("{ptr}/{idx}");
                let next_dot = format!("{dot}[{idx}]");
                if is_scalar(v) {
                    push_kv_row(rows, next_dot, next_ptr, v, enriched);
                } else {
                    flatten_object(v, &next_ptr, &next_dot, enriched, rows, depth + 1);
                }
            }
        }
        _ => push_kv_row(rows, dot.to_owned(), ptr.to_owned(), value, enriched),
    }
}

fn push_kv_row(
    rows: &mut Vec<TableRow>,
    dot: String,
    ptr: String,
    value: &Value,
    enriched: &BTreeMap<String, EnrichedEntry>,
) {
    let found = enriched.get(&dot);
    let badge = found.map(|e| e.badge.clone());
    let jump = found.and_then(|e| e.jump.clone());
    let mut val_cell = scalar_cell(Some(value), Some(ptr), None);
    val_cell.jump.clone_from(&jump);
    rows.push(TableRow {
        index: rows.len(),
        cells: vec![
            readonly_cell(dot),
            val_cell,
            TableCell {
                raw: badge.clone().unwrap_or_default(),
                badge,
                jump,
                pointer: None,
                kind: CellKind::ReadOnly,
            },
        ],
    });
}

const fn is_scalar(value: &Value) -> bool {
    matches!(
        value,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_)
    )
}

fn readonly_cell(raw: String) -> TableCell {
    TableCell {
        raw,
        badge: None,
        jump: None,
        pointer: None,
        kind: CellKind::ReadOnly,
    }
}

fn scalar_cell(val: Option<&Value>, pointer: Option<String>, badge: Option<String>) -> TableCell {
    let Some(val) = val else {
        return TableCell {
            raw: String::new(),
            badge,
            jump: None,
            pointer: None,
            kind: CellKind::ReadOnly,
        };
    };
    match val {
        Value::String(s) => TableCell {
            raw: s.clone(),
            badge,
            jump: None,
            pointer,
            kind: CellKind::Text,
        },
        Value::Bool(b) => TableCell {
            raw: b.to_string(),
            badge,
            jump: None,
            pointer,
            kind: CellKind::Bool,
        },
        Value::Number(n) => {
            let kind = if n.is_u64() {
                CellKind::Unsigned
            } else if n.is_i64() {
                CellKind::Signed
            } else {
                CellKind::Float
            };
            TableCell {
                raw: n.to_string(),
                badge,
                jump: None,
                pointer,
                kind,
            }
        }
        Value::Null => TableCell {
            raw: "null".to_owned(),
            badge,
            jump: None,
            pointer: None,
            kind: CellKind::ReadOnly,
        },
        Value::Array(_) | Value::Object(_) => TableCell {
            raw: compact_json(val),
            badge,
            jump: None,
            pointer: None,
            kind: CellKind::ReadOnly,
        },
    }
}

fn value_as_text(val: Option<&Value>) -> String {
    match val {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(map)) => map
            .get("text")
            .and_then(Value::as_str)
            .map_or_else(|| compact_json(&Value::Object(map.clone())), str::to_owned),
        Some(other) => compact_json(other),
        None => String::new(),
    }
}

fn compact_json(val: &Value) -> String {
    serde_json::to_string(val).unwrap_or_default()
}

fn escape_pointer(segment: &str) -> String {
    segment.replace('~', "~0").replace('/', "~1")
}
