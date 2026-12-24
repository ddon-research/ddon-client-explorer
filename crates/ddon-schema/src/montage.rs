//! rDDOModelMontage (`.dmt`): a model's montages, the parts, colours and settings each one
//! applies.
//!
//! `rDDOModelMontage::load` (its types in `rDDOModelMontage.h`) reads the whole file as one
//! block, `mpHeader`, checks `magic` (`DMT\0`) and `version` (`DATA_VERSION`, 10), and turns the
//! header's eight offsets and each `mindex` entry that is not 0 into pointers. `HEADER` is the
//! counts (`modelType`, `parts_num`, `montage_num`, `montage_max`, `color_num`,
//! `material_num`), `other` (`OTHER_INFO`, a word of bit fields) and the offsets of `parts`,
//! `mindex` (an array of `montage_max` pointers), `montage`, `color`, `hide`, `se`, `body` and
//! `expression`; 0x44 bytes on the PC, whose 32-bit build has no padding after `other` (0x68 on
//! the PS4, its pointers 8 bytes apart from 0x28). `hide` (`HIDE_INFO`, a word of bit fields),
//! `se` (`SE_INFO`, the byte `soundType`), `body` (`BODY_INFO`, the bit `shakeBust`) and
//! `expression` (`EXPRESSION_INFO`, the bit `playExpression`) each hold one record per `mindex`
//! entry.
//!
//! The tables are fields, laid out as the files lay them: `PARTS` at the 16-byte boundary
//! after the header, `mindex` and the `MONTAGE`s straight after, `color` at the next 16-byte
//! boundary, then `hide`, `se`, `body` and `expression` straight after one another to the
//! file's end, zeros between; the header's offsets are written from that layout, and a file
//! whose offsets name another is refused. A `mindex` entry is kept as the number of the
//! `MONTAGE` it points to. The PS4 layout is the PC image widened by `crate::pc32`'s
//! rDDOModelMontage rules, and a PS4 file is read through the PC image it narrows to.

pub mod color;
pub mod parts;

use crate::Error;
use crate::core::model;
use crate::core::{
    Align, Bits, Computed, FieldTable, FieldType, Place, Placed, Ps4Route, ReadContext, Rest, Word,
    bit_field, count, pack_bits, position, refused, resource,
};
use crate::montage::color::{COLOR_INFO_SIZE, ColorInfo};
use crate::montage::parts::{
    MONTAGE_SIZE, MontageRecord, Montages, PARTS_SIZE, Part, read_mindex, widen, write_mindex,
};
use crate::pc32::montage::CROSSING;
use binrw::binrw;
use binrw::{BinRead, BinResult};

/// `sizeof(HEADER)` in the PC layout: where the tables start.
const HEADER: u64 = 0x44;
/// The header's offsets' positions in the PC layout, in [`NAMES`]' order.
const OFFSETS_AT: [u64; 8] = [0x24, 0x28, 0x2c, 0x30, 0x34, 0x38, 0x3c, 0x40];
/// The header's offsets, as a refusal names them.
const NAMES: [&str; 8] = [
    "parts",
    "mindex",
    "montage",
    "color",
    "hide",
    "se",
    "body",
    "expression",
];
/// The boundary `parts` and `color` start at.
const TABLE_ALIGN: u64 = 16;

