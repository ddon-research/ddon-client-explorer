//! XFS: `MtSerializer`'s binary object graph, in both client layouts.
//!
//! A file is a header, a database of the object types it holds (each type's DTI id and its
//! property records, their names in a string pool), and the objects, the root first
//! (`MtSerializer::serializeBinary` and `deserializeBinary`; the structs `HEADER`,
//! `OBJECTDATA` and `PROPERTYDATA` of `MtSerializer.h`).
//!
//! The header's major version selects the layout: [`XfsFile::V15`] is
//! `MtSerializer::MAJOR_VERSION`, and a file of another major is kept as bytes
//! ([`XfsFile::Unknown`]). The minor version is the class's data version; its layout is the
//! file's own database, so a file of any minor reads by it. Each standalone class is one
//! [`crate::core::Resource`] over [`XfsFile`] ([`QuestList`] and the others).
//!
//! The model keeps what the file says and computes the rest in the writer's layout pass: the
//! object table's offsets, each name's place in the pool, `object_num`, `database_size`, and
//! each object's size in the value stream. The pool is the names in the order of their first
//! use, each once, padded to four bytes (`serializeBinary` pads `mStringPoolPt` to four).

mod classes;
mod database;
mod values;

pub use classes::{
    AiFsm, BowActParamList, CameraParamList, CameraQuakeList, CnsIk, FullbodyIkHuman2,
    LoadingParam, OccluderEx, OmKey, OutlineParamList, QuestList, Scenario, ShlParamList,
    SoundAttributeSe, SoundMotionSe, SoundSequenceSe, SoundSubMixerSet, StartPos, TblMenuComm,
    TblMenuOption, TexDetailEdit,
};
pub use values::{Class, PropertyRef, PropertyTarget, Root, Values};

use crate::core::{
    Ctx, FieldTable, KNOWN_VERSION, Magic, Rest, Version16, VersionStatus, position, refused,
};
use crate::stream::{Reader, Writer};
use crate::{Error, Layout, Text};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use database::{Plan, read_database, write_database};
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, Write};

/// `HEADER::magic`, `XFS\0`.
pub const MAGIC: u32 = 0x0053_4658;
/// `MtSerializer::MAJOR_VERSION`.
pub const MAJOR_VERSION: u16 = 15;
/// `MtProperty::TYPE`'s pointer-sized types: TYPE_CLASS, TYPE_CLASSREF, TYPE_STRING and
/// TYPE_CUSTOM, whose `bytes` is the layout's pointer width (`MtProperty::getBytes`).
const POINTER_TYPES: [u8; 4] = [1, 2, 14, 128];

/// A standalone XFS file: the magic, then the major version that selects its layout.
#[derive(FieldTable)]
#[field_table(record = "HEADER", version = "major_version")]
#[binrw]
#[brw(little, magic = 0x0053_4658_u32, import_raw(ctx: Ctx))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum XfsFile {
    /// `MtSerializer::MAJOR_VERSION`, the major `deserializeBinary` reads.
    #[brw(magic = 15u16)]
    V15(#[brw(args_raw = ctx)] Xfs),
    /// Another major version, kept as bytes.
    Unknown {
        #[br(assert(version != MAJOR_VERSION, KNOWN_VERSION))]
        version: u16,
        bytes: Rest,
    },
}

impl XfsFile {
    /// The file's version against the season 2 build's, whose class reads `season2_minor`:
    /// another minor under major 15 is [`VersionStatus::Other`] (its layout is the file's own
    /// database), another major [`VersionStatus::Unknown`].
    pub fn version_status(&self, season2_minor: u16) -> VersionStatus {
        match self {
            Self::V15(xfs) if xfs.minor_version == season2_minor => VersionStatus::Season2,
            Self::V15(xfs) => VersionStatus::Other(xfs.minor_version.into()),
            Self::Unknown { version, .. } => VersionStatus::Unknown((*version).into()),
        }
    }
}

/// A major version 15 graph after `major_version`: the header's own fields, the object types
/// and the root object. A class that holds a graph inside its own stream holds this.
#[derive(FieldTable)]
#[field_table(record = "HEADER")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Xfs {
    /// `HEADER::minor_version`: the class's data version.
    pub minor_version: u16,
    /// `HEADER::max_object_id`: the object slots the reader allocates.
    pub max_object_id: u32,
    /// `HEADER::reserved`.
    pub reserved: u32,
    /// The writer's layout pass over the database; no bytes of its own.
    #[field(skip)]
    #[br(temp, ignore)]
    #[bw(try_calc = Plan::of(objects, ctx))]
    plan: Plan,
    #[br(temp)]
    #[bw(calc = plan.object_num)]
    object_num: u32,
    #[br(temp)]
    #[bw(calc = plan.database_size)]
    database_size: u32,
    /// The database's object types, in their table's order (`CLASSDATA::type` indexes them).
    #[field(
        name = "database",
        kind = "OBJECTDATA[object_num]",
        elements = "database::ObjectData, database::PropertyData"
    )]
    #[br(parse_with = read_database, args(ctx, object_num, database_size))]
    #[bw(write_with = write_database, args(ctx, &plan))]
    pub objects: Vec<ObjectType>,
    /// The root object, read by `readClass`.
    #[field(skip)]
    #[br(args_raw = Root::new(ctx, &objects))]
    #[bw(args_raw = Root::new(ctx, objects))]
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
    /// words of `setter` and `setcount` (zero in what the PS4 writes).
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

impl Xfs {
    /// Reads one graph where `reader` stands, its magic and major version first, and leaves
    /// the reader after the root (`MtSerializer::deserializeBinary` on another class's reader;
    /// that class's own version fixes the graph's major).
    pub(crate) fn read_from(reader: &mut Reader<'_>, layout: Layout) -> Result<Self, Error> {
        reader
            .binrw::<Embedded<Self>>(Ctx::new(layout), "the XFS graph")
            .map(|embedded| embedded.0)
    }

    /// Writes the graph, its magic and major version first, after what `writer` holds
    /// (`MtSerializer::serializeBinary`).
    pub(crate) fn write_to(&self, writer: &mut Writer, layout: Layout) -> Result<(), Error> {
        writer.binrw(&Embedded(self), Ctx::new(layout))
    }
}

/// A graph inside another class's stream: the magic and major version 15, then the graph.
struct Embedded<X>(X);

impl BinRead for Embedded<Xfs> {
    type Args<'a> = Ctx;

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, ctx: Ctx) -> BinResult<Self> {
        Magic::<MAGIC>::read_options(reader, endian, ())?;
        let pos = position(reader)?;
        Version16::<MAJOR_VERSION>::read_options(reader, endian, ()).map_err(|_| {
            refused(
                pos,
                Error::Invalid {
                    what: "the XFS graph's major version",
                    why: "a graph inside another class's stream is major version 15",
                },
            )
        })?;
        Xfs::read_options(reader, endian, ctx).map(Self)
    }
}

impl BinWrite for Embedded<&Xfs> {
    type Args<'a> = Ctx;

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        ctx: Ctx,
    ) -> BinResult<()> {
        Magic::<MAGIC>.write_options(writer, endian, ())?;
        Version16::<MAJOR_VERSION>.write_options(writer, endian, ())?;
        self.0.write_options(writer, endian, ctx)
    }
}
