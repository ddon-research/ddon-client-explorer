//! A graph whose every value is typed by its property record's `MtProperty::TYPE`
//! (`MtSerializer::writeClass`'s switch): the file's database kept as it holds it, the type
//! table its values are read and written by, and each value of a scalar type decoded as the
//! type's reading gives it ([`super::scalar`]).
//!
//! A graph with a value of a type that has no reading, or of a width that is not its type's,
//! has no typed form: [`TypedXfs::of`] refuses it and names the type.

use super::scalar::{Element, Scalar};
use super::{Class, ObjectType, Property, PropertyRef, Values, Xfs};
use crate::core::model;
use crate::tbl2::types::F32;
use crate::{Error, Text};

/// A major version 15 graph, its values typed.
#[model]
#[derive(Debug, Clone, PartialEq)]
pub struct TypedXfs {
    /// `HEADER::minor_version`: the class's data version.
    pub minor_version: u16,
    /// `HEADER::max_object_id`: the object slots the reader allocates.
    pub max_object_id: u32,
    /// `HEADER::reserved`.
    pub reserved: u32,
    /// The database's object types, in their table's order: each type's DTI id and its
    /// property records, each a name and a type.
    pub objects: Vec<ObjectType>,
    /// The root object.
    pub root: TypedClass,
}

/// An object, its values typed.
#[model]
#[derive(Debug, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TypedClass {
    /// A null pointer: `type` is `OBJECTDATA_NULL`; the word's other bits as written.
    Null { inst: bool, id: u16 },
    /// An object read before: `inst` is 0.
    Reference { object: u16, id: u16 },
    /// An object's contents: `object` indexes the database's types, and each entry of
    /// `properties` holds the values of that type's property record at the same place.
    Instance {
        object: u16,
        id: u16,
        properties: Vec<TypedValues>,
    },
}

/// One property's values, by its record's type.
#[model]
#[derive(Debug, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TypedValues {
    /// TYPE_CLASS and TYPE_CLASSREF: objects.
    Classes(Vec<TypedClass>),
    /// TYPE_STRING and TYPE_CSTRING: strings to a NUL.
    Strings(Vec<Text>),
    /// TYPE_PROPERTY and TYPE_PROPERTYLIST: references to another object's property.
    Properties(Vec<PropertyRef>),
    /// TYPE_CUSTOM: each value's parameter strings.
    Custom(Vec<Vec<Text>>),
    /// TYPE_BOOL.
    Bool(Vec<bool>),
    /// TYPE_U8, TYPE_U16, TYPE_U32 and TYPE_U64.
    Unsigned(Vec<u64>),
    /// TYPE_S8, TYPE_S16, TYPE_S32 and TYPE_S64.
    Signed(Vec<i64>),
    /// TYPE_F32.
    F32(Vec<F32>),
    /// TYPE_F64.
    F64(Vec<f64>),
    /// TYPE_COLOR: each colour's `rgba` word.
    Color(Vec<u32>),
    /// The vector, matrix and struct types: each value's floats in the file's order.
    Floats(Vec<Vec<F32>>),
}

/// The refusal of a value with no typed form.
const NO_READING: Error = Error::Invalid {
    what: "a property's values",
    why: "the property's type has no reading as typed values, or its record not its width",
};

/// The refusal of an object whose type is not in the database.
const NO_TYPE: Error = Error::Invalid {
    what: "an object",
    why: "its type is not in the database",
};

/// The refusal of values that are not of their record's type.
const MISMATCH: Error = Error::Invalid {
    what: "a property's values",
    why: "they are not of the property record's type",
};

impl TypedXfs {
    /// `graph` with its values typed.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] where a value's type has no reading.
    pub fn of(graph: &Xfs) -> Result<Self, Error> {
        Ok(Self {
            minor_version: graph.minor_version,
            max_object_id: graph.max_object_id,
            reserved: graph.reserved,
            objects: graph.objects.clone(),
            root: typed_class(&graph.root, &graph.objects)?,
        })
    }

    /// The graph the typed values write as.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] where a value is not of its record's type, or an object's type is not
    /// in the database; [`Error::Overflow`] where a value is past its type's width.
    pub fn graph(&self) -> Result<Xfs, Error> {
        Ok(Xfs {
            minor_version: self.minor_version,
            max_object_id: self.max_object_id,
            reserved: self.reserved,
            objects: self.objects.clone(),
            root: graph_class(&self.root, &self.objects)?,
        })
    }

    /// The property records of the type `object` indexes.
    #[must_use]
    pub fn records(&self, object: u16) -> Option<&[Property]> {
        self.objects
            .get(usize::from(object))
            .map(|object| object.properties.as_slice())
    }
}

/// The records of the type `object` indexes.
fn records(objects: &[ObjectType], object: u16) -> Result<&[Property], Error> {
    objects
        .get(usize::from(object))
        .map(|object| object.properties.as_slice())
        .ok_or(NO_TYPE)
}

fn typed_class(class: &Class, objects: &[ObjectType]) -> Result<TypedClass, Error> {
    Ok(match class {
        Class::Null { inst, id } => TypedClass::Null {
            inst: *inst,
            id: *id,
        },
        Class::Reference { object, id } => TypedClass::Reference {
            object: *object,
            id: *id,
        },
        Class::Instance {
            object,
            id,
            properties,
        } => {
            let records = records(objects, *object)?;
            if records.len() != properties.len() {
                return Err(MISMATCH);
            }
            TypedClass::Instance {
                object: *object,
                id: *id,
                properties: properties
                    .iter()
                    .zip(records)
                    .map(|(values, record)| typed_values(values, record, objects))
                    .collect::<Result<_, _>>()?,
            }
        }
    })
}

