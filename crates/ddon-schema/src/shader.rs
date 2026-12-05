//! rShader2 (`.mfx`): the effect file, every technique, function, constant buffer, texture,
//! sampler, state and input layout the shaders are built from, as a table of objects with names.
//!
//! `rShader2::load` reads the whole file into memory and turns its offsets into pointers. The
//! file is, in this order:
//!
//! 1. `rShader2::HEADER`: `magic` (`MFX\0`), `major_version` (0x4035) and `minor_version`
//!    (`MINOR_VERSION`, 33), which the load requires, `shader_version`, `object_num`, then
//!    `string_pool` and `object_num` entries of `pobjects`, each pointer-wide (`MT_CHAR*`,
//!    `nDraw::OBJECT*`): file offsets, 0 for an absent object;
//! 2. the objects, in their table's order, each followed by the records it points at, and
//!    each starting where the one before it ends;
//! 3. the string pool, to the end of the file. A name is an offset into it, 0 for none.
//!
//! Each object starts with `nDraw::OBJECT` (`nDrawShader.h`): `name`, `sname`, a word of bit
//! fields (`type:6`, `attr:16`, `annotation_num:10`), a word of `sindex:16` and `index:16`,
//! `hash` and `annotations`; 0x28 bytes on the PS4, 0x18 on the PC, whose pointers are 4
//! bytes and which has no padding before `annotations`. Its `type` (`nDraw::OBJECT_TYPE`)
//! decides what follows. Two kinds are read field by field:
//!
//! - an **input layout** (`OT_INPUTLAYOUT`): `element_num` and `stride` (`u16` each), a pointer
//!   the load fills (0 in the file; on the PS4 after four bytes of padding), then
//!   `element_num` `nDraw::INPUT_ELEMENT`s (`nDrawInputLayout.h`): `sname` and a word of
//!   `sindex:6`, `format:5` (`nDraw::INPUT_ELEMENT_FORMAT`), `count:7`, `start:4`,
//!   `offset:9`, `instance:1`, padded to 16 bytes on the PS4;
//! - a **constant buffer** (`OT_CBUFFER`): a word of its size in 32-bit words (low half) and
//!   its variable count (high half), a word that identifies it, then two pointers: its
//!   variables and its initial values (`rShader2::load`). The variables (`nDraw::VARIABLE`,
//!   0x30 bytes on the PS4, 0x1c on the PC) follow; after them, each variable's annotations
//!   (an array of variables, laid out the same way) and its own initial values (`size` 32-bit
//!   words; a string is a pool offset a pointer wide, so two words on the PS4), in the
//!   variables' order (`rShader2::mapVariables`); then the buffer's initial values, its size
//!   in words, at the next multiple of 16 bytes from the file's start, after zeros.
//!
//! A blend state and a depth and stencil state without annotations are read field by field
//! where their desc holds every bit of them (`states`).
//!
//! Every other kind (functions, structures, textures, samplers, the other states, techniques),
//! and an object of the kinds above with annotations of its own, is kept as the bytes after its
//! `nDraw::OBJECT`; a function's object and dependency lists (`function`) and a technique's
//! passes (`technique`) are read from and written back into those bytes. Those bytes hold file offsets for their own place, so the writer puts such
//! an object back where it was read, in the layout it was read in, and refuses to move it.
//!
//! A file of another `major_version` or `minor_version` is kept as bytes
//! ([`Shader::Unknown`]).
//!
//! The writer lays every object out again, computes each pointer and count, and writes the
//! string pool it was read with, each name not in it added at its end. A name is written as
//! the first place in the pool that holds its text and a NUL, where the reader also requires it.

pub(crate) mod fields;
mod function;
mod pool;
mod records;
mod source;
mod statement;
mod states;
mod technique;

