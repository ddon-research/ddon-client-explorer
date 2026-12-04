//! A montage's part selection and hide words, read from the data [`Montage`] keeps, and the
//! per-part pass rDDOModelMontage and rDDOModelMontageEm share.
//!
//! The records come from `rDDOModelMontage.h` (and the same in `rDDOModelMontageEm.h`):
//! `PARTS` is `{u16 no; u16 type; u32 group; u32 flg}` (12 bytes), `MONTAGE` is
//! `{u32 kind[8]; u32 id; s8 modelColor; s8 dummy[3]}` (0x28 bytes), `mindex` is
//! `montage_max` pointers to `MONTAGE`s (0 for none), and `hide` is one `HIDE_INFO` word per
//! `mindex` entry, `montage_max` words.
//!
//! - `rDDOModelMontage::applyParts` picks the montage `mindex[no % montage_max]`, or
//!   `mindex[0]` when that is null, and applies nothing when both are null or `montage_num` is
//!   0. `rDDOModelMontageEm::applyMontage` picks it the same way.
//! - `rDDOModelMontage::applyCoreParts` and `rDDOModelMontageEm::applyCore` walk `PARTS` in
//!   file order ([`apply_parts`]). They skip a part whose `type` is 0 or whose `no` this pass
//!   already hid. The byte `k`, `kind`'s byte number `type`, hides the part when it is 255;
//!   otherwise the part's bit `k & 31` of `group` says whether the montage draws it.
//! - `rDDOModelMontage::getHideInfo` takes `hide[no]` by the raw `no` and keeps the bits the
//!   montage's `modelType` may hide.

use super::{HEADER, Montage};
use crate::Error;
use crate::core::{FieldTable, model};
use binrw::binrw;
use std::collections::{BTreeMap, BTreeSet};

/// `sizeof(PARTS)`.
const PARTS_SIZE: usize = 12;
/// `sizeof(MONTAGE::kind)`: the bytes a part's `type` indexes.
pub(crate) const KIND_SIZE: usize = 32;
/// The `kind` byte that hides a part.
const HIDDEN: u8 = 255;

/// `rDDOModelMontage::PARTS`: one part of the model and the groups that draw it.
#[derive(FieldTable)]
#[field_table(record = "PARTS")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    /// `no`: the part number the model's primitives carry.
    #[field(name = "no", member_offset = 0)]
    pub no: u16,
    /// `type`: the `kind` byte that chooses the part, 0 for a part no montage changes.
    #[field(name = "type", member_offset = 2)]
    pub part_type: u16,
    /// `group`: the groups that draw the part, one bit each.
    #[field(name = "group", member_offset = 4)]
    pub group: u32,
    /// `flg`.
    #[field(name = "flg", member_offset = 8)]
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

/// `rDDOModelMontageEm::PARTS_DISP`: how a montage pass writes a part's bit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartsDisp {
    /// `PARTS_SET`: the bit is whether the montage draws the part; a `kind` byte of 255 clears
    /// it and keeps later rows with the same `no` from writing it again.
    Set,
    /// `PARTS_ON`: a part the montage draws is set; the others keep their bit.
    On,
    /// `PARTS_OFF`: a part the montage draws is cleared; the others keep their bit.
    Off,
}

/// One montage's pass over `parts` with its `kind` bytes, writing `bits` as `disp` says. A
/// part whose `type` names a byte past the 32 `kind` bytes is refused.
pub(crate) fn apply_parts(
    parts: &[Part],
    kind: &[u8; KIND_SIZE],
    disp: PartsDisp,
    bits: &mut PartBits,
) -> Result<(), Error> {
    let mut hidden = BTreeSet::new();
    for part in parts {
        if part.part_type == 0 || hidden.contains(&part.no) {
            continue;
        }
        let k = *kind
            .get(usize::from(part.part_type))
            .ok_or(Error::Invalid {
                what: "PARTS",
                why: "a type of 32 or more, past the kind bytes",
            })?;
        if k == HIDDEN {
            if disp == PartsDisp::Set {
                hidden.insert(part.no);
                bits.0.insert(part.no, false);
            }
            continue;
        }
        let hit = (part.group >> (k & 31)) & 1 == 1;
        match (disp, hit) {
            (PartsDisp::Set, _) => {
                bits.0.insert(part.no, hit);
            }
            (PartsDisp::On, true) => {
                bits.0.insert(part.no, true);
            }
            (PartsDisp::Off, true) => {
                bits.0.insert(part.no, false);
            }
            (PartsDisp::On | PartsDisp::Off, false) => {}
        }
    }
    Ok(())
}

