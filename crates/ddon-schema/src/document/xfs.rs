//! A standalone XFS class's document in its readable form: each object a map of its class's
//! name (`$class`) and its properties by name, each value typed by its property record's
//! `MtProperty::TYPE` (`MtSerializer::writeClass`'s switch), and the object ids left out where
//! they follow the write order.
//!
//! The graph's `objects` stay as the file's database holds them: they are the type table the
//! values are read and written by. `root` is the readable tree:
//!
//! - an object is `{"$class": name, key: value, …}`; `$class` is the class's name where
//!   the class table knows its DTI id, its id in hex otherwise; a key is its property's
//!   name, or `$bytes:` and the name's bytes in hex where it is not UTF-8 or starts with `$`;
//! - a null object is `null` (`{"$null": {inst, id}}` for one whose word holds other bits);
//! - another place of an object, before or after it in the write order, is `{"$ref": id}`,
//!   the id of that object, which then shows its own `$id`;
//! - a property holding one value holds it bare, and one holding another count an array;
//! - properties of one type that give one key are held under it as a list of their values, one
//!   item each in the file's order; the list keeps its length, the number of those properties;
//! - a value of a type with no reading here stays `{"$raw": {type, count, bytes}}`.
//!
//! Where every object's id is its place in the write order and `max_object_id` is the number
//! of objects, the document leaves `max_object_id` and the ids out; otherwise every object
//! keeps its `$id` and the graph its `max_object_id`. A graph the readable form cannot
//! hold ([`crate::xfs::Refusal`]) keeps the form of its model. The import takes either form.

mod element;
mod embedded;
mod error;

pub(super) use embedded::ClassData;
pub use error::XfsDocumentError;

use crate::catalog::AnyResource;
use crate::xfs::readable::{Plan, names};
use crate::xfs::scalar::Element;
use crate::xfs::{Class, ObjectType, Property, Values, Xfs};
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::de::Error as _;
use serde::ser::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value, from_value, json, to_value};
use std::collections::BTreeMap;

const CLASS: &str = "$class";
const ID: &str = "$id";
const REF: &str = "$ref";
const NULL: &str = "$null";
const RAW: &str = "$raw";
const PROPERTIES: &str = "$properties";
const CUSTOM: &str = "$custom";
/// The major version whose graph the readable form rewrites, as the model's variant names it.
const GRAPH: &str = "V15";

/// A standalone XFS class's model, written and read in the readable form.
pub(super) struct XfsData(pub(super) AnyResource);

impl Serialize for XfsData {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut value = to_value(&self.0).map_err(S::Error::custom)?;
        if let Some(graph) = graph_mut(&mut value) {
            readable(graph).map_err(S::Error::custom)?;
        }
        value.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for XfsData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut value = Value::deserialize(deserializer)?;
        if let Some(graph) = graph_mut(&mut value) {
            model_form(graph).map_err(D::Error::custom)?;
        }
        serde_path_to_error::deserialize(value)
            .map(Self)
            .map_err(|error| D::Error::custom(format!("{}: {}", error.path(), error.inner())))
    }
}

impl JsonSchema for XfsData {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        AnyResource::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        AnyResource::json_schema(generator)
    }
}

/// The graph's definition among a class schema's `definitions` takes either form: its `root`
/// the readable tree or the model's, its `max_object_id` left out where the ids follow the
/// write order.
pub(super) fn readable_schema(definitions: &mut Map<String, Value>) {
    // A raw value is kept only for a type with no reading here: the class is editable where
    // no file of it holds one.
    let variants = definitions
        .get_mut("Values")
        .and_then(|values| values.get_mut("oneOf"))
        .and_then(Value::as_array_mut);
    for variant in variants.into_iter().flatten() {
        if variant.pointer("/properties/raw").is_some()
            && let Some(variant) = variant.as_object_mut()
        {
            variant.insert("x-edit".to_owned(), json!({ "kind": "by-files" }));
        }
    }
    let Some(graph) = definitions.get_mut("Xfs").and_then(Value::as_object_mut) else {
        return;
    };
    if let Some(required) = graph.get_mut("required").and_then(Value::as_array_mut) {
        required.retain(|name| name != "max_object_id");
    }
    let root = graph
        .get_mut("properties")
        .and_then(Value::as_object_mut)
        .and_then(|properties| properties.get_mut("root"));
    if let Some(root) = root {
        let model = root.take();
        *root = json!({
            "anyOf": [
                {
                    "description": "An object: `$class`, its class's name, and its properties \
                                    by name; `null`; or `{\"$ref\": id}`, an object read before",
                    "type": ["object", "null"],
                },
                model,
            ],
        });
    }
}

