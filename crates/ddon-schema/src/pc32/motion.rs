//! rMotionList (`.lmt`, 1,818 PC files), ported from the reconstructor's `pc32/motion.rs`
//! (031 plan-HOST-SERDE-3 and -4). The PS4 layout is DWARF's
//! (`shared/rMotionList.h`, `nMotion.h`); the load (0x11d8af0, `orbis-objdump`, a lead) adds the
//! header's address to each non-zero offset it follows: `pmotion[i]`, a motion's `param`, each
//! MOTION_PARAM's `pparam` and (its type outside 0, 1, 2, 3, 6, 8 and 9, the mask 0x34f)
//! `pparamex`, `seq_info` and its four SEQUENCE_INFOs' `seq`, and `kf_info` and its `kf_num`
//! KEYFRAME_INFOs' `key`. A motion whose `duplicate` bits are set shares that part with an
//! earlier one, and the load leaves it:
//!
//! | record | PC | PS4 |
//! |---|---|---|
//! | `MOTION_LIST_HDR` | magic, version, motion_num, `pmotion[n]` u32 +8 | `pmotion[n]` +8 |
//! | `MOTION_INFO` | 0x3c: param u32, three u32, base_trans +0x10, base_quat +0x20, info +0x30, seq_info u32 +0x34, kf_info u32 +0x38 | 0x58: param, three u32, base_trans +0x20, base_quat +0x30, info +0x40, seq_info +0x48, kf_info +0x50 |
//! | `MOTION_PARAM` | 0x24: three u32, pparam u32 +0xc, value +0x10, pparamex u32 +0x20 | 0x30: `padding` +0xc, pparam +0x10, value +0x18, pparamex +0x28 |
//! | `SEQUENCE_INFO` | 0x48: work, seq_num +0x40, seq u32 +0x44 | 0x50: `padding` +0x44, seq +0x48 |
//! | `KEYFRAME_INFO` | 12: info, key_num, key u32 +8 | 16: key +8 |
//!
//! The data the records point into (keys, sequences) is carried as it is, and each offset moves
//! by the growth of the records before it. A record straight after another (at its side's
//! alignment: MOTION_INFO 16, the others 4 on the PC and 8 on the PS4) is placed by that rule on
//! each side with zero padding; one after carried bytes keeps its distance from them, and is
//! refused when that leaves it off its alignment. Carried bytes that end in the four zeros a
//! PS4 padding would be go into a host note ([`PcNote`], 031 plan-HOST-SERDE-4): the PS4 image
//! stays exactly the PS4 layout.

use std::collections::{BTreeMap, BTreeSet};

use super::{PC, PS4, Refused, Side, put, u32_at, wide_at, zeros};

/// The class's two translations. The PS4 layout cannot hold the note: a PC file with one is
/// refused ([`AMBIGUOUS`]), and a PS4 file is narrowed with none.
pub(crate) const CROSSING: super::Crossing = super::Crossing {
    to_ps4: |pc| {
        let widened = to_ps4(pc)?;
        if widened.note.0.is_empty() {
            Ok(widened.image)
        } else {
            Err(AMBIGUOUS)
        }
    },
    to_pc: |ps4| to_pc(ps4, &PcNote::default()),
};

/// Why a PC file whose carried bytes end in four zeros just before a record that the PS4 layout
/// aligns to 8 bytes is refused: its PS4 image would hold the same bytes as the PC file without
/// those zeros. 545 of the 1,818 PC files; the reconstructor's host keeps such a record's
/// ordinal in a note beside the image, which a PS4 file has no room for, and found no load fact
/// that tells the two apart (031 plan-HOST-SERDE-3's receipt). A search over the readings
/// (E3E's scratch measure) gave 11 of them back; for 164 it found another PC image of the same
/// PS4 image, and it ran out of its budget on the rest.
pub(crate) const AMBIGUOUS_WHY: &str =
    "carried zeros before a motion record, which the PS4 layout cannot tell from its padding";

const AMBIGUOUS: Refused = Refused::Layout(AMBIGUOUS_WHY);

