//! A readable document: each name an [`Enrich`](super::Enrich) gives a value written as fields
//! beside the value's own field, in the same record, and each field whose value is `null` left
//! out (an absent field reads as `null`).
//!
//! The fields follow the field they explain, in the order the enricher gives them. A value in a
//! list of numbers is named by a list beside the list, one entry per element, `null` where an
//! element has no name. A field the names would add that the record already has is refused.

use super::{DocumentError, Inline};
use serde::ser::{
    self, Serialize, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant,
    SerializeTuple, SerializeTupleStruct, SerializeTupleVariant, Serializer,
};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::fmt::{self, Write as _};

/// The key that marks a readable document, beside `class` and `layout`.
pub(super) const MARK: &str = "enriched";

/// A document's values in the order it writes them: a scalar, a list, or an object's fields.
pub(super) enum Node {
    Scalar(Value),
    Bool(bool),
    I64(i64),
    U64(u64),
    F32(f32),
    F64(f64),
    String(String),
    Null,
    Array(Vec<Node>),
    Object(Vec<(String, Node)>),
}

impl Node {
    const fn is_null(&self) -> bool {
        matches!(self, Self::Null | Self::Scalar(Value::Null))
    }
}

impl From<Value> for Node {
    fn from(value: Value) -> Self {
        match value {
            Value::Null => Self::Null,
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
            Self::Bool(value) => serializer.serialize_bool(*value),
            Self::I64(value) => serializer.serialize_i64(*value),
            Self::U64(value) => serializer.serialize_u64(*value),
            Self::F32(value) => serializer.serialize_f32(*value),
            Self::F64(value) => serializer.serialize_f64(*value),
            Self::String(value) => serializer.serialize_str(value),
            Self::Null => serializer.serialize_unit(),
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

/// Serializes `value` directly into a [`Node`] without an intermediate JSON byte buffer.
pub(super) fn to_node<T: Serialize>(value: &T) -> Result<Node, DocumentError> {
    value
        .serialize(NodeSerializer)
        .map_err(|err| DocumentError::Yaml(err.0))
}

#[derive(Debug)]
struct SerError(String);

impl fmt::Display for SerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for SerError {}

impl ser::Error for SerError {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}

struct NodeSerializer;

impl Serializer for NodeSerializer {
    type Ok = Node;
    type Error = SerError;
    type SerializeSeq = SeqBuilder;
    type SerializeTuple = SeqBuilder;
    type SerializeTupleStruct = SeqBuilder;
    type SerializeTupleVariant = VariantSeqBuilder;
    type SerializeMap = MapBuilder;
    type SerializeStruct = MapBuilder;
    type SerializeStructVariant = VariantMapBuilder;

    fn serialize_bool(self, value: bool) -> Result<Node, SerError> {
        Ok(Node::Bool(value))
    }

    fn serialize_i8(self, value: i8) -> Result<Node, SerError> {
        Ok(Node::I64(i64::from(value)))
    }

    fn serialize_i16(self, value: i16) -> Result<Node, SerError> {
        Ok(Node::I64(i64::from(value)))
    }

    fn serialize_i32(self, value: i32) -> Result<Node, SerError> {
        Ok(Node::I64(i64::from(value)))
    }

    fn serialize_i64(self, value: i64) -> Result<Node, SerError> {
        Ok(Node::I64(value))
    }

    fn serialize_u8(self, value: u8) -> Result<Node, SerError> {
        Ok(Node::U64(u64::from(value)))
    }

    fn serialize_u16(self, value: u16) -> Result<Node, SerError> {
        Ok(Node::U64(u64::from(value)))
    }

    fn serialize_u32(self, value: u32) -> Result<Node, SerError> {
        Ok(Node::U64(u64::from(value)))
    }

    fn serialize_u64(self, value: u64) -> Result<Node, SerError> {
        Ok(Node::U64(value))
    }

    fn serialize_f32(self, value: f32) -> Result<Node, SerError> {
        if value.is_finite() {
            Ok(Node::F32(value))
        } else {
            Ok(Node::Null)
        }
    }

    fn serialize_f64(self, value: f64) -> Result<Node, SerError> {
        if value.is_finite() {
            Ok(Node::F64(value))
        } else {
            Ok(Node::Null)
        }
    }

    fn serialize_char(self, value: char) -> Result<Node, SerError> {
        Ok(Node::String(value.to_string()))
    }

    fn serialize_str(self, value: &str) -> Result<Node, SerError> {
        Ok(Node::String(value.to_owned()))
    }

    fn serialize_bytes(self, value: &[u8]) -> Result<Node, SerError> {
        Ok(Node::Array(
            value.iter().map(|&b| Node::U64(u64::from(b))).collect(),
        ))
    }

    fn serialize_none(self) -> Result<Node, SerError> {
        Ok(Node::Null)
    }

    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<Node, SerError> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<Node, SerError> {
        Ok(Node::Null)
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<Node, SerError> {
        Ok(Node::Null)
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
    ) -> Result<Node, SerError> {
        Ok(Node::String(variant.to_owned()))
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<Node, SerError> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<Node, SerError> {
        Ok(Node::Object(vec![(
            variant.to_owned(),
            value.serialize(self)?,
        )]))
    }

    fn serialize_seq(self, len: Option<usize>) -> Result<SeqBuilder, SerError> {
        Ok(SeqBuilder(Vec::with_capacity(len.unwrap_or(0))))
    }

    fn serialize_tuple(self, len: usize) -> Result<SeqBuilder, SerError> {
        Ok(SeqBuilder(Vec::with_capacity(len)))
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        len: usize,
    ) -> Result<SeqBuilder, SerError> {
        Ok(SeqBuilder(Vec::with_capacity(len)))
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<VariantSeqBuilder, SerError> {
        Ok(VariantSeqBuilder {
            variant: variant.to_owned(),
            items: Vec::with_capacity(len),
        })
    }

    fn serialize_map(self, len: Option<usize>) -> Result<MapBuilder, SerError> {
        Ok(MapBuilder {
            fields: Vec::with_capacity(len.unwrap_or(0)),
            pending_key: None,
        })
    }

    fn serialize_struct(self, _name: &'static str, len: usize) -> Result<MapBuilder, SerError> {
        Ok(MapBuilder {
            fields: Vec::with_capacity(len),
            pending_key: None,
        })
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<VariantMapBuilder, SerError> {
        Ok(VariantMapBuilder {
            variant: variant.to_owned(),
            fields: Vec::with_capacity(len),
        })
    }
}

struct SeqBuilder(Vec<Node>);

impl SerializeSeq for SeqBuilder {
    type Ok = Node;
    type Error = SerError;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), SerError> {
        self.0.push(value.serialize(NodeSerializer)?);
        Ok(())
    }

    fn end(self) -> Result<Node, SerError> {
        Ok(Node::Array(self.0))
    }
}

impl SerializeTuple for SeqBuilder {
    type Ok = Node;
    type Error = SerError;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), SerError> {
        SerializeSeq::serialize_element(self, value)
    }

    fn end(self) -> Result<Node, SerError> {
        Ok(Node::Array(self.0))
    }
}

impl SerializeTupleStruct for SeqBuilder {
    type Ok = Node;
    type Error = SerError;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), SerError> {
        SerializeSeq::serialize_element(self, value)
    }

    fn end(self) -> Result<Node, SerError> {
        Ok(Node::Array(self.0))
    }
}

struct VariantSeqBuilder {
    variant: String,
    items: Vec<Node>,
}

impl SerializeTupleVariant for VariantSeqBuilder {
    type Ok = Node;
    type Error = SerError;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), SerError> {
        self.items.push(value.serialize(NodeSerializer)?);
        Ok(())
    }

    fn end(self) -> Result<Node, SerError> {
        Ok(Node::Object(vec![(self.variant, Node::Array(self.items))]))
    }
}

struct MapBuilder {
    fields: Vec<(String, Node)>,
    pending_key: Option<String>,
}

impl SerializeMap for MapBuilder {
    type Ok = Node;
    type Error = SerError;

    fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> Result<(), SerError> {
        self.pending_key = Some(key.serialize(KeySerializer)?);
        Ok(())
    }

    fn serialize_value<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), SerError> {
        let key = self
            .pending_key
            .take()
            .ok_or_else(|| SerError("map value without key".to_owned()))?;
        self.fields.push((key, value.serialize(NodeSerializer)?));
        Ok(())
    }

    fn end(self) -> Result<Node, SerError> {
        Ok(Node::Object(self.fields))
    }
}

impl SerializeStruct for MapBuilder {
    type Ok = Node;
    type Error = SerError;

    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), SerError> {
        self.fields
            .push((key.to_owned(), value.serialize(NodeSerializer)?));
        Ok(())
    }

    fn end(self) -> Result<Node, SerError> {
        Ok(Node::Object(self.fields))
    }
}

struct VariantMapBuilder {
    variant: String,
    fields: Vec<(String, Node)>,
}

impl SerializeStructVariant for VariantMapBuilder {
    type Ok = Node;
    type Error = SerError;

    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), SerError> {
        self.fields
            .push((key.to_owned(), value.serialize(NodeSerializer)?));
        Ok(())
    }

