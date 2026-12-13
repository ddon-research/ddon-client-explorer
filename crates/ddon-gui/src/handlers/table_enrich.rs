//! Enriched badge and `cResPath` jump extraction from inline enrichment fields
//! (`<key>_name`, `<key>_names`, `<key>_text`, `<key>_path`, `<key>_area_name`,
//! `<key>_command`, `<key>_description`, plus `_japanese` / `_english`) and legacy
//! `"enriched"` maps.

use super::{JumpTarget, res_path_key, resource_key_of};
use crate::content::Records;
use ddon_client::document::Placement;
use ddon_client::dti::{ResPathId, class_of};
use ddon_client::enrich::{Enricher, ResourceFile, Translation};
use ddon_export::document::{ClientEnricher, ClientReader};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Builds a [`ClientEnricher`] wired to `records`, optional `translation`, and `placement`.
pub(crate) fn client_enricher(
    records: &Records,
    translation: Option<&Translation>,
    placement: Placement,
) -> ClientEnricher {
    let file_records = records.clone();
    let reader: ClientReader = Box::new(move |path| file_records.file(path));
    let res_records = records.clone();
    let resources = Box::new(move |id: ResPathId| {
        let holder = res_records.index.holders_of_key(id).first()?;
        let archive = res_records.index.archive_of(holder);
        let stem = archive.strip_suffix(".arc").unwrap_or(archive);
        let ext = ddon_client::dti::extension_of(holder.info.type_id);
        let raw = &holder.info.path;
        let len = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        let path = String::from_utf8_lossy(&raw[..len]).into_owned();
        let slashed = path.replace('\\', "/");
        Some(ResourceFile {
            path,
            document: format!("{stem}/{slashed}.{ext}.json"),
        })
    });
    Enricher::new(reader, translation.cloned())
        .with_resources(resources)
        .with_placement(placement)
}

const INLINE_SUFFIXES: [&str; 7] = [
    "_name",
    "_names",
    "_text",
    "_path",
    "_area_name",
    "_command",
    "_description",
];

/// Extracted enrichment entry for one document field path.
#[derive(Debug, Clone)]
pub(crate) struct EnrichedEntry {
    pub badge: String,
    pub jump: Option<JumpTarget>,
}

/// Extracts all enriched annotations from inline fields and any legacy `"enriched"` map.
pub(crate) fn parse_enriched(doc: &Value) -> BTreeMap<String, EnrichedEntry> {
    let mut map = BTreeMap::new();
    let data = doc.get("data").unwrap_or(doc);
    collect_inline(data, "data", &mut map);
    if let Some(obj) = doc.get("enriched").and_then(Value::as_object) {
        collect_legacy(obj, &mut map);
    }
    map
}

/// Returns keys in `obj` that are inline enrichment siblings of another key in `obj`.
pub(crate) fn inline_sibling_keys(obj: &Map<String, Value>) -> BTreeSet<String> {
    let mut skip = BTreeSet::new();
    for (base, base_val) in obj {
        if matches!(base_val, Value::Null | Value::Object(_)) {
            continue;
        }
        for suffix in INLINE_SUFFIXES {
            let field = format!("{base}{suffix}");
            let Some(sib_val) = obj.get(&field) else {
                continue;
            };
            if !inline_value_matches(base_val, sib_val, suffix) {
                continue;
            }
            skip.insert(field.clone());
            for lang in ["_japanese", "_english"] {
                let lang_field = format!("{field}{lang}");
                if obj.contains_key(&lang_field) {
                    skip.insert(lang_field);
                }
            }
        }
    }
    skip
}

fn inline_value_matches(base_val: &Value, sib_val: &Value, suffix: &str) -> bool {
    if base_val.is_array() {
        return sib_val.is_array();
    }
    if suffix == "_names" {
        return sib_val.is_array() || sib_val.is_string();
    }
    sib_val.is_string() || is_byte_array(sib_val)
}

fn is_byte_array(val: &Value) -> bool {
    val.as_array()
        .is_some_and(|items| items.iter().all(|v| v.as_u64().is_some_and(|n| n <= 255)))
}

fn collect_inline(value: &Value, dot: &str, out: &mut BTreeMap<String, EnrichedEntry>) {
    match value {
        Value::Object(map) => {
            let skip = inline_sibling_keys(map);
            for (key, val) in map {
                if skip.contains(key.as_str()) {
                    continue;
                }
                let child_dot = format!("{dot}.{key}");
                match val {
                    Value::Array(items) => {
                        for (idx, item) in items.iter().enumerate() {
                            let item_dot = format!("{child_dot}[{idx}]");
                            if let Some(entry) = extract_inline_entry(map, key, Some(idx), item) {
                                out.insert(item_dot.clone(), entry);
                            }
                            if matches!(item, Value::Object(_) | Value::Array(_)) {
                                collect_inline(item, &item_dot, out);
                            }
                        }
                    }
                    Value::Object(_) => collect_inline(val, &child_dot, out),
                    Value::Null => {}
                    _ => {
                        if let Some(entry) = extract_inline_entry(map, key, None, val) {
                            out.insert(child_dot, entry);
                        }
                    }
                }
            }
        }
        Value::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                if matches!(item, Value::Object(_) | Value::Array(_)) {
                    collect_inline(item, &format!("{dot}[{idx}]"), out);
                }
            }
        }
        _ => {}
    }
}