use crate::core::model;
use crate::core::{
    Bits, FieldTable, KNOWN_VERSION, Parsed, Ps4Route, ReadContext, Resource, Rest, VersionStatus,
    Word, at, bit_field, count, emit_binrw, pack_bits, parse_binrw, position, refused, stream_end,
    version16,
};
use crate::{Error, FieldRow, Layout, SEASON2, Text, VersionInfo, wide};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
pub use function::{
    FUNCTION_LIST_LENGTH, FUNCTION_LIST_OUTSIDE, Function, FunctionBody, NOT_A_FUNCTION,
};
use pool::Pool;
pub use records::{ConstantBuffer, InputElement, InputLayout, Variable};
pub use source::{
    CALL_CYCLE, Dialect, EffectSource, FunctionSource, Global, Owner, PassStage, ProgramSource,
    ProgramWriter, RESERVED_C0, Stage, intrinsic_name,
};
pub use statement::{Attribute, Expression, Sequence, Statement, ValueType};
pub use states::{
    BLEND_DESC_SIZE, BlendDesc, BlendEquation, BlendFactor, BlendOp, ComparisonFunc,
    DEPTHSTENCIL_DESC_SIZE, DepthStencilDesc, HANDLE_ID_SHIFT, PASS_TYPES, UNRESOLVED_HANDLE,
    object_id,
};
use std::io::{Read, Seek, SeekFrom, Write};
pub use technique::{NOT_A_TECHNIQUE, PASS_COUNT, PASSES_PAST_THE_OBJECT, Pass};

/// `magic`, `MFX\0`.
pub const MAGIC: u32 = 0x0058_464d;
/// The `major_version` the load requires.
pub const MAJOR_VERSION: u16 = 0x4035;
/// `rShader2::MINOR_VERSION`.
pub const MINOR_VERSION: u16 = 33;

/// `nDraw::OBJECT_TYPE`'s names, by value.
pub const KINDS: [&str; 16] = [
    "CBUFFER",
    "TEXTURE",
    "FUNCTION",
    "SAMPLER",
    "BLEND",
    "DEPTHSTENCIL",
    "RASTERIZER",
    "TECHNIQUE",
    "STRUCT",
    "INPUTLAYOUT",
    "SAMPLERCMP",
    "POINTSTREAM",
    "LINESTREAM",
    "TRIANGLESTREAM",
    "INPUTPATCH",
    "OUTPUTPATCH",
];
/// `OT_CBUFFER`.
pub const CBUFFER: u8 = 0;
/// `OT_TEXTURE`.
pub const TEXTURE: u8 = 1;
/// `OT_FUNCTION`.
pub const FUNCTION: u8 = 2;
/// `OT_SAMPLER`.
pub const SAMPLER: u8 = 3;
/// `OT_BLEND`.
pub const BLEND: u8 = 4;
/// `OT_DEPTHSTENCIL`.
pub const DEPTHSTENCIL: u8 = 5;
/// `OT_TECHNIQUE`.
pub const TECHNIQUE: u8 = 7;
/// `OT_STRUCT`.
pub const STRUCT: u8 = 8;
/// `OT_INPUTLAYOUT`.
pub const INPUTLAYOUT: u8 = 9;

/// The refusal of an object kept as bytes at another place or in another layout.
pub const KEPT_MOVED: Error = Error::Invalid {
    what: "an object kept as bytes",
    why: "its bytes hold file offsets for the place and layout it was read at, so it cannot move",
};

/// An effect file: `magic`, then `major_version` and `minor_version`, which together select
/// its layout.
#[binrw]
#[brw(little, magic = b"MFX\0", import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum Shader {
    /// `major_version` 0x4035 and `rShader2::MINOR_VERSION` 33, the versions the season 2
    /// build loads.
    #[brw(magic = 0x0021_4035_u32)]
    V33(#[brw(args_raw = ctx)] Effect),
    /// Another pair of versions, with no layout here, kept as bytes.
    Unknown {
        major: u16,
        #[br(assert((major, minor) != (MAJOR_VERSION, MINOR_VERSION), KNOWN_VERSION))]
        minor: u16,
        bytes: Rest,
    },
}