/// The graph inside a class's model value: `{class: {"V15": graph}}`.
fn graph_mut(value: &mut Value) -> Option<&mut Map<String, Value>> {
    value
        .as_object_mut()?
        .values_mut()
        .next()?
        .as_object_mut()?
        .get_mut(GRAPH)?
        .as_object_mut()
}

fn field<T: for<'de> Deserialize<'de>>(
    graph: &Map<String, Value>,
    name: &str,
) -> Result<T, XfsDocumentError> {
    let value = graph
        .get(name)
        .cloned()
        .ok_or_else(|| XfsDocumentError::MissingGraphField(name.to_owned()))?;
    from_value(value).map_err(|source| XfsDocumentError::FieldDeserialize {
        field: name.to_owned(),
        source,
    })
}

/// The graph's root in the readable form, or as its model holds it where the readable form
/// cannot hold it.
fn readable(graph: &mut Map<String, Value>) -> Result<(), XfsDocumentError> {
    let model: Xfs = from_value(Value::Object(graph.clone()))?;
    let Ok(plan) = Plan::of(&model) else {
        return Ok(());
    };
    let writer = Writer {
        objects: &model.objects,
        plan: &plan,
    };
    let Some(node) = writer.class(&model.root)? else {
        return Ok(());
    };
    graph.insert("root".to_owned(), node);
    if plan.implicit {
        graph.remove("max_object_id");
    }
    Ok(())
}

/// The graph's root as its model holds it, from either form.
fn model_form(graph: &mut Map<String, Value>) -> Result<(), XfsDocumentError> {
    if !graph.contains_key("root") {
        // A graph with no root is refused for it, whichever form leaves out its `max_object_id`.
        graph.entry("max_object_id").or_insert(Value::from(0));
        return Ok(());
    }
    let readable = match graph.get("root") {
        Some(Value::Null) => true,
        Some(Value::Object(root)) => root.contains_key(CLASS) || root.contains_key(NULL),
        _ => false,
    };
    if !readable {
        return Ok(());
    }
    let objects: Vec<ObjectType> = field(graph, "objects")?;
    let (names, keys) =
        names(&objects).map_err(|refusal| XfsDocumentError::NonUniqueReadableNames {
            name: refusal.name(),
        })?;
    let explicit = match graph.get("max_object_id") {
        Some(value) => Some(from_value::<u32>(value.clone())?),
        None => None,
    };
    let mut reader = Reader {
        objects: &objects,
        by_name: names
            .iter()
            .enumerate()
            .map(|(index, name)| (name.clone(), index))
            .collect(),
        keys: &keys,
        explicit: explicit.is_some(),
        next: 0,
        seen: BTreeMap::new(),
    };
    let root = graph.get("root").cloned().unwrap_or(Value::Null);
    let mut class = reader.class(&root, "root")?;
    targets(&mut class, &reader.seen)?;
    let max_object_id = match explicit {
        Some(max) => max,
        None => u32::try_from(reader.next).map_err(|_| XfsDocumentError::TooManyObjects)?,
    };
    graph.insert("root".to_owned(), to_value(class)?);
    graph.insert("max_object_id".to_owned(), Value::from(max_object_id));
    Ok(())
}

/// Each reference's type, its target's: a reference may name an object after it.
fn targets(class: &mut Class, seen: &BTreeMap<u16, u16>) -> Result<(), XfsDocumentError> {
    match class {
        Class::Reference { object, id } => {
            *object = *seen.get(id).ok_or(XfsDocumentError::UnknownRefId(*id))?;
        }
        Class::Instance { properties, .. } => {
            for values in properties {
                if let Values::Classes(classes) = values {
                    for class in classes {
                        targets(class, seen)?;
                    }
                }
            }
        }
        Class::Null { .. } => {}
    }
    Ok(())
}

