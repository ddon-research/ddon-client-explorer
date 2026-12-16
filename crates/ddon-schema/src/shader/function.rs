//! A function (`nDraw::FUNCTION`, `nDrawShader.h`), read field by field in the PC layout, and
//! its object and dependency lists read from and written back into the bytes a kept function
//! holds.
//!
//! After the `nDraw::OBJECT`, a function holds three words of bit fields: `argument_num:8`,
//! `local_num:12` and `immediate_num:12`; `object_num:10`, `depend_num:9`, `direct_call:1`,
//! `attrtype:4` and `attrcount:8`; then the tessellation word. In the PS4 layout a word of
//! padding follows. Then five pointers: `locals`, `immediates`, `pstatement`, `objects` and
//! `depends`, file offsets.
//!
//! In the PC layout (`rShader2::load`, `rShader2::mapVariables`, `rShader2::mapStatement`) the
//! return variable (`ret`, with its own annotations and initial values) follows the pointers,
//! then `locals`, `immediates`, `objects` (aligned to 4 bytes), `depends` (aligned to 4
//! bytes), the statement tree at `pstatement` (0 for none), and the object's annotations; the
//! four list pointers hold their place in the stream even when empty.
//!
//! `sShader2::initObjectTable` splits a function's `depends` into the functions among them and
//! the other objects, each in the list's order.

use super::flat::Annotations;
use super::pool::{self, Builder, Pool};
use super::records::{Out, Place};
use super::statement::{Attribute, Reader, Statement};
use super::statement_codec;
use super::{
    Effect, FUNCTION, Kept, Object, ObjectBody, STRUCT, Variable, count_at, expect_at, position,
    seek,
};
use crate::core::{Align, Bits, ReadContext, bit_field, model, pack_bits, refused};
use crate::{Error, Layout, wide};
use binrw::{BinRead, BinResult, BinWrite};
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom, Write};

/// The refusal of an object that is not a function kept as bytes.
pub const NOT_A_FUNCTION: Error = Error::Invalid {
    what: "an object",
    why: "it is not a function kept as bytes",
};

/// The refusal of a function whose lists lie outside its object's bytes.
pub const FUNCTION_LIST_OUTSIDE: Error = Error::Invalid {
    what: "a function's objects or depends",
    why: "the list lies outside the bytes its object is kept as",
};

/// The refusal of a function list written back at another length.
pub const FUNCTION_LIST_LENGTH: Error = Error::Invalid {
    what: "a function's objects or depends",
    why: "a list is written back in place, at the length it was read at",
};

/// A function's lists of object indexes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    /// `objects`, `object_num` of them.
    pub objects: Vec<u16>,
    /// `depends`, `depend_num` of them.
    pub depends: Vec<u16>,
}

/// `nDraw::OBJECT`'s width in `layout`: where a kept object's bytes start.
const fn object_width(layout: Layout) -> u64 {
    match layout {
        Layout::Pc => 0x18,
        Layout::Ps4 => 0x28,
    }
}

/// Where a function's pointers start in its kept bytes: after the three words of bit fields,
/// and in the PS4 layout their padding.
const fn pointers(layout: Layout) -> usize {
    match layout {
        Layout::Pc => 0xc,
        Layout::Ps4 => 0x10,
    }
}

/// The `objects` pointer's place among the pointers.
const OBJECTS: usize = 3;
/// The `depends` pointer's place among the pointers.
const DEPENDS: usize = 4;

/// Where a list of `count` indexes lies in `kept`'s bytes: from the pointer at `slot`.
fn list_range(kept: &Kept, slot: usize, count: usize) -> Result<std::ops::Range<usize>, Error> {
    if count == 0 {
        return Ok(0..0);
    }
    let width = kept.layout.pointer_width();
    let at = pointers(kept.layout) + slot * width;
    let pointer = kept
        .bytes
        .get(at..at + width)
        .ok_or(FUNCTION_LIST_OUTSIDE)?;
    let mut word = [0; 8];
    word[..width].copy_from_slice(pointer);
    let start = u64::from_le_bytes(word)
        .checked_sub(kept.at + object_width(kept.layout))
        .ok_or(FUNCTION_LIST_OUTSIDE)?;
    let start = usize::try_from(start).map_err(|_| FUNCTION_LIST_OUTSIDE)?;
    let end = start.checked_add(2 * count).ok_or(FUNCTION_LIST_OUTSIDE)?;
    if end > kept.bytes.len() {
        return Err(FUNCTION_LIST_OUTSIDE);
    }
    Ok(start..end)
}

