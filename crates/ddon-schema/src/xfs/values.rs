//! The objects after the database: `MtSerializer::readClass` and the property readers
//! (`readStaticProperty`, `readDynamicProperty`, `skipProperty`; `recompilation/src/MT/
//! MtSerializer.cpp`), as the harness walks them (`xfs/values.rs`, 031 plan-LADDER-XFS-1).
//!
//! An object starts with a `CLASSDATA` word (`inst` bit 0, `type` bits 1-15, `id` bits
//! 16-31). An instance then holds its size, pointer-wide (the PS4 reads it with `readUPtr`,
//! the PC holds a u32), which spans the size field and the values (measured on the harness's
//! 4,681 standalone PC files, 390,043 records), and one entry per property record of its type:
//! a `u32` count and that many values, read by the property's type.

use super::{Bytes, ObjectType, POINTER_TYPES};
use crate::stream::{Reader, Writer};
use crate::{Error, Layout, Text};
use serde::{Deserialize, Serialize};

/// `CLASSDATA::type` of a null object (`OBJECTDATA_NULL`).
const NULL: u16 = 0x7fff;
/// The nesting the reader refuses: the files hold fewer than 200 levels (the harness's
/// measure), and a bound keeps a malformed file from exhausting the stack.
const DEPTH: usize = 256;

/// An object in the value stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    /// A null pointer: `type` is `OBJECTDATA_NULL`; the word's other bits as written.
    Null { inst: bool, id: u16 },
    /// An object read before: `inst` is 0.
    Reference { object: u16, id: u16 },
    /// An object's contents: `object` indexes the database's types, and each entry of
    /// `properties` holds the values of that type's property record at the same place.
    Instance {
        object: u16,
        id: u16,
        properties: Vec<Values>,
    },
}

/// One property's values, by its type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Values {
    /// TYPE_CLASS and TYPE_CLASSREF: objects.
    Classes(Vec<Class>),
    /// TYPE_STRING and TYPE_CSTRING: strings to a NUL.
    Strings(Vec<Text>),
    /// TYPE_PROPERTY and TYPE_PROPERTYLIST: references to another object's property.
    Properties(Vec<PropertyRef>),
    /// TYPE_CUSTOM: each value's parameter strings, a byte's count of them.
    Custom(Vec<Vec<Text>>),
    /// Every other type: `count` values of the record's `bytes` each, as written.
    Raw { count: u32, bytes: Vec<u8> },
}

/// A TYPE_PROPERTY value: a `CLASSDATA` word and, unless its object is null, the property's
/// type and name (`readStaticProperty`: `readU8`, `readString`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropertyRef {
    pub classdata: u32,
    pub target: Option<PropertyTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropertyTarget {
    pub kind: u8,
    pub name: Text,
}

/// The `type` field of a `CLASSDATA` word.
fn object_of(classdata: u32) -> u16 {
    let [low, high, ..] = (classdata >> 1).to_le_bytes();
    u16::from_le_bytes([low, high]) & NULL
}

struct Walk<'r, 'a> {
    reader: &'r mut Reader<'a>,
    objects: &'r [ObjectType],
    layout: Layout,
}

pub(super) fn read_root(
    reader: &mut Reader<'_>,
    objects: &[ObjectType],
    layout: Layout,
) -> Result<Class, Error> {
    Walk {
        reader,
        objects,
        layout,
    }
    .class(0)
}

impl Walk<'_, '_> {
    fn class(&mut self, depth: usize) -> Result<Class, Error> {
        if depth == DEPTH {
            return Err(Error::Invalid {
                what: "an object",
                why: "objects nest 256 levels deep, past the reader's bound",
            });
        }
        let at = self.reader.at();
        let classdata = self.reader.u32("an object's CLASSDATA")?;
        let object = object_of(classdata);
        let [_, _, id_low, id_high] = classdata.to_le_bytes();
        let id = u16::from_le_bytes([id_low, id_high]);
        let inst = classdata & 1 != 0;
        if object == NULL {
            return Ok(Class::Null { inst, id });
        }
        let properties = &self
            .objects
            .get(usize::from(object))
            .ok_or(Error::Invalid {
                what: "an object",
                why: "its type is not in the database",
            })?
            .properties;
        if !inst {
            return Ok(Class::Reference { object, id });
        }
        let start = self.reader.at();
        let width = self.layout.pointer_width();
        let size = self.reader.u32_in(width, "an object's size")?;
        let values = properties
            .iter()
            .map(|property| self.values(property.kind, property.bytes, depth))
            .collect::<Result<Vec<_>, _>>()?;
        let span = self.reader.at() - start;
        if usize::try_from(size).ok() != Some(span) {
            return Err(Error::Unexpected {
                what: "an object's size",
                at,
                found: size.into(),
                expected: crate::wide(span),
            });
        }
        Ok(Class::Instance {
            object,
            id,
            properties: values,
        })
    }

    fn values(&mut self, kind: u8, bytes: Bytes, depth: usize) -> Result<Values, Error> {
        let count = self.reader.u32("a property's count")?;
        let each = 0..count;
        Ok(match kind {
            1 | 2 => Values::Classes(
                each.map(|_| self.class(depth + 1))
                    .collect::<Result<_, _>>()?,
            ),
            14 | 32 => Values::Strings(each.map(|_| self.text()).collect::<Result<_, _>>()?),
            23 | 30 => Values::Properties(each.map(|_| self.property()).collect::<Result<_, _>>()?),
            128 => Values::Custom(each.map(|_| self.custom()).collect::<Result<_, _>>()?),
            _ => {
                let Bytes::Fixed(width) = bytes else {
                    return Err(Error::Invalid {
                        what: "a property",
                        why: "a pointer-sized type has no raw values",
                    });
                };
                let length = usize::try_from(count)
                    .ok()
                    .and_then(|count| count.checked_mul(usize::from(width)))
                    .ok_or(Error::Overflow {
                        what: "a property's values",
                    })?;
                let bytes = self.reader.take(length, "a property's values")?.to_vec();
                Values::Raw { count, bytes }
            }
        })
    }

