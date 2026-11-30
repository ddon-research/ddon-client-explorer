//! rDDOModelMontage (`.dmt`, 2,038 PC files), ported from the reconstructor's
//! `pc32/montage.rs` (031 plan-HOST-SERDE-3). The PS4 layout is DWARF's
//! (`shared/rDDOModelMontage.h`); the load (0x65edb0, `orbis-objdump`, a lead) adds the
//! header's address to each header pointer and to each non-zero `mindex` entry:
//!
//! | record | PC | PS4 |
//! |---|---|---|
//! | `.dmt` `HEADER` | 9 u32, then 8 u32 offsets +0x24 (0x44) | 9 u32, padding, 8 pointers +0x28 (0x68) |
//! | `mindex` | `montage_max` u32 offsets | `montage_max` pointers |
//!
//! The header's pointers are `parts`, `mindex`, `montage`, then the rest (`color`, `hide`, `se`,
//! `body`, `expression`), which hold no pointer. Every PC file is laid out alike (all 2,038
//! measured): `parts` (`parts_num` 12-byte PARTS) at the 16-byte boundary after
//! the header, `mindex` straight after them, `montage` (`montage_num` 0x28-byte MONTAGE)
//! straight after `mindex`, and the rest from the 16-byte boundary after `montage` to the
//! file's end, carried as it is. The PS4 side puts `mindex` at the next multiple of 8. Each side
//! writes its zero padding by that rule; a gap that is not that padding, a header pointer off
//! it, and a `mindex` entry outside `montage` are refused.

use super::{PC, PS4, Refused, Side, put, slice, u32_at, wide_at, zeros};

/// The class's two translations.
pub(crate) const CROSSING: super::Crossing = super::Crossing { to_ps4, to_pc };

/// A format's header: its magic and version, its leading u32s, the pointers after them, and
/// the u32s that count PARTS, MONTAGE and `mindex` entries.
struct Format {
    magic: u32,
    version: u32,
    words: usize,
    pointers: usize,
    parts_num_at: usize,
    montage_num_at: usize,
    montage_max_at: usize,
}

const DMT: Format = Format {
    magic: 0x0054_4d44,
    version: 10,
    words: 0x24,
    pointers: 8,
    parts_num_at: 0xc,
    montage_num_at: 0x10,
    montage_max_at: 0x14,
};

/// `PARTS` and `MONTAGE`, the same on both sides.
const PARTS: usize = 12;
const MONTAGE: usize = 0x28;
const ALIGN: usize = 16;
/// The header's pointers before the rest: parts, mindex, montage.
const PARTS_POINTER: usize = 0;
const MINDEX_POINTER: usize = 1;
const MONTAGE_POINTER: usize = 2;

/// A file's counts, read from its header (the same u32s on both sides).
struct Counts {
    parts: usize,
    montages: usize,
    mindex: usize,
}

/// Where a side's blocks start.
struct Starts {
    header_pointers: usize,
    parts: usize,
    mindex: usize,
    montage: usize,
    rest: usize,
}

impl Side {
    fn starts(self, format: &Format, counts: &Counts) -> Starts {
        let header_pointers = format.words.next_multiple_of(self.width);
        let parts = (header_pointers + self.width * format.pointers).next_multiple_of(ALIGN);
        let mindex = (parts + PARTS * counts.parts).next_multiple_of(self.width);
        let montage = mindex + self.width * counts.mindex;
        let rest = (montage + MONTAGE * counts.montages).next_multiple_of(ALIGN);
        Starts {
            header_pointers,
            parts,
            mindex,
            montage,
            rest,
        }
    }

    fn read(self, image: &[u8], at: usize, what: &'static str) -> Result<usize, Refused> {
        let value = wide_at(image, at, self.width, what)?;
        usize::try_from(value).map_err(|_| Refused::Overflow(what))
    }

    fn push(self, out: &mut Vec<u8>, value: usize, what: &'static str) -> Result<(), Refused> {
        put(out, value as u64, self.width, what)
    }
}

/// A PC `.dmt` in the PS4 layout.
pub(crate) fn to_ps4(image: &[u8]) -> Result<Vec<u8>, Refused> {
    translate(image, PC, PS4)
}