/// The function's `object_num` and `depend_num`.
fn counts(kept: &Kept) -> Result<(usize, usize), Error> {
    let word = kept.bytes.get(4..8).ok_or(FUNCTION_LIST_OUTSIDE)?;
    let word = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
    Ok((bit_field(word, 0, 10), bit_field(word, 10, 9)))
}

/// The function kept as `object`'s bytes.
fn kept_function(object: &Object) -> Result<&Kept, Error> {
    match &object.body {
        ObjectBody::Kept(kept) if object.kind == FUNCTION => Ok(kept),
        _ => Err(NOT_A_FUNCTION),
    }
}

impl Object {
    /// The function's object and dependency lists. Refused for another kind, and where a list
    /// lies outside the object's bytes.
    pub fn function(&self) -> Result<Function, Error> {
        if let ObjectBody::Function(function) = &self.body {
            return Ok(Function {
                objects: function.objects.clone(),
                depends: function.depends.clone(),
            });
        }
        let kept = kept_function(self)?;
        let (object_num, depend_num) = counts(kept)?;
        let read = |slot, count| -> Result<Vec<u16>, Error> {
            let range = list_range(kept, slot, count)?;
            Ok(kept.bytes[range]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .collect())
        };
        Ok(Function {
            objects: read(OBJECTS, object_num)?,
            depends: read(DEPENDS, depend_num)?,
        })
    }

    /// Writes `function`'s lists back into the object, each in its place. Refused for another
    /// kind, and for a list of another length than the one the object holds.
    pub fn set_function(&mut self, function: &Function) -> Result<(), Error> {
        if let ObjectBody::Function(held) = &mut self.body {
            if function.objects.len() != held.objects.len()
                || function.depends.len() != held.depends.len()
            {
                return Err(FUNCTION_LIST_LENGTH);
            }
            held.objects.clone_from(&function.objects);
            held.depends.clone_from(&function.depends);
            return Ok(());
        }
        let kept = kept_function(self)?;
        let (object_num, depend_num) = counts(kept)?;
        if function.objects.len() != object_num || function.depends.len() != depend_num {
            return Err(FUNCTION_LIST_LENGTH);
        }
        let ranges = [
            (list_range(kept, OBJECTS, object_num)?, &function.objects),
            (list_range(kept, DEPENDS, depend_num)?, &function.depends),
        ];
        let ObjectBody::Kept(kept) = &mut self.body else {
            return Err(NOT_A_FUNCTION);
        };
        for (range, list) in ranges {
            let bytes: Vec<u8> = list.iter().flat_map(|index| index.to_le_bytes()).collect();
            kept.bytes[range].copy_from_slice(&bytes);
        }
        Ok(())
    }
}

/// A function (`nDraw::FUNCTION`) read field by field in the PC layout.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionObject {
    /// `direct_call`, 1 bit.
    pub direct_call: bool,
    /// `attrtype:4` and `attrcount:8`.
    pub attribute: Attribute,
    /// The tessellation header word (`nDraw::FUNCTION`), as read.
    pub tessellation: u32,
    pub body: FunctionBody,
    /// `objects`, `object_num` of them.
    pub objects: Vec<u16>,
    /// `depends`, `depend_num` of them.
    pub depends: Vec<u16>,
    /// The object's annotations.
    pub annotations: Vec<Variable>,
}

/// The refusal of a file offset past 32 bits in the PC layout.
const FAR: Error = Error::Invalid {
    what: "a file offset",
    why: "it does not fit the PC layout's 32 bits",
};

fn read_u16_list<R: Read + Seek>(reader: &mut R, count: usize) -> BinResult<Vec<u16>> {
    let mut list = Vec::with_capacity(count);
    for _ in 0..count {
        list.push(u16::read_le(reader)?);
    }
    Ok(list)
}

