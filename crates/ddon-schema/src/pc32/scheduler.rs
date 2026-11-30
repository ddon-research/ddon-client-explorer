//! rScheduler (`.sdl`, 2,476 PC files), ported from the reconstructor's `pc32/scheduler.rs`
//! (031 plan-HOST-SERDE-3). The PS4 layout is DWARF's
//! (`shared/rScheduler.h`); the load (0x11dee90, `orbis-objdump`, a lead) adds the header's
//! address to `meta_data`, the meta block's to a track's name, and the header's to its
//! `key_frame` and `key_value` (track types 6 to 16, by its jump table at 0x11df198; types 1 and
//! 5 move only the name, 2 and 3 the name and the DTI id at +0x10, 4 nothing). A
//! `TYPE_RESOURCE` (13) track's values are 8-byte offsets into the meta block, and a
//! `TYPE_STRING` (14) track's too:
//!
//! | record | PC | PS4 |
//! |---|---|---|
//! | `HEADER` | 0x18: `meta_data` u32 +0x14 | 0x20: padding +0x14, `meta_data` +0x18 |
//! | `TRACK` | 0x20: name u32 +8, the union u32 +0xc, `unit_group` +0x10, `key_frame` u32 +0x18, `key_value` u32 +0x1c | 0x30: name +8, the union +0x10, `unit_group` +0x18, `key_frame` +0x20, `key_value` +0x28 |
//! | a resource track's values | `key_num` u32 | `key_num` u64 |
//!
//! Every PC file (2,476 measured) holds the header, the tracks, the key data (each `key_value`
//! at a 16-byte boundary) and the meta block last. The key data and the meta block are carried
//! as they are, but for each resource track's values, which widen: the PS4 side then pads them
//! with zero bytes so that everything after them keeps its place modulo 16 (the PC size rounded
//! up to 16 bytes is added), as the tracks are padded by 8 bytes. A file offset inside a
//! widened array, a `TYPE_STRING` track with keys, and non-zero padding are refused.

use std::collections::BTreeMap;

use super::{Refused, put, slice, u32_at, wide_at, zeros};

/// The class's two translations.
pub(crate) const CROSSING: super::Crossing = super::Crossing { to_ps4, to_pc };

const MAGIC: u32 = 0x004c_4453;
const VERSION: u32 = 22;
/// `HEADER`'s bytes before `meta_data`, the same on both sides.
const HEADER_WORDS: usize = 0x14;
const ALIGN: usize = 16;
const TYPE_RESOURCE: u32 = 13;
const TYPE_STRING: u32 = 14;
/// The track types whose `key_frame` and `key_value` the load moves.
const KEYED: std::ops::RangeInclusive<u32> = 6..=16;

/// A side's layout.
#[derive(Clone, Copy)]
struct Side {
    width: usize,
    header: usize,
    track: usize,
}

const PC: Side = Side {
    width: 4,
    header: 0x18,
    track: 0x20,
};

const PS4: Side = Side {
    width: 8,
    header: 0x20,
    track: 0x30,
};

impl Side {
    /// Where the key data starts after `tracks` tracks: the PC straight after them, the PS4 at
    /// the place that keeps the PC's offsets modulo 16.
    fn data(self, tracks: usize) -> usize {
        let end = self.header + self.track * tracks;
        if self.width == PC.width {
            end
        } else {
            let pc = PC.header + PC.track * tracks;
            pc + (end - pc).next_multiple_of(ALIGN)
        }
    }

    fn read(self, image: &[u8], at: usize, what: &'static str) -> Result<usize, Refused> {
        let value = wide_at(image, at, self.width, what)?;
        usize::try_from(value).map_err(|_| Refused::Overflow(what))
    }
}

/// A PC `.sdl` in the PS4 layout.
pub(crate) fn to_ps4(image: &[u8]) -> Result<Vec<u8>, Refused> {
    translate(image, PC, PS4)
}

/// A PS4 `.sdl` image back in the PC layout.
pub(crate) fn to_pc(image: &[u8]) -> Result<Vec<u8>, Refused> {
    translate(image, PS4, PC)
}

/// One track as the source holds it.
struct Track {
    bits: u32,
    second: u32,
    name: usize,
    union: u32,
    unit_group: [u8; 8],
    key_frame: usize,
    key_value: usize,
}

impl Track {
    fn kind(&self) -> u32 {
        self.bits & 0xff
    }

    fn keys(&self) -> usize {
        (self.bits >> 16) as usize
    }

    fn read(image: &[u8], at: usize, from: Side) -> Result<Self, Refused> {
        let w = from.width;
        let union_at = 8 + w;
        zeros(image, at + union_at + 4, w - 4, "a track's union")?;
        let unit_at = union_at + w;
        Ok(Self {
            bits: u32_at(image, at, "a track")?,
            second: u32_at(image, at + 4, "a track")?,
            name: from.read(image, at + 8, "a track's name")?,
            union: u32_at(image, at + union_at, "a track")?,
            unit_group: slice(image, at + unit_at, 8, "a track")?
                .try_into()
                .map_err(|_| Refused::Truncated("a track"))?,
            key_frame: from.read(image, at + unit_at + 8, "a track's key_frame")?,
            key_value: from.read(image, at + unit_at + 8 + w, "a track's key_value")?,
        })
    }
}

/// The widened arrays (resource values) by their source offset, with their source size and the
/// shift they add to every offset after them.
struct Shifts {
    data_from: usize,
    data_to: usize,
    widened: BTreeMap<usize, Widened>,
}

