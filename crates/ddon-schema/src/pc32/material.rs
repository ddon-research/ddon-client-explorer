//! rMaterial (`.mrl`, 14,122 PC files), ported from the reconstructor's `pc32/material.rs`
//! (031 plan-HOST-SERDE-1 to -3). The layouts are DWARF's (`shared/rMaterial.h`,
//! `nDrawMaterial.h`) for the PS4 side and the research report's (every file measured) for the
//! PC side:
//!
//! | record | PC | PS4 |
//! |---|---|---|
//! | `HEADER` | 0x1c: textures u32 +0x14, materials u32 +0x18 | 0x28: `padding1` +0x14, textures +0x18, materials +0x20 |
//! | `TEXTURE_INFO` | 0x4c: ptex +4, plut +8, the rest +0xc | 0x58: `padding` +4, ptex +8, plut +0x10, the rest +0x18 |
//! | `MATERIAL_INFO` | 0x3c: `state_bufsize` +8, states +0x34, animation_list +0x38 | 0x48: `padding` +4, `state_bufsize` +0xc, states +0x38, animation_list +0x40 |
//! | `nDraw::Material::STATE` | 12: bits, ivalue u32, crc | 0x18: `padding` +4, ivalue (uintptr) +8, crc +0x10, padding +0x14 |
//!
//! Each material's state block is its STATE array followed by opaque data. A type-1 STATE's
//! ivalue is an offset from the block's start into that data, so it moves by the array's growth,
//! and `state_bufsize` grows with it. A material's animation block (`animation`) is its own
//! block, and `animation_bufsize` is its size on each side.
//!
//! The blocks follow the records in file order. On the PC a state block starts at the next
//! 16-byte boundary and an animation block straight after the block before it; the file ends at
//! the 16-byte boundary after a last state block and straight after a last animation block
//! (every animation file). On the PS4 every block starts at the next 16-byte boundary and the
//! file ends at the one after its last block. Each side writes its own zero padding by its rule,
//! and a gap that is not that padding is refused.
//!
//! 13 of pd006's files hold bytes after an animation block, ending in 16 to 32 bytes of 0xcd
//! fill, which their last PARAM runs into past `animation_bufsize`. Each side carries those
//! bytes, up to the gap's last 0xcd, straight after the block, so the PARAM reads the same bytes
//! on both, and places the next block (or the file's end) by its rule after them.

mod animation;

use super::{Refused, put, signed, slice, u32_at, wide_at, zeros};

/// The class's two translations.
pub(crate) const CROSSING: super::Crossing = super::Crossing { to_ps4, to_pc };

/// `HEADER::magic`, `MRL\0`, and the version every PC file holds.
const MAGIC: u32 = 0x004c_524d;
const VERSION: u32 = 34;
/// `HEADER`'s five leading u32s (magic, version, material_num, texture_num, shader_version).
const COUNTS: usize = 0x14;
const MATERIAL_NUM_AT: usize = 8;
const TEXTURE_NUM_AT: usize = 0xc;
/// `TEXTURE_INFO`'s bytes after plut, the same 0x40 on both sides.
const TEXTURE_REST: usize = 0x40;
/// `MATERIAL_INFO`'s words carried at its start: the first, then (after the PS4 padding) the
/// second.
const MATERIAL_WORD: usize = 4;
/// `MATERIAL_INFO`'s bytes between `state_bufsize` and `states`, the same 0x28 on both sides:
/// `state_num` (low 12 bits) at +0xc in it, `animation_bufsize` at +0x24.
const MATERIAL_MIDDLE: usize = 0x28;
const STATE_NUM_IN_MIDDLE: usize = 0xc;
const ANIMATION_SIZE_IN_MIDDLE: usize = 0x24;
const STATE_NUM: u32 = 0xfff;
/// A STATE's type (its low 4 bits) whose ivalue is a block-relative offset.
const OFFSET_TYPE: u32 = 1;
/// The blocks' and the file's alignment.
const ALIGN: usize = 16;
/// The fill byte pd006's files hold after an animation block.
const FILL: u8 = 0xcd;

/// One side's layout.
#[derive(Clone, Copy)]
struct Side {
    width: usize,
    header: usize,
    texture: usize,
    material: usize,
    state: usize,
    /// The byte where each record's pointers start (PS4: after a 4-byte padding member).
    pointers: usize,
    /// Where an animation block starts after the block before it: the next multiple of this.
    animation_align: usize,
}

