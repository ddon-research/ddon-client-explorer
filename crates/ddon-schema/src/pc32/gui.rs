//! rGUI (`.gui`). The layouts are `rGUI.h`'s `HEADER` and `nGUI.h`'s records; `rGUI::load`
//! reads the whole file, checks the magic and version, and `rGUI::setData` adds the file's
//! base to the header's slots and each section's base to the records' slots:
//!
//! | block | PC | PS4 |
//! |---|---|---|
//! | `HEADER` | 0xa0 the same, 33 slots of 4 | 0xa0 the same, 33 slots of 8 |
//! | the 24 record sections, the keys among them | `ORDER`, slots of 4 | `ORDER`, slots of 8 |
//! | font filters, strings, values, extend data, vertices | the same bytes | the same bytes |
//!
//! - The font filters (`rGUI::createFontFilter`) are a stream of `u32`s, and each class's
//!   `setExtendData` that reads its data reads `u32`s and floats: the same on both sides.
//! - The values of 1, 4 and 16 bytes are the same, but for a string's (`PARAM_TYPE_STRING`), a
//!   `uintptr` that `setData` adds the strings' base to: its width differs, and a parameter of
//!   that type is refused by name.
//! - The slots hold indices, or offsets into a section, and `setData` reads their low half; the
//!   texture's path and name are `uintptr`s. Every slot is carried zero-extended, and a slot
//!   whose high half is not zero is refused.
//!
//! On both sides the sections lie in `ORDER`, the header and each record section followed by
//! zeros to the next multiple of 16, each byte section up to the next section, the last one
//! ending the file. A pointer the load fills in is zero on both sides, and so is each PS4
//! padding member.

use super::{PC, PS4, Refused, Side, put, slice, u32_at, wide_at, zeros};
use crate::gui::ParamType;

/// The class's two translations.
pub(crate) const CROSSING: super::Crossing = super::Crossing { to_ps4, to_pc };

const MAGIC: u32 = 0x0049_5547;
const VERSION: u32 = 0x0002_1f13;
/// `HEADER::startFlowIndex`, the first slot, and the slots from it on.
const SLOTS: usize = 0xa0;
const SLOT_COUNT: usize = 33;
/// `HEADER::instExeParamOffset`: a parameter's index, not an offset.
const INST_EXE_PARAM: usize = 31;
/// A section's alignment.
const ALIGN: usize = 16;

/// A part of a record.
#[derive(Clone, Copy)]
enum Part {
    /// Bytes that are the same on both sides.
    Same(usize),
    /// A pointer-width slot.
    Slot,
    /// A parameter's 4 bytes of bits, its type among them, then 4 of padding on the PS4.
    Type,
    /// Padding on the PS4.
    Ps4Pad,
    /// Padding on the PC.
    PcPad(usize),
}

use Part::{PcPad, Ps4Pad, Same, Slot, Type};

impl Part {
    fn size(self, side: Side) -> usize {
        let ps4_pad = if side == PS4 { 4 } else { 0 };
        match self {
            Same(len) => len,
            Slot => side.width,
            Type => 4 + ps4_pad,
            Ps4Pad => ps4_pad,
            PcPad(len) => {
                if side == PC {
                    len
                } else {
                    0
                }
            }
        }
    }
}