impl Resource for Shader {
    const CLASS: &'static str = "rShader2";
    const EXTENSION: &'static str = "mfx";
    const PS4: Ps4Route = Ps4Route::Direct;
    const VERSIONS: &'static [VersionInfo] = &[VersionInfo {
        word: version16(MINOR_VERSION),
        builds: SEASON2,
        source: module_path!(),
    }];

    fn parse(bytes: &[u8], ctx: &ReadContext) -> Result<Parsed<Self>, Error> {
        parse_binrw(bytes, *ctx, Self::CLASS)
    }

    fn emit(&self, ctx: &ReadContext) -> Result<Vec<u8>, Error> {
        emit_binrw(self, *ctx)
    }

    /// The minor version against the context's build; a file of another major version is
    /// [`VersionStatus::Uncited`] by its minor version too.
    fn version_status(&self, ctx: &ReadContext) -> VersionStatus {
        match self {
            Self::V33(_) => VersionStatus::of_cited(SEASON2, ctx),
            Self::Unknown { minor, .. } => VersionStatus::Uncited((*minor).into()),
        }
    }
}

/// Version 33's header after the versions, its objects and its string pool.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    /// `shader_version`, which every shader package and material must match.
    pub shader_version: u32,
    /// The objects, `None` where the table's offset is 0.
    pub objects: Vec<Option<Object>>,
    /// The string pool as read: the names a kept object's bytes refer to are offsets into it.
    #[serde(with = "crate::bytes")]
    pub string_pool: Vec<u8>,
    /// The value of `nDraw::OBJECT::padding1`, the word after an object's `hash` in the PS4
    /// layout, the same in every object; 0 in a PC file, which has no such word.
    pub fill: u32,
}

/// An object: `nDraw::OBJECT` and what its kind adds.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    pub name: Option<Text>,
    pub sname: Option<Text>,
    /// `type`, 6 bits: an `nDraw::OBJECT_TYPE` ([`KINDS`]).
    pub kind: u8,
    /// `attr`, 16 bits.
    pub attr: u16,
    /// `sindex`, 16 bits.
    pub sindex: u16,
    /// `index`, 16 bits.
    pub index: u16,
    pub hash: u32,
    pub body: ObjectBody,
}

/// What follows an object's `nDraw::OBJECT`.
#[model]
#[derive(Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ObjectBody {
    InputLayout(InputLayout),
    ConstantBuffer(ConstantBuffer),
    /// A blend state (`OT_BLEND`) whose desc holds its bytes whole.
    Blend(BlendDesc),
    /// A depth and stencil state (`OT_DEPTHSTENCIL`) whose desc holds its bytes whole.
    DepthStencil(DepthStencilDesc),
    /// A kind read as bytes.
    Kept(Kept),
}

/// An object kept as bytes, with the place and layout its offsets hold for.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    /// The layout it was read in.
    pub layout: Layout,
    /// Its offset in the file.
    pub at: u64,
    /// `annotation_num`, 10 bits.
    pub annotation_num: u16,
    /// `annotations`: the file offset of its annotations, 0 for none.
    pub annotations: u64,
    /// The bytes after its `nDraw::OBJECT`, to the next object.
    #[serde(with = "crate::bytes")]
    pub bytes: Vec<u8>,
}

impl Shader {
    /// The effect file's objects and pool, `None` for a version kept as bytes.
    pub const fn effect(&self) -> Option<&Effect> {
        match self {
            Self::V33(effect) => Some(effect),
            Self::Unknown { .. } => None,
        }
    }

    /// The effect file's objects and pool to change, `None` for a version kept as bytes.
    pub const fn effect_mut(&mut self) -> Option<&mut Effect> {
        match self {
            Self::V33(effect) => Some(effect),
            Self::Unknown { .. } => None,
        }
    }
}

impl Object {
    /// The object's input layout to change, if it is one read field by field.
    pub const fn input_layout_mut(&mut self) -> Option<&mut InputLayout> {
        match &mut self.body {
            ObjectBody::InputLayout(layout) => Some(layout),
            _ => None,
        }
    }

    /// The object's constant buffer, if it is one read field by field.
    pub const fn constant_buffer(&self) -> Option<&ConstantBuffer> {
        match &self.body {
            ObjectBody::ConstantBuffer(buffer) => Some(buffer),
            _ => None,
        }
    }

    /// The kind's name, `None` for a value `nDraw::OBJECT_TYPE` does not name.
    pub fn kind_name(&self) -> Option<&'static str> {
        KINDS.get(usize::from(self.kind)).copied()
    }
}

