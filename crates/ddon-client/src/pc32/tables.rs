//! The classes whose load reads the file whole and moves the offsets of its leading record
//! tables in place. Each file is its header's words, its tables one after the other from
//! offset 0, then a rest that is the same bytes on both sides, at the next multiple of the
//! shape's alignment. The records, by their headers:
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

use super::walk::Walk;
use super::{PC, PS4, Refused, Side, u32_at, wide_at};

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

/// A part of a record.
#[derive(Clone, Copy)]
enum Part {
    /// Bytes that are the same on both sides.
    Same(usize),
    /// Padding on the PS4.
    Ps4Pad(usize),
    /// A pointer-width value that is no offset.
    Value,
    /// An offset the load moves.
    Offset(Empty),
}

/// What an offset that leads nowhere is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Empty {
    /// Every offset leads somewhere.
    Never,
    /// -1, pointer-wide.
    MinusOne,
}

use Part::{Offset, Ps4Pad, Same, Value};

impl Part {
    fn size(self, side: Side) -> usize {
        match self {
            Same(len) => len,
            Ps4Pad(len) if side == PS4 => len,
            Ps4Pad(_) => 0,
            Value | Offset(_) => side.width,
        }
    }
}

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

/// A table: its count and its record's parts.
type Table = (Count, &'static [Part]);

/// A format: the u32s it starts with, its tables from offset 0 on, and the rest's alignment.
struct Shape {
    words: &'static [u32],
    /// Why an image that does not start with `words` is refused.
    other: &'static str,
    tables: &'static [Table],
    rest: usize,
}

const MOVED: Part = Offset(Empty::Never);
const MINUS_ONE: Part = Offset(Empty::MinusOne);

/// `rArchiveListArray.h`: `stHeader` (its version first), then `TagNum` `cArchiveListTag`s
/// (`mpArcPath`, `mTagId`, `mGroup`, `mType`, `mNodeNum`, `mpNodeArray`).
const ALA: Shape = Shape {
    words: &[11],
    other: "no rArchiveListArray version 11",
    tables: &[
        (Count::Fixed(1), &[Same(0x10)]),
        (
            Count::Header {
                at: 0xc,
                shift: 0,
                mask: 0xffff,
            },
            &[MOVED, Same(0x10), MOVED],
        ),
    ],
    rest: 1,
};

/// `rRigidBody.h`: `HEADER` (`NumRigidBody`, the upper 24 bits of its third u32, and
/// `NumGeometry`), then the `RIGID_BODY`s (`padding` and `Geometry` at 0x64), then the
/// `GEOMETRY`s (`padding` and `Parameter` at 4); the parameters are the rest.
const RBD: Shape = Shape {
    words: &[0x0044_4252, 0x77de_39d8],
    other: "no RBD magic of version 0x77de39d8",
    tables: &[
        (Count::Fixed(1), &[Same(0x30)]),
        (
            Count::Header {
                at: 8,
                shift: 8,
                mask: u32::MAX,
            },
            &[Same(0x64), Ps4Pad(4), Value, Same(0x48)],
        ),
        (count(0xc), &[Same(4), Ps4Pad(4), Value, Same(8)]),
    ],
    rest: 1,
};

/// `rSoundDirectionalSet.h`: `NATIVE_FILE_HEADER`, `ListNum` `List`s (`mID`, `mPadding`,
/// `mpCurve`), `CurveNum` `DirectionalCurve`s (four u32s, `mpElementData`); the elements are
/// the rest.
const SDSR: Shape = Shape {
    words: &[0x5253_4453, 2],
    other: "no SDSR magic of version 2",
    tables: &[
        (Count::Fixed(1), &[Same(0x10)]),
        (count(8), &[Same(8), MINUS_ONE]),
        (count(0xc), &[Same(0x10), MINUS_ONE]),
    ],
    rest: 1,
};

/// `rSoundCurveSet.h`: `NATIVE_FILE_HEADER`, `ListNum` `List`s, `CurveNum` `Curve*`
/// references; the curves are the rest.
const SCSR: Shape = Shape {
    words: &[0x5253_4353, 2],
    other: "no SCSR magic of version 2",
    tables: &[
        (Count::Fixed(1), &[Same(0x10)]),
        (count(8), &[Same(8)]),
        (count(0xc), &[MOVED]),
    ],
    rest: 1,
};

/// A table placed on both sides.
struct Placed {
    parts: &'static [Part],
    count: usize,
    source: usize,
    target: usize,
}

impl Placed {
    fn record(&self, side: Side) -> usize {
        self.parts.iter().map(|part| part.size(side)).sum()
    }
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
    let mut walk = Walk::new(image, from, to);
    for table in &places.tables {
        for _ in 0..table.count {
            for part in table.parts {
                places.part(&mut walk, *part)?;
            }
        }
    }
    walk.align(shape.rest, "the padding before the rest")?;
    Ok(walk.finish())
}

impl Places {
    fn new(shape: &Shape, image: &[u8], from: Side, to: Side) -> Result<Self, Refused> {
        let mut tables = Vec::with_capacity(shape.tables.len());
        let (mut source, mut target) = (0_usize, 0_usize);
        for (count, parts) in shape.tables {
            let mut table = Placed {
                parts,
                count: 0,
                source,
                target,
            };
            table.count = records(*count, image)?;
            source = table
                .count
                .checked_mul(table.record(from))
                .and_then(|len| len.checked_add(source))
                .ok_or(Refused::Truncated("the records"))?;
            target += table.count * table.record(to);
            tables.push(table);
        }
        let places = Self {
            tables,
            source_rest: source.next_multiple_of(shape.rest),
            target_rest: target.next_multiple_of(shape.rest),
            len: image.len(),
            from,
            to,
        };
        if places.source_rest > image.len() {
            return Err(Refused::Truncated("the records"));
        }
        Ok(places)
    }

    /// The target's offset of the record or the byte of the rest at the source's `offset`.
    fn moved(&self, offset: usize) -> Result<usize, Refused> {
        if (self.source_rest..=self.len).contains(&offset) {
            return Ok(self.target_rest + (offset - self.source_rest));
        }
        self.tables
            .iter()
            .find_map(|table| {
                let record = table.record(self.from);
                let ahead = offset.checked_sub(table.source)?;
                (ahead % record == 0 && ahead / record < table.count)
                    .then(|| table.target + ahead / record * table.record(self.to))
            })
            .ok_or(Refused::Layout(
                "an offset to no record and not into the rest",
            ))
    }

    fn part(&self, walk: &mut Walk<'_>, part: Part) -> Result<(), Refused> {
        match part {
            Same(len) => walk.bytes(len, "a record"),
            Ps4Pad(len) => walk.pad(PS4, len, "a record's padding"),
            Value => walk.value("a record's pointer"),
            Offset(empty) => {
                let value = wide_at(walk.rest(), 0, self.from.width, "an offset")?;
                let none = match empty {
                    Empty::Never => None,
                    Empty::MinusOne if self.from == PS4 => Some(u64::MAX),
                    Empty::MinusOne => Some(u64::from(u32::MAX)),
                };
                if none == Some(value) {
                    return walk.signed("an empty offset");
                }
                let target = self.moved(walk.offset("an offset")?)?;
                walk.put_offset(target, "an offset")
            }
        }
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
