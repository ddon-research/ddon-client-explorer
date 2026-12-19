//! The database after the header: the object table (each object's offset from the database's
//! start, pointer-wide), each `OBJECTDATA` and its `PROPERTYDATA` records, and the string pool
//! of the properties' names (`MtSerializer.h`, `serializeBinary`).

use super::{Bytes, ObjectType, POINTER_TYPES, Property};
use crate::core::{
    Bits, FieldTable, Place, Placed, Ps4Zeros, ReadContext, Word, bit_field, count, pack_bits,
    position, refused, stream_end,
};
use crate::{Error, Layout, Text};
use binrw::{BinRead, BinResult, BinWrite, binrw};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;

/// `MtSerializer::OBJECTDATA` before `prop[]`.
#[derive(FieldTable)]
#[field_table(record = "OBJECTDATA")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ObjectData {
    #[brw(args_raw = ctx)]
    id: Word,
    #[field(bits = "prop_num:15, init:1, reserved:16")]
    param32: u32,
    #[brw(args_raw = ctx)]
    padding1: Ps4Zeros<4>,
}

/// `MtSerializer::PROPERTYDATA`: 0x18 bytes on the PC; 0x50 on the PS4, where `setter` and
/// `setcount` lie past words the file holds as zero.
#[derive(FieldTable)]
#[field_table(record = "PROPERTYDATA")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct PropertyData {
    #[brw(args_raw = ctx)]
    name: Word,
    #[field(bits = "type:8, attr:8, bytes:15, disable:1")]
    param32: u32,
    #[brw(args_raw = ctx)]
    padding1: Ps4Zeros<4>,
    offset: u32,
    count: u32,
    #[field(name = "padding before setter")]
    #[brw(args_raw = ctx)]
    before_setter: Ps4Zeros<0x18>,
    setter: u32,
    setcount: u32,
    #[field(name = "padding after setcount")]
    #[brw(args_raw = ctx)]
    after_setcount: Ps4Zeros<0x18>,
}

/// The string pool the writer builds: each name once, in the order of first use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Pool {
    bytes: Vec<u8>,
    starts: BTreeMap<Vec<u8>, usize>,
}

impl Pool {
    /// The pool of the properties' names.
    fn of<'a>(properties: impl Iterator<Item = &'a Property>) -> Result<Self, Error> {
        let mut pool = Self::default();
        for property in properties {
            let bytes = property.name.as_bytes();
            if bytes.contains(&0) {
                return Err(Error::Invalid {
                    what: "a property's name",
                    why: "a string holds a NUL",
                });
            }
            if !pool.starts.contains_key(bytes) {
                pool.starts.insert(bytes.to_vec(), pool.bytes.len());
                pool.bytes.extend_from_slice(bytes);
                pool.bytes.push(0);
            }
        }
        Ok(pool)
    }

    fn at(&self, name: &Text) -> Option<usize> {
        self.starts.get(name.as_bytes()).copied()
    }
}

/// The writer's layout pass over the database: its counts and every offset, from the model.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Plan {
    /// `HEADER::object_num`.
    pub(super) object_num: u32,
    /// `HEADER::database_size`.
    pub(super) database_size: u32,
    /// Each object's offset from the database's start.
    table: Vec<u64>,
    pool: Pool,
    /// The pool's offset from the database's start.
    strings: usize,
}

/// No bytes: the plan is the writer's, and its counts are the header's own fields.
impl BinWrite for Plan {
    type Args<'a> = ();

    fn write_options<W: Write + std::io::Seek>(
        &self,
        _: &mut W,
        _: binrw::Endian,
        (): (),
    ) -> BinResult<()> {
        Ok(())
    }
}

impl Plan {
    pub(super) fn of(objects: &[ObjectType], ctx: ReadContext) -> Result<Self, Error> {
        let pool = Pool::of(objects.iter().flat_map(|object| &object.properties))?;
        let object = object_data_size(ctx.layout());
        let property = property_data_size(ctx.layout());
        let mut next = objects.len().saturating_mul(ctx.pointer_width());
        let mut table = Vec::with_capacity(objects.len());
        for each in objects {
            table.push(crate::wide(next));
            next = next
                .saturating_add(object)
                .saturating_add(property.saturating_mul(each.properties.len()));
        }
        let size = next.saturating_add(pool.bytes.len().next_multiple_of(4));
        Ok(Self {
            object_num: count(objects.len(), "object_num")?,
            database_size: count(size, "database_size")?,
            table,
            pool,
            strings: next,
        })
    }
}

/// `OBJECTDATA`'s encoded byte width in `layout`.
const fn object_data_size(layout: Layout) -> usize {
    match layout {
        Layout::Pc => 0x08,
        Layout::Ps4 => 0x10,
    }
}

/// `PROPERTYDATA`'s encoded byte width in `layout`.
const fn property_data_size(layout: Layout) -> usize {
    match layout {
        Layout::Pc => 0x18,
        Layout::Ps4 => 0x50,
    }
}