impl Effect {
    /// The objects by kind name, with how many of each, in name order; an absent object counts
    /// as `null`.
    pub fn kinds(&self) -> std::collections::BTreeMap<&'static str, usize> {
        let mut kinds = std::collections::BTreeMap::new();
        for object in &self.objects {
            let name = object
                .as_ref()
                .map_or(Some("null"), Object::kind_name)
                .unwrap_or("other");
            *kinds.entry(name).or_default() += 1;
        }
        kinds
    }

    /// The object at `index` in the table, `None` past the table or where its offset is 0.
    pub fn object(&self, index: usize) -> Option<&Object> {
        self.objects.get(index)?.as_ref()
    }

    /// The input layouts with their objects, in the table's order.
    pub fn input_layouts(&self) -> impl Iterator<Item = (&Object, &InputLayout)> {
        self.objects
            .iter()
            .flatten()
            .filter_map(|object| match &object.body {
                ObjectBody::InputLayout(layout) => Some((object, layout)),
                _ => None,
            })
    }
}

impl Effect {
    /// The value of the word after the first object's `hash` in the PS4 layout, which every
    /// object's must equal; 0 in the PC layout or a file with no object.
    fn first_padding<R: Read + Seek>(
        reader: &mut R,
        offsets: &[u64],
        ctx: ReadContext,
    ) -> BinResult<u32> {
        let Some(first) = offsets.iter().find(|offset| **offset != 0) else {
            return Ok(0);
        };
        if ctx.layout() == Layout::Pc {
            return Ok(0);
        }
        let here = position(reader)?;
        seek(reader, first.saturating_add(0x1c))?;
        let fill = u32::read_le(reader)?;
        seek(reader, here)?;
        Ok(fill)
    }
}

impl BinRead for Effect {
    type Args<'a> = ReadContext;

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        _: Endian,
        ctx: ReadContext,
    ) -> BinResult<Self> {
        let shader_version = u32::read_le(reader)?;
        let object_num = u32::read_le(reader)?;
        let Word(pool_at) = Word::read_le_args(reader, ctx)?;
        let table = position(reader)?;
        let mut offsets = Vec::new();
        for _ in 0..object_num {
            offsets.push(Word::read_le_args(reader, ctx)?.0);
        }
        let objects_at = position(reader)?;
        let end = stream_end(reader)?;
        if pool_at > end {
            return Err(refused(
                0x10,
                Error::Truncated {
                    what: "the string pool",
                    at: at(pool_at),
                },
            ));
        }
        seek(reader, pool_at)?;
        let bytes = read_bytes(reader, end - pool_at, "the string pool")?;
        seek(reader, objects_at)?;
        let pool = Pool::new(&bytes);
        let index = pool.index();
        let fill = Self::first_padding(reader, &offsets, ctx)?;
        let place = records::Place {
            ctx,
            pool: &pool,
            index: &index,
            fill,
        };
        let ends = object_ends(&offsets, pool_at);
        let width = wide(ctx.pointer_width());
        let mut objects = Vec::with_capacity(offsets.len());
        for ((slot, offset), end) in (0u64..).zip(&offsets).zip(ends) {
            if *offset == 0 {
                objects.push(None);
                continue;
            }
            let here = position(reader)?;
            expect_at("an object's offset", table + width * slot, *offset, here)?;
            objects.push(Some(read_object(reader, end, place)?));
        }
        let here = position(reader)?;
        expect_at("string_pool", 0x10, pool_at, here)?;
        seek(reader, end)?;
        Ok(Self {
            shader_version,
            objects,
            string_pool: bytes,
            fill,
        })
    }
}

impl BinWrite for Effect {
    type Args<'a> = ReadContext;

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        _: Endian,
        ctx: ReadContext,
    ) -> BinResult<()> {
        let mut pool = pool::Builder::new(&self.string_pool);
        let out = records::Out {
            ctx,
            fill: self.fill,
        };
        self.shader_version.write_le(writer)?;
        let count: u32 = count_at(writer, self.objects.len(), "object_num")?;
        count.write_le(writer)?;
        let table = position(writer)?;
        let width = ctx.pointer_width();
        writer
            .write_all(&vec![0; width * (self.objects.len() + 1)])
            .map_err(binrw::Error::Io)?;
        let mut offsets = Vec::with_capacity(self.objects.len());
        for object in &self.objects {
            match object {
                None => offsets.push(0),
                Some(object) => {
                    offsets.push(position(writer)?);
                    write_object(writer, object, out, &mut pool)?;
                }
            }
        }
        let pool_at = position(writer)?;
        writer.write_all(pool.bytes()).map_err(binrw::Error::Io)?;
        let end = position(writer)?;
        seek(writer, table)?;
        Word(pool_at).write_le_args(writer, ctx)?;
        for offset in offsets {
            Word(offset).write_le_args(writer, ctx)?;
        }
        seek(writer, end)
    }
}