    fn text(&mut self) -> Result<Text, Error> {
        self.reader.cstring("a string value").map(Text::from)
    }

    fn property(&mut self) -> Result<PropertyRef, Error> {
        let classdata = self.reader.u32("a property value's CLASSDATA")?;
        let target = if object_of(classdata) == NULL {
            None
        } else {
            let kind = self.reader.u8("a property value's type")?;
            Some(PropertyTarget {
                kind,
                name: self.text()?,
            })
        };
        Ok(PropertyRef { classdata, target })
    }

    fn custom(&mut self) -> Result<Vec<Text>, Error> {
        let count = self.reader.u8("a custom value's parameter count")?;
        (0..count).map(|_| self.text()).collect()
    }
}

pub(super) fn write_root(
    writer: &mut Writer,
    root: &Class,
    objects: &[ObjectType],
    layout: Layout,
) -> Result<(), Error> {
    write_class(writer, root, objects, layout)
}

fn classdata(inst: bool, object: u16, id: u16) -> Result<u32, Error> {
    if object > NULL {
        return Err(Error::Overflow {
            what: "an object's type",
        });
    }
    Ok(u32::from(inst) | u32::from(object) << 1 | u32::from(id) << 16)
}

fn write_class(
    writer: &mut Writer,
    class: &Class,
    objects: &[ObjectType],
    layout: Layout,
) -> Result<(), Error> {
    let (object, id, properties) = match class {
        Class::Null { inst, id } => {
            writer.u32(classdata(*inst, NULL, *id)?);
            return Ok(());
        }
        Class::Reference { object, id } => (*object, *id, None),
        Class::Instance {
            object,
            id,
            properties,
        } => (*object, *id, Some(properties)),
    };
    let records = objects
        .get(usize::from(object))
        .filter(|_| object != NULL)
        .map(|object| &object.properties)
        .ok_or(Error::Invalid {
            what: "an object",
            why: "its type is not in the database",
        })?;
    writer.u32(classdata(properties.is_some(), object, id)?);
    let Some(values) = properties else {
        return Ok(());
    };
    if values.len() != records.len() {
        return Err(Error::Invalid {
            what: "an object",
            why: "its values are not one per property record of its type",
        });
    }
    let start = writer.bytes.len();
    let width = layout.pointer_width();
    writer.zeros(width);
    for (values, record) in values.iter().zip(records) {
        write_values(writer, values, record.kind, record.bytes, objects, layout)?;
    }
    let size = Writer::len32(writer.bytes.len() - start, "an object's size")?;
    writer.bytes[start..start + 4].copy_from_slice(&size.to_le_bytes());
    Ok(())
}

fn write_values(
    writer: &mut Writer,
    values: &Values,
    kind: u8,
    bytes: Bytes,
    objects: &[ObjectType],
    layout: Layout,
) -> Result<(), Error> {
    let mismatch = Error::Invalid {
        what: "a property's values",
        why: "they are not of the property record's type",
    };
    match (values, kind) {
        (Values::Classes(classes), 1 | 2) => {
            writer.u32(Writer::len32(classes.len(), "a count")?);
            classes
                .iter()
                .try_for_each(|class| write_class(writer, class, objects, layout))
        }
        (Values::Strings(texts), 14 | 32) => {
            writer.u32(Writer::len32(texts.len(), "a count")?);
            texts
                .iter()
                .try_for_each(|text| writer.cstring(text.as_bytes(), "a string value"))
        }
        (Values::Properties(references), 23 | 30) => {
            writer.u32(Writer::len32(references.len(), "a count")?);
            references
                .iter()
                .try_for_each(|reference| write_property(writer, reference))
        }
        (Values::Custom(customs), 128) => {
            writer.u32(Writer::len32(customs.len(), "a count")?);
            customs.iter().try_for_each(|parameters| {
                let count = u8::try_from(parameters.len()).map_err(|_| Error::Overflow {
                    what: "a custom value's parameter count",
                })?;
                writer.u8(count);
                parameters
                    .iter()
                    .try_for_each(|text| writer.cstring(text.as_bytes(), "a parameter"))
            })
        }
        (Values::Raw { count, bytes: raw }, kind)
            if !POINTER_TYPES.contains(&kind) && !matches!(kind, 23 | 30 | 32) =>
        {
            let Bytes::Fixed(width) = bytes else {
                return Err(mismatch);
            };
            let length = usize::try_from(*count)
                .ok()
                .and_then(|count| count.checked_mul(usize::from(width)));
            if length != Some(raw.len()) {
                return Err(Error::Invalid {
                    what: "a property's values",
                    why: "their bytes are not count times the record's bytes",
                });
            }
            writer.u32(*count);
            writer.bytes.extend_from_slice(raw);
            Ok(())
        }
        _ => Err(mismatch),
    }
}

fn write_property(writer: &mut Writer, reference: &PropertyRef) -> Result<(), Error> {
    writer.u32(reference.classdata);
    match (&reference.target, object_of(reference.classdata) == NULL) {
        (None, true) => Ok(()),
        (Some(target), false) => {
            writer.u8(target.kind);
            writer.cstring(target.name.as_bytes(), "a property value's name")
        }
        _ => Err(Error::Invalid {
            what: "a property value",
            why: "it names a property exactly when its object is not null",
        }),
    }
}
