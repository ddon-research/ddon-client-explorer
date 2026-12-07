//! A standalone XFS class's document in its readable form: each object a map of its class's
//! name (`$class`) and its properties by name, each value typed by its property record's
//! `MtProperty::TYPE` (`MtSerializer::writeClass`'s switch), and the object ids left out where
//! they follow the write order.
//!
//! The graph's `objects` stay as the file's database holds them: they are the type table the
//! values are read and written by. `root` is the readable tree:
//!
//! - an object is `{"$class": name, property: value, …}`; `$class` is the class's name where
//!   the class table knows its DTI id, its id in hex otherwise;
//! - a null object is `null` (`{"$null": {inst, id}}` for one whose word holds other bits);
//! - an object read before is `{"$ref": id}`, the id of that object, which then shows its own
//!   `$id`;
//! - a property holding one value holds it bare, and one holding another count an array;
//! - a value of a type with no reading here stays `{"$raw": {type, count, bytes}}`.
//!
//! Where every object's id is its place in the write order and `max_object_id` is the number
//! of objects, the document leaves `max_object_id` and the ids out; otherwise every object
//! keeps its `$id` and the graph its `max_object_id`. A graph whose names or references the
//! readable form cannot hold (a name that is not UTF-8 or starts with `$`, two properties of
//! one name, two types of one class, a reference to no object before it) keeps the form of
//! its model. The import takes either form.

mod element;

use crate::catalog::AnyResource;
use crate::dti::name_of;
use crate::xfs::{Class, ObjectType, Property, Values};
use element::Element;
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::de::Error as _;
use serde::ser::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value, from_value, json, to_value};
use std::collections::{BTreeMap, BTreeSet};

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
) -> Result<T, String> {
    let value = graph
        .get(name)
        .cloned()
        .ok_or_else(|| format!("the graph has no `{name}`"))?;
    from_value(value).map_err(|error| format!("{name}: {error}"))
}

/// The graph's root in the readable form, or as its model holds it where the readable form
/// cannot hold it.
fn readable(graph: &mut Map<String, Value>) -> Result<(), String> {
    let objects: Vec<ObjectType> = field(graph, "objects")?;
    let root: Class = field(graph, "root")?;
    let max_object_id: u32 = field(graph, "max_object_id")?;
    let Some(names) = class_names(&objects) else {
        return Ok(());
    };
    let Some(ids) = Ids::of(&root, max_object_id) else {
        return Ok(());
    };
    let writer = Writer {
        objects: &objects,
        names: &names,
        ids: &ids,
    };
    let Some(node) = writer.class(&root)? else {
        return Ok(());
    };
    graph.insert("root".to_owned(), node);
    if ids.implicit {
        graph.remove("max_object_id");
    }
    Ok(())
}

/// The graph's root as its model holds it, from either form.
fn model_form(graph: &mut Map<String, Value>) -> Result<(), String> {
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
    let names = class_names(&objects)
        .ok_or("the readable form names each type once, but two types share a class")?;
    let explicit = match graph.get("max_object_id") {
        Some(value) => Some(from_value::<u32>(value.clone()).map_err(|error| error.to_string())?),
        None => None,
    };
    let mut reader = Reader {
        objects: &objects,
        by_name: names
            .iter()
            .enumerate()
            .map(|(index, name)| (name.clone(), index))
            .collect(),
        explicit: explicit.is_some(),
        next: 0,
        seen: BTreeMap::new(),
    };
    let root = graph.get("root").cloned().unwrap_or(Value::Null);
    let class = reader.class(&root, "root")?;
    let max_object_id = match explicit {
        Some(max) => max,
        None => u32::try_from(reader.next).map_err(|_| "too many objects")?,
    };
    graph.insert(
        "root".to_owned(),
        to_value(class).map_err(|error| error.to_string())?,
    );
    graph.insert("max_object_id".to_owned(), Value::from(max_object_id));
    Ok(())
}

/// Each type's `$class`, by its index; `None` where two types would share one, or a property
/// name the readable form cannot hold as a key.
fn class_names(objects: &[ObjectType]) -> Option<Vec<String>> {
    let names: Vec<String> = objects
        .iter()
        .map(|object| {
            name_of(object.dti).map_or_else(|| format!("{:#010x}", object.dti), str::to_owned)
        })
        .collect();
    let distinct: BTreeSet<&String> = names.iter().collect();
    let keys_hold = objects.iter().all(|object| {
        let mut seen = BTreeSet::new();
        object.properties.iter().all(|property| {
            std::str::from_utf8(property.name.as_bytes())
                .is_ok_and(|name| !name.starts_with('$') && seen.insert(name))
        })
    });
    (distinct.len() == names.len() && keys_hold).then_some(names)
}

