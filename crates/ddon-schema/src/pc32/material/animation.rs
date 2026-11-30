//! A material's animation block (031 plan-HOST-SERDE-2): `nDraw::Animation`'s `ANIMATION_LIST`,
//! its `ANIMATION` records and the data they point into (DWARF, `shared/nDrawMaterial.h`):
//!
//! | record | PC | PS4 |
//! |---|---|---|
//! | `ANIMATION_LIST` | animation_num, `animations[n]` u32 +4 | `padding` +4, `animations[n]` +8 |
//! | `ANIMATION` | length, bits, cbuffers u32 +8, crc +0xc, `params[p]` u32 +0x10 | cbuffers +8, crc +0x10, `padding` +0x14, `params[p]` +0x18 |
//!
//! `bits` holds `param_num` (bits 2..18) and `cbuffer_num` (bits 18..32). Every offset in the
//! block is from the list's start: `rMaterial::loadEnd` (0x11d3bf0, `orbis-objdump`, a lead)
//! adds the list's address to `animations[i]`, to `cbuffers` and to `params[j]`, and leaves a
//! zero offset null. The rest of the block (the cbuffer handles and the PARAMs) holds no pointer
//! in any PC file (no `PARAM_TEX` or `PARAM_SAMPLER` among the 596 files' params), so it is
//! carried as it is; a `PARAM_TEX`, whose `KEY_TEX::value` widens, is refused.
//!
//! An offset moves by the growth of the records before it and by the padding before them; one
//! inside a record or its padding is refused. An `ANIMATION` holds pointers, so on the PS4 it
//! starts at a multiple of 8 from the block's start. Where the object just before it (a cbuffer
//! array or a PARAM, each of a size its counts give) ends 4 bytes short of that, the PS4 side
//! puts 4 zero bytes there and the PC side none (13 PC files). An `ANIMATION` after any other
//! bytes gets no padding, so one that would leave its alignment is refused.

use std::collections::BTreeMap;

use super::{Refused, Side, Sides, pad, pointer, push, u32_at, word, zeros};

/// `ANIMATION`'s `param_num`, the 16 bits from bit 2, and `cbuffer_num`, the bits from 18.
const PARAM_NUM_SHIFT: u32 = 2;
const PARAM_NUM: u32 = 0xffff;
const CBUFFER_NUM_SHIFT: u32 = 18;
/// A PARAM's type (its low 4 bits), and `key_num`, the bits from 8.
const PARAM_TYPE: u32 = 0xf;
const KEY_NUM_SHIFT: u32 = 8;
/// `TYPE_TEX`, whose keys hold pointers.
const PARAM_TEX: u32 = 3;

/// A PARAM's size from its type and key count (DWARF's `PARAM_*` and `KEY_*` structs): `None`
/// for a type whose size this translation does not know (`TYPE_TEXCOORD2`).
fn param_size(kind: u32, keys: usize) -> Option<usize> {
    let (head, key) = match kind {
        // PARAM_FLOAT, PARAM_INT: handle, bits, svhandle; KEY_FLOAT/KEY_INT 8.
        0 | 2 => (12, 8),
        // PARAM_VECTOR: KEY_VECTOR frame + MtFloat4.
        1 => (12, 20),
        // PARAM_LEGACY: LEGACY_ANIMATION 0x10 + MtHermiteCurve 0x40.
        4 => (12, 0x50),
        // PARAM_SAMPLER: handle, bits; KEY_SAMPLER 8.
        5 => (8, 8),
        // PARAM_TEXCOORD: KEY_TEXCOORD frame + MtFloat4 + rad.
        6 => (12, 24),
        _ => return None,
    };
    Some(head + key * keys)
}

/// The record at an offset of the block.
#[derive(Clone, Copy)]
enum Record {
    List { count: usize },
    Animation { params: usize },
}

impl Record {
    /// The record's size on `side`.
    fn size(self, side: Side) -> usize {
        match self {
            Self::List { count } => side.pointers + side.width * count,
            // length, bits, cbuffers, crc and its padding, params.
            Self::Animation { params } => 8 + side.width + side.pointers + side.width * params,
        }
    }
}

