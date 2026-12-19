//! The objects after the database: `MtSerializer::readClass` and the property readers
//! (`readStaticProperty`, `readDynamicProperty`, `skipProperty`), an interpreter of the
//! database the file has just declared.
//!
//! An object starts with a `CLASSDATA` word (`inst` bit 0, `type` bits 1-15, `id` bits
//! 16-31). An instance then holds its size, pointer-wide (the PS4 reads it with `readUPtr`,
//! the PC holds a u32), which spans the size field and the values, and one entry per property
//! record of its type: a `u32` count and that many values, read by the property's type.

use super::{Bytes, ObjectType, POINTER_TYPES};
use crate::core::model;
use crate::core::{ReadContext, Word, position, refused, stream_end};
use crate::{Error, Text};
use binrw::{BinRead, BinResult, BinWrite, Endian};
use std::io::{Read, Seek, SeekFrom, Write};

/// `CLASSDATA::type` of a null object (`OBJECTDATA_NULL`).
const NULL: u16 = 0x7fff;
/// The nesting the reader refuses: a bound that keeps a malformed file from exhausting the
/// stack, past the deepest nesting the client's files hold.
const DEPTH: usize = 256;

/// An object in the value stream.
#[model]
#[derive(Debug, Clone, PartialEq)]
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
#[model]
#[derive(Debug, Clone, PartialEq)]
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
#[model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyRef {
    pub classdata: u32,
    pub target: Option<PropertyTarget>,
}

#[model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyTarget {
    pub kind: u8,
    pub name: Text,
}

/// What an object's read and write take: the layout, and the database's object types its
/// `CLASSDATA` words index.
#[derive(Clone, Copy, Debug)]
pub struct Root<'a> {
    pub ctx: ReadContext,
    pub objects: &'a [ObjectType],
}

impl<'a> Root<'a> {
    pub const fn new(ctx: ReadContext, objects: &'a [ObjectType]) -> Self {
        Self { ctx, objects }
    }
}

/// The `type` field of a `CLASSDATA` word.
fn object_of(classdata: u32) -> u16 {
    let [low, high, ..] = (classdata >> 1).to_le_bytes();
    u16::from_le_bytes([low, high]) & NULL
}

/// `pos` as a byte offset in an [`Error`].
fn at(pos: u64) -> usize {
    usize::try_from(pos).unwrap_or(usize::MAX)
}

/// The root object and every object it holds.
impl BinRead for Class {
    type Args<'a> = Root<'a>;

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        root: Root<'_>,
    ) -> BinResult<Self> {
        let end = stream_end(reader)?;
        Walk {
            reader,
            endian,
            root,
            end,
        }
        .class(0)
    }
}

struct Walk<'r, 'a, R> {
    reader: &'r mut R,
    endian: Endian,
    root: Root<'a>,
    /// The stream's end: a count is checked against it before its values are read.
    end: u64,
}

impl<R: Read + Seek> Walk<'_, '_, R> {
    fn u8(&mut self) -> BinResult<u8> {
        u8::read_options(self.reader, self.endian, ())
    }

    fn u32(&mut self) -> BinResult<u32> {
        u32::read_options(self.reader, self.endian, ())
    }

    fn class(&mut self, depth: usize) -> BinResult<Class> {
        let at = position(self.reader)?;
        if depth == DEPTH {
            return Err(refused(
                at,
                Error::Invalid {
                    what: "an object",
                    why: "objects nest 256 levels deep, past the reader's bound",
                },
            ));
        }
        let classdata = self.u32()?;
        let object = object_of(classdata);
        let [_, _, id_low, id_high] = classdata.to_le_bytes();
        let id = u16::from_le_bytes([id_low, id_high]);
        let inst = classdata & 1 != 0;
        if object == NULL {
            return Ok(Class::Null { inst, id });
        }
        let objects = self.root.objects;
        let properties = &objects
            .get(usize::from(object))
            .ok_or_else(|| {
                refused(
                    at,
                    Error::Invalid {
                        what: "an object",
                        why: "its type is not in the database",
                    },
                )
            })?
            .properties;
        if !inst {
            return Ok(Class::Reference { object, id });
        }
        let start = position(self.reader)?;
        let Word(size) = Word::read_options(self.reader, self.endian, self.root.ctx)?;
        let values = properties
            .iter()
            .map(|property| self.values(property.kind, property.bytes, depth))
            .collect::<BinResult<Vec<_>>>()?;
        let span = position(self.reader)? - start;
        if size != span {
            return Err(refused(
                at,
                Error::Unexpected {
                    what: "an object's size",
                    at: self::at(at),
                    found: size,
                    expected: span,
                },
            ));
        }
        Ok(Class::Instance {
            object,
            id,
            properties: values,
        })
    }