impl FunctionObject {
    /// The function from the reader's position, in the PC layout; `annotations` is the object's
    /// `annotation_num` and its offset.
    pub(super) fn read<R: Read + Seek>(
        reader: &mut R,
        annotations: Annotations,
        place: Place<'_, '_>,
    ) -> BinResult<Self> {
        let word0 = u32::read_le(reader)?;
        let word1 = u32::read_le(reader)?;
        let tessellation = u32::read_le(reader)?;
        let ptr_base = position(reader)?;
        let locals_ptr = u64::from(u32::read_le(reader)?);
        let immediates_ptr = u64::from(u32::read_le(reader)?);
        let statement_ptr = u64::from(u32::read_le(reader)?);
        let objects_ptr = u64::from(u32::read_le(reader)?);
        let depends_ptr = u64::from(u32::read_le(reader)?);
        let ret = Variable::read_list(reader, place, 1)?
            .pop()
            .ok_or_else(|| refused(ptr_base, FUNCTION_LIST_OUTSIDE))?;
        let local_num: usize = bit_field(word0, 8, 12);
        let immediate_num: usize = bit_field(word0, 20, 12);
        let object_num: usize = bit_field(word1, 0, 10);
        let depend_num: usize = bit_field(word1, 10, 9);
        expect_at(
            "a function's locals",
            ptr_base,
            locals_ptr,
            position(reader)?,
        )?;
        let locals = Variable::read_list(reader, place, local_num)?;
        expect_at(
            "a function's immediates",
            ptr_base + 4,
            immediates_ptr,
            position(reader)?,
        )?;
        let mut immediates = Vec::with_capacity(immediate_num);
        for _ in 0..immediate_num {
            immediates.push(u32::read_le(reader)?);
        }
        expect_at(
            "a function's objects",
            ptr_base + 12,
            objects_ptr,
            position(reader)?,
        )?;
        let objects = read_u16_list(reader, object_num)?;
        Align::<4>::read_le(reader)?;
        expect_at(
            "a function's depends",
            ptr_base + 16,
            depends_ptr,
            position(reader)?,
        )?;
        let depends = read_u16_list(reader, depend_num)?;
        Align::<4>::read_le(reader)?;
        let statement = if statement_ptr == 0 {
            None
        } else {
            expect_at(
                "a function's statement",
                ptr_base + 8,
                statement_ptr,
                position(reader)?,
            )?;
            Some(statement_codec::read_statement(reader, 0)?)
        };
        Ok(Self {
            direct_call: bit_field::<u8>(word1, 19, 1) != 0,
            attribute: Attribute {
                kind: bit_field(word1, 20, 4),
                count: bit_field(word1, 24, 8),
            },
            tessellation,
            body: FunctionBody {
                arguments: bit_field(word0, 0, 8),
                ret,
                locals,
                immediates,
                statement,
            },
            objects,
            depends,
            annotations: annotations.read(reader, place)?,
        })
    }

    /// Writes the function; the offset its object's annotations are written at, 0 for none.
    pub(super) fn write<W: Write + Seek>(
        &self,
        writer: &mut W,
        out: Out,
        pool: &mut Builder,
    ) -> BinResult<u64> {
        let (word0, word1) = self.header_words(writer)?;
        word0.write_le(writer)?;
        word1.write_le(writer)?;
        self.tessellation.write_le(writer)?;
        let ptr_base = position(writer)?;
        for _ in 0..5 {
            0u32.write_le(writer)?;
        }
        Variable::write_list(std::slice::from_ref(&self.body.ret), writer, out, pool)?;
        let locals_at = position(writer)?;
        Variable::write_list(&self.body.locals, writer, out, pool)?;
        let immediates_at = position(writer)?;
        for word in &self.body.immediates {
            word.write_le(writer)?;
        }
        let objects_at = write_aligned_u16_list(writer, &self.objects)?;
        let depends_at = write_aligned_u16_list(writer, &self.depends)?;
        let statement_at = match &self.body.statement {
            None => 0,
            Some(statement) => {
                let at = position(writer)?;
                statement_codec::write_statement(writer, statement)?;
                at
            }
        };
        let annotations_at = if self.annotations.is_empty() {
            0
        } else {
            position(writer)?
        };
        Variable::write_list(&self.annotations, writer, out, pool)?;
        patch_pointers(
            writer,
            ptr_base,
            [
                locals_at,
                immediates_at,
                statement_at,
                objects_at,
                depends_at,
            ],
        )?;
        Ok(annotations_at)
    }

