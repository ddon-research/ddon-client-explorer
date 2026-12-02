//! A montage's part selection and hide words, read from the data [`Montage`] keeps.
//!
//! The records come from `rDDOModelMontage.h`: `PARTS` is `{u16 no; u16 type; u32 group;
//! u32 flg}` (12 bytes), `MONTAGE` is `{u32 kind[8]; u32 id; s8 modelColor; s8 dummy[3]}`
//! (0x28 bytes), `mindex` is `montage_max` pointers to `MONTAGE`s (0 for none), and `hide` is
//! one `HIDE_INFO` word per `mindex` entry, `montage_max` words.
//!
//! - `rDDOModelMontage::applyParts` picks the montage `mindex[no % montage_max]`, or
//!   `mindex[0]` when that is null, and applies nothing when both are null or `montage_num` is
//!   0.
//! - `rDDOModelMontage::applyCoreParts` walks `PARTS` in file order. It skips a part whose
//!   `type` is 0 or whose `no` this pass already hid. The byte `k = ((u8*)kind)[type]` hides
//!   the part when it is 255; otherwise the part is drawn when bit `k & 31` of `group` is set.
//! - `rDDOModelMontage::getHideInfo` takes `hide[no]` by the raw `no` and keeps the bits the
//!   montage's `modelType` may hide.

use super::{HEADER, Montage};
use crate::Error;
use std::collections::{BTreeMap, BTreeSet};

/// `sizeof(PARTS)`.
const PARTS_SIZE: usize = 12;
/// `sizeof(MONTAGE::kind)`: the bytes a part's `type` indexes.
const KIND_SIZE: usize = 32;
/// The `kind` byte that hides a part.
const HIDDEN: u8 = 255;

/// `rDDOModelMontage::PARTS`: one part of the model and the groups that draw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    /// `no`: the part number the model's primitives carry.
    pub no: u16,
    /// `type`: the `kind` byte that chooses the part, 0 for a part no montage changes.
    pub part_type: u16,
    /// `group`: the groups that draw the part, one bit each.
    pub group: u32,
    /// `flg`.
    pub flg: u32,
}

/// The part bits a montage pass writes: each part number it set, with whether it is drawn.
/// A part number it does not hold keeps the value it had.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PartBits(pub BTreeMap<u16, bool>);

impl PartBits {
    /// The value the pass wrote for part `no`, `None` where it wrote none.
    pub fn get(&self, no: u16) -> Option<bool> {
        self.0.get(&no).copied()
    }

    /// The part numbers the pass drew.
    pub fn drawn(&self) -> BTreeSet<u16> {
        self.0
            .iter()
            .filter_map(|(&no, &drawn)| drawn.then_some(no))
            .collect()
    }
}

/// The bits of `HIDE_INFO` a model of `model_type` may hide (`getHideInfo`); 0 for a type it
/// does not name.
pub const fn hide_mask(model_type: u32) -> u32 {
    match model_type {
        0 => 0xff,
        1 => 0x3340,
        2 => 0xf_8000,
        3 => 0x4600,
        4 => 0x8340,
        5 => 0x3_8000,
        6 => 0x1880,
        7 | 9 => 0x3_877f,
        _ => 0,
    }
}

impl Montage {
    /// The bytes of the data at `at` (an offset from the data's start), `len` long, `None`
    /// where they run past it.
    pub(super) fn bytes_at(&self, at: usize, len: usize) -> Option<&[u8]> {
        self.data.0.get(at..at.checked_add(len)?)
    }

    /// The `u32` at `at` in the data.
    fn word_at(&self, at: usize) -> Option<u32> {
        let bytes = self.bytes_at(at, 4)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    }