    fn end(self) -> Result<Node, SerError> {
        Ok(Node::Object(vec![(
            self.variant,
            Node::Object(self.fields),
        )]))
    }
}

struct KeySerializer;

impl Serializer for KeySerializer {
    type Ok = String;
    type Error = SerError;
    type SerializeSeq = ser::Impossible<String, SerError>;
    type SerializeTuple = ser::Impossible<String, SerError>;
    type SerializeTupleStruct = ser::Impossible<String, SerError>;
    type SerializeTupleVariant = ser::Impossible<String, SerError>;
    type SerializeMap = ser::Impossible<String, SerError>;
    type SerializeStruct = ser::Impossible<String, SerError>;
    type SerializeStructVariant = ser::Impossible<String, SerError>;

    fn serialize_bool(self, value: bool) -> Result<String, SerError> {
        Ok(value.to_string())
    }

    fn serialize_i8(self, value: i8) -> Result<String, SerError> {
        Ok(value.to_string())
    }

    fn serialize_i16(self, value: i16) -> Result<String, SerError> {
        Ok(value.to_string())
    }

    fn serialize_i32(self, value: i32) -> Result<String, SerError> {
        Ok(value.to_string())
    }

    fn serialize_i64(self, value: i64) -> Result<String, SerError> {
        Ok(value.to_string())
    }

