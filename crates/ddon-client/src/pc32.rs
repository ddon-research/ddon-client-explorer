//! The PS4 layouts of the classes whose records the model keeps as PC bytes: rMaterial
//! ([`material`]), rScheduler ([`scheduler`]), rDDOModelMontage and rDDOModelMontageEm
//! ([`montage`]), rMotionList ([`motion`]), rCameraList ([`camera_list`]), rGUI ([`gui`]), and
//! the classes of leading record tables ([`tables`]).
//!
//! Each module widens a whole PC image to the PS4 layout (`to_ps4`) and narrows a PS4 image
//! back (`to_pc`); each module's table cites its records' headers. The PC client writes 4-byte
//! offsets and pointers where the PS4 load reads 8-byte ones.
//!
//! Both directions fail closed: a PS4 byte with no PC home (a `padding` member, an implicit
//! alignment gap, a pointer's high half) must be zero, and every offset must land where the
//! layout says. A class reads a PS4 file by narrowing it, reading the PC image, and refusing
//! the file unless that image widens back to it byte for byte ([`Crossing`]).

pub(crate) mod camera_list;
pub(crate) mod gui;
pub(crate) mod material;
pub(crate) mod montage;
pub(crate) mod motion;
pub(crate) mod scheduler;
pub(crate) mod tables;

use crate::{Error, Layout};

/// A side's pointer width.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Side {
    width: usize,
}

const PC: Side = Side { width: 4 };
const PS4: Side = Side { width: 8 };

impl Side {
    /// -1 as this side's pointer-width word.
    const fn minus_one(self) -> u64 {
        if self.width == 8 {
            u64::MAX
        } else {
            u32::MAX as u64
        }
    }
}

/// Why a translation refuses an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refused {
    /// Not this format.
    NotFormat(&'static str),
    /// The named part runs past the image's end.
    Truncated(&'static str),
    /// The layout does not hold.
    Layout(&'static str),
    /// The byte, which the translation drops, is not zero.
    NonZero(usize),
    /// The named value does not fit the target's width.
    Overflow(&'static str),
}

impl From<Refused> for Error {
    fn from(refused: Refused) -> Self {
        match refused {
            Refused::NotFormat(why) | Refused::Layout(why) => Self::Invalid {
                what: "the PS4 translation",
                why,
            },
            Refused::Truncated(what) => Self::Invalid {
                what,
                why: "it runs past the image's end",
            },
            Refused::NonZero(at) => Self::NonZero {
                what: "a byte the PS4 translation drops",
                at,
            },
            Refused::Overflow(what) => Self::Overflow { what },
        }
    }
}

/// The refusal of a PS4 file whose PC image does not widen back to it.
pub(crate) const NOT_NARROWED: Error = Error::Invalid {
    what: "the PS4 file",
    why: "its PC image does not widen back to it byte for byte",
};

/// A class's two translations, between its whole PC and PS4 images.
pub struct Crossing {
    pub(crate) to_ps4: fn(&[u8]) -> Result<Vec<u8>, Refused>,
    pub(crate) to_pc: fn(&[u8]) -> Result<Vec<u8>, Refused>,
}

impl std::fmt::Debug for Crossing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Crossing")
    }
}

impl Crossing {
    /// The model `read_pc` reads from `bytes` in `layout`: a PS4 file through its PC image,
    /// which must widen back to it byte for byte.
    pub(crate) fn read<T>(
        &self,
        bytes: &[u8],
        layout: Layout,
        read_pc: impl FnOnce(&[u8]) -> Result<T, Error>,
    ) -> Result<T, Error> {
        match layout {
            Layout::Pc => read_pc(bytes),
            Layout::Ps4 => {
                let pc = (self.to_pc)(bytes)?;
                if (self.to_ps4)(&pc)? != bytes {
                    return Err(NOT_NARROWED);
                }
                read_pc(&pc)
            }
        }
    }

    /// The PC image `pc` in `layout`.
    pub(crate) fn write(&self, pc: Vec<u8>, layout: Layout) -> Result<Vec<u8>, Error> {
        match layout {
            Layout::Pc => Ok(pc),
            Layout::Ps4 => Ok((self.to_ps4)(&pc)?),
        }
    }
}

/// The little-endian u32 at `at`.
fn u32_at(image: &[u8], at: usize, what: &'static str) -> Result<u32, Refused> {
    image
        .get(at..at + 4)
        .and_then(|bytes| bytes.first_chunk::<4>())
        .map(|bytes| u32::from_le_bytes(*bytes))
        .ok_or(Refused::Truncated(what))
}

/// The little-endian u64 at `at`.
fn u64_at(image: &[u8], at: usize, what: &'static str) -> Result<u64, Refused> {
    image
        .get(at..at + 8)
        .and_then(|bytes| bytes.first_chunk::<8>())
        .map(|bytes| u64::from_le_bytes(*bytes))
        .ok_or(Refused::Truncated(what))
}

/// The bytes `at..at + len` of `image`.
fn slice<'a>(
    image: &'a [u8],
    at: usize,
    len: usize,
    what: &'static str,
) -> Result<&'a [u8], Refused> {
    image.get(at..at + len).ok_or(Refused::Truncated(what))
}

