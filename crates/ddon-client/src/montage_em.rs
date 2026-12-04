//! rDDOModelMontageEm (`.dme`): an enemy model's montages, the parts and colours each one
//! applies.
//!
//! `rDDOModelMontageEm::load` (its types in `rDDOModelMontageEm.h`) reads the whole file as one
//! block, `mpHeader`, checks `magic` (`DME\0`) and `version` (`DATA_VERSION`, 2), and turns the
//! header's four offsets and each `mindex` entry that is not 0 into pointers. `HEADER` is the
//! counts (`parts_num`, `montage_num`, `montage_max`, `color_num`, `material_num`) and the
//! offsets of `parts` (`PARTS`), `mindex` (an array of `montage_max` pointers to `MONTAGE`s),
//! `montage` and `cindex` (`COLOR_INFO`); 0x2c bytes on the PC, whose 32-bit build has no
//! padding before `parts` (0x40 on the PS4, its pointers 8 bytes apart from 0x20). `PARTS` and
//! `MONTAGE` are rDDOModelMontage's ([`crate::montage::parts`]); `COLOR_INFO` is `{MtVector3
//! specular; MtVector3 albedo; u32 index; u32 padding[3]}`, 0x30 bytes.
//!
//! - `rDDOModelMontageEm::applyMontage(no, dispType, setColor)` picks `mindex[no %
//!   montage_max]`, or `mindex[0]` when that is null, and applies nothing when both are null.
//!   `applyCore` walks `PARTS` as rDDOModelMontage's pass does ([`PartsDisp`]).
//! - `cpStatusChange::applyMontagePartsDisp` clears every part bit, then applies each montage
//!   whose bit is set in the status's 64 montage bits with `PARTS_ON`, so a part is drawn when
//!   any of them draws it; it adds montage 70 when the enemy's eyelids flag is set.
//! - `cBitCtrl::doBitCommand(index, commandSet)` changes the 64 bits by the bit table's record
//!   `index` ([`MontageBits::command`]).
//! - With `setColor`, `applyCore` takes the colour set `modelColor` when it is in
//!   `0..color_num`: the `material_num` records `cindex[modelColor * material_num + j]`, each
//!   writing `specular` and `albedo` to the model's material `index`.
//!
//! The data after the header is kept as bytes in the PC layout, each offset into it relative
//! to its start. The PS4 layout is the PC image widened by [`crate::pc32`]'s
//! rDDOModelMontageEm rules, and a PS4 file is read through the PC image it narrows to.

use crate::Error;
use crate::core::model;
use crate::core::{Ctx, FieldTable, Ps4Route, RelBounds, RelOffset, Rest, resource};
use crate::montage::parts::{KIND_SIZE, Part, PartBits, PartsDisp, Tables, apply_parts, widen};
use crate::pc32::montage::CROSSING_EM;
use crate::tbl2::BitTable;
use binrw::binrw;

/// `sizeof(HEADER)` in the PC layout: where the data starts.
const HEADER: u64 = 0x2c;
/// `sizeof(MONTAGE)`, and `id`'s and `modelColor`'s offsets in it.
const MONTAGE_SIZE: usize = 0x28;
const MONTAGE_ID: usize = 0x20;
const MODEL_COLOR: usize = 0x24;
/// `sizeof(COLOR_INFO)`, and `albedo`'s and `index`'s offsets in it.
const COLOR_INFO_SIZE: usize = 0x30;
const ALBEDO: usize = 0x10;
const COLOR_INDEX: usize = 0x20;
/// The montages the bit data holds, one bit each.
const MONTAGE_BITS: u32 = 64;

