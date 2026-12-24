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
//! [`crate::core::Resource`] over [`XfsFile`] ([`QuestList`] and the others), except
//! [`StartPos`], over the graph with its values typed ([`TypedXfs`]).
//!
//! The model keeps what the file says and computes the rest in the writer's layout pass: the
//! object table's offsets, each name's place in the pool, `object_num`, `database_size`, and
//! each object's size in the value stream. The pool is the names in the order of their first
//! use, each once, padded to four bytes (`serializeBinary` pads `mStringPoolPt` to four).

mod classes;
mod database;
pub(crate) mod readable;
pub(crate) mod scalar;
mod start_pos;
mod typed;
mod values;

pub use classes::{
    AiFsm, BowActParamList, CameraParamList, CameraQuakeList, CnsIk, FullbodyIkHuman2,
    LoadingParam, OccluderEx, OmKey, OutlineParamList, QuestList, Scenario, ShlParamList,
    SoundAttributeSe, SoundMotionSe, SoundSequenceSe, SoundSubMixerSet, TblMenuComm, TblMenuOption,
    TexDetailEdit,
};
pub use readable::{Readability, Refusal, readability, readability_of};
pub use scalar::ScalarBytesError;
pub use start_pos::StartPos;
pub use typed::{TypedClass, TypedObject, TypedValues, TypedXfs, TypedXfsIndex};
pub use values::{Class, PropertyRef, PropertyTarget, Root, Values};

use crate::core::model;
use crate::core::{
    FieldTable, KNOWN_VERSION, Magic, ReadContext, Rest, Version16, VersionStatus, position,
    refused,
};
use crate::{Error, SEASON1_TO_2, Text};
use binrw::{BinRead, BinResult, BinWrite, binrw};
use database::{Plan, read_database, write_database};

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
#[brw(little, magic = 0x0053_4658_u32, import_raw(ctx: ReadContext))]
#[model]
#[derive(Debug, Clone, PartialEq)]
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
    /// The file's version against the context's build: every minor under major 15 reads, its
    /// layout being the file's own database, cited for the season 2 builds; another major is
    /// [`VersionStatus::Uncited`].
    pub fn version_status(&self, ctx: &ReadContext) -> VersionStatus {
        match self {
            Self::V15(_) => VersionStatus::of_cited(SEASON1_TO_2, ctx),
            Self::Unknown { version, .. } => VersionStatus::Uncited((*version).into()),
        }
    }
}

/// A major version 15 graph after `major_version`: the header's own fields, the object types
/// and the root object. A class that holds a graph inside its own stream holds this.
#[derive(FieldTable)]
#[field_table(record = "HEADER")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Debug, Clone, PartialEq)]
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
#[model]
#[derive(Debug, Clone, PartialEq, Eq)]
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
#[model]
#[derive(Debug, Clone, PartialEq, Eq)]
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
#[model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Bytes {
    Pointer,
    Fixed(u16),
}

/// Reads one graph inside another class's stream, its magic and major version first
/// (`MtSerializer::deserializeBinary` on that class's reader, whose own version fixes the
/// graph's major at 15).
#[binrw::parser(reader, endian)]
pub(crate) fn read_graph(ctx: ReadContext) -> BinResult<Xfs> {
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
    Xfs::read_options(reader, endian, ctx)
}

/// Writes one graph inside another class's stream, its magic and major version first
/// (`MtSerializer::serializeBinary`).
#[binrw::writer(writer, endian)]
pub(crate) fn write_graph(xfs: &Xfs, ctx: ReadContext) -> BinResult<()> {
    Magic::<MAGIC>.write_options(writer, endian, ())?;
    Version16::<MAJOR_VERSION>.write_options(writer, endian, ())?;
    xfs.write_options(writer, endian, ctx)
}

/// A graph as a field: of variable width.
impl crate::core::FieldType for Xfs {
    fn kind(_: ReadContext) -> &'static str {
        "XFS"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}