    fn header_words<W: Write + Seek>(&self, writer: &mut W) -> BinResult<(u32, u32)> {
        let here = position(writer)?;
        let local_num: u16 = count_at(writer, self.body.locals.len(), "a function's local_num")?;
        let immediate_num: u16 = count_at(
            writer,
            self.body.immediates.len(),
            "a function's immediate_num",
        )?;
        let object_num: u16 = count_at(writer, self.objects.len(), "a function's object_num")?;
        let depend_num: u16 = count_at(writer, self.depends.len(), "a function's depend_num")?;
        let word0 = pack_bits(&[
            Bits {
                name: "a function's argument_num",
                value: self.body.arguments.into(),
                width: 8,
            },
            Bits {
                name: "a function's local_num",
                value: local_num.into(),
                width: 12,
            },
            Bits {
                name: "a function's immediate_num",
                value: immediate_num.into(),
                width: 12,
            },
        ])
        .map_err(|error| refused(here, error))?;
        let word1 = pack_bits(&[
            Bits {
                name: "a function's object_num",
                value: object_num.into(),
                width: 10,
            },
            Bits {
                name: "a function's depend_num",
                value: depend_num.into(),
                width: 9,
            },
            Bits {
                name: "a function's direct_call",
                value: self.direct_call.into(),
                width: 1,
            },
            Bits {
                name: "a function's attrtype",
                value: self.attribute.kind.into(),
                width: 4,
            },
            Bits {
                name: "a function's attrcount",
                value: self.attribute.count.into(),
                width: 8,
            },
        ])
        .map_err(|error| refused(here, error))?;
        Ok((word0, word1))
    }
}

fn write_aligned_u16_list<W: Write + Seek>(writer: &mut W, list: &[u16]) -> BinResult<u64> {
    let at = position(writer)?;
    for index in list {
        index.write_le(writer)?;
    }
    Align::<4>.write_le(writer)?;
    Ok(at)
}

fn patch_pointers<W: Write + Seek>(
    writer: &mut W,
    ptr_base: u64,
    pointers: [u64; 5],
) -> BinResult<()> {
    let end = position(writer)?;
    seek(writer, ptr_base)?;
    for (slot, pointer) in pointers.into_iter().enumerate() {
        let at = ptr_base + wide(4 * slot);
        let word = u32::try_from(pointer).map_err(|_| refused(at, FAR))?;
        word.write_le(writer)?;
    }
    seek(writer, end)
}

/// What a function computes: its arguments, locals, return value, immediates and statements.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionBody {
    /// `argument_num`: the first locals are the arguments.
    pub arguments: u8,
    /// `ret`, the return value's type.
    pub ret: Variable,
    /// `locals`, `local_num` of them, the arguments first.
    pub locals: Vec<Variable>,
    /// `immediates`, `immediate_num` 32-bit words the expressions' constants are read from.
    pub immediates: Vec<u32>,
    /// `pstatement`: the body, `None` where the pointer is 0.
    pub statement: Option<Statement>,
}

/// The function's `argument_num`, `local_num` and `immediate_num`.
struct BodyCounts {
    arguments: u8,
    locals: usize,
    immediates: usize,
}

fn body_counts(kept: &Kept) -> Result<BodyCounts, Error> {
    let word = kept.bytes.get(..4).ok_or(FUNCTION_LIST_OUTSIDE)?;
    let word = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
    Ok(BodyCounts {
        arguments: bit_field(word, 0, 8),
        locals: bit_field(word, 8, 12),
        immediates: bit_field(word, 20, 12),
    })
}

/// The `locals` pointer's place among the pointers.
const LOCALS: usize = 0;
/// The `immediates` pointer's place among the pointers.
const IMMEDIATES: usize = 1;
/// The `pstatement` pointer's place among the pointers.
const PSTATEMENT: usize = 2;
/// `ret`'s place: after the five pointers.
const RET: usize = 5;