/// The database `plan` lays out: the object table, the records, the padded pool.
#[binrw::writer(writer, endian)]
pub(super) fn write_database(
    objects: &Vec<ObjectType>,
    ctx: ReadContext,
    plan: &Plan,
) -> BinResult<()> {
    for offset in &plan.table {
        Word(*offset).write_options(writer, endian, ctx)?;
    }
    for object in objects {
        let pos = position(writer)?;
        let data = ObjectData::of(object).map_err(|error| refused(pos, error))?;
        data.write_options(writer, endian, ctx)?;
        for property in &object.properties {
            let pos = position(writer)?;
            let name = plan.pool.at(&property.name).ok_or(Error::Invalid {
                what: "a property's name",
                why: "it is not in the pool",
            });
            let record = name
                .and_then(|at| PropertyData::of(property, plan.strings + at, ctx.layout()))
                .map_err(|error| refused(pos, error))?;
            record.write_options(writer, endian, ctx)?;
        }
    }
    writer
        .write_all(&plan.pool.bytes)
        .map_err(binrw::Error::Io)?;
    let pad = plan.pool.bytes.len().next_multiple_of(4) - plan.pool.bytes.len();
    if pad != 0 {
        writer
            .write_all(&[0u8; 3][..pad])
            .map_err(binrw::Error::Io)?;
    }
    Ok(())
}

/// The `object_num` object types of a database `database_size` bytes long: the table's
/// offsets must be the records' places, one after another, and the pool must be what the
/// writer would build from the names.
#[binrw::parser(reader, endian)]
pub(super) fn read_database(
    ctx: ReadContext,
    object_num: u32,
    database_size: u32,
) -> BinResult<Vec<ObjectType>> {
    let start = position(reader)?;
    let end = start.saturating_add(database_size.into());
    let table_size = u64::from(object_num).saturating_mul(crate::wide(ctx.pointer_width()));
    if end > stream_end(reader)? || table_size > database_size.into() {
        return Err(refused(
            start,
            Error::Truncated {
                what: "the database",
                at: at(start),
            },
        ));
    }
    let table = (0..object_num)
        .map(|_| Word::read_options(reader, endian, ctx))
        .collect::<BinResult<Vec<_>>>()?;
    let mut objects = Vec::with_capacity(table.len());
    let mut names = Vec::new();
    for (index, offset) in (0u64..).zip(table) {
        let place = Place {
            offset: start.saturating_add(offset.0),
            at: start + index * crate::wide(ctx.pointer_width()),
            what: "an object offset",
        };
        Placed::read_options(reader, endian, place)?;
        let pos = position(reader)?;
        let data = ObjectData::read_options(reader, endian, ctx)?;
        let mut properties = Vec::new();
        for _ in 0..bit_field::<u32>(data.param32, 0, 15) {
            let pos = position(reader)?;
            let record = PropertyData::read_options(reader, endian, ctx)?;
            names.push(low32(record.name, pos, "a property's name")?);
            properties.push(record.property(ctx.layout(), pos)?);
        }
        objects.push(ObjectType {
            dti: low32(data.id, pos, "an object's id")?,
            init: bit_field::<u32>(data.param32, 15, 1) != 0,
            reserved: bit_field(data.param32, 16, 16),
            properties,
        });
    }
    let strings = position(reader)?;
    let Some(length) = end.checked_sub(strings) else {
        return Err(refused(
            strings,
            Error::Invalid {
                what: "the database",
                why: "its records run past database_size",
            },
        ));
    };
    let mut pool = vec![0; usize::try_from(length).unwrap_or(usize::MAX)];
    reader.read_exact(&mut pool).map_err(binrw::Error::Io)?;
    join_names(&mut objects, &names, &pool, strings - start).map_err(|error| {
        refused(
            strings,
            error.moved(usize::try_from(start).unwrap_or(usize::MAX)),
        )
    })?;
    Ok(objects)
}

