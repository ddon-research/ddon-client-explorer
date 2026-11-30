//! XFS: `MtSerializer`'s binary object graph, in both client layouts.
//!
//! A file is a header, a database of the object types it holds (each type's DTI id and its
//! property records, their names in a string pool), and the objects, the root first
//! (`MtSerializer::serializeBinary` and `deserializeBinary`, `recompilation/src/MT/
//! MtSerializer.cpp`; the structs are DWARF's, `MtSerializer.h`; the client docs'
//! `reference/formats/xfs.md`). The reconstructor's harness walks the same layouts to move PC
//! files to the PS4 (`crates/reconstructor-harness/src/xfs.rs`, 031 plan-HOST-SERDE-XFS); its
//! measured facts are cited where they are used.
//!
//! The model keeps what the file says and computes the rest in the writer's layout pass: the
//! object table's offsets, each name's place in the pool, `database_size`, and each object's
//! size in the value stream. The pool is the names in the order of their first use, each once,
//! padded to four bytes (`serializeBinary` pads `mStringPoolPt` to four; the order holds in
//! all 4,681 PC files of the 21 standalone classes, measured 2026-11-30).

#[cfg(test)]
mod tests;
mod values;

pub use values::{Class, PropertyRef, PropertyTarget, Values};

use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, Text, expect};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// `HEADER::magic`, `XFS\0`.
pub const MAGIC: u32 = 0x0053_4658;
/// `MtSerializer::MAJOR_VERSION`: `deserializeBinary` refuses another.
pub const MAJOR_VERSION: u16 = 15;
/// The 15-bit counts and sizes of `OBJECTDATA::prop_num` and `PROPERTYDATA::bytes`.
const BITS15: u32 = 0x7fff;
/// `MtProperty::TYPE`'s pointer-sized types (DWARF enumerators): TYPE_CLASS, TYPE_CLASSREF,
/// TYPE_STRING and TYPE_CUSTOM, whose `bytes` is the layout's pointer width (4 in every PC
/// file, the harness's 64,972 such properties; 8 on the PS4, `MtProperty::getBytes`).
const POINTER_TYPES: [u8; 4] = [1, 2, 14, 128];

/// A file: its header's own fields, its object types and its root object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Xfs {
    /// `HEADER::minor_version`: the class's data version.
    pub minor_version: u16,
    /// `HEADER::max_object_id`: the object slots the reader allocates.
    pub max_object_id: u32,
    /// `HEADER::reserved`.
    pub reserved: u32,
    /// The database's object types, in their table's order (`CLASSDATA::type` indexes them).
    pub objects: Vec<ObjectType>,
    /// The root object, read by `readClass`.
    pub root: Class,
}

/// `MtSerializer::OBJECTDATA`: a class and the properties the file holds for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectType {
    /// `id`: the class's DTI id.
    pub dti: u32,
    /// `init`, bit 15 of `param32`.
    pub init: bool,
    /// `reserved`, bits 16-31 of `param32`.
    pub reserved: u16,
    /// `prop[]`, `prop_num` of them.
    pub properties: Vec<Property>,
}

/// `MtSerializer::PROPERTYDATA`: one property of an object type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Property {
    /// `name`, from the string pool.
    pub name: Text,
    /// `type`, bits 0-7 of `param32`: `MtProperty::TYPE`.
    pub kind: u8,
    /// `attr`, bits 8-15.
    pub attr: u8,
    /// `bytes`, bits 16-30: a value's size.
    pub bytes: Bytes,
    /// `disable`, bit 31.
    pub disable: bool,
    /// The words after `param32` as the file holds them: `offset` and `count`, and the low
    /// words of `setter` and `setcount` (the harness's PC layout; zero in what the PS4 writes).
    pub offset: u32,
    pub count: u32,
    pub setter: u32,
    pub setcount: u32,
}

/// A property's `bytes`: a pointer-sized type's is the layout's pointer width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bytes {
    Pointer,
    Fixed(u16),
}

/// One layout's database records (the harness's `PC` and `PS4`, `xfs.rs`).
struct Records {
    /// The object table's entries and the slot of `OBJECTDATA::id` and `PROPERTYDATA::name`.
    slot: usize,
    /// `OBJECTDATA`'s size before `prop[]`.
    object: usize,
    /// `sizeof(PROPERTYDATA)`.
    property: usize,
    /// The offsets of `offset`, `count`, `setter` and `setcount` in `PROPERTYDATA`.
    words: [usize; 4],
}

