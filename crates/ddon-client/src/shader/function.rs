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

use super::{FUNCTION, Kept, Object, ObjectBody};
use crate::core::bit_field;
use crate::{Error, Layout};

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