/// A model montage file: `magic`, then the version that selects its layout.
#[resource(
    class = "rDDOModelMontage",
    ext = "dmt",
    magic = 0x0054_4d44_u32,
    ps4 = Ps4Route::ViaPc(&CROSSING),
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
pub enum ModelMontage {
    /// `rDDOModelMontage::DATA_VERSION`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 10u32)]
    V10(#[brw(args_raw = ctx)] Montage),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 10's header after `version`, and the tables its offsets point to.
#[derive(FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Montage {
    #[field(name = "modelType", member_offset = 8)]
    pub model_type: u32,
    #[field(member_offset = 0xc)]
    #[br(temp)]
    #[bw(try_calc = count(parts.len(), "parts_num"))]
    parts_num: u32,
    #[field(member_offset = 0x10)]
    #[br(temp)]
    #[bw(try_calc = count(montages.len(), "montage_num"))]
    montage_num: u32,
    #[field(member_offset = 0x14)]
    #[br(temp)]
    #[bw(try_calc = count(mindex.len(), "montage_max"))]
    montage_max: u32,
    #[field(member_offset = 0x18)]
    pub color_num: u32,
    #[field(member_offset = 0x1c)]
    pub material_num: u32,
    /// `other`.
    #[field(kind = "OTHER_INFO", member_offset = 0x20, elements = "OtherInfo")]
    pub other: OtherInfo,
    #[field(name = "parts", member_offset = 0x28)]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Word(places(self)[0]), ctx))]
    parts_offset: Computed<Word>,
    #[field(name = "mindex", member_offset = 0x30)]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Word(places(self)[1]), ctx))]
    mindex_offset: Computed<Word>,
    #[field(name = "montage", member_offset = 0x38)]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Word(places(self)[2]), ctx))]
    montage_offset: Computed<Word>,
    #[field(name = "color", member_offset = 0x40)]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Word(places(self)[3]), ctx))]
    color_offset: Computed<Word>,
    #[field(name = "hide", member_offset = 0x48)]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Word(places(self)[4]), ctx))]
    hide_offset: Computed<Word>,
    #[field(name = "se", member_offset = 0x50)]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Word(places(self)[5]), ctx))]
    se_offset: Computed<Word>,
    #[field(name = "body", member_offset = 0x58)]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Word(places(self)[6]), ctx))]
    body_offset: Computed<Word>,
    #[field(name = "expression", member_offset = 0x60)]
    #[br(temp, args_raw = ctx)]
    #[bw(calc = Computed::new(Word(places(self)[7]), ctx))]
    expression_offset: Computed<Word>,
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
    /// [`Montage::montages`], `None` for a null pointer.
    #[field(name = "mindex", kind = "MONTAGE*[montage_max]")]
    #[br(parse_with = read_mindex, args(montage_max, Montages::of(ctx, montage_offset.value.0, montage_num)))]
    #[bw(write_with = write_mindex, args(Montages { ctx, start: places(self)[2], count: crate::wide(montages.len()) }))]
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
    color_align: Align<TABLE_ALIGN>,
    #[field(skip)]
    #[br(temp, args_raw = place(3, color_offset))]
    #[bw(calc = Placed)]
    color_at: Placed,
    /// `color`: `color_num` sets of `material_num` records each, set after set.
    #[field(
        name = "COLOR_INFO",
        kind = "COLOR_INFO[color_num * material_num]",
        elements
    )]
    #[br(count = widen(color_num).saturating_mul(widen(material_num)))]
    #[bw(assert(color.len() == widen(*color_num).saturating_mul(widen(*material_num)), COLOR_COUNT))]
    pub color: Vec<ColorInfo>,
    #[field(skip)]
    #[br(temp, args_raw = place(4, hide_offset))]
    #[bw(calc = Placed)]
    hide_at: Placed,
    /// `hide`: one `HIDE_INFO` word per `mindex` entry, its bits the parts the montage hides.
    #[field(name = "hide", kind = "HIDE_INFO[montage_max]")]
    #[br(count = montage_max)]
    #[bw(assert(hide.len() == mindex.len(), per_entry("hide")))]
    pub hide: Vec<u32>,
    #[field(skip)]
    #[br(temp, args_raw = place(5, se_offset))]
    #[bw(calc = Placed)]
    se_at: Placed,
    /// `se`: one `SE_INFO` per `mindex` entry.
    #[field(name = "se", kind = "SE_INFO[montage_max]")]
    #[br(count = montage_max)]
    #[bw(assert(se.len() == mindex.len(), per_entry("se")))]
    pub se: Vec<SeInfo>,
    #[field(skip)]
    #[br(temp, args_raw = place(6, body_offset))]
    #[bw(calc = Placed)]
    body_at: Placed,
    /// `body`: one `BODY_INFO` per `mindex` entry.
    #[field(name = "body", kind = "BODY_INFO[montage_max]")]
    #[br(count = montage_max)]
    #[bw(assert(body.len() == mindex.len(), per_entry("body")))]
    pub body: Vec<BodyInfo>,
    #[field(skip)]
    #[br(temp, args_raw = place(7, expression_offset))]
    #[bw(calc = Placed)]
    expression_at: Placed,
    /// `expression`: one `EXPRESSION_INFO` per `mindex` entry.
    #[field(name = "expression", kind = "EXPRESSION_INFO[montage_max]")]
    #[br(count = montage_max)]
    #[bw(assert(expression.len() == mindex.len(), per_entry("expression")))]
    pub expression: Vec<ExpressionInfo>,
}

/// The refusal of `color` records of another number than `color_num * material_num`.
pub const COLOR_COUNT: Error = Error::Invalid {
    what: "color",
    why: "its records are not color_num sets of material_num",
};

/// The refusal of a table `what` (`hide`, `se`, `body` or `expression`) of another length than
/// `mindex`'s `montage_max` entries.
pub const fn per_entry(what: &'static str) -> Error {
    Error::Invalid {
        what,
        why: "its records are not one per mindex entry",
    }
}

