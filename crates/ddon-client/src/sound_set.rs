//! rSoundDirectionalSet (`.sdsr`) and rSoundCurveSet (`.scsr`): the curves a sound's volume
//! follows by its direction and by its distance.
//!
//! `rSoundDirectionalSet::load` and `rSoundCurveSet::load` (`rSoundDirectionalSet.h`,
//! `rSoundCurveSet.h`) read the whole file, refuse a `Magic` other than `NativeFileMagic`
//! (`SDSR`, `SCSR`) or a `Version` other than `NativeFileVersion` (2), and read
//! `NATIVE_FILE_HEADER`'s `ListNum` and `CurveNum`. After the header:
//!
//! - rSoundDirectionalSet: `ListNum` `List`s (`mID`, `mPadding`, `mpCurve`: 12 bytes on the PC,
//!   16 on the PS4), then `CurveNum` `DirectionalCurve`s (`mElementNum`, `mZeroRadianValue`,
//!   `mPiRadianValue`, `mPadding`, `mpElementData`: 20 bytes, 24), then the elements. The load
//!   adds the file's address to each `mpCurve` and `mpElementData` that is not -1, and makes
//!   -1 a null pointer.
//! - rSoundCurveSet: `ListNum` `List`s (four `s16`s), then `CurveNum` `Curve*` references
//!   (4 bytes, 8), then the curves. The load adds the file's address to each reference.
//!
//! The elements and the curves are kept as bytes, each offset into them relative to their
//! start; a list's `mpCurve` is kept as the index of the curve it points to. The PS4 layouts
//! are the PC images widened by [`crate::pc32`]'s rules for the two classes, and a PS4 file is
//! read through the PC image it narrows to.

use crate::Error;
use crate::core::model;
use crate::core::{
    Ctx, FieldTable, Ps4Route, RelBounds, RelOffset, Rest, SignedWord, count, position, refused,
    resource,
};
use crate::pc32::tables::{SOUND_CURVE_SET, SOUND_DIRECTIONAL_SET};
use binrw::{BinRead, BinResult, BinWrite, binrw};

/// `sizeof(NATIVE_FILE_HEADER)`.
const HEADER: u64 = 0x10;
/// `sizeof(rSoundDirectionalSet::List)` in the PC layout.
const DIRECTIONAL_LIST: u64 = 12;
/// `sizeof(rSoundDirectionalSet::DirectionalCurve)` in the PC layout.
const DIRECTIONAL_CURVE: u64 = 20;
/// `sizeof(rSoundCurveSet::List)`.
const CURVE_LIST: u64 = 8;
/// A `Curve*` reference in the PC layout.
const CURVE_REF: u64 = 4;

/// A directional curve file: `Magic`, then the version that selects its layout.
#[resource(
    class = "rSoundDirectionalSet",
    ext = "sdsr",
    magic = 0x5253_4453_u32,
    ps4 = Ps4Route::ViaPc(&SOUND_DIRECTIONAL_SET),
    season2 = V2,
    region = V2.data
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(
    record = "NATIVE_FILE_HEADER",
    layout = "pc",
    magic = "Magic",
    version = "Version"
)]
pub enum SoundDirectionalSet {
    /// `NativeFileVersion`, the version the season 2 build loads.
    #[brw(magic = 2u32)]
    V2(#[brw(args_raw = ctx)] DirectionalSet),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 2's header after `Version`, its lists and curves, and the elements after them.
#[derive(FieldTable)]
#[field_table(record = "NATIVE_FILE_HEADER", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct DirectionalSet {
    #[field(name = "ListNum", member_offset = 8)]
    #[br(temp)]
    #[bw(try_calc = count(lists.len(), "ListNum"))]
    list_num: u32,
    #[field(name = "CurveNum", member_offset = 0xc)]
    #[br(temp)]
    #[bw(try_calc = count(curves.len(), "CurveNum"))]
    curve_num: u32,
    #[field(name = "List", kind = "List[ListNum]", elements)]
    #[br(count = list_num, args { inner: CurveTable::of(ctx, list_num.into(), curve_num.into()) })]
    #[bw(args_raw = CurveTable::of(ctx, crate::wide(lists.len()), crate::wide(curves.len())))]
    pub lists: Vec<DirectionalList>,
    #[field(
        name = "DirectionalCurve",
        kind = "DirectionalCurve[CurveNum]",
        elements
    )]
    #[br(count = curve_num, args { inner: elements(ctx, list_num.into(), curve_num.into(), None) })]
    #[bw(args_raw = elements(ctx, crate::wide(lists.len()), crate::wide(curves.len()), Some(data)))]
    pub curves: Vec<DirectionalCurve>,
    /// The elements after the curves, to the end of the file.
    #[field(skip)]
    pub data: Rest,
}