/// What a header slot leads to.
#[derive(Clone, Copy)]
enum Section {
    /// Records, their count at this offset of the header.
    Records(usize, &'static [Part]),
    /// Bytes that are the same on both sides, up to the next section.
    Raw,
}

/// `nGUI::FONT`, `MESSAGE` and `GUIRESOURCE`.
const RESOURCE: &[Part] = &[Same(4), Ps4Pad, Slot, Slot];
/// `nGUI::FLOW_INPUT` and `FLOW_SWITCH`, and `KEY`.
const COUNTED: &[Part] = &[Same(4), Ps4Pad, Slot];

/// The sections in their files' order, each with its header slot's number.
const ORDER: [(usize, Section); 31] = [
    (1, Section::Records(0x28, &[Same(0x10), Slot, Slot])), // ANIMATION
    (2, Section::Records(0x2c, &[Same(8), Slot])),          // SEQUENCE
    (
        3,
        Section::Records(0x30, &[Same(0x10), Slot, Slot, Slot, Slot, Slot]),
    ), // OBJECT
    (4, Section::Records(0x34, &[Same(8), Slot, Slot])),    // OBJ_SEQUENCE
    (5, Section::Records(0x38, &[Type, Slot, Slot, Slot])), // INIT_PARAM
    (
        6,
        Section::Records(0x3c, &[Type, Slot, Same(4), Ps4Pad, Slot, Slot, Slot]),
    ), // PARAM
    (
        7,
        Section::Records(0x44, &[Same(0x14), Ps4Pad, Slot, Slot, Slot, Slot]),
    ), // INSTANCE
    (8, Section::Records(0x48, &[Same(0xc), Ps4Pad, Slot, Slot])), // FLOW
    (9, Section::Records(0x4c, &[Same(0x1c), Ps4Pad, Slot, Slot])), // FLOW_PROCESS
    (10, Section::Records(0x50, COUNTED)),                  // FLOW_INPUT
    (11, Section::Records(0x54, COUNTED)),                  // FLOW_SWITCH
    (12, Section::Records(0x58, &[Slot, Slot])),            // FLOW_FUNCTION
    (13, Section::Records(0x5c, &[Same(0xc), Ps4Pad, Slot])), // ACTION
    (14, Section::Records(0x60, &[Slot])),                  // INPUT_CONDITION
    (15, Section::Records(0x68, &[Same(0xc)])),             // SWITCH_OPERATOR
    (16, Section::Records(0x64, &[Same(8), Slot, Slot])),   // SWITCH_CONDITION
    (
        17,
        Section::Records(0x6c, &[Same(8), Slot, Slot, Same(0xc), Ps4Pad]),
    ), // VARIABLE
    (
        18,
        Section::Records(0x70, &[Same(0x28), Slot, Slot, Slot, PcPad(0xc)]),
    ), // TEXTURE
    (19, Section::Records(0x74, RESOURCE)),                 // FONT
    (20, Section::Raw),                                     // the font filters
    (21, Section::Records(0x7c, RESOURCE)),                 // MESSAGE
    (22, Section::Records(0x80, RESOURCE)),                 // GUIRESOURCE
    (23, Section::Records(0x84, &[Same(8), Slot, Slot])),   // GENERALRESOURCE
    (24, Section::Records(0x88, &[Same(0x30), Slot])),      // CAMERA_SETTING
    (26, Section::Records(0x40, COUNTED)),                  // KEY
    (27, Section::Raw),                                     // the values of 1 byte
    (28, Section::Raw),                                     // the values of 4
    (29, Section::Raw),                                     // the values of 16
    (30, Section::Raw),                                     // the extend data
    (25, Section::Raw),                                     // the strings
    (32, Section::Raw),                                     // the vertices
];

/// A PC `.gui` in the PS4 layout.
pub(crate) fn to_ps4(image: &[u8]) -> Result<Vec<u8>, Refused> {
    translate(image, PC, PS4)
}

/// A PS4 `.gui` image back in the PC layout.
pub(crate) fn to_pc(image: &[u8]) -> Result<Vec<u8>, Refused> {
    translate(image, PS4, PC)
}

/// Where a slot's section is on each side: 0 for one the file does not have.
#[derive(Clone, Copy)]
struct Place {
    source: usize,
    target: usize,
}

/// The places by slot.
type Places = [Place; SLOT_COUNT];

fn translate(image: &[u8], from: Side, to: Side) -> Result<Vec<u8>, Refused> {
    if u32_at(image, 0, "the header")? != MAGIC || u32_at(image, 4, "the header")? != VERSION {
        return Err(Refused::NotFormat("no GUI magic of version 0x21f13"));
    }
    let places = places(image, from, to)?;
    let mut walk = Walk::new(image, from, to);
    walk.bytes(8, "the header")?;
    // `HEADER::size`, the whole file's.
    let size = u32_at(image, 8, "the header")?;
    if usize::try_from(size).ok() != Some(image.len()) {
        return Err(Refused::Layout("HEADER::size is not the file's length"));
    }
    walk.at += 4;
    let size_at = walk.out.len();
    walk.out.extend_from_slice(&[0; 4]);
    walk.bytes(SLOTS - 0xc, "the header")?;
    for (slot, place) in places.into_iter().enumerate() {
        if slot == 0 || slot == INST_EXE_PARAM {
            walk.value("a header's index")?;
        } else {
            walk.fixed(place.source, place.target, "a section")?;
        }
    }
    walk.align(ALIGN, "the header")?;
    for (at, (slot, section)) in ORDER.into_iter().enumerate() {
        if places[slot].source == 0 {
            continue;
        }
        match section {
            Section::Raw => {
                let end = next(&places, at).unwrap_or(image.len());
                walk.bytes(end - places[slot].source, "a section")?;
            }
            Section::Records(count, parts) => {
                for _ in 0..u32_at(image, count, "the header")? {
                    record(&mut walk, parts)?;
                }
                walk.align(ALIGN, "a section's padding")?;
            }
        }
    }
    let mut out = walk.finish();
    let size = u32::try_from(out.len()).map_err(|_| Refused::Overflow("HEADER::size"))?;
    out[size_at..size_at + 4].copy_from_slice(&size.to_le_bytes());
    Ok(out)
}

/// The source's offset of the section after `ORDER[at]` that the file has.
fn next(places: &Places, at: usize) -> Option<usize> {
    ORDER[at + 1..]
        .iter()
        .map(|(slot, _)| places[*slot].source)
        .find(|offset| *offset != 0)
}

/// Where the source's sections are and the target's will be, refused where they do not follow
/// one another from the header to the file's end.
fn places(image: &[u8], from: Side, to: Side) -> Result<Places, Refused> {
    let mut places = [Place {
        source: 0,
        target: 0,
    }; SLOT_COUNT];
    for (slot, place) in places.iter_mut().enumerate() {
        let offset = wide_at(image, SLOTS + slot * from.width, from.width, "the header")?;
        place.source = usize::try_from(offset).map_err(|_| Refused::Overflow("a section"))?;
    }
    let header = |side: Side| (SLOTS + SLOT_COUNT * side.width).next_multiple_of(ALIGN);
    let (mut source, mut target) = (header(from), header(to));
    for (at, (slot, section)) in ORDER.into_iter().enumerate() {
        let records = match section {
            Section::Raw => 0,
            Section::Records(count, _) => usize::try_from(u32_at(image, count, "the header")?)
                .map_err(|_| Refused::Overflow("a section's count"))?,
        };
        if places[slot].source == 0 {
            if records != 0 {
                return Err(Refused::Layout("records without a section"));
            }
            continue;
        }
        if places[slot].source != source {
            return Err(Refused::Layout("a section not after the one before it"));
        }
        places[slot].target = target;
        match section {
            Section::Raw => {
                let end = next(&places, at).unwrap_or(image.len());
                let len = end
                    .checked_sub(source)
                    .ok_or(Refused::Layout("a section not after the one before it"))?;
                source += len;
                target += len;
            }
            Section::Records(_, parts) => {
                let size = |side| parts.iter().map(|part| part.size(side)).sum::<usize>();
                source = (source + records * size(from)).next_multiple_of(ALIGN);
                target = (target + records * size(to)).next_multiple_of(ALIGN);
            }
        }
    }
    if source == image.len() {
        Ok(places)
    } else {
        Err(Refused::Layout("the last section does not end the file"))
    }
}

fn record(walk: &mut Walk<'_>, parts: &[Part]) -> Result<(), Refused> {
    for part in parts {
        match *part {
            Same(len) => walk.bytes(len, "a record")?,
            Slot => walk.value("a record's slot")?,
            Ps4Pad => walk.pad(PS4, 4, "a record's padding")?,
            PcPad(len) => walk.pad(PC, len, "a record's padding")?,
            Type => {
                if walk.image.get(walk.at).copied().map(ParamType::from_raw)
                    == Some(ParamType::String)
                {
                    return Err(Refused::Layout(
                        "a parameter of type PARAM_TYPE_STRING, whose uintptr values differ in \
                         width",
                    ));
                }
                walk.bytes(4, "a parameter")?;
                walk.pad(PS4, 4, "a parameter's padding")?;
            }
        }
    }
    Ok(())
}

/// A translation that reads the source front to back and writes the target's twin of each
/// part.
struct Walk<'a> {
    image: &'a [u8],
    at: usize,
    out: Vec<u8>,
    from: Side,
    to: Side,
}