const fn records(layout: Layout) -> Records {
    match layout {
        // u32 slots; OBJECTDATA id +0, param32 +4; PROPERTYDATA name +0, param32 +4, then
        // offset, count, setter, setcount (measured on every PC file, the harness's report).
        Layout::Pc => Records {
            slot: 4,
            object: 0x8,
            property: 0x18,
            words: [0x8, 0xc, 0x10, 0x14],
        },
        // DWARF: OBJECTDATA id +0 (8-byte slot), param32 +8, padding1 +0xc, prop[] +0x10;
        // PROPERTYDATA name +0, param32 +8, padding1 +0xc, offset and count +0x10, +0x14,
        // setter's low words +0x30, +0x34, size 0x50.
        Layout::Ps4 => Records {
            slot: 8,
            object: 0x10,
            property: 0x50,
            words: [0x10, 0x14, 0x30, 0x34],
        },
    }
}

impl Property {
    fn param32(&self, layout: Layout) -> Result<u32, Error> {
        let bytes = match self.bytes {
            Bytes::Pointer if POINTER_TYPES.contains(&self.kind) => layout.pointer_width(),
            Bytes::Fixed(bytes) if !POINTER_TYPES.contains(&self.kind) => usize::from(bytes),
            _ => {
                return Err(Error::Invalid {
                    what: "a property's bytes",
                    why: "a pointer-sized type's is `pointer`, another's `fixed`",
                });
            }
        };
        let bytes = u32::try_from(bytes)
            .ok()
            .filter(|bytes| *bytes <= BITS15)
            .ok_or(Error::Overflow {
                what: "a property's bytes",
            })?;
        Ok(u32::from(self.kind)
            | u32::from(self.attr) << 8
            | bytes << 16
            | u32::from(self.disable) << 31)
    }

    fn of(
        name: Text,
        param32: u32,
        words: [u32; 4],
        layout: Layout,
        at: usize,
    ) -> Result<Self, Error> {
        let [kind, attr, ..] = param32.to_le_bytes();
        let bytes = (param32 >> 16) & BITS15;
        let bytes = if POINTER_TYPES.contains(&kind) {
            let width = crate::wide(layout.pointer_width());
            if u64::from(bytes) != width {
                return Err(Error::Unexpected {
                    what: "a pointer-sized property's bytes",
                    at,
                    found: bytes.into(),
                    expected: width,
                });
            }
            Bytes::Pointer
        } else {
            // 15 bits fit a u16.
            Bytes::Fixed(u16::try_from(bytes).map_err(|_| Error::Overflow { what: "bytes" })?)
        };
        let [offset, count, setter, setcount] = words;
        Ok(Self {
            name,
            kind,
            attr,
            bytes,
            disable: param32 >> 31 != 0,
            offset,
            count,
            setter,
            setcount,
        })
    }
}

impl Xfs {
    /// Reads a file in `layout`.
    pub fn read(bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let xfs = Self::read_from(&mut reader, layout)?;
        reader.finish()?;
        Ok(xfs)
    }

    /// Writes the file in `layout`.
    pub fn write(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        let mut writer = Writer::default();
        self.write_to(&mut writer, layout)?;
        Ok(writer.bytes)
    }

    /// Reads one graph where `reader` stands and leaves it after the root, for a class that
    /// holds a graph inside its own stream (`MtSerializer::deserializeBinary` on its reader).
    pub(crate) fn read_from(reader: &mut Reader<'_>, layout: Layout) -> Result<Self, Error> {
        let xfs = Self::read_database(reader, layout)?;
        let root = values::read_root(reader, &xfs.objects, layout)?;
        Ok(Self { root, ..xfs })
    }

    /// Writes the graph after what `writer` holds (`MtSerializer::serializeBinary`).
    pub(crate) fn write_to(&self, writer: &mut Writer, layout: Layout) -> Result<(), Error> {
        self.write_database(writer, layout)?;
        values::write_root(writer, &self.root, &self.objects, layout)
    }

    /// The header and the database; the root is left `Null` for the value stream's reader.
    fn read_database(reader: &mut Reader<'_>, layout: Layout) -> Result<Self, Error> {
        let magic = reader.u32("the magic")?;
        expect("the magic", 0, magic.into(), MAGIC.into())?;
        let major = reader.u16("the major version")?;
        expect("the major version", 4, major.into(), MAJOR_VERSION.into())?;
        let minor_version = reader.u16("the minor version")?;
        let max_object_id = reader.u32("max_object_id")?;
        let reserved = reader.u32("reserved")?;
        let count = reader.u32("object_num")?;
        let size = reader.u32("database_size")?;
        let size = usize::try_from(size).map_err(|_| Error::Overflow {
            what: "database_size",
        })?;
        let start = reader.at();
        let database = reader.take(size, "the database")?;
        let objects = Database {
            bytes: database,
            layout,
        }
        .read(count)
        .map_err(|error| error.moved(start))?;
        Ok(Self {
            minor_version,
            max_object_id,
            reserved,
            objects,
            root: Class::Null { inst: false, id: 0 },
        })
    }