/// Each object's end: the next present object's offset, or the string pool's.
fn object_ends(offsets: &[u64], pool_at: u64) -> Vec<u64> {
    let mut ends = vec![pool_at; offsets.len()];
    let mut next = pool_at;
    for (slot, offset) in offsets.iter().enumerate().rev() {
        ends[slot] = next;
        if *offset != 0 {
            next = *offset;
        }
    }
    ends
}

/// `nDraw::OBJECT` as the file holds it: names and annotations as offsets, the bit fields as
/// words.
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
struct ObjectRecord {
    #[brw(args_raw = ctx)]
    name: Word,
    #[brw(args_raw = ctx)]
    sname: Word,
    /// `type:6`, `attr:16`, `annotation_num:10`.
    bits: u32,
    /// `sindex:16`, `index:16`.
    slots: u32,
    hash: u32,
    /// `padding1`, in the PS4 layout only.
    #[brw(if(ctx.layout() == Layout::Ps4))]
    padding: u32,
    #[brw(args_raw = ctx)]
    annotations: Word,
}

fn read_object<R: Read + Seek>(
    reader: &mut R,
    end: u64,
    place: records::Place<'_, '_>,
) -> BinResult<Object> {
    let ctx = place.ctx;
    let at_object = position(reader)?;
    let record = ObjectRecord::read_le_args(reader, ctx)?;
    let width = wide(ctx.pointer_width());
    let name = place.name(record.name.0, at_object, "an object's name")?;
    let sname = place.name(record.sname.0, at_object + width, "an object's sname")?;
    if ctx.layout() == Layout::Ps4 {
        expect_at(
            "an object's padding",
            at_object + 2 * width + 12,
            record.padding.into(),
            place.fill.into(),
        )?;
    }
    let annotation_num: u16 = bit_field(record.bits, 22, 10);
    let plain = annotation_num == 0 && record.annotations.0 == 0;
    let kind: u8 = bit_field(record.bits, 0, 6);
    let body = match kind {
        INPUTLAYOUT if plain => ObjectBody::InputLayout(InputLayout::read(reader, place)?),
        CBUFFER if plain => ObjectBody::ConstantBuffer(ConstantBuffer::read(reader, place)?),
        _ => {
            let here = position(reader)?;
            if end < here {
                return Err(refused(
                    at_object,
                    Error::Truncated {
                        what: "an object",
                        at: at(at_object),
                    },
                ));
            }
            let bytes = read_bytes(reader, end - here, "an object")?;
            match states::read_state(kind, &bytes, ctx.layout()).filter(|_| plain) {
                Some(state) => state,
                None => ObjectBody::Kept(Kept {
                    layout: ctx.layout(),
                    at: at_object,
                    annotation_num,
                    annotations: record.annotations.0,
                    bytes,
                }),
            }
        }
    };
    if position(reader)? != end {
        return Err(refused(
            at_object,
            Error::Invalid {
                what: "an object",
                why: "it ends before the next object starts",
            },
        ));
    }
    Ok(Object {
        name,
        sname,
        kind,
        attr: bit_field(record.bits, 6, 16),
        sindex: bit_field(record.slots, 0, 16),
        index: bit_field(record.slots, 16, 16),
        hash: record.hash,
        body,
    })
}