/// How a graph's ids are written: left out where they follow the write order, with the ids
/// references name.
struct Ids {
    implicit: bool,
    referenced: BTreeSet<u16>,
}

impl Ids {
    /// `None` where a reference names no object before it, or one of another type.
    fn of(root: &Class, max_object_id: u32) -> Option<Self> {
        let mut order = Vec::new();
        let mut referenced = BTreeSet::new();
        let mut seen = BTreeMap::new();
        walk(root, &mut |class| match class {
            Class::Instance { object, id, .. } => {
                order.push(*id);
                seen.insert(*id, *object);
                true
            }
            Class::Reference { object, id } => {
                referenced.insert(*id);
                seen.get(id) == Some(object)
            }
            Class::Null { .. } => true,
        })
        .then_some(())?;
        let in_order = order
            .iter()
            .enumerate()
            .all(|(place, id)| usize::from(*id) == place);
        let distinct = order.iter().collect::<BTreeSet<_>>().len() == order.len();
        distinct.then_some(())?;
        let implicit = in_order && u32::try_from(order.len()).ok() == Some(max_object_id);
        Some(Self {
            implicit,
            referenced,
        })
    }

    fn shown(&self, id: u16) -> bool {
        !self.implicit || self.referenced.contains(&id)
    }
}

/// Each object in the write order, `visit` returning whether the walk goes on.
fn walk(class: &Class, visit: &mut impl FnMut(&Class) -> bool) -> bool {
    if !visit(class) {
        return false;
    }
    let Class::Instance { properties, .. } = class else {
        return true;
    };
    properties.iter().all(|values| match values {
        Values::Classes(classes) => classes.iter().all(|class| walk(class, visit)),
        _ => true,
    })
}

/// The readable tree of a model's objects.
struct Writer<'a> {
    objects: &'a [ObjectType],
    names: &'a [String],
    ids: &'a Ids,
}