impl Effect {
    /// Every function's body, by its index in the object table; each one refused alone where
    /// its bytes do not read.
    pub fn function_bodies(&self) -> BTreeMap<usize, Result<FunctionBody, Error>> {
        let bytes = pool::bytes(&self.string_pool);
        let pool = Pool::new(&bytes);
        let index = pool.index();
        let mut bodies = BTreeMap::new();
        for (slot, object) in self.objects.iter().enumerate() {
            let Some(object) = object else { continue };
            if let ObjectBody::Function(function) = &object.body {
                bodies.insert(slot, Ok(function.body.clone()));
                continue;
            }
            let Ok(kept) = kept_function(object) else {
                continue;
            };
            let place = Place {
                ctx: ReadContext::of_layout(kept.layout),
                pool: &pool,
                index: &index,
                fill: self.fill,
            };
            bodies.insert(slot, function_body(kept, place));
        }
        bodies
    }

    /// Each `(target_slot, reference_fn)` pair in the object table where `reference_fn`'s
    /// return variable carries a `"ReferenceFunction"` annotation naming `target_slot`.
    pub fn reference_functions(&self) -> Vec<(usize, usize)> {
        let by_name: BTreeMap<&[u8], usize> = self
            .objects
            .iter()
            .enumerate()
            .filter_map(|(idx, obj)| {
                let obj = obj.as_ref().filter(|o| o.kind == FUNCTION)?;
                let name = obj.name.as_ref()?;
                Some((name.as_bytes(), idx))
            })
            .collect();
        let bytes = pool::bytes(&self.string_pool);
        let pool = Pool::new(&bytes);
        let index = pool.index();
        let mut refs = Vec::new();
        for (fn_idx, object) in self.objects.iter().enumerate() {
            let Some(object) = object.as_ref().filter(|o| o.kind == FUNCTION) else {
                continue;
            };
            let kept_anns;
            let ret_annotations = match &object.body {
                ObjectBody::Function(function) => &function.body.ret.annotations,
                ObjectBody::Kept(kept) => {
                    let place = Place {
                        ctx: ReadContext::of_layout(kept.layout),
                        pool: &pool,
                        index: &index,
                        fill: self.fill,
                    };
                    let Ok(body) = function_body(kept, place) else {
                        continue;
                    };
                    kept_anns = body.ret.annotations;
                    &kept_anns
                }
                _ => continue,
            };
            for ann in ret_annotations {
                if ann
                    .name
                    .as_ref()
                    .is_none_or(|name| name.as_bytes() != b"ReferenceFunction")
                {
                    continue;
                }
                let Some(&offset) = ann.initial_values.as_ref().and_then(|vals| vals.first())
                else {
                    continue;
                };
                let Ok(start) = usize::try_from(offset) else {
                    continue;
                };
                let Some(rest) = bytes.get(start..) else {
                    continue;
                };
                let Some(len) = rest.iter().position(|&b| b == 0) else {
                    continue;
                };
                if let Some(&target_slot) = by_name.get(&rest[..len]) {
                    refs.push((target_slot, fn_idx));
                }
            }
        }
        refs
    }
}

impl Effect {
    /// Each structure's members (`nDraw::STRUCT`: `size:10`, `member_num:12`, `rcount:10`, on
    /// the PS4 a word of padding, then `members`), by the structure's index in the object
    /// table; a structure whose members do not read is left out.
    pub(super) fn struct_members(&self) -> BTreeMap<usize, Vec<Variable>> {
        let bytes = pool::bytes(&self.string_pool);
        let pool = Pool::new(&bytes);
        let index = pool.index();
        let mut structures = BTreeMap::new();
        for (slot, object) in self.objects.iter().enumerate() {
            let Some(object) = object else { continue };
            if let ObjectBody::Structure(structure) = &object.body {
                structures.insert(slot, structure.members.clone());
                continue;
            }
            let ObjectBody::Kept(kept) = &object.body else {
                continue;
            };
            if object.kind != STRUCT {
                continue;
            }
            let place = Place {
                ctx: ReadContext::of_layout(kept.layout),
                pool: &pool,
                index: &index,
                fill: self.fill,
            };
            if let Ok(members) = struct_members(kept, place) {
                structures.insert(slot, members);
            }
        }
        structures
    }
}