/// Where each table starts, in [`NAMES`]' order, as the header's offsets hold it: `parts` and
/// `color` at a 16-byte boundary, each other table straight after the one before.
fn places(montage: &Montage) -> [u64; 8] {
    let wide = |len: usize, size: u64| crate::wide(len).saturating_mul(size);
    let parts = HEADER.next_multiple_of(TABLE_ALIGN);
    let mindex = parts.saturating_add(wide(montage.parts.len(), PARTS_SIZE));
    let first = mindex.saturating_add(wide(montage.mindex.len(), 4));
    let color = first
        .saturating_add(wide(montage.montages.len(), MONTAGE_SIZE))
        .next_multiple_of(TABLE_ALIGN);
    let hide = color.saturating_add(wide(montage.color.len(), COLOR_INFO_SIZE));
    let se = hide.saturating_add(wide(montage.hide.len(), 4));
    let body = se.saturating_add(wide(montage.se.len(), 1));
    let expression = body.saturating_add(wide(montage.body.len(), 1));
    [parts, mindex, first, color, hide, se, body, expression]
}

/// The header's offset `index` as a [`Place`].
fn place(index: usize, offset: Computed<Word>) -> Place {
    Place {
        offset: offset.value.0,
        at: OFFSETS_AT[index],
        what: NAMES[index],
    }
}

/// `rDDOModelMontage::OTHER_INFO`: a word of bit fields.
#[derive(FieldTable)]
#[field_table(record = "OTHER_INFO")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OtherInfo {
    #[field(bits = "swing:1, dummy:31", member_offset = 0)]
    #[br(temp)]
    #[bw(try_calc = pack_bits(&[
        Bits { name: "swing", value: (*swing).into(), width: 1 },
        Bits { name: "dummy", value: *dummy, width: 31 },
    ]))]
    word: u32,
    /// `swing`, 1 bit.
    #[field(skip)]
    #[br(calc = bit_field::<u8>(word, 0, 1) != 0)]
    #[bw(ignore)]
    pub swing: bool,
    /// `dummy`, 31 bits.
    #[field(skip)]
    #[br(calc = bit_field(word, 1, 31))]
    #[bw(ignore)]
    pub dummy: u32,
}

impl FieldType for OtherInfo {
    fn kind(_: ReadContext) -> &'static str {
        "OTHER_INFO"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(size_of::<u32>())
    }
}

/// `rDDOModelMontage::SE_INFO`: a montage's sound.
#[derive(FieldTable)]
#[field_table(record = "SE_INFO")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeInfo {
    /// `soundType`.
    #[field(name = "soundType", member_offset = 0)]
    pub sound_type: u8,
}

/// `rDDOModelMontage::BODY_INFO`: a byte of bit fields, `shakeBust:1` and `dummy:7`. `dummy`
/// is zero in every file of the client; it is written as zeros and a file that sets it is
/// refused.
#[derive(FieldTable)]
#[field_table(record = "BODY_INFO")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyInfo {
    #[field(bits = "shakeBust:1, dummy:7", member_offset = 0)]
    #[br(temp, parse_with = flag_byte, args("BODY_INFO"))]
    #[bw(calc = u8::from(*shake_bust))]
    byte: u8,
    /// `shakeBust`, 1 bit.
    #[field(skip)]
    #[br(calc = byte == 1)]
    #[bw(ignore)]
    pub shake_bust: bool,
}

/// `rDDOModelMontage::EXPRESSION_INFO`: a byte of bit fields, `playExpression:1` and
/// `dummy:7`. `dummy` is zero in every file of the client; it is written as zeros and a file
/// that sets it is refused.
#[derive(FieldTable)]
#[field_table(record = "EXPRESSION_INFO")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpressionInfo {
    #[field(bits = "playExpression:1, dummy:7", member_offset = 0)]
    #[br(temp, parse_with = flag_byte, args("EXPRESSION_INFO"))]
    #[bw(calc = u8::from(*play_expression))]
    byte: u8,
    /// `playExpression`, 1 bit.
    #[field(skip)]
    #[br(calc = byte == 1)]
    #[bw(ignore)]
    pub play_expression: bool,
}

/// A byte whose lowest bit is a flag and whose 7 bits above (`dummy`) are zero; a set `dummy`
/// bit is refused at the byte.
#[binrw::parser(reader, endian)]
fn flag_byte(what: &'static str) -> BinResult<u8> {
    let pos = position(reader)?;
    let byte = u8::read_options(reader, endian, ())?;
    if byte & !1 != 0 {
        let at = usize::try_from(pos).unwrap_or(usize::MAX);
        return Err(refused(pos, Error::NonZero { what, at }));
    }
    Ok(byte)
}
