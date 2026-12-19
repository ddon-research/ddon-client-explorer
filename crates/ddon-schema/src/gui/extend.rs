//! The extend data (`pExtendData`): each block the class of the record that names it reads, in
//! the order of their offsets, each starting on a multiple of 16 and followed by zeros to the
//! next one.
//!
//! - `cGUIObjTextureSet::setExtendData`: `mDataNum`, the first vertex `mVertexBufferOffset`,
//!   then `mDataNum` bounding rectangles (`MtFloat4`).
//! - `cGUIObjChildAnimationRoot::setExtendData`: the id of the animation it plays.
//! - `cGUIInstAnimControl::setExtendData`: `count`, then `count` `nGUI::ANIM_SECTION` records.
//! - A `MODE_HERMITE2` key's curve (`nGUI::KEY::curveOffset`): an `MtHermiteCurve`, eight `x`,
//!   then eight `y`.
//!
//! A block another record names has no layout here and is kept as its bytes up to the next block.
//! The writer places the blocks in order, and refuses an object's, instance's or key's offset
//! that does not start a block of its kind.

use super::records::{Instance, Key, Object};
use super::types::KeyMode;
use crate::Error;
use crate::core::{Zeros, model};
use crate::tbl2::types::{Array, F32};
use binrw::{BinRead, BinWrite, binrw};
use std::collections::BTreeMap;
use std::io::Cursor;

/// `cGUIObjChildAnimationRoot`'s DTI id.
pub const CHILD_ANIMATION_ROOT: u32 = 0x2787_db24;
/// `cGUIObjTextureSet`'s DTI id.
pub const TEXTURE_SET: u32 = 0x4f72_28fc;
/// `cGUIInstAnimControl`'s DTI id.
pub const ANIM_CONTROL: u32 = 0x7c43_1e8a;
/// `nGUI::KEY::MODE_HERMITE2`: a key whose curve is in the extend data.
pub const MODE_HERMITE2: u8 = 8;
/// A record's offset that names no block.
const NONE: u32 = 0xffff_ffff;
/// The blocks' alignment.
const ALIGN: usize = 16;

/// One block of the extend data.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub enum Extend {
    /// A `cGUIObjTextureSet`'s quads.
    TextureSet(TextureSet),
    /// A `cGUIObjChildAnimationRoot`'s animation.
    ChildAnimationRoot(ChildAnimationRoot),
    /// A `cGUIInstAnimControl`'s animation sections.
    AnimControl(AnimControl),
    /// A `MODE_HERMITE2` key's `MtHermiteCurve`.
    HermiteCurve(HermiteCurve),
    /// A block of a record with no layout here: its bytes up to the next block.
    Unknown(#[serde(with = "crate::bytes")] Vec<u8>),
}

/// `cGUIObjTextureSet`'s extend data.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct TextureSet {
    #[br(temp)]
    #[bw(try_calc = crate::core::count(rects.len(), "mDataNum"))]
    data_num: u32,
    /// `mVertexBufferOffset`: the first vertex of the quads, by index.
    pub vertex_buffer_offset: u32,
    /// The quads' bounding rectangles, `mDataNum` of them.
    #[br(count = data_num)]
    pub rects: Vec<Array<F32, 4>>,
}

/// `cGUIObjChildAnimationRoot`'s extend data.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChildAnimationRoot {
    /// The id of the animation it plays.
    pub animation_id: u32,
}

/// `cGUIInstAnimControl`'s extend data (`cGUIInstAnimControl::setExtendData`).
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct AnimControl {
    #[br(temp)]
    #[bw(try_calc = crate::core::count(sections.len(), "cGUIInstAnimControl's section count"))]
    count: u32,
    /// The `nGUI::ANIM_SECTION` records, `count` of them.
    #[br(count = count)]
    pub sections: Vec<AnimSection>,
}