    /// `PARTS`, in file order: `parts_num` records from the `parts` offset.
    pub fn parts(&self) -> Result<Vec<Part>, Error> {
        let count =
            usize::try_from(self.parts_num).map_err(|_| Error::Overflow { what: "parts_num" })?;
        if count == 0 {
            return Ok(Vec::new());
        }
        let start = self.parts.0.map(widen).ok_or(Error::Invalid {
            what: "parts",
            why: "a null pointer with parts_num above 0",
        })?;
        let len = count.saturating_mul(PARTS_SIZE);
        let bytes = self.bytes_at(start, len).ok_or(Error::Truncated {
            what: "PARTS",
            at: start,
        })?;
        Ok(bytes
            .as_chunks::<PARTS_SIZE>()
            .0
            .iter()
            .map(|record| {
                let half = |at: usize| u16::from_le_bytes([record[at], record[at + 1]]);
                let word = |at: usize| {
                    u32::from_le_bytes([record[at], record[at + 1], record[at + 2], record[at + 3]])
                };
                Part {
                    no: half(0),
                    part_type: half(2),
                    group: word(4),
                    flg: word(8),
                }
            })
            .collect())
    }

    /// Where in the data the montage `applyParts` picks for `model_parts` starts: `mindex[n]`
    /// with `n = model_parts % montage_max`, or `mindex[0]` when that is null; `None` when
    /// `montage_num` is 0, both are null, or the pointer lies outside the data.
    pub(super) fn montage_at(&self, model_parts: u32) -> Option<usize> {
        if self.montage_num == 0 {
            return None;
        }
        let n = model_parts.checked_rem(self.montage_max)?;
        let mindex = widen(self.mindex.0?);
        let entry = |n: u32| self.word_at(mindex.checked_add(widen(n).checked_mul(4)?)?);
        let pointer = match entry(n)? {
            0 => entry(0)?,
            pointer => pointer,
        };
        let at = widen(pointer.checked_sub(u32::try_from(HEADER).ok()?)?);
        (pointer != 0 && self.bytes_at(at, KIND_SIZE).is_some()).then_some(at)
    }

    /// The `kind` bytes of the montage `applyParts` picks for `model_parts`, `None` when it
    /// picks none.
    pub fn montage(&self, model_parts: u32) -> Option<&[u8; 32]> {
        let at = self.montage_at(model_parts)?;
        self.bytes_at(at, KIND_SIZE)?.try_into().ok()
    }

    /// `getHideInfo(model_parts)`: `hide[model_parts]` masked by [`hide_mask`] of the
    /// montage's `modelType`; `None` past the `montage_max` words of the table, or without a
    /// table.
    pub fn hide(&self, model_parts: u32) -> Option<u32> {
        if model_parts >= self.montage_max {
            return None;
        }
        let at = widen(self.hide.0?).checked_add(widen(model_parts).checked_mul(4)?)?;
        Some(self.word_at(at)? & hide_mask(self.model_type))
    }

    /// The part bits `applyCoreParts` writes for `model_parts`: empty when `applyParts` picks
    /// no montage. A `type` whose byte lies past the data is refused.
    pub fn visible(&self, model_parts: u32) -> Result<PartBits, Error> {
        let mut bits = PartBits::default();
        let Some(at) = self.montage_at(model_parts) else {
            return Ok(bits);
        };
        let mut hidden = BTreeSet::new();
        for part in self.parts()? {
            if part.part_type == 0 || hidden.contains(&part.no) {
                continue;
            }
            let byte = at.checked_add(usize::from(part.part_type));
            let k = byte
                .and_then(|byte| self.data.0.get(byte))
                .ok_or(Error::Invalid {
                    what: "PARTS",
                    why: "a type names a byte past the data",
                })?;
            if *k == HIDDEN {
                hidden.insert(part.no);
                bits.0.insert(part.no, false);
            } else {
                bits.0.insert(part.no, (part.group >> (k & 31)) & 1 == 1);
            }
        }
        Ok(bits)
    }
}

/// A `u32` offset or count as an index: a `usize` holds it on every target this builds for.
pub(super) fn widen(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}
