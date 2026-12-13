//! A readable document: each name an [`Enrich`](super::Enrich) gives a value written as fields
//! beside the value's own field, in the same record, and each field whose value is `null` left
//! out (an absent field reads as `null`).
//!
//! The fields follow the field they explain, in the order the enricher gives them. A value in a
//! list of numbers is named by a list beside the list, one entry per element, `null` where an
//! element has no name. A field the names would add that the record already has is refused.

use super::{DocumentError, Inline};
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

/// The key that marks a readable document, beside `class` and `layout`.
pub(super) const MARK: &str = "enriched";

/// A document's values in the order it writes them: a scalar, a list, or an object's fields.
pub(super) enum Node {
    Scalar(Value),
    Array(Vec<Node>),
    Object(Vec<(String, Node)>),
}

impl From<Value> for Node {
    fn from(value: Value) -> Self {
        match value {
            Value::Array(items) => Self::Array(items.into_iter().map(Self::from).collect()),
            Value::Object(fields) => Self::Object(
                fields
                    .into_iter()
                    .map(|(key, value)| (key, Self::from(value)))
                    .collect(),
            ),
            scalar => Self::Scalar(scalar),
        }
    }
}

impl Serialize for Node {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Scalar(value) => value.serialize(serializer),
            Self::Array(items) => {
                let mut seq = serializer.serialize_seq(Some(items.len()))?;
                for item in items {
                    seq.serialize_element(item)?;
                }
                seq.end()
            }
            Self::Object(fields) => {
                let mut map = serializer.serialize_map(Some(fields.len()))?;
                for (key, value) in fields {
                    map.serialize_entry(key, value)?;
                }
                map.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(NodeVisitor)
    }
}

struct NodeVisitor;