fn extract_inline_entry(
    map: &Map<String, Value>,
    key: &str,
    index: Option<usize>,
    raw_val: &Value,
) -> Option<EnrichedEntry> {
    let field_val = |suffix: &str| -> Option<&Value> {
        let val = map.get(&format!("{key}{suffix}"))?;
        match index {
            Some(idx) => val
                .as_array()
                .and_then(|arr| arr.get(idx))
                .filter(|v| !v.is_null()),
            None => Some(val).filter(|v| !v.is_null()),
        }
    };
    let field_text = |suffix: &str| -> Option<String> {
        let field = format!("{key}{suffix}");
        let primary_val = field_val(suffix);
        let primary = primary_val.and_then(|val| inline_value_text(val, suffix));
        let jp_val = match index {
            Some(idx) => map
                .get(&format!("{field}_japanese"))
                .and_then(Value::as_array)
                .and_then(|arr| arr.get(idx)),
            None => map.get(&format!("{field}_japanese")),
        };
        let en_val = match index {
            Some(idx) => map
                .get(&format!("{field}_english"))
                .and_then(Value::as_array)
                .and_then(|arr| arr.get(idx)),
            None => map.get(&format!("{field}_english")),
        };
        let jp = jp_val.and_then(Value::as_str);
        let en = en_val.and_then(Value::as_str);
        format_jp_en(primary.as_deref(), jp, en)
    };

    let path_raw = field_val("_path")
        .and_then(|val| inline_value_text(val, "_path"))
        .filter(|s| !s.is_empty());
    let parts = [
        field_text("_name"),
        field_text("_names"),
        field_text("_text"),
        field_text("_path"),
        field_text("_area_name"),
        field_text("_command"),
    ];
    let mut badge_parts = Vec::new();
    for part in parts.into_iter().flatten() {
        if !part.is_empty() {
            badge_parts.push(part);
        }
    }
    let mut badge = badge_parts.join(" / ");
    if let Some(desc) = field_text("_description")
        && !desc.is_empty()
    {
        if badge.is_empty() {
            badge = desc;
        } else {
            badge.push_str(" — ");
            badge.push_str(&desc);
        }
    }
    let jump = path_raw.and_then(|path| res_path_jump(raw_val, &path));
    if badge.is_empty() && jump.is_none() {
        return None;
    }
    Some(EnrichedEntry { badge, jump })
}

fn inline_value_text(val: &Value, suffix: &str) -> Option<String> {
    match val {
        Value::String(s) => Some(s.clone()),
        Value::Array(items) if suffix == "_names" => {
            let joined: Vec<&str> = items
                .iter()
                .filter_map(Value::as_str)
                .filter(|s| !s.is_empty())
                .collect();
            if joined.is_empty() {
                None
            } else {
                Some(joined.join(" / "))
            }
        }
        Value::Array(items) if is_byte_array(val) => {
            let bytes: Vec<u8> = items
                .iter()
                .filter_map(Value::as_u64)
                .filter_map(|n| u8::try_from(n).ok())
                .collect();
            Some(String::from_utf8_lossy(&bytes).into_owned())
        }
        _ => None,
    }
}

fn format_jp_en(primary: Option<&str>, jp: Option<&str>, en: Option<&str>) -> Option<String> {
    match (en, jp) {
        (Some(en), Some(jp)) if !en.is_empty() && en != jp => Some(format!("{en} ({jp})")),
        (Some(en), _) if !en.is_empty() => Some(en.to_owned()),
        (_, Some(jp)) if !jp.is_empty() => Some(jp.to_owned()),
        _ => primary.filter(|s| !s.is_empty()).map(str::to_owned),
    }
}

fn res_path_jump(raw_val: &Value, path: &str) -> Option<JumpTarget> {
    let raw_id = raw_val.as_u64()?;
    let type_id = ResPathId(raw_id).type_id();
    if let Some(dti) = class_of(type_id)
        && let Some(key) = resource_key_of(dti.name, path)
    {
        return Some(JumpTarget {
            label: format!("{path} ({})", dti.name),
            key,
        });
    }
    res_path_key(raw_id).map(|key| JumpTarget {
        label: path.to_owned(),
        key,
    })
}

fn collect_legacy(obj: &Map<String, Value>, out: &mut BTreeMap<String, EnrichedEntry>) {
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
        out.entry(dot_path.clone())
            .or_insert(EnrichedEntry { badge, jump });
    }
}

pub(crate) fn value_as_text(val: Option<&Value>) -> String {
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