const PC: Side = Side {
    width: 4,
    header: 0x1c,
    texture: 0x4c,
    material: 0x3c,
    state: 12,
    pointers: 4,
    animation_align: 4,
};

const PS4: Side = Side {
    width: 8,
    header: 0x28,
    texture: 0x58,
    material: 0x48,
    state: 0x18,
    pointers: 8,
    animation_align: ALIGN,
};

impl Side {
    /// The alignment a block of `kind` starts at, and the file's end after it.
    const fn align(self, kind: Kind) -> usize {
        match kind {
            Kind::State => ALIGN,
            Kind::Animation => self.animation_align,
        }
    }
}

/// A block's kind.
#[derive(Clone, Copy)]
enum Kind {
    State,
    Animation,
}

/// One block as the source side holds it.
struct Block {
    material: usize,
    kind: Kind,
    start: usize,
    size: usize,
}

/// Where a material's blocks start in the target image, and its animation block's size there.
#[derive(Clone, Copy, Default)]
struct Placed {
    states: Option<usize>,
    animation: Option<Span>,
}

/// A translated animation block: its start in the target image and its size there.
#[derive(Clone, Copy)]
struct Span {
    at: usize,
    size: u32,
}

/// A PC `.mrl` in the PS4 layout.
pub(crate) fn to_ps4(image: &[u8]) -> Result<Vec<u8>, Refused> {
    translate(image, PC, PS4)
}

/// A PS4 `.mrl` image back in the PC layout.
pub(crate) fn to_pc(image: &[u8]) -> Result<Vec<u8>, Refused> {
    translate(image, PS4, PC)
}

fn pointer(image: &[u8], at: usize, side: Side, what: &'static str) -> Result<u64, Refused> {
    wide_at(image, at, side.width, what)
}

fn push(out: &mut Vec<u8>, value: u64, side: Side, what: &'static str) -> Result<(), Refused> {
    put(out, value, side.width, what)
}

