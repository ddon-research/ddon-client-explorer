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
//! The tables are fields, laid out as the files lay them: `PARTS` at the 16-byte boundary
//! after the header, `mindex` and the `MONTAGE`s straight after, `cindex` at the next 16-byte
//! boundary, zeros between; the header's offsets are written from that layout, and a file
//! whose offsets name another is refused. A `mindex` entry is kept as the number of the
//! `MONTAGE` it points to. The PS4 layout is the PC image widened by [`crate::pc32`]'s
//! rDDOModelMontageEm rules, and a PS4 file is read through the PC image it narrows to.

use crate::Error;
use crate::core::model;
use crate::core::{
    Align, Computed, Ctx, FieldTable, Place, Placed, Ps4Route, Rest, Word, Zeros, count, position,
    refused, resource,
};
use crate::montage::parts::{KIND_SIZE, Part, PartBits, PartsDisp, apply_parts, widen};
use crate::pc32::montage::CROSSING_EM;
use crate::tbl2::BitTable;
use binrw::{BinRead, BinResult, BinWrite, binrw};

/// `sizeof(HEADER)` in the PC layout.
const HEADER: u64 = 0x2c;
/// The header's offsets' positions in the PC layout: `parts`, `mindex`, `montage`, `cindex`.
const OFFSETS_AT: [u64; 4] = [0x1c, 0x20, 0x24, 0x28];
/// `sizeof(PARTS)` and `sizeof(MONTAGE)`.
const PARTS_SIZE: u64 = 12;
const MONTAGE_SIZE: u64 = 0x28;
/// The boundary `parts` and `cindex` start at.
const TABLE_ALIGN: u64 = 16;
/// The montages the bit data holds, one bit each.
const MONTAGE_BITS: u32 = 64;

/// An enemy model montage file: `magic`, then the version that selects its layout.
#[resource(
    class = "rDDOModelMontageEm",
    ext = "dme",
    magic = 0x0045_4d44_u32,
    ps4 = Ps4Route::ViaPc(&CROSSING_EM),
    season2 = V2
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
pub enum ModelMontageEm {
    /// `rDDOModelMontageEm::DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 2u32)]
    V2(#[brw(args_raw = ctx)] MontageEm),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 2's header after `version`, and the tables its offsets point to.
#[derive(FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct MontageEm {
    #[field(member_offset = 8)]
    #[br(temp)]
    #[bw(try_calc = count(parts.len(), "parts_num"))]
    parts_num: u32,
    #[field(member_offset = 0xc)]
    #[br(temp)]
    #[bw(try_calc = count(montages.len(), "montage_num"))]
    montage_num: u32,
    #[field(member_offset = 0x10)]
    #[br(temp)]
    #[bw(try_calc = count(mindex.len(), "montage_max"))]
    montage_max: u32,
    #[field(member_offset = 0x14)]
    pub color_num: u32,
    #[field(member_offset = 0x18)]
    pub material_num: u32,
    #[field(name = "parts", member_offset = 0x20)]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Word(places(self).parts), ctx))]
    parts_offset: Computed<Word>,
    #[field(name = "mindex", member_offset = 0x28)]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Word(places(self).mindex), ctx))]
    mindex_offset: Computed<Word>,
    #[field(name = "montage", member_offset = 0x30)]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Word(places(self).montage), ctx))]
    montage_offset: Computed<Word>,
    #[field(name = "cindex", member_offset = 0x38)]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Word(places(self).cindex), ctx))]
    cindex_offset: Computed<Word>,
    #[field(skip)]
    #[br(temp)]
    #[bw(calc = Align)]
    parts_align: Align<TABLE_ALIGN>,
    #[field(skip)]
    #[br(temp, args_raw = place(0, parts_offset))]
    #[bw(calc = Placed)]
    parts_at: Placed,
    /// `PARTS`, `parts_num` of them.
    #[field(name = "PARTS", kind = "PARTS[parts_num]", elements)]
    #[br(count = parts_num)]
    pub parts: Vec<Part>,
    #[field(skip)]
    #[br(temp, args_raw = place(1, mindex_offset))]
    #[bw(calc = Placed)]
    mindex_at: Placed,
    /// `mindex`, `montage_max` entries: each the number of the `MONTAGE` it points to in
    /// [`MontageEm::montages`], `None` for a null pointer.
    #[field(name = "mindex", kind = "MONTAGE*[montage_max]")]
    #[br(parse_with = read_mindex, args(montage_max, Montages::of(ctx, montage_offset.value.0, montage_num)))]
    #[bw(write_with = write_mindex, args(Montages { ctx, start: places(self).montage, count: crate::wide(montages.len()) }))]
    pub mindex: Vec<Option<u32>>,
    #[field(skip)]
    #[br(temp, args_raw = place(2, montage_offset))]
    #[bw(calc = Placed)]
    montage_at: Placed,
    /// The `MONTAGE`s, `montage_num` of them.
    #[field(name = "MONTAGE", kind = "MONTAGE[montage_num]", elements)]
    #[br(count = montage_num)]
    pub montages: Vec<MontageRecord>,
    #[field(skip)]
    #[br(temp)]
    #[bw(calc = Align)]
    cindex_align: Align<TABLE_ALIGN>,
    #[field(skip)]
    #[br(temp, args_raw = place(3, cindex_offset))]
    #[bw(calc = Placed)]
    cindex_at: Placed,
    /// `cindex`: `color_num` sets of `material_num` records each, set after set.
    #[field(
        name = "COLOR_INFO",
        kind = "COLOR_INFO[color_num * material_num]",
        elements
    )]
    #[br(count = widen(color_num).saturating_mul(widen(material_num)))]
    #[bw(assert(cindex.len() == widen(*color_num).saturating_mul(widen(*material_num)), COLOR_COUNT))]
    pub cindex: Vec<ColorInfo>,
}