impl Writer<'_> {
    /// An object's node; `None` where its type is not in the database.
    fn class(&self, class: &Class) -> Result<Option<Value>, String> {
        let (object, id, properties) = match class {
            Class::Null { inst: false, id: 0 } => return Ok(Some(Value::Null)),
            Class::Null { .. } => {
                return Ok(Some(
                    json!({ NULL: to_value(class).map_err(|e| e.to_string())?["null"] }),
                ));
            }
            Class::Reference { id, .. } => return Ok(Some(json!({ REF: id }))),
            Class::Instance {
                object,
                id,
                properties,
            } => (*object, *id, properties),
        };
        let index = usize::from(object);
        let (Some(record), Some(name)) = (self.objects.get(index), self.names.get(index)) else {
            return Ok(None);
        };
        if record.properties.len() != properties.len() {
            return Ok(None);
        }
        let mut node = Map::new();
        node.insert(CLASS.to_owned(), Value::from(name.clone()));
        if self.ids.shown(id) {
            node.insert(ID.to_owned(), Value::from(id));
        }
        for (values, property) in properties.iter().zip(&record.properties) {
            let Some(value) = self.values(values, property)? else {
                return Ok(None);
            };
            node.insert(
                String::from_utf8_lossy(property.name.as_bytes()).into_owned(),
                value,
            );
        }
        Ok(Some(Value::Object(node)))
    }

    fn values(&self, values: &Values, property: &Property) -> Result<Option<Value>, String> {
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
                match Element::of(property).and_then(|element| element.read(*count, bytes)) {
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
fn to_json<T: Serialize>(value: &T) -> Result<Value, String> {
    to_value(value).map_err(|error| error.to_string())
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
    /// Every object names its `$id`, and the graph its `max_object_id`.
    explicit: bool,
    /// The objects read so far: the next object's id where the ids follow the write order.
    next: usize,
    /// Each object read so far, by id, with its type.
    seen: BTreeMap<u16, u16>,
}

impl Reader<'_> {
    fn class(&mut self, value: &Value, at: &str) -> Result<Class, String> {
        let map = match value {
            Value::Null => return Ok(Class::Null { inst: false, id: 0 }),
            Value::Object(map) => map,
            _ => {
                return Err(format!(
                    "{at}: an object is a map, `null` or `{{\"$ref\": id}}`"
                ));
            }
        };
        if let Some(word) = map.get(NULL) {
            return from_value(json!({ "null": word })).map_err(|error| format!("{at}: {error}"));
        }
        if let Some(id) = map.get(REF) {
            let id: u16 = from_value(id.clone()).map_err(|error| format!("{at}.$ref: {error}"))?;
            let object = *self
                .seen
                .get(&id)
                .ok_or_else(|| format!("{at}.$ref: no object before it has the id {id}"))?;
            return Ok(Class::Reference { object, id });
        }
        let name = map
            .get(CLASS)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{at}: an object names its `$class`"))?;
        let index = *self
            .by_name
            .get(name)
            .ok_or_else(|| format!("{at}: no type of the graph is the class `{name}`"))?;
        let object = u16::try_from(index).map_err(|_| format!("{at}: too many types"))?;
        let given = match map.get(ID) {
            Some(id) => {
                Some(from_value::<u16>(id.clone()).map_err(|error| format!("{at}.$id: {error}"))?)
            }
            None => None,
        };
        let place = u16::try_from(self.next).map_err(|_| format!("{at}: too many objects"))?;
        let id = match (self.explicit, given) {
            (true, Some(id)) => id,
            (true, None) => {
                return Err(format!(
                    "{at}: a graph with `max_object_id` gives each object its `$id`"
                ));
            }
            (false, Some(id)) if id != place => {
                return Err(format!(
                    "{at}.$id: {id} is not the object's place in the write order, {place}"
                ));
            }
            (false, _) => place,
        };
        self.next += 1;
        self.seen.insert(id, object);
        let records = &self
            .objects
            .get(index)
            .ok_or_else(|| format!("{at}: no type {index}"))?
            .properties;
        let known = records.len() + 1 + usize::from(map.contains_key(ID));
        if map.len() != known {
            let unknown: Vec<&String> = map
                .keys()
                .filter(|key| {
                    !matches!(key.as_str(), CLASS | ID)
                        && !records
                            .iter()
                            .any(|record| record.name.as_bytes() == key.as_bytes())
                })
                .collect();
            return Err(format!("{at}: `{name}` has no property {unknown:?}"));
        }
        let mut properties = Vec::with_capacity(records.len());
        for record in records {
            let key = String::from_utf8_lossy(record.name.as_bytes()).into_owned();
            let value = map
                .get(&key)
                .ok_or_else(|| format!("{at}: `{name}` holds its property `{key}`"))?;
            properties.push(self.values(value, record, &format!("{at}.{key}"))?);
        }
        Ok(Class::Instance {
            object,
            id,
            properties,
        })
    }

    fn values(&mut self, value: &Value, record: &Property, at: &str) -> Result<Values, String> {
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
                        format!("{at}: a property reference list is `{{\"$properties\": […]}}`")
                    })?,
                )
                .get()?,
            )),
            128 => Ok(Values::Custom(
                parse(
                    CUSTOM,
                    wrapped(CUSTOM).ok_or_else(|| {
                        format!("{at}: a custom value list is `{{\"$custom\": […]}}`")
                    })?,
                )
                .get()?,
            )),
            _ => {
                if let Some(raw) = wrapped(RAW) {
                    let kind: u8 =
                        parse("$raw.type", raw.get("type").unwrap_or(&Value::Null)).get()?;
                    if kind != record.kind {
                        return Err(format!(
                            "{at}.$raw.type: {kind} is not the property's type, {}",
                            record.kind
                        ));
                    }
                    let count =
                        parse("$raw.count", raw.get("count").unwrap_or(&Value::Null)).get()?;
                    let bytes =
                        parse("$raw.bytes", raw.get("bytes").unwrap_or(&Value::Null)).get()?;
                    return Ok(Values::Raw { count, bytes });
                }
                let element = Element::of(record).ok_or_else(|| {
                    format!(
                        "{at}: a value of the type {} is `{{\"$raw\": …}}`",
                        record.kind
                    )
                })?;
                element
                    .write(value)
                    .map_err(|error| format!("{at}: {error}"))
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
    fn get<T: for<'de> Deserialize<'de>>(self) -> Result<T, String> {
        from_value(self.inner.clone())
            .map_err(|error| format!("{}.{}: {error}", self.at, self.what))
    }
}