fn typed_values(
    values: &Values,
    record: &Property,
    objects: &[ObjectType],
) -> Result<TypedValues, Error> {
    Ok(match values {
        Values::Classes(classes) => TypedValues::Classes(
            classes
                .iter()
                .map(|class| typed_class(class, objects))
                .collect::<Result<_, _>>()?,
        ),
        Values::Strings(texts) => TypedValues::Strings(texts.clone()),
        Values::Properties(references) => TypedValues::Properties(references.clone()),
        Values::Custom(customs) => TypedValues::Custom(customs.clone()),
        Values::Raw { count, bytes } => {
            let element = Element::of(record).ok_or(NO_READING)?;
            let scalars = element.read(*count, bytes).ok_or(NO_READING)?;
            scalar_values(element, scalars).ok_or(NO_READING)?
        }
    })
}

/// `scalars`, each of `element`, as typed values.
fn scalar_values(element: Element, scalars: Vec<Scalar>) -> Option<TypedValues> {
    fn each<T>(scalars: Vec<Scalar>, pick: impl Fn(Scalar) -> Option<T>) -> Option<Vec<T>> {
        scalars.into_iter().map(pick).collect()
    }
    Some(match element {
        Element::Bool => TypedValues::Bool(each(scalars, |scalar| match scalar {
            Scalar::Bool(value) => Some(value),
            _ => None,
        })?),
        Element::Unsigned(_) => TypedValues::Unsigned(each(scalars, |scalar| match scalar {
            Scalar::Unsigned(value) => Some(value),
            _ => None,
        })?),
        Element::Signed(_) => TypedValues::Signed(each(scalars, |scalar| match scalar {
            Scalar::Signed(value) => Some(value),
            _ => None,
        })?),
        Element::F32 => TypedValues::F32(each(scalars, |scalar| match scalar {
            Scalar::F32(value) => Some(F32(value)),
            _ => None,
        })?),
        Element::F64 => TypedValues::F64(each(scalars, |scalar| match scalar {
            Scalar::F64(value) => Some(value),
            _ => None,
        })?),
        Element::Color => TypedValues::Color(each(scalars, |scalar| match scalar {
            Scalar::Color(value) => Some(value),
            _ => None,
        })?),
        Element::Floats(_) | Element::Struct(_) => {
            TypedValues::Floats(each(scalars, |scalar| match scalar {
                Scalar::Floats(values) => Some(values.into_iter().map(F32).collect()),
                _ => None,
            })?)
        }
    })
}

fn graph_class(class: &TypedClass, objects: &[ObjectType]) -> Result<Class, Error> {
    Ok(match class {
        TypedClass::Null { inst, id } => Class::Null {
            inst: *inst,
            id: *id,
        },
        TypedClass::Reference { object, id } => Class::Reference {
            object: *object,
            id: *id,
        },
        TypedClass::Instance {
            object,
            id,
            properties,
        } => {
            let records = records(objects, *object)?;
            if records.len() != properties.len() {
                return Err(MISMATCH);
            }
            Class::Instance {
                object: *object,
                id: *id,
                properties: properties
                    .iter()
                    .zip(records)
                    .map(|(values, record)| graph_values(values, record, objects))
                    .collect::<Result<_, _>>()?,
            }
        }
    })
}

fn graph_values(
    values: &TypedValues,
    record: &Property,
    objects: &[ObjectType],
) -> Result<Values, Error> {
    let scalars: Vec<Scalar> = match values {
        TypedValues::Classes(classes) => {
            return Ok(Values::Classes(
                classes
                    .iter()
                    .map(|class| graph_class(class, objects))
                    .collect::<Result<_, _>>()?,
            ));
        }
        TypedValues::Strings(texts) => return Ok(Values::Strings(texts.clone())),
        TypedValues::Properties(references) => return Ok(Values::Properties(references.clone())),
        TypedValues::Custom(customs) => return Ok(Values::Custom(customs.clone())),
        TypedValues::Bool(values) => values.iter().copied().map(Scalar::Bool).collect(),
        TypedValues::Unsigned(values) => values.iter().copied().map(Scalar::Unsigned).collect(),
        TypedValues::Signed(values) => values.iter().copied().map(Scalar::Signed).collect(),
        TypedValues::F32(values) => values.iter().map(|value| Scalar::F32(value.0)).collect(),
        TypedValues::F64(values) => values.iter().copied().map(Scalar::F64).collect(),
        TypedValues::Color(values) => values.iter().copied().map(Scalar::Color).collect(),
        TypedValues::Floats(values) => values
            .iter()
            .map(|floats| Scalar::Floats(floats.iter().map(|value| value.0).collect()))
            .collect(),
    };
    let element = Element::of(record).ok_or(MISMATCH)?;
    let mut bytes = Vec::with_capacity(scalars.len() * element.width());
    for scalar in &scalars {
        bytes.extend(element.bytes(scalar).map_err(|_| MISMATCH)?);
    }
    let count = u32::try_from(scalars.len()).map_err(|_| Error::Overflow { what: "a count" })?;
    Ok(Values::Raw { count, bytes })
}
