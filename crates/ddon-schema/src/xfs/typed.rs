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
use std::collections::BTreeMap;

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

    /// Indexes every [`TypedClass::Instance`] in this graph by its object id for reference
    /// resolution and named property lookup.
    #[must_use]
    pub fn index(&self) -> TypedXfsIndex<'_> {
        let mut by_id = BTreeMap::new();
        index_instances(self, &self.root, &mut by_id);
        TypedXfsIndex { xfs: self, by_id }
    }
}

/// An index of every [`TypedClass::Instance`] in a [`TypedXfs`] graph, keyed by object id.
#[derive(Debug, Clone)]
pub struct TypedXfsIndex<'a> {
    xfs: &'a TypedXfs,
    by_id: BTreeMap<u16, TypedObject<'a>>,
}

impl<'a> TypedXfsIndex<'a> {
    /// The indexed [`TypedXfs`] graph.
    #[must_use]
    pub const fn xfs(&self) -> &'a TypedXfs {
        self.xfs
    }

    /// Resolves the graph's root object, if it is an instance or known reference.
    #[must_use]
    pub fn root(&self) -> Option<TypedObject<'a>> {
        self.resolve(&self.xfs.root)
    }

    /// Looks up an indexed instance by its XFS object `id`.
    #[must_use]
    pub fn get(&self, id: u16) -> Option<TypedObject<'a>> {
        self.by_id.get(&id).copied()
    }

    /// Resolves a [`TypedClass`] (inline instance or reference) to a [`TypedObject`].
    #[must_use]
    pub fn resolve(&self, class: &'a TypedClass) -> Option<TypedObject<'a>> {
        match class {
            TypedClass::Instance {
                object,
                id,
                properties,
            } => Some(TypedObject {
                xfs: self.xfs,
                object: *object,
                id: *id,
                properties: properties.as_slice(),
            }),
            TypedClass::Reference { id, .. } => self.by_id.get(id).copied(),
            TypedClass::Null { .. } => None,
        }
    }
}

/// A resolved [`TypedClass::Instance`] paired with its owning [`TypedXfs`] graph.
#[derive(Debug, Clone, Copy)]
pub struct TypedObject<'a> {
    xfs: &'a TypedXfs,
    object: u16,
    id: u16,
    properties: &'a [TypedValues],
}

impl<'a> TypedObject<'a> {
    /// The owning [`TypedXfs`] graph.
    #[must_use]
    pub const fn xfs(&self) -> &'a TypedXfs {
        self.xfs
    }

    /// The type index into `xfs.objects`.
    #[must_use]
    pub const fn object(&self) -> u16 {
        self.object
    }

    /// The instance's XFS object id.
    #[must_use]
    pub const fn id(&self) -> u16 {
        self.id
    }

    /// The instance's property values in database record order.
    #[must_use]
    pub const fn properties(&self) -> &'a [TypedValues] {
        self.properties
    }

    /// The DTI id of this object's type, if valid in `xfs.objects`.
    #[must_use]
    pub fn dti(&self) -> Option<u32> {
        self.xfs
            .objects
            .get(usize::from(self.object))
            .map(|ty| ty.dti)
    }

    /// The property records of this object's type.
    #[must_use]
    pub fn records(&self) -> Option<&'a [Property]> {
        self.xfs.records(self.object)
    }

    /// Looks up a named property's values on this object.
    #[must_use]
    pub fn property(&self, name: &str) -> Option<&'a TypedValues> {
        let records = self.records()?;
        records
            .iter()
            .zip(self.properties)
            .find(|(record, _)| record.name.as_bytes() == name.as_bytes())
            .map(|(_, values)| values)
    }

    /// Looks up a named class/class-ref property slice on this object.
    #[must_use]
    pub fn classes(&self, name: &str) -> Option<&'a [TypedClass]> {
        match self.property(name)? {
            TypedValues::Classes(list) => Some(list.as_slice()),
            _ => None,
        }
    }

    /// Reads the first string value of property `name`, decoded lossily as UTF-8.
    #[must_use]
    pub fn string(&self, name: &str) -> Option<String> {
        let TypedValues::Strings(texts) = self.property(name)? else {
            return None;
        };
        texts
            .first()
            .map(|text| String::from_utf8_lossy(text.as_bytes()).into_owned())
    }

    /// Reads the first non-empty string value among `candidates`.
    #[must_use]
    pub fn first_nonempty_string(&self, candidates: &[&str]) -> Option<String> {
        for name in candidates {
            if let Some(value) = self.string(name)
                && !value.is_empty()
            {
                return Some(value);
            }
        }
        None
    }

    /// Reads the first `i32` from property `name` (accepting signed or unsigned scalars).
    #[must_use]
    pub fn i32(&self, name: &str) -> Option<i32> {
        match self.property(name)? {
            TypedValues::Signed(values) => values.first().and_then(|&v| i32::try_from(v).ok()),
            TypedValues::Unsigned(values) => values.first().and_then(|&v| i32::try_from(v).ok()),
            _ => None,
        }
    }

    /// Reads the first non-negative `u32` from property `name` (accepting unsigned or signed
    /// scalars).
    #[must_use]
    pub fn u32(&self, name: &str) -> Option<u32> {
        match self.property(name)? {
            TypedValues::Unsigned(values) => values.first().and_then(|&v| u32::try_from(v).ok()),
            TypedValues::Signed(values) => values.first().and_then(|&v| u32::try_from(v).ok()),
            _ => None,
        }
    }

    /// Reads the first non-negative `u32` from any property in `candidates`.
    #[must_use]
    pub fn first_u32(&self, candidates: &[&str]) -> Option<u32> {
        candidates.iter().find_map(|name| self.u32(name))
    }
}

fn index_instances<'a>(
    xfs: &'a TypedXfs,
    class: &'a TypedClass,
    by_id: &mut BTreeMap<u16, TypedObject<'a>>,
) {
    if let TypedClass::Instance {
        object,
        id,
        properties,
    } = class
    {
        by_id.entry(*id).or_insert(TypedObject {
            xfs,
            object: *object,
            id: *id,
            properties: properties.as_slice(),
        });
        for values in properties {
            if let TypedValues::Classes(children) = values {
                for child in children {
                    index_instances(xfs, child, by_id);
                }
            }
        }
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
