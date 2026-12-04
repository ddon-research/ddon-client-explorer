//! The classes whose load reads the file whole and moves the offsets of its leading record
//! tables in place. Each file is its header's words, its tables one after the other from
//! offset 0, then a rest that is the same bytes on both sides, straight after them. The
//! records, by their headers:
//!
//! | class | load | records (PC, PS4 size) |
//! |---|---|---|
//! | rArchiveListArray | `rArchiveListArray::load` | `stHeader` 0x10; `cArchiveListTag` 0x18, 0x20 |
//! | rRigidBody | `rRigidBody::loadCore` | `HEADER` 0x30; `RIGID_BODY` 0xb0, 0xb8; `GEOMETRY` 0x10, 0x18 |
//! | rSoundDirectionalSet | `rSoundDirectionalSet::load` | `NATIVE_FILE_HEADER` 0x10; `List` 12, 16; `DirectionalCurve` 20, 24 |
//! | rSoundCurveSet | `rSoundCurveSet::load` | `NATIVE_FILE_HEADER` 0x10; `List` 8; the `Curve*` references 4, 8 |
//!
//! Each offset leads to a record or into the rest, and moves with it; an offset a load treats
//! as empty (0, or -1 pointer-wide) crosses as it is. A pointer the load fills in itself
//! (`RIGID_BODY::Geometry`, `GEOMETRY::Parameter`) is carried zero-extended, and refused when
//! its PS4 high half is not zero. Each PS4 padding member is zero.

use super::{Field, Moves, PC, PS4, Refused, Side, fields, size, u32_at};

/// rArchiveListArray's two translations.
pub(crate) const ARCHIVE_LIST: super::Crossing = super::Crossing {
    to_ps4: |image| translate(image, &ALA, PC, PS4),
    to_pc: |image| translate(image, &ALA, PS4, PC),
};

/// rRigidBody's two translations.
pub(crate) const RIGID_BODY: super::Crossing = super::Crossing {
    to_ps4: |image| translate(image, &RBD, PC, PS4),
    to_pc: |image| translate(image, &RBD, PS4, PC),
};

/// rSoundDirectionalSet's two translations.
pub(crate) const SOUND_DIRECTIONAL_SET: super::Crossing = super::Crossing {
    to_ps4: |image| translate(image, &SDSR, PC, PS4),
    to_pc: |image| translate(image, &SDSR, PS4, PC),
};

/// rSoundCurveSet's two translations.
pub(crate) const SOUND_CURVE_SET: super::Crossing = super::Crossing {
    to_ps4: |image| translate(image, &SCSR, PC, PS4),
    to_pc: |image| translate(image, &SCSR, PS4, PC),
};

use Field::{Bytes, Offset, OffsetOrMinusOne, Ps4Pad, Value};

/// How many records a table has.
#[derive(Clone, Copy)]
enum Count {
    Fixed(usize),
    /// A count in the header: the u32 at `at`, shifted right by `shift` and masked by `mask`.
    Header {
        at: usize,
        shift: u32,
        mask: u32,
    },
}

const fn count(at: usize) -> Count {
    Count::Header {
        at,
        shift: 0,
        mask: u32::MAX,
    }
}

