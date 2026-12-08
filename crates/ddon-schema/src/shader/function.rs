//! A function's object and dependency lists (`nDraw::FUNCTION`, `nDrawShader.h`), read from
//! and written back into the bytes its object is kept as.
//!
//! After the `nDraw::OBJECT`, a function holds three words of bit fields: `argument_num:8`,
//! `local_num:12` and `immediate_num:12`; `object_num:10`, `depend_num:9`, `direct_call:1`,
//! `attrtype:4` and `attrcount:8`; then the tessellation fields. In the PS4 layout a word of
//! padding follows. Then five pointers: `locals`, `immediates`, `pstatement`, `objects` and
//! `depends`, file offsets. `objects` points at `object_num` and `depends` at `depend_num`
//! object indexes (`u16`), each an index into the effect file's table.
//!
//! `sShader2::initObjectTable` splits a function's `depends` into the functions among them and
//! the other objects, each in the list's order.

use super::pool::{self, Pool};
use super::records::Place;
use super::statement::{Reader, Statement};
use super::{Effect, FUNCTION, Kept, Object, ObjectBody, STRUCT, Variable};
use crate::core::{ReadContext, bit_field};
use crate::{Error, Layout, wide};
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};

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

    /// Writes `function`'s lists back into the object's bytes, each in its place. Refused for
    /// another kind, and for a list of another length than the one the object holds.
    pub fn set_function(&mut self, function: &Function) -> Result<(), Error> {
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

/// What a function computes: its arguments, locals, return value, immediates and statements.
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
            let Some(Ok(kept)) = object.as_ref().map(kept_function) else {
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
