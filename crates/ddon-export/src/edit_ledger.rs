//! The edit ledger: each class's byte fields, found by walking its document schema, each with
//! the kind its schema declares through the `x-edit` keyword, and whether the class is editable
//! by field.
//!
//! A byte field is a base64 string (`contentEncoding`) or an array of `uint8`. Text
//! (`$defs/Text`, a string that keeps the bytes of one that is not UTF-8) and the `Unknown`
//! variant of a versioned class (a version with no layout, kept as bytes) are not fields of the
//! class's layouts and are left out.
//!
//! A field's kind is the `x-edit` its own schema, or a schema on its path, carries:
//! `{"kind": "payload", "route": …}` for bytes an interchange import writes back,
//! `{"kind": "derived"}` for bytes the writer computes whatever the document holds,
//! `{"kind": "by-files"}` for bytes a document keeps only for a value its readable form has no
//! reading for. A payload that names, under `"only"`, the one case of a shared field its import
//! writes (one chunk id of a list of chunks) leaves the field's other cases kept as bytes, so the
//! field is opaque. Any other field, or a keyword of another shape, is opaque. A class is editable
//! when each of its fields is a payload or derived, and editable by files when it has no opaque
//! field but some by files.

use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// What a byte field is to someone editing a document.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Edit {
    /// A payload an interchange format edits.
    Payload {
        /// The command that imports it, its subcommands' names separated by spaces.
        route: String,
    },
    /// Bytes the writer computes or writes from nothing; the document's value is not read.
    Derived,
    /// Bytes a class's document keeps only for a value its readable form has no reading
    /// for: the class is editable where no file of it needs them, which only its files tell.
    #[serde(rename = "by-files")]
    ByFiles,
    /// Bytes kept as the file holds them, with no field or import for them.
    Opaque,
}

/// One byte field of a class's document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ByteField {
    /// Its place in the document, from `data`: `.name` for a property, `[]` for an array's
    /// items.
    pub path: String,
    /// What it is to someone editing the document.
    #[serde(flatten)]
    pub edit: Edit,
}

/// A class's byte fields and whether the class is editable by field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClassLedger {
    /// The class's name.
    pub class: String,
    /// Whether each of its byte fields is a payload or derived.
    pub editable: bool,
    /// Whether none of its byte fields is opaque but some are kept only where a file needs
    /// them: the class is editable where its files hold none.
    pub by_files: bool,
    /// Its byte fields, by path.
    pub fields: Vec<ByteField>,
}

/// The ledger of each class `schemas` holds, by class name: a payload counts only when
/// `served` says the command its route names exists, and is opaque otherwise.
///
/// ```
/// use ddon_export::edit_ledger::{count_line, ledger};
///
/// let schemas = ddon_export::document::json_schemas();
/// let ledgers = ledger(&schemas, &|_| false);
/// let all: Vec<_> = ledgers.iter().collect();
/// assert!(count_line(&all).starts_with("classes editable "));
/// ```
#[must_use]
pub fn ledger(
    schemas: &BTreeMap<&'static str, Value>,
    served: &dyn Fn(&str) -> bool,
) -> Vec<ClassLedger> {
    schemas
        .iter()
        .map(|(class, schema)| class_ledger(class, schema, served))
        .collect()
}

/// `classes editable N of M` over `ledgers`, then `; by files K` when K of them are editable
/// only where their files hold no kept bytes.
#[must_use]
pub fn count_line(ledgers: &[&ClassLedger]) -> String {
    let editable = ledgers.iter().filter(|ledger| ledger.editable).count();
    let by_files = ledgers.iter().filter(|ledger| ledger.by_files).count();
    let mut line = format!("classes editable {editable} of {}", ledgers.len());
    if by_files > 0 {
        let _ = write!(line, "; by files {by_files}");
    }
    line
}