#[derive(Clone, Copy)]
struct Widened {
    keys: usize,
    /// The bytes the array spans on the source side, the PS4's padding after it included.
    size: usize,
    /// What it adds to the offsets after it, going PC to PS4 (negated the other way).
    grows: usize,
}

impl Shifts {
    /// The target offset of the source file offset `value`; zero stays zero.
    fn moved(&self, value: usize, forward: bool) -> Result<usize, Refused> {
        if value == 0 {
            return Ok(0);
        }
        if value < self.data_from {
            return Err(Refused::Layout("a file offset before the key data"));
        }
        let mut moved = value - self.data_from + self.data_to;
        for (start, array) in &self.widened {
            if *start >= value {
                break;
            }
            if value < start + array.size {
                return Err(Refused::Layout(
                    "a file offset inside a resource track's values",
                ));
            }
            moved = if forward {
                moved + array.grows
            } else {
                moved - array.grows
            };
        }
        Ok(moved)
    }
}

fn translate(image: &[u8], from: Side, to: Side) -> Result<Vec<u8>, Refused> {
    if u32_at(image, 0, "the header")? != MAGIC
        || u32_at(image, 4, "the header")? & 0xffff != VERSION
    {
        return Err(Refused::NotFormat("no SDL magic of version 22"));
    }
    let forward = to.width > from.width;
    let tracks_num = u32_at(image, 4, "the header")? as usize >> 16;
    zeros(
        image,
        HEADER_WORDS,
        from.header - from.width - HEADER_WORDS,
        "the header's padding",
    )?;
    let meta = from.read(image, from.header - from.width, "meta_data")?;
    let tracks = (0..tracks_num)
        .map(|index| Track::read(image, from.header + from.track * index, from))
        .collect::<Result<Vec<_>, _>>()?;
    let (data_from, data_to) = (from.data(tracks_num), to.data(tracks_num));
    let tracks_end = from.header + from.track * tracks_num;
    zeros(
        image,
        tracks_end,
        data_from - tracks_end,
        "the padding after the tracks",
    )?;
    let shifts = Shifts {
        data_from,
        data_to,
        widened: widened(&tracks, forward)?,
    };
    let mut out = Vec::with_capacity(image.len() + image.len() / 2);
    out.extend_from_slice(slice(image, 0, HEADER_WORDS, "the header")?);
    out.resize(to.header - to.width, 0);
    put(
        &mut out,
        shifts.moved(meta, forward)? as u64,
        to.width,
        "meta_data",
    )?;
    for track in &tracks {
        write(&mut out, track, &shifts, forward, to)?;
    }
    out.resize(data_to, 0);
    let mut cursor = data_from;
    for (start, array) in &shifts.widened {
        if *start < cursor {
            return Err(Refused::Layout("two resource tracks' values overlap"));
        }
        out.extend_from_slice(slice(image, cursor, start - cursor, "the key data")?);
        let begin = out.len();
        for index in 0..array.keys {
            let value = wide_at(
                image,
                start + from.width * index,
                from.width,
                "a resource value",
            )?;
            put(&mut out, value, to.width, "a resource value")?;
        }
        let pad = array.grows + PC.width * array.keys - PS4.width * array.keys;
        if forward {
            out.resize(begin + PS4.width * array.keys + pad, 0);
        } else {
            let pad_at = start + PS4.width * array.keys;
            zeros(image, pad_at, pad, "a resource array's padding")?;
        }
        cursor = start + array.size;
    }
    out.extend_from_slice(
        image
            .get(cursor..)
            .ok_or(Refused::Truncated("the key data"))?,
    );
    Ok(out)
}

/// The resource tracks' value arrays by their source offset; a `TYPE_STRING` track with keys is
/// refused.
fn widened(tracks: &[Track], forward: bool) -> Result<BTreeMap<usize, Widened>, Refused> {
    let mut widened = BTreeMap::new();
    for track in tracks {
        if track.kind() == TYPE_STRING && track.keys() != 0 {
            return Err(Refused::NotFormat("a TYPE_STRING track with keys"));
        }
        if track.kind() == TYPE_RESOURCE && track.keys() != 0 {
            let keys = track.keys();
            let grows = (PC.width * keys).next_multiple_of(ALIGN);
            let size = if forward {
                PC.width * keys
            } else {
                grows + PC.width * keys
            };
            let array = Widened { keys, size, grows };
            if widened.insert(track.key_value, array).is_some() {
                return Err(Refused::Layout("two resource tracks share their values"));
            }
        }
    }
    Ok(widened)
}

/// One track in `to`'s layout.
fn write(
    out: &mut Vec<u8>,
    track: &Track,
    shifts: &Shifts,
    forward: bool,
    to: Side,
) -> Result<(), Refused> {
    out.extend_from_slice(&track.bits.to_le_bytes());
    out.extend_from_slice(&track.second.to_le_bytes());
    put(out, track.name as u64, to.width, "a track's name")?;
    out.extend_from_slice(&track.union.to_le_bytes());
    out.resize(out.len() + to.width - 4, 0);
    out.extend_from_slice(&track.unit_group);
    let (frame, value) = if KEYED.contains(&track.kind()) {
        (
            shifts.moved(track.key_frame, forward)?,
            shifts.moved(track.key_value, forward)?,
        )
    } else if track.key_frame == 0 && track.key_value == 0 {
        (0, 0)
    } else {
        return Err(Refused::Layout(
            "keys on a track type the load leaves unmoved",
        ));
    };
    put(out, frame as u64, to.width, "a track's key_frame")?;
    put(out, value as u64, to.width, "a track's key_value")
}
