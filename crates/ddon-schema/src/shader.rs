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
//! Every other kind (functions, structures, textures, samplers, states, techniques), and an
//! input layout or constant buffer with annotations of its own, is kept as the bytes after its
//! `nDraw::OBJECT`. Those bytes hold file offsets for their own place, so the writer puts such
//! an object back where it was read, in the layout it was read in, and refuses to move it.
//!
//! The writer lays every object out again, computes each pointer and count, and writes the
//! string pool it was read with, each name not in it added at its end. A name is written as
//! the first place in the pool that holds its text and a NUL, where the reader also requires it.

pub(crate) mod fields;
mod pool;
mod records;

use crate::core::{Ctx, FieldTable, Parsed, Ps4Route, Resource, VersionStatus};
use crate::stream::{Reader, Writer};
use crate::{Error, FieldRow, Layout, Text, expect, wide};
use pool::Pool;
pub use records::{ConstantBuffer, InputElement, InputLayout, Variable};
use serde::{Deserialize, Serialize};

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
/// `OT_INPUTLAYOUT`.
pub const INPUTLAYOUT: u8 = 9;

/// The refusal of an object kept as bytes at another place or in another layout.
pub const KEPT_MOVED: Error = Error::Invalid {
    what: "an object kept as bytes",
    why: "its bytes hold file offsets for the place and layout it was read at, so it cannot move",
};

/// An effect file: its `major_version`, then the minor version that selects its layout.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shader {
    pub major_version: u16,
    pub data: ShaderData,
}

/// The file after its versions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShaderData {
    /// `major_version` 0x4035 and `minor_version` 33, which the season 2 build loads.
    V33(Effect),
    /// Another version, with no layout here, kept as bytes.
    Unknown {
        version: u16,
        #[serde(with = "crate::bytes")]
        bytes: Vec<u8>,
    },
}

/// Version 33's header after the versions, its objects and its string pool.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectBody {
    InputLayout(InputLayout),
    ConstantBuffer(ConstantBuffer),
    /// A kind read as bytes.
    Kept(Kept),
}