fn write_object<W: Write + Seek>(
    writer: &mut W,
    object: &Object,
    out: records::Out,
    pool: &mut pool::Builder,
) -> BinResult<()> {
    let at_object = position(writer)?;
    let (annotation_num, annotations, expected) = match &object.body {
        ObjectBody::Kept(kept) => {
            if kept.at != at_object || kept.layout != out.ctx.layout() {
                return Err(refused(at_object, KEPT_MOVED));
            }
            (kept.annotation_num, kept.annotations, None)
        }
        ObjectBody::InputLayout(_) => (0, 0, Some(INPUTLAYOUT)),
        ObjectBody::ConstantBuffer(_) => (0, 0, Some(CBUFFER)),
        ObjectBody::Blend(_) => (0, 0, Some(BLEND)),
        ObjectBody::DepthStencil(_) => (0, 0, Some(DEPTHSTENCIL)),
    };
    if expected.is_some_and(|kind| kind != object.kind) {
        return Err(refused(
            at_object,
            Error::Invalid {
                what: "an object's type",
                why: "it is not the kind its body is",
            },
        ));
    }
    let bits = pack_bits(&[
        Bits {
            name: "an object's type",
            value: object.kind.into(),
            width: 6,
        },
        Bits {
            name: "an object's attr",
            value: object.attr.into(),
            width: 16,
        },
        Bits {
            name: "an object's annotation_num",
            value: annotation_num.into(),
            width: 10,
        },
    ])
    .map_err(|error| refused(at_object, error))?;
    let record = ObjectRecord {
        name: Word(
            pool.offset(object.name.as_ref(), "an object's name")
                .map_err(|error| refused(at_object, error))?,
        ),
        sname: Word(
            pool.offset(object.sname.as_ref(), "an object's sname")
                .map_err(|error| refused(at_object, error))?,
        ),
        bits,
        slots: u32::from(object.sindex) | (u32::from(object.index) << 16),
        hash: object.hash,
        padding: out.fill,
        annotations: Word(annotations),
    };
    record.write_le_args(writer, out.ctx)?;
    match &object.body {
        ObjectBody::InputLayout(input) => input.write(writer, out, pool),
        ObjectBody::ConstantBuffer(buffer) => buffer.write(writer, out, pool),
        ObjectBody::Blend(desc) => {
            let bytes = desc
                .bytes(out.ctx.layout())
                .map_err(|error| refused(at_object, error))?;
            writer.write_all(&bytes).map_err(binrw::Error::Io)
        }
        ObjectBody::DepthStencil(desc) => {
            let bytes = desc.bytes().map_err(|error| refused(at_object, error))?;
            writer.write_all(&bytes).map_err(binrw::Error::Io)
        }
        ObjectBody::Kept(kept) => writer.write_all(&kept.bytes).map_err(binrw::Error::Io),
    }
}

/// The refusal at `at` unless `found` is `expected`.
pub(crate) fn expect_at(
    what: &'static str,
    at_field: u64,
    found: u64,
    expected: u64,
) -> BinResult<()> {
    if found == expected {
        Ok(())
    } else {
        Err(refused(
            at_field,
            Error::Unexpected {
                what,
                at: at(at_field),
                found,
                expected,
            },
        ))
    }
}

/// `count` bytes at the stream's position, `what`, refused where the stream ends first.
pub(crate) fn read_bytes<R: Read + Seek>(
    reader: &mut R,
    count: u64,
    what: &'static str,
) -> BinResult<Vec<u8>> {
    let here = position(reader)?;
    if here.saturating_add(count) > stream_end(reader)? {
        return Err(refused(here, Error::Truncated { what, at: at(here) }));
    }
    let mut bytes = vec![0; at(count)];
    reader.read_exact(&mut bytes).map_err(binrw::Error::Io)?;
    Ok(bytes)
}

/// The stream moved to `to`.
pub(crate) fn seek<S: Seek>(stream: &mut S, to: u64) -> BinResult<()> {
    stream
        .seek(SeekFrom::Start(to))
        .map(|_| ())
        .map_err(binrw::Error::Io)
}

/// `len` as a count field, refused at the stream's position when `T` cannot hold it.
pub(crate) fn count_at<T: TryFrom<usize>, S: Seek>(
    stream: &mut S,
    len: usize,
    what: &'static str,
) -> BinResult<T> {
    let here = position(stream)?;
    count(len, what).map_err(|error| refused(here, error))
}

impl FieldTable for Shader {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        fields::effect(layout)
    }
}