/// An enemy model montage file: `magic`, then the version that selects its layout.
#[resource(
    class = "rDDOModelMontageEm",
    ext = "dme",
    magic = 0x0045_4d44_u32,
    ps4 = Ps4Route::ViaPc(&CROSSING_EM),
    season2 = V2,
    region = V2.data
)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq, FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
pub enum ModelMontageEm {
    /// `rDDOModelMontageEm::DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 2u32)]
    V2(#[brw(args_raw = ctx)] MontageEm),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 2's header after `version`, and the data its offsets point into.
#[derive(FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MontageEm {
    #[field(member_offset = 8)]
    pub parts_num: u32,
    #[field(member_offset = 0xc)]
    pub montage_num: u32,
    #[field(member_offset = 0x10)]
    pub montage_max: u32,
    #[field(member_offset = 0x14)]
    pub color_num: u32,
    #[field(member_offset = 0x18)]
    pub material_num: u32,
    /// `parts`: the `PARTS` table's offset in [`MontageEm::data`], `None` for a null pointer.
    #[field(member_offset = 0x20)]
    #[br(args_raw = bounds(ctx, "parts", None))]
    #[bw(args_raw = bounds(ctx, "parts", Some(data)))]
    pub parts: RelOffset,
    /// `mindex`: the montage index's offset in [`MontageEm::data`].
    #[field(member_offset = 0x28)]
    #[br(args_raw = bounds(ctx, "mindex", None))]
    #[bw(args_raw = bounds(ctx, "mindex", Some(data)))]
    pub mindex: RelOffset,
    /// `montage`: the `MONTAGE`s' offset in [`MontageEm::data`].
    #[field(member_offset = 0x30)]
    #[br(args_raw = bounds(ctx, "montage", None))]
    #[bw(args_raw = bounds(ctx, "montage", Some(data)))]
    pub montage: RelOffset,
    /// `cindex`: the `COLOR_INFO`s' offset in [`MontageEm::data`].
    #[field(member_offset = 0x38)]
    #[br(args_raw = bounds(ctx, "cindex", None))]
    #[bw(args_raw = bounds(ctx, "cindex", Some(data)))]
    pub cindex: RelOffset,
    /// The records after the header, to the end of the file.
    #[field(skip)]
    pub data: Rest,
}

/// Where the data an offset named `what` points into lies: after the header, `data` long when
/// it is known (on write) or to the end of the file.
fn bounds(ctx: Ctx, what: &'static str, data: Option<&Rest>) -> RelBounds {
    let len = |data: &Rest| u64::try_from(data.0.len()).unwrap_or(u64::MAX);
    RelBounds::new(
        ctx,
        HEADER,
        data.map(|data| HEADER.saturating_add(len(data))),
        what,
    )
}

/// `rDDOModelMontageEm::MONTAGE`: one montage's `kind` bytes, `id` and `modelColor`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MontageRecord {
    /// `kind`, as 32 bytes, little-endian: the byte a part's `type` indexes.
    pub kind: [u8; KIND_SIZE],
    pub id: u32,
    /// `modelColor`: the colour set, or below 0 for none.
    pub model_color: i8,
}

/// A `mindex` entry: the `MONTAGE` it points to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MindexEntry {
    /// A null pointer.
    Null,
    /// The `MONTAGE` of this number in file order.
    Montage(usize),
    /// A file offset that is no `MONTAGE`'s start.
    Outside(u32),
}

/// `rDDOModelMontageEm::COLOR_INFO`: one material's colours in a set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorInfo {
    /// `index`: the model's material the colours go to.
    pub index: u32,
    /// `specular`'s `x`, `y` and `z`, written to the material's constant buffer 0x7B2C216E
    /// floats 40 to 42.
    pub specular: [f32; 3],
    /// `albedo`'s `x`, `y` and `z`, written to the same buffer's floats 1 to 3.
    pub albedo: [f32; 3],
}

/// The montages an enemy shows: bit `i` set for montage `i` (`cBitCtrl::mCurrentBitData`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MontageBits(pub u64);