const MAGIC: u32 = 0x0054_4d4c;
const VERSION: u32 = 0x43;
/// `MOTION_PARAM` types whose `pparamex` the load leaves as it is.
const PARAMEX_KEPT: u32 = 0x34f;
/// `MOTION_INFO::info`'s `kf_num` (5 bits from 16) and `duplicate` (3 bits from 24).
const KF_NUM_SHIFT: u32 = 16;
const KF_NUM: u32 = 0x1f;
const DUPLICATE_SHIFT: u32 = 24;
const D_MOTION: u32 = 1;
const D_SEQUENCE: u32 = 2;
const D_KEYFRAME: u32 = 4;
/// The SEQUENCE_INFOs the load moves at `seq_info`.
const SEQUENCES: usize = 4;
/// The alignment carried data keeps.
const ALIGN: usize = 16;

/// One field of a record.
#[derive(Clone, Copy)]
enum Field {
    /// A u32 carried as it is.
    Word,
    /// Bytes carried as they are.
    Bytes(usize),
    /// A pointer-width offset from the header the load moves; zero stays zero.
    Offset,
    /// A pointer-width value the load leaves (carried, zero-extended or narrowed).
    Value,
    /// A padding member only the PS4 side has.
    Ps4Pad(usize),
}

impl Field {
    fn size(self, side: Side) -> usize {
        match self {
            Self::Word => 4,
            Self::Bytes(len) => len,
            Self::Offset | Self::Value => side.width,
            Self::Ps4Pad(len) => {
                if side == PS4 {
                    len
                } else {
                    0
                }
            }
        }
    }
}

/// A record's kind, with the element count of an array.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Header { motions: usize },
    Motion,
    Params { count: usize },
    Sequences,
    Keyframes { count: usize },
}

const MOTION: &[Field] = &[
    Field::Offset,
    Field::Word,
    Field::Word,
    Field::Word,
    Field::Ps4Pad(0xc),
    Field::Bytes(0x20),
    Field::Word,
    Field::Ps4Pad(4),
    Field::Offset,
    Field::Offset,
];
const SEQUENCE: &[Field] = &[
    Field::Bytes(0x40),
    Field::Word,
    Field::Ps4Pad(4),
    Field::Offset,
];
const KEYFRAME: &[Field] = &[Field::Word, Field::Word, Field::Offset];
/// `MOTION_PARAM` before `pparamex`.
const PARAM: &[Field] = &[
    Field::Word,
    Field::Word,
    Field::Word,
    Field::Ps4Pad(4),
    Field::Offset,
    Field::Bytes(0x10),
];

fn size(fields: &[Field], side: Side) -> usize {
    fields.iter().map(|field| field.size(side)).sum()
}

impl Kind {
    fn size(self, side: Side) -> usize {
        match self {
            Self::Header { motions } => 8 + side.width * motions,
            Self::Motion => size(MOTION, side),
            Self::Params { count } => (size(PARAM, side) + side.width) * count,
            Self::Sequences => size(SEQUENCE, side) * SEQUENCES,
            Self::Keyframes { count } => size(KEYFRAME, side) * count,
        }
    }

    fn align(self, side: Side) -> usize {
        match self {
            Self::Motion => 16,
            _ => side.width,
        }
    }
}

/// A run of bytes carried as they are: where it starts on each side, and where it ends on the
/// source side.
#[derive(Clone, Copy)]
struct Carried {
    from: usize,
    end: usize,
    to: usize,
}

/// A record placed on both sides, with the bytes carried before it.
#[derive(Clone, Copy)]
struct Placed {
    kind: Kind,
    carried: Carried,
    to: usize,
    zeros: Zeros,
}

/// Whether the zeros before a record are its PS4 padding, or carried bytes that only look so.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Zeros {
    Padding,
    Carried,
}

/// The records, by their order in the file, whose four zero bytes before them are carried data
/// and no PS4 padding: what the PS4 image cannot say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PcNote(pub(crate) BTreeSet<usize>);

/// A PS4 image with the host's note of its PC file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ps4Motion {
    pub(crate) image: Vec<u8>,
    pub(crate) note: PcNote,
}

struct Layout {
    at: BTreeMap<usize, Placed>,
    /// The bytes after the last record.
    tail: Carried,
    /// The records whose zeros are carried.
    note: PcNote,
    from: Side,
    to: Side,
}

/// Whether a record at `start` follows the previous one (ending at `cursor`) by `side`'s rule.
fn follows(image: &[u8], cursor: usize, start: usize, kind: Kind, side: Side) -> bool {
    start == cursor.next_multiple_of(kind.align(side))
        && image[cursor..start].iter().all(|byte| *byte == 0)
}

