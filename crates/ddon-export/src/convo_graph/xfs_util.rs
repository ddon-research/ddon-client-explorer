//! Shared helpers for navigating `TypedXfs` object graphs.

use ddon_client::Text;
use ddon_client::dti::name_of;
use ddon_client::xfs::{TypedValues, TypedXfs};

/// Decodes a [`Text`] value into a UTF-8 `String` (replacing non-UTF-8 bytes lossily).
pub(crate) fn text_to_string(text: &Text) -> String {
    String::from_utf8_lossy(text.as_bytes()).into_owned()
}

/// Extracts every non-negative `u32` from a [`TypedValues`] scalar list.
pub(crate) fn all_u32(values: &TypedValues) -> Vec<u32> {
    match values {
        TypedValues::Unsigned(list) => list.iter().filter_map(|&v| u32::try_from(v).ok()).collect(),
        TypedValues::Signed(list) => list.iter().filter_map(|&v| u32::try_from(v).ok()).collect(),
        _ => Vec::new(),
    }
}

/// Returns the DTI class name for `object` in `xfs`, or a hex id fallback if unknown.
pub(crate) fn class_name(xfs: &TypedXfs, object: u16) -> String {
    match xfs.objects.get(usize::from(object)) {
        Some(obj) => name_of(obj.dti).map_or_else(|| format!("0x{:08x}", obj.dti), str::to_owned),
        None => String::from("unknown"),
    }
}

/// Formats up to `limit` scalar/string properties of an object into a compact `key=val` list.
pub(crate) fn summarize_properties(
    xfs: &TypedXfs,
    object: u16,
    properties: &[TypedValues],
    limit: usize,
) -> Vec<String> {
    let Some(records) = xfs.records(object) else {
        return Vec::new();
    };
    let mut parts = Vec::new();
    for (record, values) in records.iter().zip(properties) {
        if parts.len() >= limit {
            break;
        }
        let prop_name = text_to_string(&record.name);
        if let Some(summary) = summarize_value(values) {
            parts.push(format!("{prop_name}={summary}"));
        }
    }
    parts
}

fn summarize_value(values: &TypedValues) -> Option<String> {
    match values {
        TypedValues::Strings(list) => list
            .first()
            .map(text_to_string)
            .filter(|s| !s.is_empty())
            .map(|s| format!("\"{s}\"")),
        TypedValues::Bool(list) => list.first().map(ToString::to_string),
        TypedValues::Unsigned(list) => list.first().map(ToString::to_string),
        TypedValues::Signed(list) => list.first().map(ToString::to_string),
        TypedValues::F32(list) => list.first().map(|v| format!("{:.2}", v.0)),
        TypedValues::F64(list) => list.first().map(|v| format!("{v:.2}")),
        TypedValues::Color(list) => list.first().map(|v| format!("#{v:08x}")),
        TypedValues::Floats(list) => list.first().map(|arr| {
            let elems: Vec<String> = arr.iter().map(|v| format!("{:.2}", v.0)).collect();
            format!("[{}]", elems.join(", "))
        }),
        TypedValues::Classes(_) | TypedValues::Properties(_) | TypedValues::Custom(_) => None,
    }
}