/// The readable tree of a model's objects.
struct Writer<'a> {
    objects: &'a [ObjectType],
    plan: &'a Plan,
}

impl Writer<'_> {
    /// An object's node; `None` where its type is not in the database.
    fn class(&self, class: &Class) -> Result<Option<Value>, XfsDocumentError> {
        let (object, id, properties) = match class {
            Class::Null { inst: false, id: 0 } => return Ok(Some(Value::Null)),
            Class::Null { .. } => {
                return Ok(Some(json!({ NULL: to_value(class)?["null"] })));
            }
            Class::Reference { id, .. } => return Ok(Some(json!({ REF: id }))),
            Class::Instance {
                object,
                id,
                properties,
            } => (*object, *id, properties),
        };
        let index = usize::from(object);
        let (Some(record), Some(name), Some(keys)) = (
            self.objects.get(index),
            self.plan.classes.get(index),
            self.plan.keys.get(index),
        ) else {
            return Ok(None);
        };
        if record.properties.len() != properties.len() {
            return Ok(None);
        }
        let mut node = Map::new();
        node.insert(CLASS.to_owned(), Value::from(name.clone()));
        if self.plan.shown(id) {
            node.insert(ID.to_owned(), Value::from(id));
        }
        let shared = shared(keys);
        let fields = properties.iter().zip(&record.properties).zip(keys);
        for ((values, property), key) in fields {
            let Some(value) = self.values(values, property)? else {
                return Ok(None);
            };
            if shared.contains_key(key.as_str()) {
                let list = node
                    .entry(key.clone())
                    .or_insert_with(|| Value::Array(Vec::new()));
                if let Value::Array(items) = list {
                    items.push(value);
                }
            } else {
                node.insert(key.clone(), value);
            }
        }
        Ok(Some(Value::Object(node)))
    }

    fn values(
        &self,
        values: &Values,
        property: &Property,
    ) -> Result<Option<Value>, XfsDocumentError> {
        Ok(Some(match values {
            Values::Classes(classes) => {
                let mut nodes = Vec::with_capacity(classes.len());
                for class in classes {
                    let Some(node) = self.class(class)? else {
                        return Ok(None);
                    };
                    nodes.push(node);
                }
                bare_or_array(nodes)
            }
            Values::Strings(texts) => {
                let texts = texts.iter().map(to_json).collect::<Result<_, _>>()?;
                bare_or_array(texts)
            }
            Values::Properties(references) => json!({ PROPERTIES: to_json(references)? }),
            Values::Custom(customs) => json!({ CUSTOM: to_json(customs)? }),
            Values::Raw { count, bytes } => {
                match Element::of(property)
                    .and_then(|element| element::read(element, *count, bytes))
                {
                    Some(elements) => bare_or_array(elements),
                    None => {
                        json!({ RAW: { "type": property.kind, "count": count, "bytes": to_json(bytes)? } })
                    }
                }
            }
        }))
    }
}

/// A serializable value as JSON.
fn to_json<T: Serialize>(value: &T) -> Result<Value, XfsDocumentError> {
    Ok(to_value(value)?)
}

/// One value bare, any other count of them an array.
fn bare_or_array(mut values: Vec<Value>) -> Value {
    if values.len() == 1 {
        values.pop().unwrap_or(Value::Null)
    } else {
        Value::Array(values)
    }
}

/// The model's objects from a readable tree.
struct Reader<'a> {
    objects: &'a [ObjectType],
    by_name: BTreeMap<String, usize>,
    /// Each type's property keys, by its index.
    keys: &'a [Vec<String>],
    /// Every object names its `$id`, and the graph its `max_object_id`.
    explicit: bool,
    /// The objects read so far: the next object's id where the ids follow the write order.
    next: usize,
    /// Each object read so far, by id, with its type.
    seen: BTreeMap<u16, u16>,
}

