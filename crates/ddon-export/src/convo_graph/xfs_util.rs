//! Shared helpers for navigating `TypedXfs` object graphs.

use ddon_client::Text;
use ddon_client::dti::name_of;
use ddon_client::xfs::{TypedClass, TypedValues, TypedXfs};
use std::collections::BTreeMap;

/// Decodes a [`Text`] value into a UTF-8 `String` (replacing non-UTF-8 bytes lossily).
pub(crate) fn text_to_string(text: &Text) -> String {
    String::from_utf8_lossy(text.as_bytes()).into_owned()
}

/// Indexes every [`TypedClass::Instance`] in `class` by its XFS object `id`.
pub(crate) fn index_instances<'a>(
    class: &'a TypedClass,
    by_id: &mut BTreeMap<u16, &'a TypedClass>,
) {
    if let TypedClass::Instance { id, properties, .. } = class {
        by_id.entry(*id).or_insert(class);
        for values in properties {
            if let TypedValues::Classes(children) = values {
                for child in children {
                    index_instances(child, by_id);
                }
            }
        }
    }
}

/// Resolves a [`TypedClass`] (inline instance or reference) to `(object_type_idx, xfs_id, properties)`.
pub(crate) fn resolve_instance<'a>(
    class: &'a TypedClass,
    by_id: &BTreeMap<u16, &'a TypedClass>,
) -> Option<(u16, u16, &'a [TypedValues])> {
    let instance = match class {
        TypedClass::Instance { .. } => class,
        TypedClass::Reference { id, .. } => *by_id.get(id)?,
        TypedClass::Null { .. } => return None,
    };
    match instance {
        TypedClass::Instance {
            object,
            id,
            properties,
        } => Some((*object, *id, properties.as_slice())),
        TypedClass::Null { .. } | TypedClass::Reference { .. } => None,
    }
}

/// Looks up a named property on `object` in `xfs`.
pub(crate) fn property<'a>(
    xfs: &'a TypedXfs,
    object: u16,
    properties: &'a [TypedValues],
    name: &str,
) -> Option<&'a TypedValues> {
    let records = xfs.records(object)?;
    records
        .iter()
        .zip(properties)
        .find(|(record, _)| record.name.as_bytes() == name.as_bytes())
        .map(|(_, values)| values)
}

/// Reads the first string from property `name`, if present.
pub(crate) fn read_string(
    xfs: &TypedXfs,
    object: u16,
    properties: &[TypedValues],
    name: &str,
) -> Option<String> {
    let TypedValues::Strings(texts) = property(xfs, object, properties, name)? else {
        return None;
    };
    texts.first().map(text_to_string)
}

/// Reads the first non-empty string among `candidates`.
pub(crate) fn read_first_nonempty_string(
    xfs: &TypedXfs,
    object: u16,
    properties: &[TypedValues],
    candidates: &[&str],
) -> Option<String> {
    for name in candidates {
        if let Some(value) = read_string(xfs, object, properties, name)
            && !value.is_empty()
        {
            return Some(value);
        }
    }
    None
}

/// Reads the first `i32` from property `name` (accepting signed or unsigned scalar values).
pub(crate) fn read_i32(
    xfs: &TypedXfs,
    object: u16,
    properties: &[TypedValues],
    name: &str,
) -> Option<i32> {
    match property(xfs, object, properties, name)? {
        TypedValues::Signed(values) => values.first().and_then(|&v| i32::try_from(v).ok()),
        TypedValues::Unsigned(values) => values.first().and_then(|&v| i32::try_from(v).ok()),
        _ => None,
    }
}

/// Reads the first non-negative `u32` from any property in `candidates`.
pub(crate) fn read_first_u32(
    xfs: &TypedXfs,
    object: u16,
    properties: &[TypedValues],
    candidates: &[&str],
) -> Option<u32> {
    for name in candidates {
        if let Some(values) = property(xfs, object, properties, name)
            && let Some(val) = first_u32(values)
        {
            return Some(val);
        }
    }
    None
}

/// Extracts the first non-negative `u32` from a [`TypedValues`] scalar list.
pub(crate) fn first_u32(values: &TypedValues) -> Option<u32> {
    match values {
        TypedValues::Unsigned(list) => list.first().and_then(|&v| u32::try_from(v).ok()),
        TypedValues::Signed(list) => list.first().and_then(|&v| u32::try_from(v).ok()),
        _ => None,
    }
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
