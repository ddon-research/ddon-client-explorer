//! A class with a module of its own, under `class`. rZone's model holds XFS graphs of its own,
//! `mContentsPool` and each layout element's extension, and its document holds each in the
//! readable form a standalone XFS class's graph takes; the import takes either form. Every
//! other class's document is its model's.

use super::{model_form, readable};
use crate::catalog::AnyResource;
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::de::value::{MapAccessDeserializer, StringDeserializer};
use serde::de::{DeserializeSeed, Error as _, MapAccess, Visitor};
use serde::ser::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value, to_value};
use std::fmt;

/// rZone's variant name in [`AnyResource`].
const ZONE: &str = "zone";

/// A class's model, under its module's name.
pub(in crate::document) struct ClassData(pub(in crate::document) AnyResource);

impl Serialize for ClassData {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if !matches!(self.0, AnyResource::Zone(_)) {
            return self.0.serialize(serializer);
        }
        let mut value = to_value(&self.0).map_err(S::Error::custom)?;
        for (place, graph) in graphs_mut(&mut value) {
            readable(graph).map_err(|error| S::Error::custom(format!("{place}: {error}")))?;
        }
        value.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ClassData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(ClassVisitor)
    }
}

impl JsonSchema for ClassData {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        AnyResource::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        AnyResource::json_schema(generator)
    }
}

struct ClassVisitor;

impl<'de> Visitor<'de> for ClassVisitor {
    type Value = ClassData;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a class's model under its module's name")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<ClassData, A::Error> {
        let Some(name) = map.next_key::<String>()? else {
            return Err(A::Error::custom("no class is named"));
        };
        if name != ZONE {
            // The other classes read as their models do, the name already taken.
            let rest = Named {
                name: Some(name),
                map,
            };
            return AnyResource::deserialize(MapAccessDeserializer::new(rest)).map(ClassData);
        }
        let mut model = Value::Object(Map::from_iter([(name, map.next_value::<Value>()?)]));
        for (place, graph) in graphs_mut(&mut model) {
            model_form(graph).map_err(|error| A::Error::custom(format!("{place}.{error}")))?;
        }
        serde_path_to_error::deserialize(model)
            .map(ClassData)
            .map_err(|error| A::Error::custom(format!("{}: {}", error.path(), error.inner())))
    }
}

/// A map whose first key was read: that key, then the map's own entries.
struct Named<A> {
    name: Option<String>,
    map: A,
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for Named<A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, A::Error> {
        match self.name.take() {
            Some(name) => seed
                .deserialize(StringDeserializer::<A::Error>::new(name))
                .map(Some),
            None => self.map.next_key_seed(seed),
        }
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, A::Error> {
        self.map.next_value_seed(seed)
    }
}

/// rZone's graphs in its model's value, `{"zone": {version: zone}}`: the contents pool, then
/// each layout element's extension, each with its place in the zone.
fn graphs_mut(value: &mut Value) -> Vec<(String, &mut Map<String, Value>)> {
    let mut graphs = Vec::new();
    let versions = value
        .get_mut(ZONE)
        .and_then(Value::as_object_mut)
        .into_iter()
        .flat_map(Map::values_mut)
        .filter_map(Value::as_object_mut);
    for zone in versions {
        for (name, part) in zone.iter_mut() {
            match name.as_str() {
                "contents_pool" => {
                    graphs.extend(part.as_object_mut().map(|graph| (name.clone(), graph)));
                }
                "layout_elements" => graphs.extend(
                    part.as_array_mut()
                        .into_iter()
                        .flatten()
                        .enumerate()
                        .filter_map(|(at, element)| {
                            let graph = element.get_mut("extend")?.as_object_mut()?;
                            Some((format!("{name}[{at}].extend"), graph))
                        }),
                ),
                _ => {}
            }
        }
    }
    graphs
}