/// A table: its count and its record's fields.
type Table = (Count, &'static [Field]);

/// A format: the u32s it starts with and its tables from offset 0 on.
struct Shape {
    words: &'static [u32],
    /// Why an image that does not start with `words` is refused.
    other: &'static str,
    tables: &'static [Table],
}

/// `rArchiveListArray.h`: `stHeader` (its version first), then `TagNum` `cArchiveListTag`s
/// (`mpArcPath`, `mTagId`, `mGroup`, `mType`, `mNodeNum`, `mpNodeArray`).
const ALA: Shape = Shape {
    words: &[11],
    other: "no rArchiveListArray version 11",
    tables: &[
        (Count::Fixed(1), &[Bytes(0x10)]),
        (
            Count::Header {
                at: 0xc,
                shift: 0,
                mask: 0xffff,
            },
            &[Offset, Bytes(0x10), Offset],
        ),
    ],
};

/// `rRigidBody.h`: `HEADER` (`NumRigidBody`, the upper 24 bits of its third u32, and
/// `NumGeometry`), then the `RIGID_BODY`s (`padding` and `Geometry` at 0x64), then the
/// `GEOMETRY`s (`padding` and `Parameter` at 4); the parameters are the rest.
const RBD: Shape = Shape {
    words: &[0x0044_4252, 0x77de_39d8],
    other: "no RBD magic of version 0x77de39d8",
    tables: &[
        (Count::Fixed(1), &[Bytes(0x30)]),
        (
            Count::Header {
                at: 8,
                shift: 8,
                mask: u32::MAX,
            },
            &[Bytes(0x64), Ps4Pad(4), Value, Bytes(0x48)],
        ),
        (count(0xc), &[Bytes(4), Ps4Pad(4), Value, Bytes(8)]),
    ],
};

/// `rSoundDirectionalSet.h`: `NATIVE_FILE_HEADER`, `ListNum` `List`s (`mID`, `mPadding`,
/// `mpCurve`), `CurveNum` `DirectionalCurve`s (four u32s, `mpElementData`); the elements are
/// the rest.
const SDSR: Shape = Shape {
    words: &[0x5253_4453, 2],
    other: "no SDSR magic of version 2",
    tables: &[
        (Count::Fixed(1), &[Bytes(0x10)]),
        (count(8), &[Bytes(8), OffsetOrMinusOne]),
        (count(0xc), &[Bytes(0x10), OffsetOrMinusOne]),
    ],
};

/// `rSoundCurveSet.h`: `NATIVE_FILE_HEADER`, `ListNum` `List`s, `CurveNum` `Curve*`
/// references; the curves are the rest.
const SCSR: Shape = Shape {
    words: &[0x5253_4353, 2],
    other: "no SCSR magic of version 2",
    tables: &[
        (Count::Fixed(1), &[Bytes(0x10)]),
        (count(8), &[Bytes(8)]),
        (count(0xc), &[Offset]),
    ],
};

/// A table placed on both sides.
struct Placed {
    fields: &'static [Field],
    count: usize,
    source: usize,
    target: usize,
}

/// Where an image's tables and its rest are on both sides.
struct Places {
    tables: Vec<Placed>,
    source_rest: usize,
    target_rest: usize,
    len: usize,
    from: Side,
    to: Side,
}

fn translate(image: &[u8], shape: &Shape, from: Side, to: Side) -> Result<Vec<u8>, Refused> {
    let starts = shape
        .words
        .iter()
        .enumerate()
        .all(|(index, word)| u32_at(image, index * 4, "the header") == Ok(*word));
    if !starts {
        return Err(Refused::NotFormat(shape.other));
    }
    let places = Places::new(shape, image, from, to)?;
    let mut out = Vec::with_capacity(image.len() * 2);
    for table in &places.tables {
        let record = size(table.fields, from);
        for index in 0..table.count {
            fields(
                image,
                table.source + index * record,
                table.fields,
                &places,
                &mut out,
            )?;
        }
    }
    out.extend_from_slice(image.get(places.source_rest..).unwrap_or_default());
    Ok(out)
}

impl Places {
    fn new(shape: &Shape, image: &[u8], from: Side, to: Side) -> Result<Self, Refused> {
        let mut tables = Vec::with_capacity(shape.tables.len());
        let (mut source, mut target) = (0_usize, 0_usize);
        for (count, plan) in shape.tables {
            let count = records(*count, image)?;
            tables.push(Placed {
                fields: plan,
                count,
                source,
                target,
            });
            source = count
                .checked_mul(size(plan, from))
                .and_then(|len| len.checked_add(source))
                .ok_or(Refused::Truncated("the records"))?;
            target += count * size(plan, to);
        }
        if source > image.len() {
            return Err(Refused::Truncated("the records"));
        }
        Ok(Self {
            tables,
            source_rest: source,
            target_rest: target,
            len: image.len(),
            from,
            to,
        })
    }
}

impl Moves for Places {
    fn sides(&self) -> (Side, Side) {
        (self.from, self.to)
    }

    /// The target's offset of the record or the byte of the rest at the source's `value`.
    fn offset(&self, value: u64) -> Result<u64, Refused> {
        let offset = usize::try_from(value).map_err(|_| Refused::Overflow("an offset"))?;
        let moved = if (self.source_rest..=self.len).contains(&offset) {
            Some(self.target_rest + (offset - self.source_rest))
        } else {
            self.tables.iter().find_map(|table| {
                let record = size(table.fields, self.from);
                let ahead = offset.checked_sub(table.source)?;
                (ahead % record == 0 && ahead / record < table.count)
                    .then(|| table.target + ahead / record * size(table.fields, self.to))
            })
        };
        moved.map(crate::wide).ok_or(Refused::Layout(
            "an offset to no record and not into the rest",
        ))
    }
}

/// The records of a table whose count is `count`.
fn records(count: Count, image: &[u8]) -> Result<usize, Refused> {
    match count {
        Count::Fixed(count) => Ok(count),
        Count::Header { at, shift, mask } => {
            let value = (u32_at(image, at, "the header")? >> shift) & mask;
            usize::try_from(value).map_err(|_| Refused::Overflow("a count"))
        }
    }
}