impl Reader<'_> {
    fn class(&mut self, value: &Value, at: &str) -> Result<Class, XfsDocumentError> {
        let map = match value {
            Value::Null => return Ok(Class::Null { inst: false, id: 0 }),
            Value::Object(map) => map,
            _ => {
                return Err(XfsDocumentError::ExpectedObject { at: at.to_owned() });
            }
        };
        if let Some(word) = map.get(NULL) {
            return from_value(json!({ "null": word })).map_err(|source| {
                XfsDocumentError::AtDeserialize {
                    at: at.to_owned(),
                    source,
                }
            });
        }
        if let Some(id) = map.get(REF) {
            let id: u16 =
                from_value(id.clone()).map_err(|source| XfsDocumentError::FieldDeserialize {
                    field: format!("{at}.$ref"),
                    source,
                })?;
            // Its type is its target's, which may come after it ([`targets`]).
            return Ok(Class::Reference { object: 0, id });
        }
        let name = map
            .get(CLASS)
            .and_then(Value::as_str)
            .ok_or_else(|| XfsDocumentError::MissingClassName { at: at.to_owned() })?;
        let index = *self
            .by_name
            .get(name)
            .ok_or_else(|| XfsDocumentError::UnknownClassName {
                at: at.to_owned(),
                class: name.to_owned(),
            })?;
        let object = u16::try_from(index)
            .map_err(|_| XfsDocumentError::TooManyTypes { at: at.to_owned() })?;
        let id = self.resolve_id(map, object, at)?;
        let (Some(object_type), Some(keys)) = (self.objects.get(index), self.keys.get(index))
        else {
            return Err(XfsDocumentError::MissingObjectType {
                at: at.to_owned(),
                index,
            });
        };
        let records = &object_type.properties;
        let distinct = keys.iter().collect::<std::collections::BTreeSet<_>>().len();
        let known = distinct + 1 + usize::from(map.contains_key(ID));
        if map.len() != known {
            let unknown: Vec<String> = map
                .keys()
                .filter(|key| !matches!(key.as_str(), CLASS | ID) && !keys.contains(key))
                .cloned()
                .collect();
            return Err(XfsDocumentError::UnknownProperties {
                at: at.to_owned(),
                class: name.to_owned(),
                unknown,
            });
        }
        let properties = self.properties(map, records, keys, (at, name))?;
        Ok(Class::Instance {
            object,
            id,
            properties,
        })
    }

    fn resolve_id(
        &mut self,
        map: &Map<String, Value>,
        object: u16,
        at: &str,
    ) -> Result<u16, XfsDocumentError> {
        let given = match map.get(ID) {
            Some(id) => Some(from_value::<u16>(id.clone()).map_err(|source| {
                XfsDocumentError::FieldDeserialize {
                    field: format!("{at}.$id"),
                    source,
                }
            })?),
            None => None,
        };
        let place = u16::try_from(self.next)
            .map_err(|_| XfsDocumentError::TooManyObjectsAt { at: at.to_owned() })?;
        let id = match (self.explicit, given) {
            (true, Some(id)) => id,
            (true, None) => {
                return Err(XfsDocumentError::MissingObjectId { at: at.to_owned() });
            }
            (false, Some(id)) if id != place => {
                return Err(XfsDocumentError::UnexpectedObjectId {
                    at: at.to_owned(),
                    id,
                    place,
                });
            }
            (false, _) => place,
        };
        self.next += 1;
        self.seen.insert(id, object);
        Ok(id)
    }

    /// An object's values, each property's from its key, a key more than one property gives
    /// holding a list of their values in the file's order.
    fn properties(
        &mut self,
        map: &Map<String, Value>,
        records: &[Property],
        keys: &[String],
        (at, name): (&str, &str),
    ) -> Result<Vec<Values>, XfsDocumentError> {
        let shared = shared(keys);
        let mut properties = Vec::with_capacity(records.len());
        let mut taken: BTreeMap<&str, usize> = BTreeMap::new();
        for (record, key) in records.iter().zip(keys) {
            let held = map
                .get(key)
                .ok_or_else(|| XfsDocumentError::MissingProperty {
                    at: at.to_owned(),
                    class: name.to_owned(),
                    property: key.clone(),
                })?;
            let (value, place) = match shared.get(key.as_str()) {
                Some(&count) => {
                    let items = held
                        .as_array()
                        .filter(|items| items.len() == count)
                        .ok_or_else(|| XfsDocumentError::SharedPropertyCount {
                            at: at.to_owned(),
                            key: key.clone(),
                            count,
                        })?;
                    let next = taken.entry(key.as_str()).or_insert(0);
                    let item =
                        items
                            .get(*next)
                            .ok_or_else(|| XfsDocumentError::TooFewSharedValues {
                                at: at.to_owned(),
                                key: key.clone(),
                            })?;
                    *next += 1;
                    (item, format!("{at}.{key}[{}]", *next - 1))
                }
                None => (held, format!("{at}.{key}")),
            };
            properties.push(self.values(value, record, &place)?);
        }
        Ok(properties)
    }

    fn values(
        &mut self,
        value: &Value,
        record: &Property,
        at: &str,
    ) -> Result<Values, XfsDocumentError> {
        let wrapped = |key: &str| value.as_object().and_then(|map| map.get(key));
        let parse = |what: &'static str, inner| Parse { at, what, inner };
        match record.kind {
            1 | 2 => {
                let items = match value {
                    Value::Array(items) => items.iter().collect(),
                    other => vec![other],
                };
                let classes = items
                    .into_iter()
                    .enumerate()
                    .map(|(index, item)| self.class(item, &format!("{at}[{index}]")))
                    .collect::<Result<_, _>>()?;
                Ok(Values::Classes(classes))
            }
            14 | 32 => {
                let one_text = !value.is_array()
                    || value.as_array().is_some_and(|items| {
                        !items.is_empty() && items.iter().all(Value::is_number)
                    });
                let texts = if one_text {
                    vec![parse("", value).get()?]
                } else {
                    parse("", value).get()?
                };
                Ok(Values::Strings(texts))
            }
            23 | 30 => Ok(Values::Properties(
                parse(
                    PROPERTIES,
                    wrapped(PROPERTIES).ok_or_else(|| {
                        XfsDocumentError::ExpectedPropertiesWrapper { at: at.to_owned() }
                    })?,
                )
                .get()?,
            )),
            128 => Ok(Values::Custom(
                parse(
                    CUSTOM,
                    wrapped(CUSTOM).ok_or_else(|| XfsDocumentError::ExpectedCustomWrapper {
                        at: at.to_owned(),
                    })?,
                )
                .get()?,
            )),
            _ => {
                if let Some(raw) = wrapped(RAW) {
                    let kind: u8 =
                        parse("$raw.type", raw.get("type").unwrap_or(&Value::Null)).get()?;
                    if kind != record.kind {
                        return Err(XfsDocumentError::RawTypeMismatch {
                            at: at.to_owned(),
                            given: kind,
                            expected: record.kind,
                        });
                    }
                    let count =
                        parse("$raw.count", raw.get("count").unwrap_or(&Value::Null)).get()?;
                    let bytes =
                        parse("$raw.bytes", raw.get("bytes").unwrap_or(&Value::Null)).get()?;
                    return Ok(Values::Raw { count, bytes });
                }
                let element =
                    Element::of(record).ok_or_else(|| XfsDocumentError::ExpectedRawWrapper {
                        at: at.to_owned(),
                        kind: record.kind,
                    })?;
                element::write(element, value).map_err(|error| XfsDocumentError::ElementAt {
                    at: at.to_owned(),
                    source: Box::new(error),
                })
            }
        }
    }
}

/// A value of the document read as a model's type, with where it stands for the error.
struct Parse<'a> {
    at: &'a str,
    what: &'static str,
    inner: &'a Value,
}

impl Parse<'_> {
    fn get<T: for<'de> Deserialize<'de>>(self) -> Result<T, XfsDocumentError> {
        from_value(self.inner.clone()).map_err(|source| XfsDocumentError::FieldDeserialize {
            field: format!("{}.{}", self.at, self.what),
            source,
        })
    }
}

/// The keys more than one property of a type gives, each with how many: each is held as a list
/// of its properties' values, in the file's order.
fn shared(keys: &[String]) -> BTreeMap<&str, usize> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for key in keys {
        *counts.entry(key.as_str()).or_insert(0) += 1;
    }
    counts.retain(|_, count| *count > 1);
    counts
}