/// `nGUI::ANIM_SECTION`: one animation section of a `cGUIInstAnimControl` instance.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimSection {
    /// `id`.
    pub id: u32,
    /// `attr`, 16 bits: `ATTR_LOOP` 1, `ATTR_REVERSE` 2.
    pub attr: u16,
    #[br(temp)]
    #[bw(calc = Zeros)]
    padding: Zeros<2>,
    /// `value`.
    pub value: i32,
    /// Union of `startFrame` (`f32` bits) and `sequenceId` (`u32`).
    pub start_frame_or_sequence_id: u32,
    /// `endFrame`.
    pub end_frame: F32,
}

/// `MtHermiteCurve`: eight `x`, then eight `y`.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HermiteCurve {
    pub x: Array<F32, 8>,
    pub y: Array<F32, 8>,
}

/// The kind of block a record names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    TextureSet,
    ChildAnimationRoot,
    AnimControl,
    HermiteCurve,
    Unknown,
}

impl Kind {
    fn of_object(dti_id: u32) -> Self {
        match dti_id {
            TEXTURE_SET => Self::TextureSet,
            CHILD_ANIMATION_ROOT => Self::ChildAnimationRoot,
            _ => Self::Unknown,
        }
    }

    fn of_instance(dti_id: u32) -> Self {
        match dti_id {
            ANIM_CONTROL => Self::AnimControl,
            _ => Self::Unknown,
        }
    }

    fn of(block: &Extend) -> Self {
        match block {
            Extend::TextureSet(_) => Self::TextureSet,
            Extend::ChildAnimationRoot(_) => Self::ChildAnimationRoot,
            Extend::AnimControl(_) => Self::AnimControl,
            Extend::HermiteCurve(_) => Self::HermiteCurve,
            Extend::Unknown(_) => Self::Unknown,
        }
    }
}

/// The records that name a block: each offset with the kind its record reads.
fn owners(objects: &[Object], instances: &[Instance], keys: &[Key]) -> Vec<(u32, Kind)> {
    let mut owners: Vec<(u32, Kind)> = objects
        .iter()
        .map(|object| (object.extend_data_offset, Kind::of_object(object.dti_id)))
        .chain(instances.iter().map(|instance| {
            (
                instance.extend_data_offset,
                Kind::of_instance(instance.dti_id),
            )
        }))
        .filter(|(offset, _)| *offset != NONE)
        .chain(
            keys.iter()
                .filter(|key| KeyMode::from_raw(key.mode) == KeyMode::Hermite2)
                .map(|key| (key.curve_offset, Kind::HermiteCurve)),
        )
        .collect();
    owners.sort_by_key(|(offset, _)| *offset);
    owners
}

fn refused(why: String) -> Error {
    Error::Field {
        record: "the extend data".to_owned(),
        field: "a block",
        why,
    }
}