/// The refusal of `cindex` records of another number than `color_num * material_num`.
pub const COLOR_COUNT: Error = Error::Invalid {
    what: "cindex",
    why: "its records are not color_num sets of material_num",
};

/// The refusal of a `mindex` entry that points to no `MONTAGE`.
pub const NO_MONTAGE: Error = Error::Invalid {
    what: "mindex",
    why: "an entry points to no MONTAGE",
};

/// Where each table starts, as the header's offsets hold it.
struct Places {
    parts: u64,
    mindex: u64,
    montage: u64,
    cindex: u64,
}

/// The tables laid out after the header: `parts` and `cindex` at a 16-byte boundary, `mindex`
/// and `montage` straight after the table before them.
fn places(montage: &MontageEm) -> Places {
    let wide = |len: usize, size: u64| crate::wide(len).saturating_mul(size);
    let parts = HEADER.next_multiple_of(TABLE_ALIGN);
    let mindex = parts.saturating_add(wide(montage.parts.len(), PARTS_SIZE));
    let first = mindex.saturating_add(wide(montage.mindex.len(), 4));
    let cindex = first
        .saturating_add(wide(montage.montages.len(), MONTAGE_SIZE))
        .next_multiple_of(TABLE_ALIGN);
    Places {
        parts,
        mindex,
        montage: first,
        cindex,
    }
}

/// The header's offset `index` as a [`Place`].
fn place(index: usize, offset: Computed<Word>) -> Place {
    const NAMES: [&str; 4] = ["parts", "mindex", "montage", "cindex"];
    Place {
        offset: offset.value.0,
        at: OFFSETS_AT[index],
        what: NAMES[index],
    }
}

/// Where the `MONTAGE`s lie, as `mindex` entries point to them.
#[derive(Clone, Copy, Debug)]
struct Montages {
    ctx: Ctx,
    /// The first `MONTAGE`, as a file offset.
    start: u64,
    count: u64,
}