impl<'a> Walk<'a> {
    fn new(image: &'a [u8], from: Side, to: Side) -> Self {
        Self {
            image,
            at: 0,
            out: Vec::with_capacity(image.len() * 2),
            from,
            to,
        }
    }

    /// `len` bytes, the same on both sides.
    fn bytes(&mut self, len: usize, what: &'static str) -> Result<(), Refused> {
        self.out
            .extend_from_slice(slice(self.image, self.at, len, what)?);
        self.at += len;
        Ok(())
    }

    /// A pointer-width value, carried zero-extended or narrowed.
    fn value(&mut self, what: &'static str) -> Result<(), Refused> {
        let value = wide_at(self.image, self.at, self.from.width, what)?;
        self.at += self.from.width;
        put(&mut self.out, value, self.to.width, what)
    }

    /// An offset that must be `source` on this side and is `target` on the other.
    fn fixed(&mut self, source: usize, target: usize, what: &'static str) -> Result<(), Refused> {
        let value = wide_at(self.image, self.at, self.from.width, what)?;
        self.at += self.from.width;
        if usize::try_from(value).ok() != Some(source) {
            return Err(Refused::Layout(
                "an offset not where its block's rule puts it",
            ));
        }
        put(&mut self.out, crate::wide(target), self.to.width, what)
    }

    /// `len` bytes of padding only `side` has.
    fn pad(&mut self, side: Side, len: usize, what: &'static str) -> Result<(), Refused> {
        if self.from == side {
            zeros(self.image, self.at, len, what)?;
            self.at += len;
        }
        if self.to == side {
            self.out.resize(self.out.len() + len, 0);
        }
        Ok(())
    }

    /// Zero padding to the next multiple of `align` on each side.
    fn align(&mut self, align: usize, what: &'static str) -> Result<(), Refused> {
        let next = self.at.next_multiple_of(align);
        zeros(self.image, self.at, next - self.at, what)?;
        self.at = next;
        self.out.resize(self.out.len().next_multiple_of(align), 0);
        Ok(())
    }

    /// The translation, the source's last bytes carried as they are.
    fn finish(mut self) -> Vec<u8> {
        self.out
            .extend_from_slice(self.image.get(self.at..).unwrap_or_default());
        self.out
    }
}