    fn values(&mut self, kind: u8, bytes: Bytes, depth: usize) -> BinResult<Values> {
        let count = self.u32()?;
        let each = 0..count;
        Ok(match kind {
            1 | 2 => Values::Classes(
                each.map(|_| self.class(depth + 1))
                    .collect::<BinResult<_>>()?,
            ),
            14 | 32 => Values::Strings(
                each.map(|_| self.text("a string value"))
                    .collect::<BinResult<_>>()?,
            ),
            23 | 30 => Values::Properties(each.map(|_| self.property()).collect::<BinResult<_>>()?),
            128 => Values::Custom(each.map(|_| self.custom()).collect::<BinResult<_>>()?),
            _ => Values::Raw {
                count,
                bytes: self.raw(count, bytes)?,
            },
        })
    }

    /// `count` values of `bytes` each, checked against the stream's end before they are read.
    fn raw(&mut self, count: u32, bytes: Bytes) -> BinResult<Vec<u8>> {
        let pos = position(self.reader)?;
        let Bytes::Fixed(width) = bytes else {
            return Err(refused(
                pos,
                Error::Invalid {
                    what: "a property",
                    why: "a pointer-sized type has no raw values",
                },
            ));
        };
        let length = u64::from(count).saturating_mul(width.into());
        if pos.saturating_add(length) > self.end {
            return Err(refused(
                pos,
                Error::Truncated {
                    what: "a property's values",
                    at: at(pos),
                },
            ));
        }
        let mut values = vec![0; usize::try_from(length).unwrap_or(usize::MAX)];
        self.reader
            .read_exact(&mut values)
            .map_err(binrw::Error::Io)?;
        Ok(values)
    }

    /// `MtDataReader::readString`'s bytes: up to the NUL, which the reader passes.
    fn text(&mut self, what: &'static str) -> BinResult<Text> {
        let start = position(self.reader)?;
        let mut bytes = Vec::new();
        let mut buf = [0u8; 256];
        loop {
            let read = self.reader.read(&mut buf).map_err(binrw::Error::Io)?;
            if read == 0 {
                return Err(refused(
                    start,
                    Error::Truncated {
                        what,
                        at: at(start),
                    },
                ));
            }
            if let Some(nul) = buf[..read].iter().position(|&byte| byte == 0) {
                let rewind = read - (nul + 1);
                if rewind != 0 {
                    let back = i64::try_from(rewind).unwrap_or(i64::MAX);
                    self.reader
                        .seek(SeekFrom::Current(-back))
                        .map_err(binrw::Error::Io)?;
                }
                return Ok(if bytes.is_empty() {
                    Text::from(&buf[..nul])
                } else {
                    bytes.extend_from_slice(&buf[..nul]);
                    Text::from(bytes.as_slice())
                });
            }
            bytes.extend_from_slice(&buf[..read]);
        }
    }

    fn property(&mut self) -> BinResult<PropertyRef> {
        let classdata = self.u32()?;
        let target = if object_of(classdata) == NULL {
            None
        } else {
            let kind = self.u8()?;
            Some(PropertyTarget {
                kind,
                name: self.text("a property value's name")?,
            })
        };
        Ok(PropertyRef { classdata, target })
    }

    fn custom(&mut self) -> BinResult<Vec<Text>> {
        let count = self.u8()?;
        (0..count).map(|_| self.text("a parameter")).collect()
    }
}

/// The root object and every object it holds, each instance's size computed.
impl BinWrite for Class {
    type Args<'a> = Root<'a>;

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        root: Root<'_>,
    ) -> BinResult<()> {
        Emit {
            writer,
            endian,
            root,
        }
        .class(self)
    }
}

struct Emit<'w, 'a, W> {
    writer: &'w mut W,
    endian: Endian,
    root: Root<'a>,
}

fn classdata(inst: bool, object: u16, id: u16) -> Result<u32, Error> {
    if object > NULL {
        return Err(Error::Overflow {
            what: "an object's type",
        });
    }
    Ok(u32::from(inst) | u32::from(object) << 1 | u32::from(id) << 16)
}

impl<W: Write + Seek> Emit<'_, '_, W> {
    /// `error` at the writer's position.
    fn refused(&mut self, error: Error) -> binrw::Error {
        match position(self.writer) {
            Ok(pos) => refused(pos, error),
            Err(io) => io,
        }
    }

    fn u8(&mut self, value: u8) -> BinResult<()> {
        value.write_options(self.writer, self.endian, ())
    }

    fn u32(&mut self, value: u32) -> BinResult<()> {
        value.write_options(self.writer, self.endian, ())
    }

    /// A count as the u32 the format stores.
    fn count(&mut self, len: usize) -> BinResult<()> {
        let count =
            u32::try_from(len).map_err(|_| self.refused(Error::Overflow { what: "a count" }))?;
        self.u32(count)
    }