/// A record placed on both sides.
#[derive(Clone, Copy)]
struct Placed {
    record: Record,
    /// Where the bytes before it that the source carries end: its start, or the end of the
    /// object just before it when that object's size is known.
    carried_end: usize,
    /// Its start on the target side.
    to: usize,
}

/// The block's records by their source offset, each placed on the target side.
struct Layout {
    at: BTreeMap<usize, Placed>,
    sides: Sides,
    len: usize,
}

impl Layout {
    /// The records' placement: each on the target side after the bytes carried before it and,
    /// when the object before it has a known end, the target's padding.
    fn new(block: &[u8], records: BTreeMap<usize, Record>, sides: Sides) -> Result<Self, Refused> {
        let Sides { from, to } = sides;
        let mut cursor = 0;
        for (start, record) in &records {
            if *start < cursor {
                return Err(Refused::Layout("two animation records overlap"));
            }
            cursor = start + record.size(from);
        }
        let ends = object_ends(block, &records, from)?;
        let mut at = BTreeMap::new();
        let mut to_cursor = 0;
        cursor = 0;
        for (start, record) in records {
            let known = ends.range(cursor..start).next_back().map(|(_, end)| *end);
            let (carried_end, to_start) = match known {
                Some(end) if end <= start => {
                    if start != end.next_multiple_of(from.width) {
                        return Err(Refused::Layout(
                            "an animation record not just after the object before it",
                        ));
                    }
                    let carried = to_cursor + (end - cursor);
                    (end, carried.next_multiple_of(to.width))
                }
                Some(_) => return Err(Refused::Layout("an object runs into an animation record")),
                None => (start, to_cursor + (start - cursor)),
            };
            if start % from.width != 0 || to_start % to.width != 0 {
                return Err(Refused::Layout(
                    "an animation record off its pointer alignment",
                ));
            }
            zeros(
                block,
                carried_end,
                start - carried_end,
                "an animation record's padding",
            )?;
            at.insert(
                start,
                Placed {
                    record,
                    carried_end,
                    to: to_start,
                },
            );
            cursor = start + record.size(from);
            to_cursor = to_start + record.size(to);
        }
        Ok(Self {
            at,
            sides,
            len: block.len(),
        })
    }

    /// The offset `value` (from the list's start) on the target side.
    fn moved(&self, value: u64) -> Result<u64, Refused> {
        let offset =
            usize::try_from(value).map_err(|_| Refused::Overflow("an animation offset"))?;
        if offset >= self.len {
            return Err(Refused::Layout("an animation offset outside its block"));
        }
        if let Some(placed) = self.at.get(&offset) {
            return Ok(placed.to as u64);
        }
        let mut after = self.at.range(..offset);
        let Some((start, placed)) = after.next_back() else {
            return Err(Refused::Layout("an animation offset before the list"));
        };
        let end = start + placed.record.size(self.sides.from);
        if offset < end {
            return Err(Refused::Layout("an animation offset inside a record"));
        }
        if let Some((_, next)) = self.at.range(offset..).next()
            && offset >= next.carried_end
        {
            return Err(Refused::Layout(
                "an animation offset into a record's padding",
            ));
        }
        Ok((placed.to + placed.record.size(self.sides.to) + (offset - end)) as u64)
    }
}

/// The end of each object of a known size (a cbuffer array, a PARAM) by its start, all
/// source offsets: these objects are carried as they are, so their size is one on both sides.
fn object_ends(
    block: &[u8],
    records: &BTreeMap<usize, Record>,
    from: Side,
) -> Result<BTreeMap<usize, usize>, Refused> {
    let offset = |value: u64| usize::try_from(value).map_err(|_| Refused::Overflow("an offset"));
    let mut ends = BTreeMap::new();
    for (start, record) in records {
        let Record::Animation { params } = *record else {
            continue;
        };
        let cbuffer_num = (u32_at(block, start + 4, "an ANIMATION")? >> CBUFFER_NUM_SHIFT) as usize;
        if cbuffer_num != 0 {
            let at = offset(pointer(block, start + 8, from, "an ANIMATION's cbuffers")?)?;
            ends.insert(at, at + 4 * cbuffer_num);
        }
        let params_at = start + 8 + from.width + from.pointers;
        for index in 0..params {
            let at = offset(pointer(
                block,
                params_at + from.width * index,
                from,
                "a PARAM",
            )?)?;
            let bits = u32_at(block, at + 4, "a PARAM")?;
            let keys = (bits >> KEY_NUM_SHIFT) as usize;
            if let Some(size) = param_size(bits & PARAM_TYPE, keys) {
                ends.insert(at, at + size);
            }
        }
    }
    Ok(ends)
}

