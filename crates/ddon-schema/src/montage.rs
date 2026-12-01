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
//! the PS4, its pointers 8 bytes apart from 0x28).
//!
//! The data after the header is kept as bytes in the PC layout, each offset into it relative
//! to its start. The PS4 layout is the PC image widened by [`crate::pc32`]'s rDDOModelMontage
//! rules (the header's pointers and `mindex` to 8 bytes, the blocks placed by each side's
//! rule), and a PS4 file is read through the PC image it narrows to.

use crate::core::{
    Bits, Ctx, FieldTable, FieldType, Ps4Route, RelBounds, RelOffset, Rest, bit_field, pack_bits,
    resource,
};
use crate::pc32::montage::CROSSING;
use binrw::binrw;
use serde::{Deserialize, Serialize};

/// `sizeof(HEADER)` in the PC layout: where the data starts.
const HEADER: u64 = 0x44;

/// A model montage file: `magic`, then the version that selects its layout.
#[resource(
    class = "rDDOModelMontage",
    ext = "dmt",
    magic = 0x0054_4d44_u32,
    ps4 = Ps4Route::ViaPc(&CROSSING),
    season2 = V10
)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
pub enum ModelMontage {
    /// `rDDOModelMontage::DATA_VERSION`, the version the season 2 build loads.
    #[brw(magic = 10u32)]
    V10(#[brw(args_raw = ctx)] Montage),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 10's header after `version`, and the data its offsets point into.
#[derive(FieldTable)]
#[field_table(record = "HEADER", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Montage {
    #[field(name = "modelType", member_offset = 8)]
    pub model_type: u32,
    #[field(member_offset = 0xc)]
    pub parts_num: u32,
    #[field(member_offset = 0x10)]
    pub montage_num: u32,
    #[field(member_offset = 0x14)]
    pub montage_max: u32,
    #[field(member_offset = 0x18)]
    pub color_num: u32,
    #[field(member_offset = 0x1c)]
    pub material_num: u32,
    /// `other`.
    #[field(kind = "OTHER_INFO", member_offset = 0x20, elements = "OtherInfo")]
    pub other: OtherInfo,
    /// `parts`: the `PARTS` table's offset in [`Montage::data`], `None` for a null pointer.
    #[field(member_offset = 0x28)]
    #[br(args_raw = bounds(ctx, "parts", None))]
    #[bw(args_raw = bounds(ctx, "parts", Some(data)))]
    pub parts: RelOffset,
    /// `mindex`: the montage index's offset in [`Montage::data`].
    #[field(member_offset = 0x30)]
    #[br(args_raw = bounds(ctx, "mindex", None))]
    #[bw(args_raw = bounds(ctx, "mindex", Some(data)))]
    pub mindex: RelOffset,
    /// `montage`: the `MONTAGE`s' offset in [`Montage::data`].
    #[field(member_offset = 0x38)]
    #[br(args_raw = bounds(ctx, "montage", None))]
    #[bw(args_raw = bounds(ctx, "montage", Some(data)))]
    pub montage: RelOffset,
    /// `color`: the `COLOR_INFO`s' offset in [`Montage::data`].
    #[field(member_offset = 0x40)]
    #[br(args_raw = bounds(ctx, "color", None))]
    #[bw(args_raw = bounds(ctx, "color", Some(data)))]
    pub color: RelOffset,
    /// `hide`: the `HIDE_INFO`s' offset in [`Montage::data`].
    #[field(member_offset = 0x48)]
    #[br(args_raw = bounds(ctx, "hide", None))]
    #[bw(args_raw = bounds(ctx, "hide", Some(data)))]
    pub hide: RelOffset,
    /// `se`: the `SE_INFO`s' offset in [`Montage::data`].
    #[field(member_offset = 0x50)]
    #[br(args_raw = bounds(ctx, "se", None))]
    #[bw(args_raw = bounds(ctx, "se", Some(data)))]
    pub se: RelOffset,
    /// `body`: the `BODY_INFO`s' offset in [`Montage::data`].
    #[field(member_offset = 0x58)]
    #[br(args_raw = bounds(ctx, "body", None))]
    #[bw(args_raw = bounds(ctx, "body", Some(data)))]
    pub body: RelOffset,
    /// `expression`: the `EXPRESSION_INFO`s' offset in [`Montage::data`].
    #[field(member_offset = 0x60)]
    #[br(args_raw = bounds(ctx, "expression", None))]
    #[bw(args_raw = bounds(ctx, "expression", Some(data)))]
    pub expression: RelOffset,
    /// The records after the header, to the end of the file.
    #[field(skip)]
    pub data: Rest,
}

/// `rDDOModelMontage::OTHER_INFO`: a word of bit fields.
#[derive(FieldTable)]
#[field_table(record = "OTHER_INFO")]
#[binrw]
#[brw(little)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    fn kind(_: Ctx) -> &'static str {
        "OTHER_INFO"
    }

    fn width(_: Ctx) -> Option<usize> {
        Some(size_of::<u32>())
    }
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