fn class_ledger(class: &str, schema: &Value, served: &dyn Fn(&str) -> bool) -> ClassLedger {
    let empty = Map::new();
    let definitions = schema
        .get("$defs")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let mut found = BTreeMap::new();
    if let Some(data) = schema.pointer("/properties/data") {
        let mut walk = Walk {
            definitions,
            following: BTreeSet::new(),
            served,
            found: &mut found,
        };
        walk.node(data, "data", None);
    }
    let fields: Vec<ByteField> = found
        .into_iter()
        .map(|(path, edit)| ByteField { path, edit })
        .collect();
    ClassLedger {
        class: class.to_owned(),
        editable: fields
            .iter()
            .all(|field| matches!(field.edit, Edit::Payload { .. } | Edit::Derived)),
        by_files: fields.iter().all(|field| field.edit != Edit::Opaque)
            && fields.iter().any(|field| field.edit == Edit::ByFiles),
        fields,
    }
}

/// The definition the schema keeps text in, left out.
const TEXT: &str = "Text";
/// The variant a versioned class keeps a version with no layout in, left out.
const UNKNOWN: &str = "Unknown";
const DEFINITIONS: &str = "#/$defs/";

struct Walk<'a, 'b> {
    definitions: &'a Map<String, Value>,
    /// The definitions on the path being walked, so a recursive one is followed once.
    following: BTreeSet<&'a str>,
    served: &'b dyn Fn(&str) -> bool,
    found: &'b mut BTreeMap<String, Edit>,
}

impl<'a> Walk<'a, '_> {
    fn node(&mut self, node: &'a Value, path: &str, edit: Option<&'a Value>) {
        let edit = node.get("x-edit").or(edit);
        if let Some(reference) = node.get("$ref").and_then(Value::as_str) {
            let name = reference.strip_prefix(DEFINITIONS).unwrap_or(reference);
            if name != TEXT
                && let Some(definition) = self.definitions.get(name)
                && self.following.insert(name)
            {
                self.node(definition, path, edit);
                self.following.remove(name);
            }
        }
        if is_bytes(node) {
            let kind = kind_of(edit, self.served);
            // A path two variants share keeps the worse kind.
            let slot = self.found.entry(path.to_owned()).or_insert(kind.clone());
            if kind == Edit::Opaque {
                *slot = Edit::Opaque;
            }
            return;
        }
        if let Some(properties) = node.get("properties").and_then(Value::as_object) {
            for (name, property) in properties {
                if name != UNKNOWN {
                    self.node(property, &format!("{path}.{name}"), edit);
                }
            }
        }
        if let Some(items) = node.get("items") {
            self.node(items, &format!("{path}[]"), edit);
        }
        if let Some(items) = node.get("prefixItems").and_then(Value::as_array) {
            for (at, item) in items.iter().enumerate() {
                self.node(item, &format!("{path}[{at}]"), edit);
            }
        }
        if let Some(values) = node
            .get("additionalProperties")
            .filter(|value| value.is_object())
        {
            self.node(values, &format!("{path}.*"), edit);
        }
        for key in ["oneOf", "anyOf", "allOf"] {
            for variant in node
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                self.node(variant, path, edit);
            }
        }
    }
}

/// Whether `node` is bytes: a base64 string, or an array whose items are `uint8`.
fn is_bytes(node: &Value) -> bool {
    let base64 = node.get("contentEncoding").and_then(Value::as_str) == Some("base64");
    let octets = node.get("type").and_then(Value::as_str) == Some("array")
        && node
            .pointer("/items/format")
            .and_then(Value::as_str)
            .is_some_and(|format| format == "uint8");
    base64 || octets
}

/// The kind an `x-edit` keyword declares; opaque without one, for one of another shape, or for
/// a payload whose route no command serves.
fn kind_of(edit: Option<&Value>, served: &dyn Fn(&str) -> bool) -> Edit {
    let kind = edit
        .and_then(|edit| edit.get("kind"))
        .and_then(Value::as_str);
    let route = edit
        .and_then(|edit| edit.get("route"))
        .and_then(Value::as_str);
    match (kind, route) {
        // A payload for one case of the field leaves its other cases opaque.
        (Some("payload"), Some(_)) if edit.is_some_and(|edit| edit.get("only").is_some()) => {
            Edit::Opaque
        }
        (Some("payload"), Some(route)) if served(route) => Edit::Payload {
            route: route.to_owned(),
        },
        (Some("derived"), None) => Edit::Derived,
        (Some("by-files"), None) => Edit::ByFiles,
        _ => Edit::Opaque,
    }
}