    fn write_database(&self, writer: &mut Writer, layout: Layout) -> Result<(), Error> {
        let records = records(layout);
        let mut pool = Pool::default();
        for property in self.objects.iter().flat_map(|object| &object.properties) {
            pool.add(&property.name)?;
        }
        let table = self.objects.len() * records.slot;
        let sizes = self
            .objects
            .iter()
            .map(|object| records.object + records.property * object.properties.len());
        let strings = table + sizes.clone().sum::<usize>();
        let size = strings + pool.bytes.len().next_multiple_of(4);
        writer.u32(MAGIC);
        writer.u16(MAJOR_VERSION);
        writer.u16(self.minor_version);
        writer.u32(self.max_object_id);
        writer.u32(self.reserved);
        writer.u32(Writer::len32(self.objects.len(), "object_num")?);
        writer.u32(Writer::len32(size, "database_size")?);
        let mut next = table;
        for size in sizes {
            writer.u32_in(Writer::len32(next, "an object offset")?, records.slot);
            next += size;
        }
        for object in &self.objects {
            write_object(writer, object, &records, layout, |name| {
                pool.at(name).map(|at| strings + at)
            })?;
        }
        writer.bytes.extend_from_slice(&pool.bytes);
        writer.zeros(pool.bytes.len().next_multiple_of(4) - pool.bytes.len());
        Ok(())
    }

    /// The field table of the header and the database's records in `layout`.
    pub fn field_table(layout: Layout) -> Vec<FieldRow> {
        let r = records(layout);
        let row = |record, name, kind, offset, width| FieldRow {
            record,
            name,
            kind,
            offset: Some(offset),
            width: Some(width),
            member_offset: None,
        };
        let mut rows = vec![
            row("HEADER", "magic", "u32", 0, 4),
            row("HEADER", "major_version", "u16", 4, 2),
            row("HEADER", "minor_version", "u16", 6, 2),
            row("HEADER", "max_object_id", "u32", 8, 4),
            row("HEADER", "reserved", "u32", 0xc, 4),
            row("HEADER", "object_num", "u32", 0x10, 4),
            row("HEADER", "database_size", "u32", 0x14, 4),
            row("OBJECTDATA", "id", "u32", 0, r.slot),
            row("OBJECTDATA", "param32", "u32", r.slot, 4),
            row("PROPERTYDATA", "name", "offset", 0, r.slot),
            row("PROPERTYDATA", "param32", "u32", r.slot, 4),
        ];
        let words = ["offset", "count", "setter", "setcount"];
        rows.extend(
            words
                .iter()
                .zip(r.words)
                .map(|(name, at)| row("PROPERTYDATA", name, "u32", at, 4)),
        );
        rows
    }
}

fn write_object(
    writer: &mut Writer,
    object: &ObjectType,
    records: &Records,
    layout: Layout,
    name_at: impl Fn(&Text) -> Option<usize>,
) -> Result<(), Error> {
    let count = u32::try_from(object.properties.len())
        .ok()
        .filter(|count| *count <= BITS15)
        .ok_or(Error::Overflow { what: "prop_num" })?;
    writer.u32_in(object.dti, records.slot);
    writer.u32(count | u32::from(object.init) << 15 | u32::from(object.reserved) << 16);
    writer.zeros(records.object - records.slot - 4);
    for property in &object.properties {
        let start = writer.bytes.len();
        let at = name_at(&property.name).ok_or(Error::Invalid {
            what: "a property's name",
            why: "it is not in the pool",
        })?;
        writer.u32_in(Writer::len32(at, "a name's offset")?, records.slot);
        writer.u32(property.param32(layout)?);
        let words = [
            property.offset,
            property.count,
            property.setter,
            property.setcount,
        ];
        for (word, at) in words.into_iter().zip(records.words) {
            writer.zeros(start + at - writer.bytes.len());
            writer.u32(word);
        }
        writer.zeros(start + records.property - writer.bytes.len());
    }
    Ok(())
}

/// The string pool the writer builds: each name once, in the order of first use.
#[derive(Default)]
struct Pool {
    bytes: Vec<u8>,
    starts: BTreeMap<Vec<u8>, usize>,
}