    /// A NUL-terminated string; a NUL inside would end it early on the way back.
    fn text(&mut self, text: &Text, what: &'static str) -> BinResult<()> {
        if text.as_bytes().contains(&0) {
            return Err(self.refused(Error::Invalid {
                what,
                why: "a string holds a NUL",
            }));
        }
        self.writer
            .write_all(text.as_bytes())
            .and_then(|()| self.writer.write_all(&[0]))
            .map_err(binrw::Error::Io)
    }

    fn class(&mut self, class: &Class) -> BinResult<()> {
        let (object, id, properties) = match class {
            Class::Null { inst, id } => {
                let word = classdata(*inst, NULL, *id).map_err(|error| self.refused(error))?;
                return self.u32(word);
            }
            Class::Reference { object, id } => (*object, *id, None),
            Class::Instance {
                object,
                id,
                properties,
            } => (*object, *id, Some(properties)),
        };
        let objects = self.root.objects;
        let Some(records) = objects
            .get(usize::from(object))
            .filter(|_| object != NULL)
            .map(|object| &object.properties)
        else {
            return Err(self.refused(Error::Invalid {
                what: "an object",
                why: "its type is not in the database",
            }));
        };
        let word =
            classdata(properties.is_some(), object, id).map_err(|error| self.refused(error))?;
        self.u32(word)?;
        let Some(values) = properties else {
            return Ok(());
        };
        if values.len() != records.len() {
            return Err(self.refused(Error::Invalid {
                what: "an object",
                why: "its values are not one per property record of its type",
            }));
        }
        let start = position(self.writer)?;
        Word(0).write_options(self.writer, self.endian, self.root.ctx)?;
        for (values, record) in values.iter().zip(records) {
            self.values(values, record.kind, record.bytes)?;
        }
        let end = position(self.writer)?;
        let seek = |writer: &mut W, to: u64| {
            writer
                .seek(SeekFrom::Start(to))
                .map(|_| ())
                .map_err(binrw::Error::Io)
        };
        let size = u32::try_from(end - start).map_err(|_| {
            self.refused(Error::Overflow {
                what: "an object's size",
            })
        })?;
        seek(self.writer, start)?;
        Word(size.into()).write_options(self.writer, self.endian, self.root.ctx)?;
        seek(self.writer, end)
    }

    fn values(&mut self, values: &Values, kind: u8, bytes: Bytes) -> BinResult<()> {
        let mismatch = Error::Invalid {
            what: "a property's values",
            why: "they are not of the property record's type",
        };
        match (values, kind) {
            (Values::Classes(classes), 1 | 2) => {
                self.count(classes.len())?;
                classes.iter().try_for_each(|class| self.class(class))
            }
            (Values::Strings(texts), 14 | 32) => {
                self.count(texts.len())?;
                texts
                    .iter()
                    .try_for_each(|text| self.text(text, "a string value"))
            }
            (Values::Properties(references), 23 | 30) => {
                self.count(references.len())?;
                references
                    .iter()
                    .try_for_each(|reference| self.property(reference))
            }
            (Values::Custom(customs), 128) => {
                self.count(customs.len())?;
                customs.iter().try_for_each(|parameters| {
                    let count = u8::try_from(parameters.len()).map_err(|_| {
                        self.refused(Error::Overflow {
                            what: "a custom value's parameter count",
                        })
                    })?;
                    self.u8(count)?;
                    parameters
                        .iter()
                        .try_for_each(|text| self.text(text, "a parameter"))
                })
            }
            (Values::Raw { count, bytes: raw }, kind)
                if !POINTER_TYPES.contains(&kind) && !matches!(kind, 23 | 30 | 32) =>
            {
                let Bytes::Fixed(width) = bytes else {
                    return Err(self.refused(mismatch));
                };
                let length = usize::try_from(*count)
                    .ok()
                    .and_then(|count| count.checked_mul(usize::from(width)));
                if length != Some(raw.len()) {
                    return Err(self.refused(Error::Invalid {
                        what: "a property's values",
                        why: "their bytes are not count times the record's bytes",
                    }));
                }
                self.u32(*count)?;
                self.writer.write_all(raw).map_err(binrw::Error::Io)
            }
            _ => Err(self.refused(mismatch)),
        }
    }

    fn property(&mut self, reference: &PropertyRef) -> BinResult<()> {
        self.u32(reference.classdata)?;
        match (&reference.target, object_of(reference.classdata) == NULL) {
            (None, true) => Ok(()),
            (Some(target), false) => {
                self.u8(target.kind)?;
                self.text(&target.name, "a property value's name")
            }
            _ => Err(self.refused(Error::Invalid {
                what: "a property value",
                why: "it names a property exactly when its object is not null",
            })),
        }
    }
}