/// Where a montage file's `PARTS` and `mindex` lie in the data after its header.
pub(crate) struct Tables<'a> {
    /// The data after the header.
    pub(crate) data: &'a [u8],
    /// `sizeof(HEADER)`: the file offset the data starts at, which `mindex` entries count from.
    pub(crate) header: usize,
    /// `parts`, `parts_num`, `mindex` and `montage_max`.
    pub(crate) parts: Option<u32>,
    pub(crate) parts_num: u32,
    pub(crate) mindex: Option<u32>,
    pub(crate) montage_max: u32,
}

impl Tables<'_> {
    /// `PARTS`, in file order: `parts_num` records from the `parts` offset.
    pub(crate) fn parts(&self) -> Result<Vec<Part>, Error> {
        let count =
            usize::try_from(self.parts_num).map_err(|_| Error::Overflow { what: "parts_num" })?;
        if count == 0 {
            return Ok(Vec::new());
        }
        let start = self.parts.map(widen).ok_or(Error::Invalid {
            what: "parts",
            why: "a null pointer with parts_num above 0",
        })?;
        let len = count.saturating_mul(PARTS_SIZE);
        let bytes = start
            .checked_add(len)
            .and_then(|end| self.data.get(start..end))
            .ok_or(Error::Truncated {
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

    /// The `u32` at `at` in the data.
    fn word_at(&self, at: usize) -> Option<u32> {
        let bytes = self.data.get(at..at.checked_add(4)?)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    }

    /// Where in the data the montage `no` picks starts: `mindex[no % montage_max]`, or
    /// `mindex[0]` when that is null; `None` when both are null or the montage lies outside
    /// the data.
    pub(crate) fn montage_at(&self, no: u32) -> Option<usize> {
        let n = no.checked_rem(self.montage_max)?;
        let mindex = widen(self.mindex?);
        let entry = |n: u32| self.word_at(mindex.checked_add(widen(n).checked_mul(4)?)?);
        let pointer = match entry(n)? {
            0 => entry(0)?,
            pointer => pointer,
        };
        let at = widen(pointer).checked_sub(self.header)?;
        let end = at.checked_add(KIND_SIZE)?;
        (pointer != 0 && end <= self.data.len()).then_some(at)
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

    /// Where `PARTS` and `mindex` lie in the data.
    fn tables(&self) -> Tables<'_> {
        Tables {
            data: &self.data.0,
            header: usize::try_from(HEADER).unwrap_or(usize::MAX),
            parts: self.parts.0,
            parts_num: self.parts_num,
            mindex: self.mindex.0,
            montage_max: self.montage_max,
        }
    }

    /// `PARTS`, in file order: `parts_num` records from the `parts` offset.
    pub fn parts(&self) -> Result<Vec<Part>, Error> {
        self.tables().parts()
    }

    /// Where in the data the montage `applyParts` picks for `model_parts` starts: `mindex[n]`
    /// with `n = model_parts % montage_max`, or `mindex[0]` when that is null; `None` when
    /// `montage_num` is 0, both are null, or the pointer lies outside the data.
    pub(super) fn montage_at(&self, model_parts: u32) -> Option<usize> {
        if self.montage_num == 0 {
            return None;
        }
        self.tables().montage_at(model_parts)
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

    /// The part bits `applyCoreParts` writes for `model_parts` ([`PartsDisp::Set`]): empty
    /// when `applyParts` picks no montage. A `type` of 32 or more is refused.
    pub fn visible(&self, model_parts: u32) -> Result<PartBits, Error> {
        let mut bits = PartBits::default();
        let Some(kind) = self.montage(model_parts) else {
            return Ok(bits);
        };
        apply_parts(&self.parts()?, kind, PartsDisp::Set, &mut bits)?;
        Ok(bits)
    }
}

/// A `u32` offset or count as an index: a `usize` holds it on every target this builds for.
pub(crate) fn widen(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}
