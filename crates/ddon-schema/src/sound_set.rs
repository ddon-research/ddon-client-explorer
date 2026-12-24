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
//! rSoundDirectionalSet's elements are `Element`s (`mAngle`, `mValue`), as many as the curves
//! with elements give in their `mElementNum`s (`rSoundDirectionalSet::save` writes each such
//! curve's `mElementNum` of them in the curves' order), and each `mpElementData` is kept as its
//! offset from the first element. rSoundCurveSet's curves are `CurveNum` `Curve`s
//! (`mElementNum`, `mMaxDistance`, `mZeroDistValue`, `mMaxDistValue`), each followed by its
//! `mElementNum` `Element`s (`mDistance`, `mValue`), as `rSoundCurveSet::save` writes them, and
//! each `Curve*` reference is kept as its offset from the first curve. A list's `mpCurve` is
//! kept as the index of the curve it points to. The PS4 layouts
//! are the PC images widened by `crate::pc32`'s rules for the two classes, and a PS4 file is
//! read through the PC image it narrows to.

use crate::Error;
use crate::core::model;
use crate::core::{
    FieldTable, Ps4Route, ReadContext, RelBounds, RelOffset, Rest, SignedWord, count, position,
    refused, resource,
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
/// `sizeof(Element)` in both classes.
const ELEMENT: u64 = 8;
/// `sizeof(rSoundCurveSet::Curve)`.
const CURVE: u64 = 0x10;

/// A directional curve file: `Magic`, then the version that selects its layout.
#[resource(
    class = "rSoundDirectionalSet",
    ext = "sdsr",
    magic = 0x5253_4453_u32,
    ps4 = Ps4Route::ViaPc(&SOUND_DIRECTIONAL_SET),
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
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 2u32)]
    V2(#[brw(args_raw = ctx)] DirectionalSet),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

/// Version 2's header after `Version`, its lists and curves, and the elements after them.
#[derive(FieldTable)]
#[field_table(record = "NATIVE_FILE_HEADER", layout = "pc")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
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
    #[br(count = curve_num, args { inner: element_bounds(ctx, list_num.into(), curve_num.into(), None) })]
    #[bw(args_raw = element_bounds(ctx, crate::wide(lists.len()), crate::wide(curves.len()), Some(elements.len())))]
    pub curves: Vec<DirectionalCurve>,
    /// The elements after the curves, as many as the curves with elements give.
    #[field(name = "Element", kind = "Element[]", elements)]
    #[br(count = element_count(&curves))]
    #[bw(assert(elements.len() == element_count(curves), ELEMENT_COUNT))]
    pub elements: Vec<DirectionalElement>,
}

/// The refusal of elements of another number than the curves with elements give.
pub const ELEMENT_COUNT: Error = Error::Invalid {
    what: "Element",
    why: "their number is not the sum of mElementNum over the curves with elements",
};

/// The elements the curves with an `mpElementData` take: the sum of their `mElementNum`.
fn element_count(curves: &[DirectionalCurve]) -> usize {
    curves
        .iter()
        .filter(|curve| curve.element_data.0.is_some())
        .map(|curve| usize::try_from(curve.element_num).unwrap_or(usize::MAX))
        .fold(0, usize::saturating_add)
}

/// `rSoundDirectionalSet::Element`.
#[derive(FieldTable)]
#[field_table(record = "Element")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DirectionalElement {
    #[field(name = "mAngle", member_offset = 0)]
    #[serde(with = "crate::float")]
    pub angle: f32,
    #[field(name = "mValue", member_offset = 4)]
    #[serde(with = "crate::float")]
    pub value: f32,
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
    /// `mpElementData`: the elements' offset in bytes from the first of
    /// [`DirectionalSet::elements`], `None` for -1.
    #[field(name = "mpElementData", member_offset = 0x10)]
    #[brw(args_raw = bounds)]
    pub element_data: RelOffset,
}

/// Where a directional set's curves lie, as its lists' `mpCurve` point to them.
#[derive(Clone, Copy, Debug)]
pub struct CurveTable {
    ctx: ReadContext,
    /// The first curve, as a file offset.
    start: u64,
    curves: u64,
}