fn word(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// The padding a side writes between a record's first word and its pointers.
fn pad(out: &mut Vec<u8>, side: Side) {
    out.resize(out.len() + side.pointers - 4, 0);
}

/// One material record as read.
struct Material {
    first: u32,
    second: u32,
    /// `state_bufsize` as the source side holds it.
    size: u32,
    middle: Vec<u8>,
    states: u64,
    animation: u64,
    /// `animation_bufsize` as the source side holds it.
    animation_size: u32,
}

impl Material {
    fn count(&self) -> usize {
        let at = STATE_NUM_IN_MIDDLE;
        (u32::from_le_bytes([
            self.middle[at],
            self.middle[at + 1],
            self.middle[at + 2],
            self.middle[at + 3],
        ]) & STATE_NUM) as usize
    }
}

/// The two sides of one translation.
#[derive(Clone, Copy)]
struct Sides {
    from: Side,
    to: Side,
}

fn translate(image: &[u8], from: Side, to: Side) -> Result<Vec<u8>, Refused> {
    let sides = Sides { from, to };
    if u32_at(image, 0, "the header")? != MAGIC || u32_at(image, 4, "the header")? != VERSION {
        return Err(Refused::NotFormat("no MRL magic of version 34"));
    }
    let materials_num = u32_at(image, MATERIAL_NUM_AT, "the header")? as usize;
    let textures_num = u32_at(image, TEXTURE_NUM_AT, "the header")? as usize;
    let header_pointers = from.header - 2 * from.width;
    zeros(image, COUNTS, header_pointers - COUNTS, "padding1")?;
    let materials_at = from.header + from.texture * textures_num;
    if pointer(image, header_pointers, from, "the header")? != from.header as u64
        || pointer(image, header_pointers + from.width, from, "the header")? != materials_at as u64
    {
        return Err(Refused::Layout("the header's offsets"));
    }
    let records_end = materials_at + from.material * materials_num;
    slice(image, 0, records_end, "the records")?;
    let mut out = Vec::with_capacity(image.len() * 2);
    out.extend_from_slice(&image[..COUNTS]);
    out.resize(to.header - 2 * to.width, 0);
    let to_materials = to.header + to.texture * textures_num;
    push(&mut out, to.header as u64, to, "the header")?;
    push(&mut out, to_materials as u64, to, "the header")?;
    for index in 0..textures_num {
        texture(image, from.header + from.texture * index, &mut out, sides)?;
    }
    let materials = (0..materials_num)
        .map(|index| Material::read(image, materials_at + from.material * index, from))
        .collect::<Result<Vec<_>, _>>()?;
    out.resize(to_materials + to.material * materials_num, 0);
    let placed = blocks(image, records_end, &materials, &mut out, sides)?;
    let mut records = Vec::with_capacity(to.material * materials_num);
    for (material, at) in materials.iter().zip(&placed) {
        material.write(&mut records, *at, sides)?;
    }
    out[to_materials..to_materials + records.len()].copy_from_slice(&records);
    Ok(out)
}

/// One `TEXTURE_INFO` at `at`, in `to`'s layout.
fn texture(image: &[u8], at: usize, out: &mut Vec<u8>, sides: Sides) -> Result<(), Refused> {
    let Sides { from, to } = sides;
    word(out, u32_at(image, at, "a texture")?);
    zeros(image, at + 4, from.pointers - 4, "a texture's padding")?;
    pad(out, to);
    let ptex = pointer(image, at + from.pointers, from, "a texture")?;
    let plut = pointer(image, at + from.pointers + from.width, from, "a texture")?;
    push(out, ptex, to, "a texture's ptex")?;
    push(out, plut, to, "a texture's plut")?;
    let rest = at + from.pointers + 2 * from.width;
    out.extend_from_slice(slice(image, rest, TEXTURE_REST, "a texture")?);
    Ok(())
}

/// The state and animation blocks after the records (which end at `cursor`), in file order,
/// each where its side's rule puts it; each material's placement in `out`.
fn blocks(
    image: &[u8],
    mut cursor: usize,
    materials: &[Material],
    out: &mut Vec<u8>,
    sides: Sides,
) -> Result<Vec<Placed>, Refused> {
    let Sides { from, to } = sides;
    let mut order = Vec::new();
    for (index, material) in materials.iter().enumerate() {
        let start = |value: u64, what| usize::try_from(value).map_err(|_| Refused::Overflow(what));
        if material.size != 0 {
            order.push(Block {
                material: index,
                kind: Kind::State,
                start: start(material.states, "states")?,
                size: material.size as usize,
            });
        }
        if material.animation_size != 0 {
            order.push(Block {
                material: index,
                kind: Kind::Animation,
                start: start(material.animation, "animation_list")?,
                size: material.animation_size as usize,
            });
        }
    }
    order.sort_by_key(|block| block.start);
    let starts: Vec<usize> = order.iter().map(|block| block.start).collect();
    let mut placed = vec![Placed::default(); materials.len()];
    let mut last = None;
    for (index, block) in order.into_iter().enumerate() {
        let (start, size) = (block.start, block.size);
        if start != cursor.next_multiple_of(from.align(block.kind)) {
            return Err(Refused::Layout("a block not where its side's rule puts it"));
        }
        zeros(image, cursor, start - cursor, "the padding before a block")?;
        let bytes = slice(image, start, size, "a block")?;
        out.resize(out.len().next_multiple_of(to.align(block.kind)), 0);
        let at = out.len();
        let slot = &mut placed[block.material];
        match block.kind {
            Kind::State => {
                slot.states = Some(at);
                states(out, bytes, materials[block.material].count(), sides)?;
            }
            Kind::Animation => {
                animation::translate(out, bytes, sides)?;
                let size = u32::try_from(out.len() - at)
                    .map_err(|_| Refused::Overflow("animation_bufsize"))?;
                slot.animation = Some(Span { at, size });
            }
        }
        cursor = start + size;
        if matches!(block.kind, Kind::Animation) {
            let bound = starts.get(index + 1).copied().unwrap_or(image.len());
            let tail = image[cursor..bound.max(cursor)]
                .iter()
                .rposition(|byte| *byte == FILL)
                .map_or(0, |last| last + 1);
            out.extend_from_slice(&image[cursor..cursor + tail]);
            cursor += tail;
        }
        last = Some(block.kind);
    }
    if image.len() != cursor.next_multiple_of(last.map_or(ALIGN, |kind| from.align(kind))) {
        return Err(Refused::Layout(
            "the file does not end where its side's rule puts it",
        ));
    }
    zeros(
        image,
        cursor,
        image.len() - cursor,
        "the padding at the end",
    )?;
    out.resize(
        out.len()
            .next_multiple_of(last.map_or(ALIGN, |kind| to.align(kind))),
        0,
    );
    Ok(placed)
}

impl Material {
    /// The `MATERIAL_INFO` at `at` on side `from`. An `animation_list` without an
    /// `animation_bufsize`, or the reverse, is refused: no block would carry it.
    fn read(image: &[u8], at: usize, from: Side) -> Result<Self, Refused> {
        let first = u32_at(image, at, "a material")?;
        zeros(image, at + 4, from.pointers - 4, "a material's padding")?;
        let second = u32_at(image, at + from.pointers, "a material")?;
        let size = u32_at(image, at + from.pointers + MATERIAL_WORD, "a material")?;
        let middle_at = at + from.pointers + 2 * MATERIAL_WORD;
        let middle = slice(image, middle_at, MATERIAL_MIDDLE, "a material")?.to_vec();
        let pointers = middle_at + MATERIAL_MIDDLE;
        let states = pointer(image, pointers, from, "a material")?;
        let animation = pointer(image, pointers + from.width, from, "a material")?;
        let animation_size = u32_at(&middle, ANIMATION_SIZE_IN_MIDDLE, "a material")?;
        if (animation_size == 0) != (animation == 0) {
            return Err(Refused::Layout(
                "an animation_list and animation_bufsize not both set",
            ));
        }
        Ok(Self {
            first,
            second,
            size,
            middle,
            states,
            animation,
            animation_size,
        })
    }

    /// The record in `to`'s layout, its blocks where `placed` put them.
    fn write(&self, records: &mut Vec<u8>, placed: Placed, sides: Sides) -> Result<(), Refused> {
        let Sides { from, to } = sides;
        word(records, self.first);
        pad(records, to);
        word(records, self.second);
        let size = if self.size == 0 {
            0
        } else {
            let grown = i64::from(self.size)
                + (signed(to.state) - signed(from.state)) * signed(self.count());
            u32::try_from(grown).map_err(|_| Refused::Overflow("state_bufsize"))?
        };
        word(records, size);
        let middle_at = records.len();
        records.extend_from_slice(&self.middle);
        let states = placed.states.map_or(self.states, |at| at as u64);
        push(records, states, to, "a material's states")?;
        let animation = placed.animation.map_or(self.animation, |span| {
            let at = middle_at + ANIMATION_SIZE_IN_MIDDLE;
            records[at..at + 4].copy_from_slice(&span.size.to_le_bytes());
            span.at as u64
        });
        push(records, animation, to, "a material's animation_list")
    }
}

/// One state block in `to`'s layout: its STATE array widened or narrowed, a type-1 ivalue moved
/// by the array's growth, then the data after the array.
fn states(out: &mut Vec<u8>, block: &[u8], count: usize, sides: Sides) -> Result<(), Refused> {
    let Sides { from, to } = sides;
    let array = from.state * count;
    if array > block.len() {
        return Err(Refused::Layout(
            "the STATE array is longer than state_bufsize",
        ));
    }
    let grow = (signed(to.state) - signed(from.state)) * signed(count);
    for index in 0..count {
        let at = from.state * index;
        let bits = u32_at(block, at, "a STATE")?;
        zeros(block, at + 4, from.pointers - 4, "a STATE's padding")?;
        let mut value = pointer(block, at + from.pointers, from, "a STATE")?;
        let crc_at = at + from.pointers + from.width;
        let crc = u32_at(block, crc_at, "a STATE")?;
        zeros(
            block,
            crc_at + 4,
            from.state - (crc_at + 4 - at),
            "a STATE's padding",
        )?;
        if bits & 0xf == OFFSET_TYPE {
            if value < array as u64 || value >= block.len() as u64 {
                return Err(Refused::Layout("a type-1 ivalue outside its block's data"));
            }
            value = value.wrapping_add_signed(grow);
        }
        word(out, bits);
        pad(out, to);
        push(out, value, to, "a STATE's ivalue")?;
        word(out, crc);
        out.resize(out.len() + to.state - (to.pointers + to.width + 4), 0);
    }
    out.extend_from_slice(&block[array..]);
    Ok(())
}