    fn serialize_u8(self, value: u8) -> Result<String, SerError> {
        Ok(value.to_string())
    }

    fn serialize_u16(self, value: u16) -> Result<String, SerError> {
        Ok(value.to_string())
    }

    fn serialize_u32(self, value: u32) -> Result<String, SerError> {
        Ok(value.to_string())
    }

    fn serialize_u64(self, value: u64) -> Result<String, SerError> {
        Ok(value.to_string())
    }

    fn serialize_f32(self, value: f32) -> Result<String, SerError> {
        Ok(value.to_string())
    }

    fn serialize_f64(self, value: f64) -> Result<String, SerError> {
        Ok(value.to_string())
    }

    fn serialize_char(self, value: char) -> Result<String, SerError> {
        Ok(value.to_string())
    }

    fn serialize_str(self, value: &str) -> Result<String, SerError> {
        Ok(value.to_owned())
    }

    fn serialize_bytes(self, _value: &[u8]) -> Result<String, SerError> {
        Err(SerError("key must be a string".to_owned()))
    }

    fn serialize_none(self) -> Result<String, SerError> {
        Err(SerError("key must be a string".to_owned()))
    }

    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<String, SerError> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<String, SerError> {
        Err(SerError("key must be a string".to_owned()))
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<String, SerError> {
        Err(SerError("key must be a string".to_owned()))
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        variant: &'static str,
    ) -> Result<String, SerError> {
        Ok(variant.to_owned())
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<String, SerError> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _value: &T,
    ) -> Result<String, SerError> {
        Err(SerError("key must be a string".to_owned()))
    }

    fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, SerError> {
        Err(SerError("key must be a string".to_owned()))
    }

    fn serialize_tuple(self, _len: usize) -> Result<Self::SerializeTuple, SerError> {
        Err(SerError("key must be a string".to_owned()))
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleStruct, SerError> {
        Err(SerError("key must be a string".to_owned()))
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleVariant, SerError> {
        Err(SerError("key must be a string".to_owned()))
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, SerError> {
        Err(SerError("key must be a string".to_owned()))
    }

    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, SerError> {
        Err(SerError("key must be a string".to_owned()))
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, SerError> {
        Err(SerError("key must be a string".to_owned()))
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
    if let Some((field, _)) = file
        .iter()
        .find(|(field, _)| fields.iter().any(|(key, _)| key == field))
    {
        return Err(DocumentError::Collision {
            place: String::new(),
            field: field.clone(),
        });
    }
    let has_enrichment = !named.is_empty() || !file.is_empty();
    let mut root = Vec::with_capacity(fields.len() + file.len() + usize::from(has_enrichment));
    let mut path = String::with_capacity(128);
    for (key, value) in fields {
        if key == "data" {
            root.extend(
                file.iter()
                    .map(|(field, value)| (field.clone(), Node::from(value.clone()))),
            );
            if has_enrichment {
                root.push((MARK.to_owned(), Node::Bool(true)));
            }
        }
        path.clear();
        path.push_str(&key);
        let value = place(value, &mut path, &mut anchors)?;
        if !value.is_null() {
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
    path: &mut String,
    anchors: &mut Anchors<'_, N>,
) -> Result<Node, DocumentError> {
    Ok(match node {
        Node::Array(items) => {
            let saved = path.len();
            let mut out = Vec::with_capacity(items.len());
            for (index, item) in items.into_iter().enumerate() {
                path.truncate(saved);
                let _ = write!(path, "[{index}]");
                out.push(place(item, path, anchors)?);
            }
            path.truncate(saved);
            Node::Array(out)
        }
        Node::Object(fields) => {
            let saved = path.len();
            let mut null_keys = Vec::new();
            let mut out = Vec::with_capacity(fields.len());
            let mut iter = fields.into_iter();
            while let Some((key, value)) = iter.next() {
                path.truncate(saved);
                path.push('.');
                path.push_str(&key);
                let value = place(value, path, anchors)?;
                let beside = match &value {
                    Node::Array(items) => {
                        let mut beside = listed(&key, path, items.len(), anchors);
                        if let Some(names) = anchors.remove(path.as_str()) {
                            beside.extend(fields_of(&key, &names));
                        }
                        beside
                    }
                    _ => anchors
                        .remove(path.as_str())
                        .map_or_else(Vec::new, |names| fields_of(&key, &names)),
                };
                if value.is_null() {
                    null_keys.push(key);
                } else {
                    out.push((key, value));
                }
                for (field, value) in beside {
                    if out.iter().any(|(existing, _)| *existing == field)
                        || null_keys.contains(&field)
                        || iter.as_slice().iter().any(|(later, _)| *later == field)
                    {
                        path.truncate(saved);
                        return Err(DocumentError::Collision {
                            place: path.clone(),
                            field,
                        });
                    }
                    out.push((field, value));
                }
            }
            path.truncate(saved);
            Node::Object(out)
        }
        scalar => scalar,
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
    at: &mut String,
    length: usize,
    anchors: &mut Anchors<'_, N>,
) -> Vec<(String, Node)> {
    let mut columns: Vec<(String, Vec<Node>)> = Vec::new();
    let saved = at.len();
    for index in 0..length {
        at.truncate(saved);
        let _ = write!(at, "[{index}]");
        let Some(names) = anchors.remove(at.as_str()) else {
            continue;
        };
        for (field, value) in fields_of(key, &names) {
            let column = columns
                .iter()
                .position(|(name, _)| *name == field)
                .unwrap_or_else(|| {
                    columns.push((field, (0..length).map(|_| Node::Null).collect()));
                    columns.len() - 1
                });
            if let Some((_, cells)) = columns.get_mut(column)
                && let Some(cell) = cells.get_mut(index)
            {
                *cell = value;
            }
        }
    }
    at.truncate(saved);
    columns
        .into_iter()
        .map(|(field, cells)| (field, Node::Array(cells)))
        .collect()
}