impl Pool {
    fn add(&mut self, name: &Text) -> Result<(), Error> {
        let bytes = name.as_bytes();
        if !self.starts.contains_key(bytes) {
            self.starts.insert(bytes.to_vec(), self.bytes.len());
            let mut writer = Writer {
                bytes: std::mem::take(&mut self.bytes),
            };
            writer.cstring(bytes, "a property's name")?;
            self.bytes = writer.bytes;
        }
        Ok(())
    }

    fn at(&self, name: &Text) -> Option<usize> {
        self.starts.get(name.as_bytes()).copied()
    }
}

/// The database's bytes, read in one layout.
struct Database<'a> {
    bytes: &'a [u8],
    layout: Layout,
}

impl Database<'_> {
    /// The `count` object types; the table's offsets must be the records' places, one after
    /// another, and the pool must be what the writer would build from the names.
    fn read(&self, count: u32) -> Result<Vec<ObjectType>, Error> {
        let records = records(self.layout);
        let mut reader = Reader::new(self.bytes);
        let count = usize::try_from(count).map_err(|_| Error::Overflow { what: "object_num" })?;
        let offsets = (0..count)
            .map(|_| reader.u32_in(records.slot, "an object offset"))
            .collect::<Result<Vec<u32>, _>>()?;
        let mut objects = Vec::new();
        let mut names = Vec::new();
        for (index, offset) in offsets.into_iter().enumerate() {
            let at = reader.at();
            expect(
                "an object offset",
                index * records.slot,
                offset.into(),
                crate::wide(at),
            )?;
            let (object, offsets) = self.object(&mut reader, &records)?;
            objects.push(object);
            names.extend(offsets);
        }
        let strings = reader.at();
        let properties = objects.iter_mut().flat_map(|object| &mut object.properties);
        for (property, at) in properties.zip(&names) {
            let name = self
                .bytes
                .get(*at..)
                .and_then(|rest| {
                    rest.iter()
                        .position(|byte| *byte == 0)
                        .map(|end| &rest[..end])
                })
                .filter(|_| *at >= strings)
                .ok_or(Error::Truncated {
                    what: "a property's name",
                    at: *at,
                })?;
            property.name = Text::from(name);
        }
        let mut pool = Pool::default();
        objects
            .iter()
            .flat_map(|object| &object.properties)
            .try_for_each(|property| pool.add(&property.name))?;
        let mut expected = pool.bytes.clone();
        expected.resize(expected.len().next_multiple_of(4), 0);
        if self.bytes[strings..] != expected[..] {
            return Err(Error::Invalid {
                what: "the string pool",
                why: "it is not the names in the order of first use, padded to four bytes",
            });
        }
        for (property, at) in objects
            .iter()
            .flat_map(|object| &object.properties)
            .zip(&names)
        {
            if pool.at(&property.name).map(|offset| offset + strings) != Some(*at) {
                return Err(Error::Invalid {
                    what: "a property's name",
                    why: "it does not point at its name's first place in the pool",
                });
            }
        }
        Ok(objects)
    }

    /// One `OBJECTDATA` and its properties, with each name's offset.
    fn object(
        &self,
        reader: &mut Reader<'_>,
        records: &Records,
    ) -> Result<(ObjectType, Vec<usize>), Error> {
        let dti = reader.u32_in(records.slot, "an object's id")?;
        let param32 = reader.u32("an object's param32")?;
        reader.zeros(records.object - records.slot - 4, "an object's padding")?;
        let mut properties = Vec::new();
        let mut names = Vec::new();
        for _ in 0..param32 & BITS15 {
            let start = reader.at();
            let name = reader.u32_in(records.slot, "a property's name")?;
            let param32 = reader.u32("a property's param32")?;
            let mut words = [0; 4];
            for (word, at) in words.iter_mut().zip(records.words) {
                reader.zeros(start + at - reader.at(), "a property's padding")?;
                *word = reader.u32("a property's word")?;
            }
            reader.zeros(
                start + records.property - reader.at(),
                "a property's padding",
            )?;
            let name_at = usize::try_from(name).map_err(|_| Error::Overflow { what: "a name" })?;
            names.push(name_at);
            properties.push(Property::of(
                Text::Bytes(Vec::new()),
                param32,
                words,
                self.layout,
                start,
            )?);
        }
        let [_, _, reserved @ ..] = param32.to_le_bytes();
        let object = ObjectType {
            dti,
            init: param32 & 0x8000 != 0,
            reserved: u16::from_le_bytes(reserved),
            properties,
        };
        Ok((object, names))
    }
}