/// `rSoundDirectionalSet::List`.
#[derive(FieldTable)]
#[field_table(record = "List", layout = "pc")]
#[binrw]
#[brw(little, import_raw(table: CurveTable))]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectionalList {
    #[field(name = "mID", member_offset = 0)]
    pub id: u32,
    #[field(name = "mPadding", member_offset = 4)]
    pub padding: u32,
    /// `mpCurve`: the index of the curve it points to in [`DirectionalSet::curves`], `None`
    /// for -1.
    #[field(name = "mpCurve", kind = "DirectionalCurve*", member_offset = 8)]
    #[br(parse_with = read_curve, args(table))]
    #[bw(write_with = write_curve, args(table))]
    pub curve: Option<u32>,
}

/// `rSoundDirectionalSet::DirectionalCurve`.
#[derive(FieldTable)]
#[field_table(record = "DirectionalCurve", layout = "pc")]
#[binrw]
#[brw(little, import_raw(bounds: RelBounds))]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DirectionalCurve {
    #[field(name = "mElementNum", member_offset = 0)]
    pub element_num: u32,
    #[field(name = "mZeroRadianValue", member_offset = 4)]
    #[serde(with = "crate::float")]
    pub zero_radian_value: f32,
    #[field(name = "mPiRadianValue", member_offset = 8)]
    #[serde(with = "crate::float")]
    pub pi_radian_value: f32,
    #[field(name = "mPadding", member_offset = 0xc)]
    pub padding: u32,
    /// `mpElementData`: the elements' offset in [`DirectionalSet::data`], `None` for -1.
    #[field(name = "mpElementData", member_offset = 0x10)]
    #[brw(args_raw = bounds)]
    pub element_data: RelOffset,
}

/// Where a directional set's curves lie, as its lists' `mpCurve` point to them.
#[derive(Clone, Copy, Debug)]
pub struct CurveTable {
    ctx: Ctx,
    /// The first curve, as a file offset.
    start: u64,
    curves: u64,
}

impl CurveTable {
    fn of(ctx: Ctx, lists: u64, curves: u64) -> Self {
        Self {
            ctx,
            start: HEADER.saturating_add(lists.saturating_mul(DIRECTIONAL_LIST)),
            curves,
        }
    }
}

/// The refusal of an `mpCurve` that points to no curve.
const NO_CURVE: Error = Error::Invalid {
    what: "mpCurve",
    why: "it points to no DirectionalCurve",
};

#[binrw::parser(reader, endian)]
fn read_curve(table: CurveTable) -> BinResult<Option<u32>> {
    let pos = position(reader)?;
    let SignedWord(word) = SignedWord::read_options(reader, endian, table.ctx)?;
    if word == -1 {
        return Ok(None);
    }
    let ahead = u64::try_from(word)
        .ok()
        .and_then(|word| word.checked_sub(table.start))
        .ok_or_else(|| refused(pos, NO_CURVE))?;
    let index = ahead / DIRECTIONAL_CURVE;
    if ahead % DIRECTIONAL_CURVE != 0 || index >= table.curves {
        return Err(refused(pos, NO_CURVE));
    }
    u32::try_from(index)
        .map(Some)
        .map_err(|_| refused(pos, NO_CURVE))
}

#[binrw::writer(writer, endian)]
#[expect(
    clippy::ref_option,
    clippy::trivially_copy_pass_by_ref,
    reason = "binrw's writer takes the field by reference"
)]
fn write_curve(curve: &Option<u32>, table: CurveTable) -> BinResult<()> {
    let pos = position(writer)?;
    let word = match *curve {
        None => -1,
        Some(index) => {
            if u64::from(index) >= table.curves {
                return Err(refused(pos, NO_CURVE));
            }
            let at = table
                .start
                .saturating_add(u64::from(index) * DIRECTIONAL_CURVE);
            i64::try_from(at).map_err(|_| refused(pos, Error::Overflow { what: "mpCurve" }))?
        }
    };
    SignedWord(word).write_options(writer, endian, table.ctx)
}