/// An object kept as bytes, with the place and layout its offsets hold for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
        match &self.data {
            ShaderData::V33(effect) => Some(effect),
            ShaderData::Unknown { .. } => None,
        }
    }

    /// The effect file's objects and pool to change, `None` for a version kept as bytes.
    pub const fn effect_mut(&mut self) -> Option<&mut Effect> {
        match &mut self.data {
            ShaderData::V33(effect) => Some(effect),
            ShaderData::Unknown { .. } => None,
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

impl Shader {
    fn read_file(bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32("magic")?;
        expect("magic", 0, magic.into(), MAGIC.into())?;
        let major_version = reader.u16("major_version")?;
        let minor_version = reader.u16("minor_version")?;
        if (major_version, minor_version) != (MAJOR_VERSION, MINOR_VERSION) {
            let rest = reader.take(reader.remaining(), "the file")?;
            return Ok(Self {
                major_version,
                data: ShaderData::Unknown {
                    version: minor_version,
                    bytes: rest.to_vec(),
                },
            });
        }
        let effect = Effect::read(&mut reader, bytes, layout)?;
        Ok(Self {
            major_version,
            data: ShaderData::V33(effect),
        })
    }

    fn write_file(&self, layout: Layout) -> Result<Vec<u8>, Error> {
        let mut writer = Writer::default();
        writer.u32(MAGIC);
        writer.u16(self.major_version);
        match &self.data {
            ShaderData::V33(effect) => {
                if self.major_version != MAJOR_VERSION {
                    return Err(Error::Invalid {
                        what: "major_version",
                        why: "version 33's layout is that of major version 0x4035",
                    });
                }
                writer.u16(MINOR_VERSION);
                effect.write(&mut writer, layout)?;
            }
            ShaderData::Unknown { version, bytes } => {
                if (self.major_version, *version) == (MAJOR_VERSION, MINOR_VERSION) {
                    return Err(crate::core::KNOWN_VERSION);
                }
                writer.u16(*version);
                writer.bytes.extend_from_slice(bytes);
            }
        }
        Ok(writer.bytes)
    }
}

impl Effect {
    fn read(reader: &mut Reader<'_>, bytes: &[u8], layout: Layout) -> Result<Self, Error> {
        let shader_version = reader.u32("shader_version")?;
        let object_num = reader.u32("object_num")?;
        let pool_at = reader.word(layout, "string_pool")?;
        let count =
            usize::try_from(object_num).map_err(|_| Error::Overflow { what: "object_num" })?;
        let mut offsets = Vec::with_capacity(count.min(reader.remaining()));
        for _ in 0..count {
            offsets.push(reader.word(layout, "pobjects")?);
        }
        let pool_start = usize::try_from(pool_at).unwrap_or(usize::MAX);
        let pool = Pool::new(bytes.get(pool_start..).ok_or(Error::Truncated {
            what: "the string pool",
            at: pool_start,
        })?);
        let index = pool.index();
        let ends = object_ends(&offsets, pool_at);
        let fill = first_padding(bytes, &offsets, layout);
        let place = records::Place {
            layout,
            pool: &pool,
            index: &index,
            fill,
        };
        let mut objects = Vec::with_capacity(offsets.len());
        for (slot, offset) in offsets.iter().enumerate() {
            if *offset == 0 {
                objects.push(None);
                continue;
            }
            let at = reader.at();
            expect(
                "an object's offset",
                0x10 + layout.pointer_width() * (slot + 1),
                *offset,
                wide(at),
            )?;
            let end = usize::try_from(ends[slot]).unwrap_or(usize::MAX);
            let object = read_object(reader, end, place)?;
            objects.push(Some(object));
        }
        expect("string_pool", 0x10, pool_at, wide(reader.at()))?;
        reader.take(reader.remaining(), "the string pool")?;
        Ok(Self {
            shader_version,
            objects,
            string_pool: pool.bytes().to_vec(),
            fill,
        })
    }

    fn write(&self, writer: &mut Writer, layout: Layout) -> Result<(), Error> {
        let mut pool = pool::Builder::new(&self.string_pool);
        let out = records::Out {
            layout,
            fill: self.fill,
        };
        writer.u32(self.shader_version);
        let count = Writer::len32(self.objects.len(), "object_num")?;
        writer.u32(count);
        let width = layout.pointer_width();
        let table = writer.bytes.len();
        writer.zeros(width * (self.objects.len() + 1));
        let mut offsets = Vec::with_capacity(self.objects.len());
        for object in &self.objects {
            match object {
                None => offsets.push(0),
                Some(object) => {
                    offsets.push(wide(writer.bytes.len()));
                    write_object(writer, object, out, &mut pool)?;
                }
            }
        }
        let pool_at = wide(writer.bytes.len());
        writer.bytes.extend_from_slice(pool.bytes());
        let mut header = Writer::default();
        header.word(pool_at, layout, "string_pool")?;
        for offset in offsets {
            header.word(offset, layout, "pobjects")?;
        }
        writer.bytes[table..table + header.bytes.len()].copy_from_slice(&header.bytes);
        Ok(())
    }
}

/// The PS4 layout's padding value: the word after the first object's `hash`; 0 in the PC
/// layout or a file with no object.
fn first_padding(bytes: &[u8], offsets: &[u64], layout: Layout) -> u32 {
    let first = offsets.iter().find(|offset| **offset != 0);
    let at = first.and_then(|offset| usize::try_from(*offset).ok());
    match (layout, at.and_then(|at| bytes.get(at + 0x1c..at + 0x20))) {
        (Layout::Ps4, Some(word)) => u32::from_le_bytes([word[0], word[1], word[2], word[3]]),
        _ => 0,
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

/// The fields of `nDraw::OBJECT` but its name pointers.
struct ObjectHeader {
    kind: u8,
    attr: u16,
    annotation_num: u16,
    sindex: u16,
    index: u16,
    hash: u32,
    annotations: u64,
}

fn read_object(
    reader: &mut Reader<'_>,
    end: usize,
    place: records::Place<'_, '_>,
) -> Result<Object, Error> {
    let records::Place {
        layout,
        pool,
        index,
        fill,
    } = place;
    let at = reader.at();
    let name = pool.name(reader, layout, index, "an object's name")?;
    let sname = pool.name(reader, layout, index, "an object's sname")?;
    let bits = reader.u32("an object's type, attr and annotation_num")?;
    let slots = reader.u32("an object's sindex and index")?;
    let hash = reader.u32("an object's hash")?;
    if layout == Layout::Ps4 {
        records::read_padding(reader, fill, "an object's padding")?;
    }
    let header = ObjectHeader {
        kind: crate::stream::narrow(crate::stream::bits(bits, 0, 6)),
        attr: crate::stream::narrow(crate::stream::bits(bits, 6, 16)),
        annotation_num: crate::stream::narrow(crate::stream::bits(bits, 22, 10)),
        sindex: crate::stream::narrow(crate::stream::bits(slots, 0, 16)),
        index: crate::stream::narrow(crate::stream::bits(slots, 16, 16)),
        hash,
        annotations: reader.word(layout, "an object's annotations")?,
    };
    let plain = header.annotation_num == 0 && header.annotations == 0;

    let body = match header.kind {
        INPUTLAYOUT if plain => ObjectBody::InputLayout(InputLayout::read(reader, place)?),
        CBUFFER if plain => ObjectBody::ConstantBuffer(ConstantBuffer::read(reader, place)?),
        _ => {
            let length = end.checked_sub(reader.at()).ok_or(Error::Truncated {
                what: "an object",
                at,
            })?;
            ObjectBody::Kept(Kept {
                layout,
                at: wide(at),
                annotation_num: header.annotation_num,
                annotations: header.annotations,
                bytes: reader.take(length, "an object")?.to_vec(),
            })
        }
    };
    if reader.at() != end {
        return Err(Error::Invalid {
            what: "an object",
            why: "it ends before the next object starts",
        });
    }
    Ok(Object {
        name,
        sname,
        kind: header.kind,
        attr: header.attr,
        sindex: header.sindex,
        index: header.index,
        hash: header.hash,
        body,
    })
}

fn write_object(
    writer: &mut Writer,
    object: &Object,
    out: records::Out,
    pool: &mut pool::Builder,
) -> Result<(), Error> {
    let records::Out { layout, fill } = out;
    let at = wide(writer.bytes.len());
    let (annotation_num, annotations) = match &object.body {
        ObjectBody::Kept(kept) => {
            if kept.at != at || kept.layout != layout {
                return Err(KEPT_MOVED);
            }
            (kept.annotation_num, kept.annotations)
        }
        ObjectBody::InputLayout(_) | ObjectBody::ConstantBuffer(_) => (0, 0),
    };
    let expected = match &object.body {
        ObjectBody::InputLayout(_) => Some(INPUTLAYOUT),
        ObjectBody::ConstantBuffer(_) => Some(CBUFFER),
        ObjectBody::Kept(_) => None,
    };
    if expected.is_some_and(|kind| kind != object.kind) {
        return Err(Error::Invalid {
            what: "an object's type",
            why: "it is not the kind its body is",
        });
    }
    pool.write_name(writer, object.name.as_ref(), layout, "an object's name")?;
    pool.write_name(writer, object.sname.as_ref(), layout, "an object's sname")?;
    let bits = crate::stream::pack(object.kind.into(), 0, 6, "an object's type")?
        | crate::stream::pack(object.attr.into(), 6, 16, "an object's attr")?
        | crate::stream::pack(annotation_num.into(), 22, 10, "an object's annotation_num")?;
    writer.u32(bits);
    writer.u32(u32::from(object.sindex) | (u32::from(object.index) << 16));
    writer.u32(object.hash);
    if layout == Layout::Ps4 {
        writer.u32(fill);
    }
    writer.word(annotations, layout, "an object's annotations")?;
    match &object.body {
        ObjectBody::InputLayout(input) => input.write(writer, out, pool),
        ObjectBody::ConstantBuffer(buffer) => buffer.write(writer, out, pool),
        ObjectBody::Kept(kept) => {
            writer.bytes.extend_from_slice(&kept.bytes);
            Ok(())
        }
    }
}

impl FieldTable for Shader {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        fields::effect(layout)
    }
}

impl Resource for Shader {
    const CLASS: &'static str = "rShader2";
    const EXTENSION: &'static str = "mfx";
    const PS4: Ps4Route = Ps4Route::Direct;
    const SEASON2_VERSION: Option<u32> = Some(crate::core::version16(MINOR_VERSION));

    fn parse(bytes: &[u8], ctx: Ctx) -> Result<Parsed<Self>, Error> {
        Ok(Parsed::whole(Self::read_file(bytes, ctx.layout)?, bytes))
    }

    fn emit(&self, ctx: Ctx) -> Result<Vec<u8>, Error> {
        self.write_file(ctx.layout)
    }

    fn version_status(&self) -> VersionStatus {
        match &self.data {
            ShaderData::V33(_) => VersionStatus::Season2,
            ShaderData::Unknown { version, .. } => VersionStatus::Unknown((*version).into()),
        }
    }
}