/// `cBitCtrl::doBitCommand`'s commands, by number.
const COMMAND_SET: u32 = 0;
const COMMAND_OR: u32 = 1;
const COMMAND_CUT: u32 = 2;
const COMMAND_AND: u32 = 3;
/// The command numbers that take the record's own `mCommandType`.
const COMMAND_OF_RECORD: [i32; 2] = [-1, 4];

impl MontageBits {
    /// `doBitCommand(index, command)` on no bits: [`MontageBits::command`] from 0.
    pub fn of(table: &BitTable, index: usize, command: i32) -> Result<Self, Error> {
        Self::default().command(table, index, command)
    }

    /// `cBitCtrl::doBitCommand(index, commandSet)`: the table's record `index` (`getData`,
    /// refused past the table's count) gives its `mBitData`; the command is `command`, or the
    /// record's `mCommandType` when `command` is −1 or 4. SET (0) takes the record's bits, OR
    /// (1) adds them, CUT (2) clears them, AND (3) keeps only them; any other command leaves
    /// the bits as they are.
    pub fn command(self, table: &BitTable, index: usize, command: i32) -> Result<Self, Error> {
        let BitTable::V2(table) = table else {
            return Err(Error::Invalid {
                what: "rBitTable",
                why: "a version with no layout",
            });
        };
        let record = table.records.get(index).ok_or(Error::Invalid {
            what: "rBitTable",
            why: "an index past the table's records",
        })?;
        let command = if COMMAND_OF_RECORD.contains(&command) {
            Some(record.command_type)
        } else {
            u32::try_from(command).ok()
        };
        let bits = record.bit_data;
        Ok(Self(match command {
            Some(COMMAND_SET) => bits,
            Some(COMMAND_OR) => self.0 | bits,
            Some(COMMAND_CUT) => self.0 & !bits,
            Some(COMMAND_AND) => self.0 & bits,
            _ => self.0,
        }))
    }

    /// The montage numbers set, in order.
    pub fn montages(self) -> impl Iterator<Item = u32> {
        (0..MONTAGE_BITS).filter(move |bit| (self.0 >> bit) & 1 == 1)
    }
}

impl MontageEm {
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

    /// The `count` records of `size` bytes from `offset`, named `what` in a refusal.
    fn records(
        &self,
        offset: Option<u32>,
        count: usize,
        size: usize,
        what: &'static str,
    ) -> Result<&[u8], Error> {
        if count == 0 {
            return Ok(&[]);
        }
        let start = offset.map(widen).ok_or(Error::Invalid {
            what,
            why: "a null pointer with records to hold",
        })?;
        start
            .checked_add(count.saturating_mul(size))
            .and_then(|end| self.data.0.get(start..end))
            .ok_or(Error::Truncated { what, at: start })
    }

    /// `PARTS`, in file order: `parts_num` records from the `parts` offset.
    pub fn parts(&self) -> Result<Vec<Part>, Error> {
        self.tables().parts()
    }

    /// The `MONTAGE`s, in file order: `montage_num` records from the `montage` offset.
    pub fn montages(&self) -> Result<Vec<MontageRecord>, Error> {
        let bytes = self.records(
            self.montage.0,
            widen(self.montage_num),
            MONTAGE_SIZE,
            "MONTAGE",
        )?;
        Ok(bytes
            .as_chunks::<MONTAGE_SIZE>()
            .0
            .iter()
            .map(|record| MontageRecord {
                kind: std::array::from_fn(|at| record[at]),
                id: u32::from_le_bytes(std::array::from_fn(|at| record[MONTAGE_ID + at])),
                model_color: i8::from_le_bytes([record[MODEL_COLOR]]),
            })
            .collect())
    }