impl CurveTable {
    fn of(ctx: ReadContext, lists: u64, curves: u64) -> Self {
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

/// Where a directional set's elements lie: after its curves, `elements` of them when their
/// number is known (on write) or to the end of the file; -1 is a null `mpElementData`.
fn element_bounds(ctx: ReadContext, lists: u64, curves: u64, elements: Option<usize>) -> RelBounds {
    let start = HEADER
        .saturating_add(lists.saturating_mul(DIRECTIONAL_LIST))
        .saturating_add(curves.saturating_mul(DIRECTIONAL_CURVE));
    let length = elements.map(|elements| crate::wide(elements).saturating_mul(ELEMENT));
    rest_bounds(ctx, start, length, "mpElementData").null_at_minus_one()
}

/// A distance curve file: `Magic`, then the version that selects its layout.
#[resource(
    class = "rSoundCurveSet",
    ext = "scsr",
    magic = 0x5253_4353_u32,
    ps4 = Ps4Route::ViaPc(&SOUND_CURVE_SET),
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(
    record = "NATIVE_FILE_HEADER",
    layout = "pc",
    magic = "Magic",
    version = "Version"
)]
pub enum SoundCurveSet {
    /// `NativeFileVersion`, the version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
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
#[brw(little, import_raw(ctx: ReadContext))]
#[model]
#[derive(Clone, Debug, PartialEq)]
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
    /// Each `Curve*` reference: the curve's offset in bytes from the first of
    /// [`CurveSet::curves`].
    #[field(name = "mpCurveRefs", kind = "Curve*[CurveNum]")]
    #[br(count = curve_num, args { inner: curve_bounds(ctx, list_num.into(), curve_num.into(), None) })]
    #[bw(args_raw = curve_bounds(ctx, crate::wide(lists.len()), crate::wide(curve_refs.len()), Some(curves_length(curves))))]
    pub curve_refs: Vec<RelOffset>,
    /// The curves after the references, one for each reference, each with its elements.
    #[field(name = "Curve", kind = "Curve[CurveNum]", elements)]
    #[br(count = curve_num)]
    #[bw(assert(curves.len() == curve_refs.len(), CURVE_COUNT))]
    pub curves: Vec<Curve>,
}

/// The refusal of curves of another number than the references.
pub const CURVE_COUNT: Error = Error::Invalid {
    what: "Curve",
    why: "their number is not CurveNum, the references' number",
};

/// `rSoundCurveSet::Curve` and the `mElementNum` elements after it.
#[derive(FieldTable)]
#[field_table(record = "Curve")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    #[field(name = "mElementNum", member_offset = 0)]
    #[br(temp)]
    #[bw(try_calc = count(elements.len(), "mElementNum"))]
    element_num: u32,
    #[field(name = "mMaxDistance", member_offset = 4)]
    #[serde(with = "crate::float")]
    pub max_distance: f32,
    #[field(name = "mZeroDistValue", member_offset = 8)]
    #[serde(with = "crate::float")]
    pub zero_dist_value: f32,
    #[field(name = "mMaxDistValue", member_offset = 0xc)]
    #[serde(with = "crate::float")]
    pub max_dist_value: f32,
    /// The elements after the curve.
    #[field(name = "Element", kind = "Element[mElementNum]", elements)]
    #[br(count = element_num)]
    pub elements: Vec<CurveElement>,
}

/// `rSoundCurveSet::Element`.
#[derive(FieldTable)]
#[field_table(record = "Element")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveElement {
    #[field(name = "mDistance", member_offset = 0)]
    #[serde(with = "crate::float")]
    pub distance: f32,
    #[field(name = "mValue", member_offset = 4)]
    #[serde(with = "crate::float")]
    pub value: f32,
}

/// The bytes `curves` take: each curve and its elements.
fn curves_length(curves: &[Curve]) -> usize {
    curves
        .iter()
        .map(|curve| {
            let elements = crate::wide(curve.elements.len()).saturating_mul(ELEMENT);
            usize::try_from(CURVE.saturating_add(elements)).unwrap_or(usize::MAX)
        })
        .fold(0, usize::saturating_add)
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

/// Where a curve set's curves lie: after its references, `length` bytes when it is known (on
/// write) or to the end of the file.
fn curve_bounds(ctx: ReadContext, lists: u64, refs: u64, length: Option<usize>) -> RelBounds {
    let start = HEADER
        .saturating_add(lists.saturating_mul(CURVE_LIST))
        .saturating_add(refs.saturating_mul(CURVE_REF));
    rest_bounds(ctx, start, length.map(crate::wide), "a Curve* reference")
}

/// The bounds of the `length` bytes after the tables, from `start`.
fn rest_bounds(ctx: ReadContext, start: u64, length: Option<u64>, what: &'static str) -> RelBounds {
    RelBounds::new(
        ctx,
        start,
        length.map(|length| start.saturating_add(length)),
        what,
    )
}