impl<'de> Visitor<'de> for NodeVisitor {
    type Value = Node;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Node, E> {
        Ok(Node::Scalar(Value::Bool(value)))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Node, E> {
        Ok(Node::Scalar(Value::from(value)))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Node, E> {
        Ok(Node::Scalar(Value::from(value)))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Node, E> {
        Ok(Node::Scalar(Value::from(value)))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Node, E> {
        Ok(Node::Scalar(Value::from(value)))
    }

    fn visit_string<E: de::Error>(self, value: String) -> Result<Node, E> {
        Ok(Node::Scalar(Value::String(value)))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Node, E> {
        Ok(Node::Scalar(Value::Null))
    }

    fn visit_none<E: de::Error>(self) -> Result<Node, E> {
        Ok(Node::Scalar(Value::Null))
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Node, D::Error> {
        Node::deserialize(deserializer)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Node, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element()? {
            items.push(item);
        }
        Ok(Node::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Node, A::Error> {
        let mut fields = Vec::new();
        while let Some((key, value)) = map.next_entry::<String, Node>()? {
            fields.push((key, value));
        }
        Ok(Node::Object(fields))
    }
}

/// The names to place, by the place of the field each explains: each name's own place and the
/// name, in the places' order.
type Anchors<'n, N> = HashMap<String, Vec<&'n N>>;

/// `document`, a document's values, readable: `file`, the fields of the values its file gives,
/// before `data`, each of `named`, keyed by its place, written beside the field it explains, the
/// mark just before `data`, and each `null` field left out.
///
/// # Errors
///
/// [`DocumentError::Collision`] where a name's field is one its record already has, and
/// [`DocumentError::Unplaced`] where a name's place is no field of the document.
pub(super) fn readable<N: Inline>(
    document: Node,
    file: &[(String, Value)],
    named: &BTreeMap<String, N>,
) -> Result<Node, DocumentError> {
    let mut anchors: Anchors<'_, N> = HashMap::new();
    for (place, name) in named {
        anchors
            .entry(name.anchor(place).to_owned())
            .or_default()
            .push(name);
    }
    let Node::Object(fields) = document else {
        return Err(DocumentError::Unplaced(String::new()));
    };
    let keys: HashSet<String> = fields.iter().map(|(key, _)| key.clone()).collect();
    if let Some((field, _)) = file.iter().find(|(field, _)| keys.contains(field)) {
        return Err(DocumentError::Collision {
            place: String::new(),
            field: field.clone(),
        });
    }
    let has_enrichment = !named.is_empty() || !file.is_empty();
    let mut root = Vec::with_capacity(fields.len() + file.len() + usize::from(has_enrichment));
    for (key, value) in fields {
        if key == "data" {
            root.extend(
                file.iter()
                    .map(|(field, value)| (field.clone(), Node::from(value.clone()))),
            );
            if has_enrichment {
                root.push((MARK.to_owned(), Node::Scalar(Value::Bool(true))));
            }
        }
        let value = place(value, &key, &mut anchors)?;
        if !matches!(value, Node::Scalar(Value::Null)) {
            root.push((key, value));
        }
    }
    let mut left: Vec<&String> = anchors.keys().collect();
    left.sort();
    match left.first() {
        Some(place) => Err(DocumentError::Unplaced((*place).clone())),
        None => Ok(Node::Object(root)),
    }
}

/// `node`, at `path`, with the names of its records' fields beside them.
fn place<N: Inline>(
    node: Node,
    path: &str,
    anchors: &mut Anchors<'_, N>,
) -> Result<Node, DocumentError> {
    Ok(match node {
        Node::Scalar(value) => Node::Scalar(value),
        Node::Array(items) => Node::Array(
            items
                .into_iter()
                .enumerate()
                .map(|(index, item)| place(item, &format!("{path}[{index}]"), anchors))
                .collect::<Result<_, _>>()?,
        ),
        Node::Object(fields) => {
            let keys: HashSet<String> = fields.iter().map(|(key, _)| key.clone()).collect();
            let mut out = Vec::with_capacity(fields.len());
            for (key, value) in fields {
                let at = format!("{path}.{key}");
                let value = place(value, &at, anchors)?;
                let beside = match &value {
                    Node::Array(items) => {
                        let mut beside = listed(&key, &at, items.len(), anchors);
                        if let Some(names) = anchors.remove(&at) {
                            beside.extend(fields_of(&key, &names));
                        }
                        beside
                    }
                    _ => anchors
                        .remove(&at)
                        .map_or_else(Vec::new, |names| fields_of(&key, &names)),
                };
                if !matches!(value, Node::Scalar(Value::Null)) {
                    out.push((key, value));
                }
                for (field, value) in beside {
                    if keys.contains(&field) || out.iter().any(|(key, _)| *key == field) {
                        return Err(DocumentError::Collision {
                            place: path.to_owned(),
                            field,
                        });
                    }
                    out.push((field, value));
                }
            }
            Node::Object(out)
        }
    })
}

/// The fields `names` write beside the field `key`, in their order.
fn fields_of<N: Inline>(key: &str, names: &[&N]) -> Vec<(String, Node)> {
    names
        .iter()
        .flat_map(|name| name.fields(key))
        .map(|(field, value)| (field, Node::from(value)))
        .collect()
}

/// The lists beside the list `key` at `at`, of `length` elements: each field its elements'
/// names write, one entry per element, `null` for an element without it.
fn listed<N: Inline>(
    key: &str,
    at: &str,
    length: usize,
    anchors: &mut Anchors<'_, N>,
) -> Vec<(String, Node)> {
    let mut columns: Vec<(String, Vec<Node>)> = Vec::new();
    for index in 0..length {
        let Some(names) = anchors.remove(&format!("{at}[{index}]")) else {
            continue;
        };
        for (field, value) in fields_of(key, &names) {
            let column = columns
                .iter()
                .position(|(name, _)| *name == field)
                .unwrap_or_else(|| {
                    columns.push((
                        field,
                        (0..length).map(|_| Node::Scalar(Value::Null)).collect(),
                    ));
                    columns.len() - 1
                });
            if let Some((_, cells)) = columns.get_mut(column)
                && let Some(cell) = cells.get_mut(index)
            {
                *cell = value;
            }
        }
    }
    columns
        .into_iter()
        .map(|(field, cells)| (field, Node::Array(cells)))
        .collect()
}