/// Refuses a non-zero byte in `image[at..at + len]`, the bytes the translation drops.
fn zeros(image: &[u8], at: usize, len: usize, what: &'static str) -> Result<(), Refused> {
    let bytes = slice(image, at, len, what)?;
    match bytes.iter().position(|byte| *byte != 0) {
        Some(found) => Err(Refused::NonZero(at + found)),
        None => Ok(()),
    }
}

/// The offset or pointer of `width` bytes (4 or 8) at `at`.
fn wide_at(image: &[u8], at: usize, width: usize, what: &'static str) -> Result<u64, Refused> {
    if width == 8 {
        u64_at(image, at, what)
    } else {
        u32_at(image, at, what).map(u64::from)
    }
}

/// `value` as an offset or pointer of `width` bytes (4 or 8), refused when it does not fit.
fn put(out: &mut Vec<u8>, value: u64, width: usize, what: &'static str) -> Result<(), Refused> {
    if width == 8 {
        out.extend_from_slice(&value.to_le_bytes());
    } else {
        out.extend_from_slice(&narrow(value, what)?.to_le_bytes());
    }
    Ok(())
}

/// A narrowed offset, refused when it does not fit a u32.
fn narrow(value: u64, what: &'static str) -> Result<u32, Refused> {
    u32::try_from(value).map_err(|_| Refused::Overflow(what))
}

/// A size or count as an i64, for a signed growth (the sizes here are far below its range).
fn signed(value: usize) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

/// One field of a record.
#[derive(Clone, Copy)]
enum Field {
    /// A u32 carried as it is.
    Word,
    /// Bytes carried as they are.
    Bytes(usize),
    /// A pointer-width offset from the header the load moves; zero stays zero.
    Offset,
    /// A pointer-width offset the load moves, but for -1, which it makes a null pointer and
    /// which stays -1.
    OffsetOrMinusOne,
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
            Self::Offset | Self::OffsetOrMinusOne | Self::Value => side.width,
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

/// `nMotion::MOTION_PARAM` before `pparamex` (`nMotion.h`): `header`, `weight`, `param_size`,
/// the PS4's `padding`, `pparam` and `value`.
const MOTION_PARAM: &[Field] = &[
    Field::Word,
    Field::Word,
    Field::Word,
    Field::Ps4Pad(4),
    Field::Offset,
    Field::Bytes(0x10),
];

/// The size of the record `fields` lay out on `side`.
fn size(fields: &[Field], side: Side) -> usize {
    fields.iter().map(|field| field.size(side)).sum()
}

/// What a translation's record walk asks of its layout: the two sides, and where an offset
/// moves.
trait Moves {
    /// The source side and the target side.
    fn sides(&self) -> (Side, Side);
    /// The target offset of the source offset `value`; zero stays zero.
    fn offset(&self, value: u64) -> Result<u64, Refused>;
}

/// The fields `plan` lays out from `at` in the source image, written in the target layout.
fn fields(
    image: &[u8],
    mut at: usize,
    plan: &[Field],
    layout: &impl Moves,
    out: &mut Vec<u8>,
) -> Result<(), Refused> {
    let (from, to) = layout.sides();
    for field in plan {
        match *field {
            Field::Word => {
                out.extend_from_slice(&u32_at(image, at, "a record")?.to_le_bytes());
            }
            Field::Bytes(len) => {
                out.extend_from_slice(slice(image, at, len, "a record")?);
            }
            Field::Offset => {
                let value = wide_at(image, at, from.width, "an offset")?;
                put(out, layout.offset(value)?, to.width, "an offset")?;
            }
            Field::OffsetOrMinusOne => {
                let value = wide_at(image, at, from.width, "an offset")?;
                let moved = if value == from.minus_one() {
                    to.minus_one()
                } else {
                    layout.offset(value)?
                };
                put(out, moved, to.width, "an offset")?;
            }
            Field::Value => {
                let value = wide_at(image, at, from.width, "a value")?;
                put(out, value, to.width, "a value")?;
            }
            Field::Ps4Pad(len) => {
                zeros(image, at, field.size(from), "a record's padding")?;
                out.resize(out.len() + Field::Ps4Pad(len).size(to), 0);
            }
        }
        at += field.size(from);
    }
    Ok(())
}