/// Each property's name from `pool`, which starts `strings` bytes into the database, at its
/// offset in `names`; the pool must be the names in the order of first use, padded to four.
fn join_names(
    objects: &mut [ObjectType],
    names: &[u32],
    pool: &[u8],
    strings: u64,
) -> Result<(), Error> {
    let mut seen: HashMap<&[u8], usize> = HashMap::new();
    let mut cursor = 0usize;
    let mut pool_mismatch = false;
    let mut offset_mismatch = false;
    let properties = objects.iter_mut().flat_map(|object| &mut object.properties);
    for (property, at) in properties.zip(names) {
        let name_rel = u64::from(*at)
            .checked_sub(strings)
            .and_then(|offset| usize::try_from(offset).ok());
        let name = name_rel
            .and_then(|offset| pool.get(offset..))
            .and_then(|rest| {
                rest.iter()
                    .position(|byte| *byte == 0)
                    .map(|end| &rest[..end])
            })
            .ok_or(Error::Truncated {
                what: "a property's name",
                at: usize::try_from(*at).unwrap_or(usize::MAX),
            })?;
        let expected_rel = if let Some(&first) = seen.get(name) {
            first
        } else {
            let expected = cursor;
            let end = cursor.saturating_add(name.len());
            if !pool_mismatch {
                let ok = pool
                    .get(cursor..=end)
                    .is_some_and(|slice| &slice[..name.len()] == name && slice[name.len()] == 0);
                if !ok {
                    pool_mismatch = true;
                }
            }
            seen.insert(name, expected);
            cursor = end.saturating_add(1);
            expected
        };
        if name_rel != Some(expected_rel) {
            offset_mismatch = true;
        }
        property.name = Text::from(name);
    }
    let padded_len = cursor.next_multiple_of(4);
    if pool_mismatch
        || pool.len() != padded_len
        || pool
            .get(cursor..)
            .is_some_and(|pad| pad.iter().any(|&b| b != 0))
    {
        return Err(Error::Invalid {
            what: "the string pool",
            why: "it is not the names in the order of first use, padded to four bytes",
        });
    }
    if offset_mismatch {
        return Err(Error::Invalid {
            what: "a property's name",
            why: "it does not point at its name's first place in the pool",
        });
    }
    Ok(())
}

/// `pos` as a byte offset in an [`Error`].
fn at(pos: u64) -> usize {
    usize::try_from(pos).unwrap_or(usize::MAX)
}

/// A pointer-wide slot that holds a `u32`, refused when the bytes past it are not zero.
fn low32(word: Word, pos: u64, what: &'static str) -> BinResult<u32> {
    u32::try_from(word.0).map_err(|_| {
        refused(
            pos,
            Error::NonZero {
                what,
                at: at(pos).saturating_add(4),
            },
        )
    })
}

impl ObjectData {
    fn of(object: &ObjectType) -> Result<Self, Error> {
        let prop_num = u32::try_from(object.properties.len())
            .map_err(|_| Error::Overflow { what: "prop_num" })?;
        let param32 = pack_bits(&[
            Bits {
                name: "prop_num",
                value: prop_num,
                width: 15,
            },
            Bits {
                name: "init",
                value: object.init.into(),
                width: 1,
            },
            Bits {
                name: "reserved",
                value: object.reserved.into(),
                width: 16,
            },
        ])?;
        Ok(Self {
            id: Word(object.dti.into()),
            param32,
            padding1: Ps4Zeros,
        })
    }
}

impl PropertyData {
    /// The record of `property`, its name `name` bytes into the database.
    fn of(property: &Property, name: usize, layout: Layout) -> Result<Self, Error> {
        let bytes = match property.bytes {
            Bytes::Pointer if POINTER_TYPES.contains(&property.kind) => layout.pointer_width(),
            Bytes::Fixed(bytes) if !POINTER_TYPES.contains(&property.kind) => bytes.into(),
            _ => {
                return Err(Error::Invalid {
                    what: "a property's bytes",
                    why: "a pointer-sized type's is `pointer`, another's `fixed`",
                });
            }
        };
        let param32 = pack_bits(&[
            Bits {
                name: "a property's type",
                value: property.kind.into(),
                width: 8,
            },
            Bits {
                name: "a property's attr",
                value: property.attr.into(),
                width: 8,
            },
            Bits {
                name: "a property's bytes",
                value: count(bytes, "a property's bytes")?,
                width: 15,
            },
            Bits {
                name: "a property's disable",
                value: property.disable.into(),
                width: 1,
            },
        ])?;
        Ok(Self {
            name: Word(crate::wide(name)),
            param32,
            offset: property.offset,
            count: property.count,
            setter: property.setter,
            setcount: property.setcount,
            ..Self::default()
        })
    }

    /// The property this record holds, its name left for the pool; a pointer-sized type's
    /// `bytes` must be the layout's pointer width.
    fn property(&self, layout: Layout, pos: u64) -> BinResult<Property> {
        let kind = bit_field(self.param32, 0, 8);
        let bytes = bit_field::<u32>(self.param32, 16, 15);
        let bytes = if POINTER_TYPES.contains(&kind) {
            let width = crate::wide(layout.pointer_width());
            if u64::from(bytes) != width {
                return Err(refused(
                    pos,
                    Error::Unexpected {
                        what: "a pointer-sized property's bytes",
                        at: at(pos),
                        found: bytes.into(),
                        expected: width,
                    },
                ));
            }
            Bytes::Pointer
        } else {
            Bytes::Fixed(bit_field(self.param32, 16, 15))
        };
        Ok(Property {
            name: Text::Bytes(Vec::new()),
            kind,
            attr: bit_field(self.param32, 8, 8),
            bytes,
            disable: bit_field::<u32>(self.param32, 31, 1) != 0,
            offset: self.offset,
            count: self.count,
            setter: self.setter,
            setcount: self.setcount,
        })
    }
}
