//! Each class's document as a JSON Schema (draft 2020-12), for an editor to check a document as
//! it is written: the class's name, the layout, and the class's values under its family's
//! name, with the definitions they use.

use super::{Document, Enrich, TextureData};
use crate::catalog::{AnyResource, ResourceId};
use crate::core::{Family, Resource};
use crate::material::Material;
use schemars::generate::SchemaSettings;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// Every class's document schema, by class name, its `enriched` section named by `E`.
#[must_use]
pub fn json_schemas<E: Enrich>() -> BTreeMap<&'static str, Value> {
    let generator = || {
        SchemaSettings::draft2020_12()
            .for_deserialize()
            .into_generator()
    };
    // Each class's variant of the whole enum: the object that holds the class's model under
    // the variant's name.
    let mut whole = generator();
    let any = whole.subschema_for::<AnyResource>().to_value();
    let definitions = whole.take_definitions(true);
    let variants = referenced(&any, &definitions)
        .and_then(|any| any.get("oneOf"))
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    ResourceId::ALL
        .iter()
        .zip(variants)
        .map(|(id, variant)| {
            // A class's schema comes from a generator of its own, which sees the class's
            // types before the document's: where two types share a name the generator
            // numbers the later one, so a definition's name follows the class's own types
            // and no other class's.
            let mut generator = generator();
            let info = id.info();
            let data = match (id, info.family) {
                (ResourceId::Texture, _) => {
                    let texture = generator.subschema_for::<TextureData>().to_value();
                    family("texture", &texture)
                }
                (_, of) => {
                    let model = id.schema(&mut generator).to_value();
                    // A standalone XFS class's graph, and the graphs a class's model holds.
                    if of == Family::Xfs || generator.definitions().contains_key("Xfs") {
                        super::xfs::readable_schema(generator.definitions_mut());
                    }
                    let name = match of {
                        Family::Tbl2 => "tbl2",
                        Family::Xfs => "xfs",
                        _ => "class",
                    };
                    family(name, &holding(variant, &model))
                }
            };
            let mut document = generator
                .root_schema_for::<Document<(), E::Named>>()
                .to_value();
            if let Some(object) = document.as_object_mut() {
                object.remove("$defs");
            }
            let definitions = generator.take_definitions(true);
            (
                info.class,
                class_schema(&document, info.class, data, &definitions),
            )
        })
        .collect()
}

/// `variant`, an object schema with one property, holding `model` as that property's schema.
fn holding(variant: &Value, model: &Value) -> Value {
    let mut variant = variant.clone();
    let properties = variant.get_mut("properties").and_then(Value::as_object_mut);
    for property in properties.into_iter().flat_map(|map| map.values_mut()) {
        *property = model.clone();
    }
    variant
}

/// The values under the family's name in a document's `data`.
fn family(name: &str, values: &Value) -> Value {
    json!({
        "type": "object",
        "properties": { name: values },
        "required": [name],
        "additionalProperties": false,
    })
}

/// The document schema of `class`: [`Document`]'s, its class the one name and its `data`
/// `data`, with the definitions it reaches; `named` only for rMaterial, the one class with
/// that view.
fn class_schema(
    document: &Value,
    class: &str,
    data: Value,
    definitions: &Map<String, Value>,
) -> Value {
    let mut schema = document.clone();
    if let Some(object) = schema.as_object_mut() {
        object.insert("title".to_owned(), Value::from(class));
        object.remove("description");
        if let Some(properties) = object.get_mut("properties").and_then(Value::as_object_mut) {
            properties.insert("class".to_owned(), json!({ "const": class }));
            properties.insert("data".to_owned(), data);
            if class != Material::CLASS {
                properties.remove("named");
            }
        }
        let mut reached = Map::new();
        let mut pending = refs(&Value::Object(object.clone()));
        while let Some(name) = pending.pop() {
            if reached.contains_key(&name) {
                continue;
            }
            if let Some(definition) = definitions.get(&name) {
                pending.extend(refs(definition));
                reached.insert(name, definition.clone());
            }
        }
        reached.sort_keys();
        object.insert("$defs".to_owned(), Value::Object(reached));
    }
    schema
}

/// The definition a `$ref` schema names, or the schema itself when it is not one.
fn referenced<'a>(schema: &'a Value, definitions: &'a Map<String, Value>) -> Option<&'a Value> {
    match schema.get("$ref").and_then(Value::as_str) {
        Some(reference) => definitions.get(reference.strip_prefix(DEFINITIONS)?),
        None => Some(schema),
    }
}

const DEFINITIONS: &str = "#/$defs/";

/// The definitions `value` names by `$ref`, outside its own `$defs`.
fn refs(value: &Value) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![value];
    while let Some(value) = pending.pop() {
        match value {
            Value::Object(object) => {
                for (key, value) in object {
                    match (key.as_str(), value) {
                        ("$ref", Value::String(reference)) => {
                            if let Some(name) = reference.strip_prefix(DEFINITIONS) {
                                found.push(name.to_owned());
                            }
                        }
                        ("$defs", _) => {}
                        _ => pending.push(value),
                    }
                }
            }
            Value::Array(items) => pending.extend(items),
            _ => {}
        }
    }
    found
}