/// Where carried bytes start on each side after records that end at `from_end` and `to_end`:
/// straight after the PC record, and on the PS4 at the next offset of the same remainder modulo
/// 16, so the data keeps its alignment.
fn carried_starts(from_end: usize, to_end: usize, from: Side) -> (usize, usize) {
    let (pc_end, ps4_end) = if from == PC {
        (from_end, to_end)
    } else {
        (to_end, from_end)
    };
    let ps4 = ps4_end + (pc_end % ALIGN + ALIGN - ps4_end % ALIGN) % ALIGN;
    if from == PC {
        (pc_end, ps4)
    } else {
        (ps4, pc_end)
    }
}

/// The padding only the PS4 side has between carried bytes and a record whose PC alignment
/// (4) is below its PS4 one (8).
const WIDEN_PAD: usize = 4;

impl Layout {
    fn new(
        image: &[u8],
        records: BTreeMap<usize, Kind>,
        (from, to): (Side, Side),
        given: &PcNote,
    ) -> Result<Self, Refused> {
        let mut at = BTreeMap::new();
        let mut note = PcNote::default();
        let (mut cursor, mut to_cursor) = (0_usize, 0_usize);
        for (ordinal, (start, kind)) in records.into_iter().enumerate() {
            let zeros = if given.0.contains(&ordinal) {
                Zeros::Carried
            } else {
                Zeros::Padding
            };
            if start < cursor {
                return Err(Refused::Layout("two motion records overlap"));
            }
            let placed = if cursor != 0 && follows(image, cursor, start, kind, from) {
                Placed {
                    kind,
                    carried: Carried {
                        from: cursor,
                        end: cursor,
                        to: to_cursor,
                    },
                    to: to_cursor.next_multiple_of(kind.align(to)),
                    zeros: Zeros::Padding,
                }
            } else {
                carried_before(image, (cursor, to_cursor), start, (kind, zeros), (from, to))?
            };
            if placed.zeros == Zeros::Carried {
                note.0.insert(ordinal);
            }
            if start % kind.align(from) != 0 || placed.to % kind.align(to) != 0 {
                return Err(Refused::Layout("a motion record off its alignment"));
            }
            cursor = start + kind.size(from);
            to_cursor = placed.to + kind.size(to);
            at.insert(start, placed);
        }
        if cursor > image.len() {
            return Err(Refused::Truncated("a motion record"));
        }
        if from == PS4 && note != *given {
            return Err(Refused::Layout(
                "a note on a motion record without carried zeros",
            ));
        }
        let (tail_from, tail_to) = carried_starts(cursor, to_cursor, from);
        if tail_from > image.len() {
            return Err(Refused::Truncated("the bytes after the motion records"));
        }
        let tail = Carried {
            from: tail_from,
            end: image.len(),
            to: tail_to,
        };
        Ok(Self {
            at,
            tail,
            note,
            from,
            to,
        })
    }

    /// The target offset of the source offset `value`; zero stays zero.
    fn moved(&self, value: u64) -> Result<u64, Refused> {
        if value == 0 {
            return Ok(0);
        }
        let offset = usize::try_from(value).map_err(|_| Refused::Overflow("a motion offset"))?;
        if let Some(placed) = self.at.get(&offset) {
            return Ok(placed.to as u64);
        }
        if let Some((start, placed)) = self.at.range(..offset).next_back()
            && offset < start + placed.kind.size(self.from)
        {
            return Err(Refused::Layout("a motion offset inside a record"));
        }
        let carried = self
            .at
            .range(offset..)
            .next()
            .map_or(self.tail, |(_, next)| next.carried);
        let inside = (carried.from..carried.end).contains(&offset)
            || (offset == carried.end && carried.end == self.tail.end);
        if !inside {
            return Err(Refused::Layout("a motion offset into padding"));
        }
        Ok((carried.to + (offset - carried.from)) as u64)
    }
}