fn struct_members(kept: &Kept, place: Place<'_, '_>) -> Result<Vec<Variable>, Error> {
    let word = kept.bytes.get(..4).ok_or(FUNCTION_LIST_OUTSIDE)?;
    let word = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
    let count: usize = bit_field(word, 10, 12);
    let reader = Reader::new(kept, kept.at + object_width(kept.layout));
    let at = match kept.layout {
        Layout::Pc => 4,
        Layout::Ps4 => 8,
    };
    let members = reader.pointer(at, "a structure's members")?;
    list_start(kept, members, count * variable_width(kept.layout))?;
    let mut file = AtFileOffsets {
        kept,
        position: members,
    };
    Ok(Variable::read_list(&mut file, place, count)?)
}

/// The body of the function kept as `kept`.
fn function_body(kept: &Kept, place: Place<'_, '_>) -> Result<FunctionBody, Error> {
    let counts = body_counts(kept)?;
    let reader = Reader::new(kept, kept.at + object_width(kept.layout));
    let width = kept.layout.pointer_width();
    let slot = |index: usize| pointers(kept.layout) + index * width;
    let mut file = AtFileOffsets {
        kept,
        position: kept.at + object_width(kept.layout) + wide(slot(RET)),
    };
    let ret = Variable::read_list(&mut file, place, 1)?
        .pop()
        .ok_or(FUNCTION_LIST_OUTSIDE)?;
    let record = variable_width(kept.layout);
    let locals_pointer = reader.pointer(slot(LOCALS), "locals")?;
    list_start(kept, locals_pointer, counts.locals * record)?;
    file.position = locals_pointer;
    let locals = Variable::read_list(&mut file, place, counts.locals)?;
    let immediates_at = list_start(
        kept,
        reader.pointer(slot(IMMEDIATES), "immediates")?,
        4 * counts.immediates,
    )?;
    let immediates = kept.bytes[immediates_at..immediates_at + 4 * counts.immediates]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect();
    let statement = match reader.pointer(slot(PSTATEMENT), "pstatement")? {
        0 => None,
        pointer => Some(reader.statement(pointer, 0)?),
    };
    Ok(FunctionBody {
        arguments: counts.arguments,
        ret,
        locals,
        immediates,
        statement,
    })
}

/// A function's kept bytes read at the file offsets they were read from, so the records'
/// pointers compare with the reader's position.
struct AtFileOffsets<'k> {
    kept: &'k Kept,
    position: u64,
}

impl AtFileOffsets<'_> {
    const fn base(&self) -> u64 {
        self.kept.at + object_width(self.kept.layout)
    }
}

impl Read for AtFileOffsets<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let start = self
            .position
            .checked_sub(self.base())
            .and_then(|start| usize::try_from(start).ok())
            .unwrap_or(usize::MAX);
        let rest = self.kept.bytes.get(start..).unwrap_or_default();
        let count = rest.len().min(buf.len());
        buf[..count].copy_from_slice(&rest[..count]);
        self.position += wide(count);
        Ok(count)
    }
}

impl Seek for AtFileOffsets<'_> {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let end = self.base() + wide(self.kept.bytes.len());
        let target = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::Current(by) => self.position.checked_add_signed(by),
            SeekFrom::End(by) => end.checked_add_signed(by),
        };
        self.position = target.ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "seek before the start")
        })?;
        Ok(self.position)
    }
}

/// `nDraw::VARIABLE`'s width in `layout`.
const fn variable_width(layout: Layout) -> usize {
    match layout {
        Layout::Pc => 0x1c,
        Layout::Ps4 => 0x30,
    }
}

/// Where a list of `length` bytes at file offset `pointer` starts in the kept bytes.
fn list_start(kept: &Kept, pointer: u64, length: usize) -> Result<usize, Error> {
    if length == 0 {
        return Ok(0);
    }
    let start = pointer
        .checked_sub(kept.at + object_width(kept.layout))
        .and_then(|start| usize::try_from(start).ok())
        .ok_or(FUNCTION_LIST_OUTSIDE)?;
    let end = start.checked_add(length).ok_or(FUNCTION_LIST_OUTSIDE)?;
    if end > kept.bytes.len() {
        return Err(FUNCTION_LIST_OUTSIDE);
    }
    Ok(start)
}
