//! Field-level JSON diffing for resource documents and archive entry naming helpers.

use crate::document::{self, TextForm};
use ddon_client::Layout;
use ddon_client::catalog::ClassInfo;
use ddon_client::container::Entry;
use ddon_client::dti::extension_of;
use serde_json::Value;
use std::collections::BTreeSet;

/// What changed at one JSON Pointer path between two documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeKind {
    /// A key or array item was added.
    Added {
        /// The new value.
        after: Value,
    },
    /// A key or array item was removed.
    Removed {
        /// The previous value.
        before: Value,
    },
    /// A value was replaced with a different value.
    Changed {
        /// The previous value.
        before: Value,
        /// The new value.
        after: Value,
    },
}

/// One field-level change between two JSON values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldChange {
    /// RFC 6901 JSON Pointer to the changed field (for example `/data/tbl2/adjust_param/V256/records/0/param`).
    pub pointer: String,
    /// Kind of change and its before/after values.
    pub kind: ChangeKind,
}

impl FieldChange {
    /// Concise single-line human-readable summary of this field change.
    #[must_use]
    pub fn summary(&self) -> String {
        match &self.kind {
            ChangeKind::Added { after } => format!("+ {}: {}", self.pointer, compact(after)),
            ChangeKind::Removed { before } => format!("- {}: {}", self.pointer, compact(before)),
            ChangeKind::Changed { before, after } => {
                format!(
                    "~ {}: {} -> {}",
                    self.pointer,
                    compact(before),
                    compact(after)
                )
            }
        }
    }
}

/// Computes deterministic field-level changes between `before` and `after`.
///
/// Object keys are compared in sorted order; array elements are compared by index.
#[must_use]
pub fn json_diff(before: &Value, after: &Value) -> Vec<FieldChange> {
    let mut changes = Vec::new();
    diff_into("", before, after, &mut changes);
    changes
}

/// Computes field-level changes between two resource documents, ignoring read-only view fields
/// (`enriched` and `named`) at the document root.
#[must_use]
pub fn json_diff_document(before: &Value, after: &Value) -> Vec<FieldChange> {
    match (before.as_object(), after.as_object()) {
        (Some(left), Some(right)) => {
            let mut changes = Vec::new();
            let keys: BTreeSet<&str> = left
                .keys()
                .chain(right.keys())
                .map(String::as_str)
                .filter(|key| !matches!(*key, "enriched" | "named"))
                .collect();
            for key in keys {
                let path = child_pointer("", key);
                match (left.get(key), right.get(key)) {
                    (Some(a), Some(b)) => diff_into(&path, a, b, &mut changes),
                    (None, Some(b)) => changes.push(FieldChange {
                        pointer: path,
                        kind: ChangeKind::Added { after: b.clone() },
                    }),
                    (Some(a), None) => changes.push(FieldChange {
                        pointer: path,
                        kind: ChangeKind::Removed { before: a.clone() },
                    }),
                    (None, None) => {}
                }
            }
            changes
        }
        _ => json_diff(before, after),
    }
}

/// Exports `before` and `after` bytes of `class` in `layout` to JSON documents and returns their
/// field-level diff.
///
/// # Errors
///
/// Either byte slice does not export under `class`, or the exported JSON fails to parse.
pub fn diff_document_bytes(
    class: &ClassInfo,
    before: &[u8],
    after: &[u8],
    layout: Layout,
) -> Result<Vec<FieldChange>, String> {
    let left = document::export(class, before, layout, TextForm::Json, "pixels")
        .map_err(|error| error.to_string())?;
    let right = document::export(class, after, layout, TextForm::Json, "pixels")
        .map_err(|error| error.to_string())?;
    let left_val: Value =
        serde_json::from_slice(&left.document).map_err(|error| error.to_string())?;
    let right_val: Value =
        serde_json::from_slice(&right.document).map_err(|error| error.to_string())?;
    Ok(json_diff_document(&left_val, &right_val))
}

fn diff_into(path: &str, before: &Value, after: &Value, out: &mut Vec<FieldChange>) {
    if before == after {
        return;
    }
    match (before, after) {
        (Value::Object(left), Value::Object(right)) => {
            let keys: BTreeSet<&str> = left
                .keys()
                .chain(right.keys())
                .map(String::as_str)
                .collect();
            for key in keys {
                let child = child_pointer(path, key);
                match (left.get(key), right.get(key)) {
                    (Some(a), Some(b)) => diff_into(&child, a, b, out),
                    (None, Some(b)) => out.push(FieldChange {
                        pointer: child,
                        kind: ChangeKind::Added { after: b.clone() },
                    }),
                    (Some(a), None) => out.push(FieldChange {
                        pointer: child,
                        kind: ChangeKind::Removed { before: a.clone() },
                    }),
                    (None, None) => {}
                }
            }
        }
        (Value::Array(left), Value::Array(right)) => {
            let max_len = left.len().max(right.len());
            for index in 0..max_len {
                let child = format!("{path}/{index}");
                match (left.get(index), right.get(index)) {
                    (Some(a), Some(b)) => diff_into(&child, a, b, out),
                    (None, Some(b)) => out.push(FieldChange {
                        pointer: child,
                        kind: ChangeKind::Added { after: b.clone() },
                    }),
                    (Some(a), None) => out.push(FieldChange {
                        pointer: child,
                        kind: ChangeKind::Removed { before: a.clone() },
                    }),
                    (None, None) => {}
                }
            }
        }
        _ => out.push(FieldChange {
            pointer: if path.is_empty() {
                "/".to_owned()
            } else {
                path.to_owned()
            },
            kind: ChangeKind::Changed {
                before: before.clone(),
                after: after.clone(),
            },
        }),
    }
}

fn child_pointer(base: &str, key: &str) -> String {
    let mut out = String::with_capacity(base.len() + key.len() + 1);
    out.push_str(base);
    out.push('/');
    for ch in key.chars() {
        match ch {
            '~' => out.push_str("~0"),
            '/' => out.push_str("~1"),
            other => out.push(other),
        }
    }
    out
}

fn compact(value: &Value) -> String {
    const MAX: usize = 80;
    let text = value.to_string();
    if text.len() <= MAX {
        text
    } else {
        let mut end = MAX;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}…", &text[..end])
    }
}

/// What matches an entry across two archives: its archive path and DTI type id.
#[must_use]
pub fn entry_key(entry: &Entry) -> (String, u32) {
    (entry.info().path_text(), entry.info().type_id)
}

/// An entry's `/`-separated file name (`<path>.<extension>`).
#[must_use]
pub fn entry_slashed(entry: &Entry) -> String {
    format!(
        "{}.{}",
        entry.info().path_text().replace('\\', "/"),
        extension_of(entry.info().type_id)
    )
}

/// Normalizes an entry path by converting separators to `/` and dropping empty segments.
#[must_use]
pub fn normalize_entry_name(name: &str) -> String {
    name.split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}