/// The blocks of `bytes`, the extend data, that the records name.
pub(crate) fn read(
    bytes: &[u8],
    objects: &[Object],
    instances: &[Instance],
    keys: &[Key],
) -> Result<Vec<Extend>, Error> {
    let mut starts: BTreeMap<u32, Kind> = BTreeMap::new();
    for (offset, kind) in owners(objects, instances, keys) {
        let held = *starts.entry(offset).or_insert(kind);
        if held != kind {
            return Err(refused(format!(
                "0x{offset:x} is named as a {held:?} and a {kind:?}"
            )));
        }
    }
    let mut blocks = Vec::new();
    let mut expected = 0usize;
    let starts: Vec<(usize, Kind)> = starts
        .into_iter()
        .map(|(offset, kind)| usize::try_from(offset).map(|offset| (offset, kind)))
        .collect::<Result<_, _>>()
        .map_err(|_| Error::Overflow {
            what: "an extend data offset",
        })?;
    for (index, &(start, kind)) in starts.iter().enumerate() {
        if start != expected {
            return Err(refused(format!(
                "starts at 0x{start:x}, not 0x{expected:x} where the one before it ends"
            )));
        }
        let next = starts.get(index + 1).map_or(bytes.len(), |(next, _)| *next);
        let span = bytes
            .get(start..next)
            .ok_or_else(|| refused(format!("0x{start:x} is past the extend data")))?;
        let mut cursor = Cursor::new(span);
        let block = match kind {
            Kind::TextureSet => TextureSet::read(&mut cursor).map(Extend::TextureSet),
            Kind::ChildAnimationRoot => {
                ChildAnimationRoot::read(&mut cursor).map(Extend::ChildAnimationRoot)
            }
            Kind::AnimControl => AnimControl::read(&mut cursor).map(Extend::AnimControl),
            Kind::HermiteCurve => HermiteCurve::read(&mut cursor).map(Extend::HermiteCurve),
            Kind::Unknown => {
                cursor.set_position(crate::wide(span.len()));
                Ok(Extend::Unknown(span.to_vec()))
            }
        }
        .map_err(|error| refused(format!("at 0x{start:x}: {error}")))?;
        let end = usize::try_from(cursor.position()).unwrap_or(usize::MAX);
        let padded = start + end.next_multiple_of(ALIGN);
        if kind != Kind::Unknown && padded != next {
            return Err(refused(format!(
                "at 0x{start:x} ends at 0x{:x}, and the next starts at 0x{next:x}, not the next \
                 multiple of 16",
                start + end
            )));
        }
        if let Some(at) = span
            .get(end..)
            .and_then(|pad| pad.iter().position(|b| *b != 0))
        {
            return Err(Error::NonZero {
                what: "the extend data's padding",
                at: start + end + at,
            });
        }
        blocks.push(block);
        expected = next;
    }
    if starts.is_empty() && !bytes.is_empty() {
        blocks.push(Extend::Unknown(bytes.to_vec()));
    }
    Ok(blocks)
}

/// The blocks laid out, and each one's offset.
pub(crate) fn lay_out(blocks: &[Extend]) -> Result<(Vec<u8>, Vec<u32>), Error> {
    let mut cursor = Cursor::new(Vec::new());
    let mut starts = Vec::with_capacity(blocks.len());
    for block in blocks {
        let start = cursor.get_ref().len();
        starts.push(u32::try_from(start).map_err(|_| Error::Overflow {
            what: "an extend data offset",
        })?);
        cursor.set_position(crate::wide(start));
        match block {
            Extend::TextureSet(set) => set.write(&mut cursor),
            Extend::ChildAnimationRoot(root) => root.write(&mut cursor),
            Extend::AnimControl(control) => control.write(&mut cursor),
            Extend::HermiteCurve(curve) => curve.write(&mut cursor),
            Extend::Unknown(bytes) => bytes.write(&mut cursor),
        }?;
        if !matches!(block, Extend::Unknown(_)) {
            let end = cursor.get_ref().len().next_multiple_of(ALIGN);
            cursor.get_mut().resize(end, 0);
        }
    }
    Ok((cursor.into_inner(), starts))
}

/// Refuses an object's or key's offset that does not start a block of its kind in `blocks`.
pub(crate) fn check(
    blocks: &[Extend],
    starts: &[u32],
    objects: &[Object],
    instances: &[Instance],
    keys: &[Key],
) -> Result<(), Error> {
    let kinds: BTreeMap<u32, Kind> = starts
        .iter()
        .zip(blocks)
        .map(|(start, block)| (*start, Kind::of(block)))
        .collect();
    for (offset, kind) in owners(objects, instances, keys) {
        if kinds.get(&offset) != Some(&kind) {
            return Err(refused(format!(
                "a record names 0x{offset:x} for a {kind:?}, which no such block starts"
            )));
        }
    }
    Ok(())
}

/// The offset each block starts at, as the writer lays them out.
///
/// # Errors
///
/// [`Error::Overflow`] where an offset does not fit in 32 bits.
pub fn offsets(blocks: &[Extend]) -> Result<Vec<u32>, Error> {
    lay_out(blocks).map(|(_, starts)| starts)
}

/// The block that starts at `offset`, `None` where none does.
pub(crate) fn at(blocks: &[Extend], offset: u32) -> Option<&Extend> {
    let starts = offsets(blocks).ok()?;
    starts
        .iter()
        .position(|start| *start == offset)
        .and_then(|index| blocks.get(index))
}
