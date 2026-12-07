//! A montage's part selection and hide words, from the tables [`Montage`] holds, and the
//! records, `mindex` form and per-part pass rDDOModelMontage and rDDOModelMontageEm share.
//!
//! The records come from `rDDOModelMontage.h` (and the same in `rDDOModelMontageEm.h`):
//! `PARTS` is `{u16 no; u16 type; u32 group; u32 flg}` (12 bytes), `MONTAGE` is
//! `{u32 kind[8]; u32 id; s8 modelColor; s8 dummy[3]}` (0x28 bytes), `mindex` is
//! `montage_max` pointers to `MONTAGE`s (0 for none), kept as the number of the `MONTAGE` each
//! points to, and `hide` is one `HIDE_INFO` word per `mindex` entry, `montage_max` words.
//!
//! - `rDDOModelMontage::applyParts` picks the montage `mindex[no % montage_max]`, or
//!   `mindex[0]` when that is null, and applies nothing when both are null or `montage_num` is
//!   0. `rDDOModelMontageEm::applyMontage` picks it the same way.
//! - `rDDOModelMontage::applyCoreParts` and `rDDOModelMontageEm::applyCore` walk `PARTS` in
//!   file order (`apply_parts`). They skip a part whose `type` is 0 or whose `no` this pass
//!   already hid. The byte `k`, `kind`'s byte number `type`, hides the part when it is 255;
//!   otherwise the part's bit `k & 31` of `group` says whether the montage draws it.
//! - `rDDOModelMontage::getHideInfo` takes `hide[no]` by the raw `no` and keeps the bits the
//!   montage's `modelType` may hide.

use super::Montage;
use crate::Error;
use crate::core::{FieldTable, ReadContext, Word, Zeros, model, position, refused};
use binrw::{BinRead, BinResult, BinWrite, binrw};
use std::collections::{BTreeMap, BTreeSet};

/// `sizeof(PARTS)` and `sizeof(MONTAGE)`.
pub(crate) const PARTS_SIZE: u64 = 12;
pub(crate) const MONTAGE_SIZE: u64 = 0x28;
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

/// `MONTAGE` (rDDOModelMontage's, and the same in rDDOModelMontageEm): one montage's `kind`
/// bytes, `id` and `modelColor`.
#[derive(FieldTable)]
#[field_table(record = "MONTAGE")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MontageRecord {
    /// `kind`, as 32 bytes, little-endian: the byte a part's `type` indexes, read by
    /// `applyCoreParts` as the bit of the part's `group` that draws it (its low 5 bits), 255
    /// hiding the part. A document holds the 32 selectors as integers.
    #[field(name = "kind", kind = "u32[8]", member_offset = 0)]
    #[serde(with = "selectors")]
    pub kind: [u8; KIND_SIZE],
    #[field(name = "id", member_offset = 0x20)]
    pub id: u32,
    /// `modelColor`: the colour set, or below 0 for none.
    #[field(name = "modelColor", member_offset = 0x24)]
    pub model_color: i8,
    #[field(name = "dummy", kind = "s8[3]", member_offset = 0x25)]
    #[br(temp)]
    #[bw(calc = Zeros)]
    dummy: Zeros<3>,
}

/// The refusal of a `mindex` entry that points to no `MONTAGE`.
pub const NO_MONTAGE: Error = Error::Invalid {
    what: "mindex",
    why: "an entry points to no MONTAGE",
};

/// Where the `MONTAGE`s lie, as `mindex` entries point to them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Montages {
    pub(crate) ctx: ReadContext,
    /// The first `MONTAGE`, as a file offset.
    pub(crate) start: u64,
    pub(crate) count: u64,
}

impl Montages {
    pub(crate) fn of(ctx: ReadContext, start: u64, count: u32) -> Self {
        Self {
            ctx,
            start,
            count: count.into(),
        }
    }
}