/// A record at `start` after carried bytes, the previous record ending at `ends` (source,
/// target); the zeros of a PS4 image as its note says. Bytes that would read back as another
/// placement are refused.
fn carried_before(
    image: &[u8],
    (cursor, to_cursor): (usize, usize),
    start: usize,
    (kind, given): (Kind, Zeros),
    (from, to): (Side, Side),
) -> Result<Placed, Refused> {
    let (carried_from, carried_to) = carried_starts(cursor, to_cursor, from);
    if carried_from > start {
        return Err(Refused::Layout(
            "a motion record inside the padding before carried bytes",
        ));
    }
    let widens = kind.align(PS4) > kind.align(PC);
    let pad_before = |end: usize| {
        end >= carried_from + WIDEN_PAD && image[end - WIDEN_PAD..end].iter().all(|byte| *byte == 0)
    };
    let (end, to_start, found) = if from == PC {
        let natural = carried_to + (start - carried_from);
        let to_start = natural.next_multiple_of(kind.align(to));
        if widens && to_start == natural && pad_before(start) {
            (start, to_start, Zeros::Carried)
        } else {
            (start, to_start, Zeros::Padding)
        }
    } else {
        let (end, found) = match (widens && pad_before(start), given) {
            (true, Zeros::Padding) => (start - WIDEN_PAD, Zeros::Padding),
            (true, Zeros::Carried) => (start, Zeros::Carried),
            (false, _) => (start, Zeros::Padding),
        };
        (end, carried_to + (end - carried_from), found)
    };
    let carried = &image[carried_from..end];
    if start != 0
        && to_start == to_cursor.next_multiple_of(kind.align(to))
        && carried.iter().all(|byte| *byte == 0)
    {
        return Err(Refused::Layout(
            "carried bytes before a motion record that read as its padding",
        ));
    }
    Ok(Placed {
        kind,
        carried: Carried {
            from: carried_from,
            end,
            to: carried_to,
        },
        to: to_start,
        zeros: found,
    })
}

/// A PC `.lmt` in the PS4 layout, with what that layout cannot say.
pub(crate) fn to_ps4(image: &[u8]) -> Result<Ps4Motion, Refused> {
    let (image, note) = translate(image, (PC, PS4), &PcNote::default())?;
    Ok(Ps4Motion { image, note })
}

/// A PS4 `.lmt` image back in the PC layout.
pub(crate) fn to_pc(image: &[u8], note: &PcNote) -> Result<Vec<u8>, Refused> {
    translate(image, (PS4, PC), note).map(|(image, _)| image)
}

fn offset_at(image: &[u8], at: usize, side: Side, what: &'static str) -> Result<usize, Refused> {
    usize::try_from(wide_at(image, at, side.width, what)?).map_err(|_| Refused::Overflow(what))
}

/// Every record the load reaches, by its source offset.
fn records(image: &[u8], from: Side) -> Result<BTreeMap<usize, Kind>, Refused> {
    let motions = (u32_at(image, 4, "the header")? >> 16) as usize;
    let mut records = BTreeMap::new();
    let mut add = |at: usize, kind: Kind| match records.insert(at, kind) {
        Some(old) if old != kind => Err(Refused::Layout("one offset holds two motion records")),
        _ => Ok(()),
    };
    add(0, Kind::Header { motions })?;
    let w = from.width;
    for index in 0..motions {
        let motion = offset_at(image, 8 + w * index, from, "pmotion")?;
        if motion == 0 {
            continue;
        }
        add(motion, Kind::Motion)?;
        let param = offset_at(image, motion, from, "a motion's param")?;
        let param_num = u32_at(image, motion + w, "a motion")? as usize;
        let info_at = motion + w + 12 + Field::Ps4Pad(0xc).size(from) + 0x20;
        let info = u32_at(image, info_at, "a motion")?;
        let seq_info = offset_at(
            image,
            info_at + 4 + Field::Ps4Pad(4).size(from),
            from,
            "seq_info",
        )?;
        let kf_info = offset_at(
            image,
            info_at + 4 + Field::Ps4Pad(4).size(from) + w,
            from,
            "kf_info",
        )?;
        let duplicate = info >> DUPLICATE_SHIFT;
        if duplicate & D_MOTION == 0 && param_num != 0 && param != 0 {
            add(param, Kind::Params { count: param_num })?;
        }
        if seq_info != 0 && duplicate & D_SEQUENCE == 0 {
            add(seq_info, Kind::Sequences)?;
        }
        let kf_num = ((info >> KF_NUM_SHIFT) & KF_NUM) as usize;
        if kf_num != 0 && kf_info != 0 && duplicate & D_KEYFRAME == 0 {
            add(kf_info, Kind::Keyframes { count: kf_num })?;
        }
    }
    Ok(records)
}