impl Montages {
    fn of(ctx: Ctx, start: u64, count: u32) -> Self {
        Self {
            ctx,
            start,
            count: count.into(),
        }
    }
}

#[binrw::parser(reader, endian)]
fn read_mindex(entries: u32, table: Montages) -> BinResult<Vec<Option<u32>>> {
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

#[binrw::writer(writer, endian)]
fn write_mindex(entries: &Vec<Option<u32>>, table: Montages) -> BinResult<()> {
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

/// `rDDOModelMontageEm::MONTAGE`: one montage's `kind` bytes, `id` and `modelColor`.
#[derive(FieldTable)]
#[field_table(record = "MONTAGE")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MontageRecord {
    /// `kind`, as 32 bytes, little-endian: the byte a part's `type` indexes.
    #[field(name = "kind", kind = "u32[8]", member_offset = 0)]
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

/// `rDDOModelMontageEm::COLOR_INFO`: one material's colours in a set.
#[derive(FieldTable)]
#[field_table(record = "COLOR_INFO")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorInfo {
    /// `specular`'s `x`, `y` and `z`, written to the material's constant buffer 0x7B2C216E
    /// floats 40 to 42.
    #[field(name = "specular", kind = "MtVector3", member_offset = 0)]
    #[serde(with = "crate::float::array")]
    pub specular: [f32; 3],
    #[field(skip)]
    #[br(temp)]
    #[bw(calc = Zeros)]
    specular_w: Zeros<4>,
    /// `albedo`'s `x`, `y` and `z`, written to the same buffer's floats 1 to 3.
    #[field(name = "albedo", kind = "MtVector3", member_offset = 0x10)]
    #[serde(with = "crate::float::array")]
    pub albedo: [f32; 3],
    #[field(skip)]
    #[br(temp)]
    #[bw(calc = Zeros)]
    albedo_w: Zeros<4>,
    /// `index`: the model's material the colours go to.
    #[field(name = "index", member_offset = 0x20)]
    pub index: u32,
    #[field(name = "padding", kind = "u32[3]", member_offset = 0x24)]
    #[br(temp)]
    #[bw(calc = Zeros)]
    padding: Zeros<12>,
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
    /// The `kind` bytes of the montage `applyMontage` picks for `no`: `mindex[no %
    /// montage_max]`, or `mindex[0]` when that is null; `None` when both are null.
    pub fn montage(&self, no: u32) -> Option<&[u8; KIND_SIZE]> {
        let n = widen(no).checked_rem(self.mindex.len())?;
        let entry = |n: usize| self.mindex.get(n).copied().flatten();
        let index = entry(n).or_else(|| entry(0))?;
        self.montages.get(widen(index)).map(|record| &record.kind)
    }

    /// The part bits `applyMontagePartsDisp` gives for `montages`: every part off, then each
    /// montage set applied with [`PartsDisp::On`]. Every `PARTS` number has its bit; a part
    /// number the table does not hold is off. A `type` of 32 or more is refused. Montage 70,
    /// which the enemy's eyelids flag adds at run time, is not applied.
    pub fn visible(&self, montages: MontageBits) -> Result<PartBits, Error> {
        let mut bits = PartBits(self.parts.iter().map(|part| (part.no, false)).collect());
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
            Some(kind) => apply_parts(&self.parts, kind, disp, bits),
            None => Ok(()),
        }
    }

    /// `cindex` as its `color_num` sets of `material_num` records each.
    pub fn colors(&self) -> Vec<&[ColorInfo]> {
        self.cindex
            .chunks(widen(self.material_num).max(1))
            .collect()
    }

    /// The colour set `applyCore` writes for a montage's `modelColor`: set `model_color` when
    /// it is in `0..color_num`, `None` otherwise.
    pub fn color_set(&self, model_color: i8) -> Option<&[ColorInfo]> {
        let set = usize::try_from(model_color).ok()?;
        if set >= widen(self.color_num) || self.material_num == 0 {
            return None;
        }
        self.colors().into_iter().nth(set)
    }
}