    /// The `montage_max` `mindex` entries, each the `MONTAGE` it points to.
    pub fn mindex(&self) -> Result<Vec<MindexEntry>, Error> {
        let bytes = self.records(self.mindex.0, widen(self.montage_max), 4, "mindex")?;
        let first = self
            .montage
            .0
            .map(|at| widen(at).saturating_add(usize::try_from(HEADER).unwrap_or(usize::MAX)));
        let count = widen(self.montage_num);
        Ok(bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|entry| {
                let pointer = u32::from_le_bytes(*entry);
                let from_first = first.and_then(|first| widen(pointer).checked_sub(first));
                match from_first {
                    _ if pointer == 0 => MindexEntry::Null,
                    Some(at) if at % MONTAGE_SIZE == 0 && at / MONTAGE_SIZE < count => {
                        MindexEntry::Montage(at / MONTAGE_SIZE)
                    }
                    _ => MindexEntry::Outside(pointer),
                }
            })
            .collect())
    }

    /// The `kind` bytes of the montage `applyMontage` picks for `no`: `mindex[no %
    /// montage_max]`, or `mindex[0]` when that is null; `None` when both are null.
    pub fn montage(&self, no: u32) -> Option<&[u8; KIND_SIZE]> {
        let tables = self.tables();
        tables.kind_at(tables.montage_at(no)?)
    }

    /// The part bits `applyMontagePartsDisp` gives for `montages`: every part off, then each
    /// montage set applied with [`PartsDisp::On`]. Every `PARTS` number has its bit; a part
    /// number the table does not hold is off. A `type` of 32 or more is refused. Montage 70,
    /// which the enemy's eyelids flag adds at run time, is not applied.
    pub fn visible(&self, montages: MontageBits) -> Result<PartBits, Error> {
        let parts = self.parts()?;
        let mut bits = PartBits(parts.iter().map(|part| (part.no, false)).collect());
        for no in montages.montages() {
            self.apply_montage(no, PartsDisp::On, &mut bits)?;
        }
        Ok(bits)
    }

    /// `applyMontage(no, disp, false)`: the montage [`MontageEm::montage`] picks for `no`
    /// written into `bits` as `disp` says; nothing when it picks none.
    pub fn apply_montage(
        &self,
        no: u32,
        disp: PartsDisp,
        bits: &mut PartBits,
    ) -> Result<(), Error> {
        match self.montage(no) {
            Some(kind) => apply_parts(&self.parts()?, kind, disp, bits),
            None => Ok(()),
        }
    }

    /// `cindex`: `color_num` sets of `material_num` records each, set after set.
    pub fn colors(&self) -> Result<Vec<Vec<ColorInfo>>, Error> {
        let per_set = widen(self.material_num);
        let count = widen(self.color_num).saturating_mul(per_set);
        let bytes = self.records(self.cindex.0, count, COLOR_INFO_SIZE, "COLOR_INFO")?;
        let word = |record: &[u8; COLOR_INFO_SIZE], at: usize| {
            u32::from_le_bytes([record[at], record[at + 1], record[at + 2], record[at + 3]])
        };
        let vector = |record: &[u8; COLOR_INFO_SIZE], at: usize| {
            [at, at + 4, at + 8].map(|at| f32::from_bits(word(record, at)))
        };
        let records: Vec<ColorInfo> = bytes
            .as_chunks::<COLOR_INFO_SIZE>()
            .0
            .iter()
            .map(|record| ColorInfo {
                index: word(record, COLOR_INDEX),
                specular: vector(record, 0),
                albedo: vector(record, ALBEDO),
            })
            .collect();
        Ok(records
            .chunks(per_set.max(1))
            .map(<[ColorInfo]>::to_vec)
            .collect())
    }

    /// The colour set `applyCore` writes for a montage's `modelColor`: set `model_color` when
    /// it is in `0..color_num`, `None` otherwise.
    pub fn color_set(&self, model_color: i8) -> Result<Option<Vec<ColorInfo>>, Error> {
        let Ok(set) = usize::try_from(model_color) else {
            return Ok(None);
        };
        if set >= widen(self.color_num) || self.material_num == 0 {
            return Ok(None);
        }
        Ok(self.colors()?.into_iter().nth(set))
    }
}