fn translate(
    image: &[u8],
    (from, to): (Side, Side),
    note: &PcNote,
) -> Result<(Vec<u8>, PcNote), Refused> {
    if u32_at(image, 0, "the header")? != MAGIC
        || u32_at(image, 4, "the header")? & 0xffff != VERSION
    {
        return Err(Refused::NotFormat("no LMT magic of version 0x43"));
    }
    let layout = Layout::new(image, records(image, from)?, (from, to), note)?;
    let mut out = Vec::with_capacity(image.len() + image.len() / 2);
    let mut cursor = 0;
    for (start, placed) in &layout.at {
        carry(image, cursor, placed.carried, *start, &mut out)?;
        out.resize(placed.to, 0);
        record(image, *start, placed.kind, &layout, &mut out)?;
        cursor = start + placed.kind.size(from);
    }
    carry(image, cursor, layout.tail, image.len(), &mut out)?;
    Ok((out, layout.note))
}

/// The bytes carried before a record at `start` (or the file's end), the previous record
/// ending at `cursor`; what lies around them on the source side must be zero padding.
fn carry(
    image: &[u8],
    cursor: usize,
    carried: Carried,
    start: usize,
    out: &mut Vec<u8>,
) -> Result<(), Refused> {
    zeros(
        image,
        cursor,
        carried.from - cursor,
        "the padding before carried motion bytes",
    )?;
    zeros(
        image,
        carried.end,
        start - carried.end,
        "the padding before a motion record",
    )?;
    out.resize(carried.to, 0);
    out.extend_from_slice(&image[carried.from..carried.end]);
    Ok(())
}

/// One record at `at` in the target layout.
fn record(
    image: &[u8],
    at: usize,
    kind: Kind,
    layout: &Layout,
    out: &mut Vec<u8>,
) -> Result<(), Refused> {
    let from = layout.from;
    match kind {
        Kind::Header { motions } => {
            out.extend_from_slice(&image[at..at + 8]);
            let pointers: Vec<Field> = vec![Field::Offset; motions];
            fields(image, at + 8, &pointers, layout, out)
        }
        Kind::Motion => fields(image, at, MOTION, layout, out),
        Kind::Sequences => (0..SEQUENCES).try_for_each(|index| {
            fields(
                image,
                at + size(SEQUENCE, from) * index,
                SEQUENCE,
                layout,
                out,
            )
        }),
        Kind::Keyframes { count } => (0..count).try_for_each(|index| {
            fields(
                image,
                at + size(KEYFRAME, from) * index,
                KEYFRAME,
                layout,
                out,
            )
        }),
        Kind::Params { count } => (0..count).try_for_each(|index| {
            let element = at + (size(PARAM, from) + from.width) * index;
            let kind = u32_at(image, element, "a MOTION_PARAM")? & 0xff;
            let paramex = if kind <= 9 && PARAMEX_KEPT & (1 << kind) != 0 {
                Field::Value
            } else {
                Field::Offset
            };
            fields(image, element, PARAM, layout, out)?;
            fields(image, element + size(PARAM, from), &[paramex], layout, out)
        }),
    }
}

/// The fields at `at` in the target layout.
fn fields(
    image: &[u8],
    mut at: usize,
    plan: &[Field],
    layout: &Layout,
    out: &mut Vec<u8>,
) -> Result<(), Refused> {
    let (from, to) = (layout.from, layout.to);
    for field in plan {
        match *field {
            Field::Word => {
                out.extend_from_slice(&u32_at(image, at, "a motion record")?.to_le_bytes());
            }
            Field::Bytes(len) => {
                out.extend_from_slice(
                    image
                        .get(at..at + len)
                        .ok_or(Refused::Truncated("a motion record"))?,
                );
            }
            Field::Offset => {
                let value = wide_at(image, at, from.width, "a motion offset")?;
                put(out, layout.moved(value)?, to.width, "a motion offset")?;
            }
            Field::Value => {
                let value = wide_at(image, at, from.width, "a motion value")?;
                put(out, value, to.width, "a motion value")?;
            }
            Field::Ps4Pad(len) => {
                zeros(image, at, field.size(from), "a motion record's padding")?;
                out.resize(out.len() + Field::Ps4Pad(len).size(to), 0);
            }
        }
        at += field.size(from);
    }
    Ok(())
}