/// `mindex`, `entries` pointers: each the number of the `MONTAGE` in `table` it points to,
/// `None` for 0; a pointer to no `MONTAGE` is refused ([`NO_MONTAGE`]).
#[binrw::parser(reader, endian)]
pub(crate) fn read_mindex(entries: u32, table: Montages) -> BinResult<Vec<Option<u32>>> {
    (0..entries)
        .map(|_| {
            let pos = position(reader)?;
            let Word(word) = Word::read_options(reader, endian, table.ctx)?;
            if word == 0 {
                return Ok(None);
            }
            let ahead = word
                .checked_sub(table.start)
                .ok_or_else(|| refused(pos, NO_MONTAGE))?;
            let index = ahead / MONTAGE_SIZE;
            if ahead % MONTAGE_SIZE != 0 || index >= table.count {
                return Err(refused(pos, NO_MONTAGE));
            }
            u32::try_from(index)
                .map(Some)
                .map_err(|_| refused(pos, NO_MONTAGE))
        })
        .collect()
}

/// `mindex` written as the pointers to the `MONTAGE`s in `table` its entries number.
#[binrw::writer(writer, endian)]
pub(crate) fn write_mindex(entries: &Vec<Option<u32>>, table: Montages) -> BinResult<()> {
    for entry in entries {
        let pos = position(writer)?;
        let word = match *entry {
            None => 0,
            Some(index) if u64::from(index) < table.count => table
                .start
                .saturating_add(u64::from(index).saturating_mul(MONTAGE_SIZE)),
            Some(_) => return Err(refused(pos, NO_MONTAGE)),
        };
        Word(word).write_options(writer, endian, table.ctx)?;
    }
    Ok(())
}

/// The montage `applyParts` and `applyMontage` pick for `no`: `mindex[no % montage_max]`, or
/// `mindex[0]` when that is null; `None` when both are null or there is no `mindex` entry.
pub(crate) fn pick<'a>(
    mindex: &[Option<u32>],
    montages: &'a [MontageRecord],
    no: u32,
) -> Option<&'a MontageRecord> {
    let n = widen(no).checked_rem(mindex.len())?;
    let entry = |n: usize| mindex.get(n).copied().flatten();
    let index = entry(n).or_else(|| entry(0))?;
    montages.get(widen(index))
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
    /// The `kind` bytes of the montage `applyParts` picks for `model_parts` (`pick`), `None`
    /// when it picks none.
    pub fn montage(&self, model_parts: u32) -> Option<&[u8; KIND_SIZE]> {
        pick(&self.mindex, &self.montages, model_parts).map(|record| &record.kind)
    }

    /// `getHideInfo(model_parts)`: `hide[model_parts]` masked by [`hide_mask`] of the
    /// montage's `modelType`; `None` past the `montage_max` words of the table.
    pub fn hide(&self, model_parts: u32) -> Option<u32> {
        let word = self.hide.get(widen(model_parts))?;
        Some(word & hide_mask(self.model_type))
    }

    /// The part bits `applyCoreParts` writes for `model_parts` ([`PartsDisp::Set`]): empty
    /// when `applyParts` picks no montage. A `type` of 32 or more is refused.
    pub fn visible(&self, model_parts: u32) -> Result<PartBits, Error> {
        let mut bits = PartBits::default();
        let Some(kind) = self.montage(model_parts) else {
            return Ok(bits);
        };
        apply_parts(&self.parts, kind, PartsDisp::Set, &mut bits)?;
        Ok(bits)
    }
}

/// A `u32` offset or count as an index: a `usize` holds it on every target this builds for.
pub(crate) fn widen(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// `MONTAGE::kind`'s serde form: its 32 bytes as the integers `applyCoreParts` reads them as,
/// each a part type's group bit selector (its low 5 bits name the bit, 255 hides the part).
mod selectors {
    use super::KIND_SIZE;
    use schemars::{Schema, SchemaGenerator, json_schema};
    use serde::{Deserialize, Deserializer, Serializer};

    /// The form's JSON Schema: 32 integers from 0 to 255.
    pub(crate) fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "By part type, the bit of the part's group that draws it (its low 5 bits); 255 hides the part",
            "type": "array",
            "items": { "type": "integer", "minimum": 0, "maximum": 255 },
            "minItems": KIND_SIZE,
            "maxItems": KIND_SIZE
        })
    }

    /// The selectors as 32 integers.
    pub(crate) fn serialize<S: Serializer>(
        kind: &[u8; KIND_SIZE],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(kind)
    }

    /// The selectors of 32 integers.
    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<[u8; KIND_SIZE], D::Error> {
        let selectors = Vec::<u8>::deserialize(deserializer)?;
        <[u8; KIND_SIZE]>::try_from(selectors)
            .map_err(|_| serde::de::Error::custom("kind is not 32 selectors"))
    }
}