/// A PS4 `.dmt` image back in the PC layout.
pub(crate) fn to_pc(image: &[u8]) -> Result<Vec<u8>, Refused> {
    translate(image, PS4, PC)
}

/// The format whose magic and version `image` holds.
fn format_of(image: &[u8]) -> Result<&'static Format, Refused> {
    let magic = u32_at(image, 0, "the header")?;
    let version = u32_at(image, 4, "the header")?;
    if DMT.magic == magic && DMT.version == version {
        Ok(&DMT)
    } else {
        Err(Refused::NotFormat("no DMT magic of version 10"))
    }
}

/// The header pointer `index` (source offset `value`) on the target side.
fn header_pointer(
    index: usize,
    value: usize,
    source: &Starts,
    target: &Starts,
    len: usize,
) -> Result<usize, Refused> {
    match index {
        PARTS_POINTER => fixed(value, source.parts, target.parts),
        MINDEX_POINTER => fixed(value, source.mindex, target.mindex),
        MONTAGE_POINTER => fixed(value, source.montage, target.montage),
        _ if (source.rest..=len).contains(&value) => Ok(value - source.rest + target.rest),
        _ => Err(Refused::Layout(
            "a header offset outside the blocks after montage",
        )),
    }
}

fn translate(image: &[u8], from: Side, to: Side) -> Result<Vec<u8>, Refused> {
    let format = format_of(image)?;
    let count = |at| u32_at(image, at, "the header").map(|value| value as usize);
    let counts = Counts {
        parts: count(format.parts_num_at)?,
        montages: count(format.montage_num_at)?,
        mindex: count(format.montage_max_at)?,
    };
    let (source, target) = (from.starts(format, &counts), to.starts(format, &counts));
    if image.len() < source.rest {
        return Err(Refused::Truncated("the blocks"));
    }
    let mut out = Vec::with_capacity(image.len() + (target.rest - source.rest.min(target.rest)));
    out.extend_from_slice(&image[..format.words]);
    zeros(
        image,
        format.words,
        source.header_pointers - format.words,
        "the header's padding",
    )?;
    out.resize(target.header_pointers, 0);
    for index in 0..format.pointers {
        let value = from.read(
            image,
            source.header_pointers + from.width * index,
            "the header",
        )?;
        let moved = header_pointer(index, value, &source, &target, image.len())?;
        to.push(&mut out, moved, "a header offset")?;
    }
    let header_end = source.header_pointers + from.width * format.pointers;
    zeros(
        image,
        header_end,
        source.parts - header_end,
        "the padding before parts",
    )?;
    out.resize(target.parts, 0);
    let parts_end = source.parts + PARTS * counts.parts;
    out.extend_from_slice(slice(image, source.parts, PARTS * counts.parts, "parts")?);
    zeros(
        image,
        parts_end,
        source.mindex - parts_end,
        "the padding before mindex",
    )?;
    out.resize(target.mindex, 0);
    let montage_end = source.montage + MONTAGE * counts.montages;
    for index in 0..counts.mindex {
        let value = from.read(image, source.mindex + from.width * index, "mindex")?;
        let moved = match value {
            0 => 0,
            _ if (source.montage..montage_end).contains(&value) => {
                value - source.montage + target.montage
            }
            _ => return Err(Refused::Layout("a mindex entry outside montage")),
        };
        to.push(&mut out, moved, "a mindex entry")?;
    }
    out.extend_from_slice(slice(
        image,
        source.montage,
        MONTAGE * counts.montages,
        "montage",
    )?);
    zeros(
        image,
        montage_end,
        source.rest - montage_end,
        "the padding after montage",
    )?;
    out.resize(target.rest, 0);
    out.extend_from_slice(&image[source.rest..]);
    Ok(out)
}

/// A header pointer that must be where its side's rule puts its block.
fn fixed(value: usize, source: usize, target: usize) -> Result<usize, Refused> {
    if value == source {
        Ok(target)
    } else {
        Err(Refused::Layout(
            "a header offset not where its block's rule puts it",
        ))
    }
}