/// Where a directional set's elements lie: after its curves, `data` long when it is known (on
/// write) or to the end of the file; -1 is a null `mpElementData`.
fn elements(ctx: Ctx, lists: u64, curves: u64, data: Option<&Rest>) -> RelBounds {
    let start = HEADER
        .saturating_add(lists.saturating_mul(DIRECTIONAL_LIST))
        .saturating_add(curves.saturating_mul(DIRECTIONAL_CURVE));
    rest_bounds(ctx, start, data, "mpElementData").null_at_minus_one()
}

/// A distance curve file: `Magic`, then the version that selects its layout.
#[resource(
    class = "rSoundCurveSet",
    ext = "scsr",
    magic = 0x5253_4353_u32,
    ps4 = Ps4Route::ViaPc(&SOUND_CURVE_SET),
    season2 = V2,
    region = V2.data
)]
#[model]
#[derive(Clone, Debug, PartialEq, Eq, FieldTable)]
#[field_table(
    record = "NATIVE_FILE_HEADER",
    layout = "pc",
    magic = "Magic",
    version = "Version"
)]
pub enum SoundCurveSet {
    /// `NativeFileVersion`, the version the season 2 build loads.
    #[brw(magic = 2u32)]
    V2(#[brw(args_raw = ctx)] CurveSet),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 2's header after `Version`, its lists and curve references, and the curves after
/// them.
#[derive(FieldTable)]
#[field_table(record = "NATIVE_FILE_HEADER", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: Ctx))]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurveSet {
    #[field(name = "ListNum", member_offset = 8)]
    #[br(temp)]
    #[bw(try_calc = count(lists.len(), "ListNum"))]
    list_num: u32,
    #[field(name = "CurveNum", member_offset = 0xc)]
    #[br(temp)]
    #[bw(try_calc = count(curve_refs.len(), "CurveNum"))]
    curve_num: u32,
    #[field(name = "List", kind = "List[ListNum]", elements)]
    #[br(count = list_num)]
    pub lists: Vec<CurveList>,
    /// Each `Curve*` reference: the curve's offset in [`CurveSet::curves`].
    #[field(name = "mpCurveRefs", kind = "Curve*[CurveNum]")]
    #[br(count = curve_num, args { inner: curves(ctx, list_num.into(), curve_num.into(), None) })]
    #[bw(args_raw = curves(ctx, crate::wide(lists.len()), crate::wide(curve_refs.len()), Some(data)))]
    pub curve_refs: Vec<RelOffset>,
    /// The curves after the references, to the end of the file.
    #[field(skip)]
    pub data: Rest,
}

/// `rSoundCurveSet::List`: a sound's curves, each an index of a curve reference.
#[derive(FieldTable)]
#[field_table(record = "List")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurveList {
    #[field(name = "mID", member_offset = 0)]
    pub id: i16,
    #[field(name = "mVolumeCurve", member_offset = 2)]
    pub volume_curve: i16,
    #[field(name = "mEffectSendCurve", member_offset = 4)]
    pub effect_send_curve: i16,
    #[field(name = "mLFECurve", member_offset = 6)]
    pub lfe_curve: i16,
}

/// Where a curve set's curves lie: after its references, `data` long when it is known (on
/// write) or to the end of the file.
fn curves(ctx: Ctx, lists: u64, refs: u64, data: Option<&Rest>) -> RelBounds {
    let start = HEADER
        .saturating_add(lists.saturating_mul(CURVE_LIST))
        .saturating_add(refs.saturating_mul(CURVE_REF));
    rest_bounds(ctx, start, data, "a Curve* reference")
}

/// The bounds of the bytes after the tables, from `start`.
fn rest_bounds(ctx: Ctx, start: u64, data: Option<&Rest>, what: &'static str) -> RelBounds {
    RelBounds::new(
        ctx,
        start,
        data.map(|data| start.saturating_add(crate::wide(data.0.len()))),
        what,
    )
}