/// The animation block `block` in `to`'s layout.
pub(super) fn translate(out: &mut Vec<u8>, block: &[u8], sides: Sides) -> Result<(), Refused> {
    let from = sides.from;
    let count = u32_at(block, 0, "an ANIMATION_LIST")? as usize;
    zeros(block, 4, from.pointers - 4, "an ANIMATION_LIST's padding")?;
    let mut records = BTreeMap::from([(0, Record::List { count })]);
    let mut animations = Vec::with_capacity(count);
    for index in 0..count {
        let value = pointer(
            block,
            from.pointers + from.width * index,
            from,
            "an animation",
        )?;
        let offset =
            usize::try_from(value).map_err(|_| Refused::Overflow("an animation offset"))?;
        let bits = u32_at(block, offset + 4, "an ANIMATION")?;
        let params = ((bits >> PARAM_NUM_SHIFT) & PARAM_NUM) as usize;
        records.insert(offset, Record::Animation { params });
        animations.push(value);
    }
    let layout = Layout::new(block, records, sides)?;
    let base = out.len();
    let mut cursor = 0;
    for (start, placed) in &layout.at {
        out.extend_from_slice(&block[cursor..placed.carried_end]);
        out.resize(base + placed.to, 0);
        let size = placed.record.size(from);
        let bytes = block
            .get(*start..start + size)
            .ok_or(Refused::Truncated("an animation record"))?;
        match placed.record {
            Record::List { .. } => list(out, &animations, &layout)?,
            Record::Animation { params } => animation(out, bytes, params, block, &layout)?,
        }
        cursor = start + size;
    }
    out.extend_from_slice(&block[cursor..]);
    Ok(())
}

fn list(out: &mut Vec<u8>, animations: &[u64], layout: &Layout) -> Result<(), Refused> {
    let to = layout.sides.to;
    word(
        out,
        u32::try_from(animations.len()).map_err(|_| Refused::Overflow("animation_num"))?,
    );
    pad(out, to);
    for value in animations {
        push(out, layout.moved(*value)?, to, "an animation")?;
    }
    Ok(())
}

/// One `ANIMATION` record (`bytes`) in the target layout; each PARAM it names must not be a
/// `PARAM_TEX`.
fn animation(
    out: &mut Vec<u8>,
    bytes: &[u8],
    params: usize,
    block: &[u8],
    layout: &Layout,
) -> Result<(), Refused> {
    let Sides { from, to } = layout.sides;
    word(out, u32_at(bytes, 0, "an ANIMATION")?);
    word(out, u32_at(bytes, 4, "an ANIMATION")?);
    let cbuffers = pointer(bytes, 8, from, "an ANIMATION's cbuffers")?;
    push(out, layout.moved(cbuffers)?, to, "an ANIMATION's cbuffers")?;
    let crc_at = 8 + from.width;
    word(out, u32_at(bytes, crc_at, "an ANIMATION")?);
    zeros(
        bytes,
        crc_at + 4,
        from.pointers - 4,
        "an ANIMATION's padding",
    )?;
    pad(out, to);
    let params_at = crc_at + from.pointers;
    for index in 0..params {
        let value = pointer(bytes, params_at + from.width * index, from, "a PARAM")?;
        let moved = layout.moved(value)?;
        let at = usize::try_from(value).map_err(|_| Refused::Overflow("a PARAM"))?;
        if u32_at(block, at + 4, "a PARAM")? & PARAM_TYPE == PARAM_TEX {
            return Err(Refused::NotFormat("a PARAM_TEX, whose keys hold pointers"));
        }
        push(out, moved, to, "a PARAM")?;
    }
    Ok(())
}
