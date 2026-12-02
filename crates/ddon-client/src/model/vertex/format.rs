//! `nDraw::INPUT_ELEMENT_FORMAT` (`nDrawInputLayout.h`): how a vertex element stores its
//! values, and their conversion to and from `f32` as `nDraw::InputLayout::read` reads them.
//!
//! An element holds `count` units of its format. A unit is one value, but for the packed
//! normals (`IEF_SCMP3N`, `IEF_UCMP3N`) and `IEF_COLOR4N`, whose 32-bit unit holds three or four
//! values. The packed normals differ by client: the PS4 client's unit holds three values of 10
//! bits each (bits 0, 10 and 20, the top two bits set; `R10G10B10A2_UNORM`), the PC client's
//! three bytes (bits 0, 8 and 16, the top byte 0xff). `read` scales each value to `f32`:
//!
//! | Format | Unit | Value |
//! |---|---|---|
//! | `F32` | 4 bytes | as stored |
//! | `F16` | 2 bytes | the IEEE half's value, a NaN's payload kept |
//! | `S16`, `U16`, `S8`, `U8` | 2 or 1 bytes | the integer |
//! | `S16N` | 2 bytes | `n * (1 / 32767)` |
//! | `U16N` | 2 bytes | `n * (1 / 65535)` |
//! | `S8N` | 1 byte | `(n - 127) * (1 / 127)`, `n` unsigned: biased by 127 |
//! | `U8N` | 1 byte | `n * (1 / 255)` |
//! | `SCMP3N`, PS4 | 4 bytes | three 10-bit `n`, each `(n - 511) * (1 / 511)` |
//! | `SCMP3N`, PC | 4 bytes | three bytes `n`, each `(n - 127) * (1 / 127)`, as `S8N` |
//! | `UCMP3N`, PS4 | 4 bytes | three 10-bit `n`, each `n * (1 / 1023)` |
//! | `UCMP3N`, PC | 4 bytes | three bytes `n`, each `n * (1 / 255)`, as `U8N` |
//! | `U8NL` | 1 byte | `c / (1.001 - c)`, `c = n * (1 / 255)` |
//! | `COLOR4N` | 4 bytes | four of `n * (1 / 255)` |
//!
//! each in `f32` arithmetic. Encoding stores the nearest unit: a value read from a unit stores
//! that unit again. A value no unit holds within half a step, or a NaN in an integer format, is
//! refused.

use crate::{Error, Layout};
use half::f16;

/// `1 / 32767`, `IEF_S16N`'s step.
const S16N: f32 = 1.0 / 32767.0;
/// `1 / 65535`, `IEF_U16N`'s step.
const U16N: f32 = 1.0 / 65535.0;
/// `1 / 127`, `IEF_S8N`'s step.
const S8N: f32 = 1.0 / 127.0;
/// `IEF_S8N`'s bias: an unsigned byte `n` stores `(n - 127) / 127`.
const S8N_BIAS: i16 = 127;
/// `1 / 255`, the step of `IEF_U8N`, `IEF_U8NL` and `IEF_COLOR4N`.
const U8N: f32 = 1.0 / 255.0;
/// `1 / 511`, `IEF_SCMP3N`'s step.
const SCMP3N: f32 = 1.0 / 511.0;
/// `1 / 1023`, `IEF_UCMP3N`'s step.
const UCMP3N: f32 = 1.0 / 1023.0;
/// The bias of `IEF_U8NL`'s curve.
const U8NL_BIAS: f32 = 1.001;
/// The bits the PS4 client's packed normals set above their three values.
const PACKED_TOP: u32 = 0xc000_0000;
/// The byte the PC client's packed normals set above their three values.
const PACKED_TOP_BYTE: u32 = 0xff00_0000;
/// One packed value's bits.
const TEN_BITS: u32 = 0x3ff;

/// The refusal of a value no unit of its format holds.
pub const OUT_OF_RANGE: Error = Error::Invalid {
    what: "a vertex value",
    why: "it lies outside its format's range or is NaN in an integer format",
};

/// The refusal of a unit or values shorter than the format's.
pub const SHORT: Error = Error::Invalid {
    what: "a vertex unit",
    why: "it is shorter than its format's size or values",
};

/// `nDraw::INPUT_ELEMENT_FORMAT`, `IEF_F32` (1) to `IEF_COLOR4N` (14).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Format {
    F32,
    F16,
    S16,
    U16,
    S16N,
    U16N,
    S8,
    U8,
    S8N,
    U8N,
    Scmp3N,
    Ucmp3N,
    U8NL,
    Color4N,
}

impl Format {
    /// Every format, in `INPUT_ELEMENT_FORMAT`'s order.
    pub const ALL: [Self; 14] = [
        Self::F32,
        Self::F16,
        Self::S16,
        Self::U16,
        Self::S16N,
        Self::U16N,
        Self::S8,
        Self::U8,
        Self::S8N,
        Self::U8N,
        Self::Scmp3N,
        Self::Ucmp3N,
        Self::U8NL,
        Self::Color4N,
    ];

    /// The format of `INPUT_ELEMENT::format`, `None` for `IEF_UNDEFINED` (0) and past
    /// `IEF_COLOR4N`.
    pub fn from_ief(format: u8) -> Option<Self> {
        Self::ALL.get(usize::from(format.checked_sub(1)?)).copied()
    }

    /// The format's `INPUT_ELEMENT::format`.
    pub fn ief(self) -> u8 {
        let index = Self::ALL.iter().position(|format| *format == self);
        index.map_or(0, |index| u8::try_from(index + 1).unwrap_or(0))
    }

    /// A unit's size in bytes.
    pub const fn size(self) -> usize {
        match self {
            Self::F32 | Self::Scmp3N | Self::Ucmp3N | Self::Color4N => 4,
            Self::F16 | Self::S16 | Self::U16 | Self::S16N | Self::U16N => 2,
            Self::S8 | Self::U8 | Self::S8N | Self::U8N | Self::U8NL => 1,
        }
    }

    /// The values a unit holds.
    pub const fn values(self) -> usize {
        match self {
            Self::Scmp3N | Self::Ucmp3N => 3,
            Self::Color4N => 4,
            _ => 1,
        }
    }

    /// The distance between two neighbouring values of a normalised integer format in
    /// `layout`'s client, `None` for the other formats.
    pub fn step(self, layout: Layout) -> Option<f32> {
        Some(match (self, layout) {
            (Self::S16N, _) => S16N,
            (Self::U16N, _) => U16N,
            (Self::S8N, _) | (Self::Scmp3N, Layout::Pc) => S8N,
            (Self::U8N | Self::Color4N, _) | (Self::Ucmp3N, Layout::Pc) => U8N,
            (Self::Scmp3N, Layout::Ps4) => SCMP3N,
            (Self::Ucmp3N, Layout::Ps4) => UCMP3N,
            _ => return None,
        })
    }

    /// The values of the unit at the start of `unit` (at least [`Self::size`] bytes) into
    /// `values` ([`Self::values`] long), as `layout`'s client reads them.
    pub fn read(self, layout: Layout, unit: &[u8], values: &mut [f32]) -> Result<(), Error> {
        let bytes = unit.get(..self.size()).ok_or(SHORT)?;
        let word = word(bytes);
        let [value, ..] = values else {
            return Err(SHORT);
        };
        match self {
            Self::F32 => *value = f32::from_bits(word),
            Self::F16 => *value = half_to_f32(low16(word)),
            Self::S16 => *value = f32::from(signed16(word)),
            Self::U16 => *value = f32::from(low16(word)),
            Self::S16N => *value = f32::from(signed16(word)) * S16N,
            Self::U16N => *value = f32::from(low16(word)) * U16N,
            Self::S8 => *value = f32::from(signed8(word)),
            Self::U8 => *value = f32::from(low8(word)),
            Self::S8N => *value = f32::from(i16::from(low8(word)) - S8N_BIAS) * S8N,
            Self::U8N => *value = f32::from(low8(word)) * U8N,
            Self::U8NL => {
                let c = f32::from(low8(word)) * U8N;
                *value = c / (U8NL_BIAS - c);
            }
            Self::Scmp3N | Self::Ucmp3N => {
                for (index, value) in values.iter_mut().take(3).enumerate() {
                    *value = match layout {
                        Layout::Ps4 => packed_value(self, (word >> (10 * index)) & TEN_BITS),
                        Layout::Pc => packed_byte_value(self, low8(word >> (8 * index))),
                    };
                }
            }
            Self::Color4N => {
                for (value, byte) in values.iter_mut().zip(bytes) {
                    *value = f32::from(*byte) * U8N;
                }
            }
        }
        Ok(())
    }

    /// The unit that holds `values` ([`Self::values`] long), at the start of `unit` (at
    /// least [`Self::size`] bytes), as `layout`'s client stores it.
    pub fn write(self, layout: Layout, values: &[f32], unit: &mut [u8]) -> Result<(), Error> {
        let size = self.size();
        let out = unit.get_mut(..size).ok_or(SHORT)?;
        let [value, ..] = values else {
            return Err(SHORT);
        };
        let value = *value;
        let word = match self {
            Self::F32 => value.to_bits(),
            Self::F16 => u32::from(f32_to_half(value)),
            Self::S16 => quantise(value, 1.0, -32768, 32767)?,
            Self::U16 => quantise(value, 1.0, 0, 65535)?,
            Self::S16N => quantise(value, 32767.0, -32768, 32767)?,
            Self::U16N => quantise(value, 65535.0, 0, 65535)?,
            Self::S8 => quantise(value, 1.0, -128, 127)?,
            Self::U8 => quantise(value, 1.0, 0, 255)?,
            Self::S8N => quantise(value, 127.0, -127, 128)?.wrapping_add(127) & 0xff,
            Self::U8N => quantise(value, 255.0, 0, 255)?,
            Self::U8NL => u8nl(value)?,
            Self::Scmp3N | Self::Ucmp3N => {
                let (mut word, width) = match layout {
                    Layout::Ps4 => (PACKED_TOP, 10),
                    Layout::Pc => (PACKED_TOP_BYTE, 8),
                };
                for index in 0..3 {
                    let value = *values.get(index).ok_or(SHORT)?;
                    let bits = match layout {
                        Layout::Ps4 => packed_bits(self, value)?,
                        Layout::Pc => packed_byte(self, value)?,
                    };
                    word |= bits << (width * index);
                }
                word
            }
            Self::Color4N => {
                let mut word = 0;
                for index in 0..4 {
                    let value = *values.get(index).ok_or(SHORT)?;
                    word |= quantise(value, 255.0, 0, 255)? << (8 * index);
                }
                word
            }
        };
        out.copy_from_slice(&word.to_le_bytes()[..size]);
        Ok(())
    }
}

/// Up to four bytes as a little-endian word, zero above them.
fn word(bytes: &[u8]) -> u32 {
    let mut word = [0; 4];
    for (to, from) in word.iter_mut().zip(bytes) {
        *to = *from;
    }
    u32::from_le_bytes(word)
}

fn low16(word: u32) -> u16 {
    u16::try_from(word & 0xffff).unwrap_or(0)
}

fn low8(word: u32) -> u8 {
    u8::try_from(word & 0xff).unwrap_or(0)
}

fn signed16(word: u32) -> i16 {
    i16::from_le_bytes(low16(word).to_le_bytes())
}

fn signed8(word: u32) -> i8 {
    i8::from_le_bytes([low8(word)])
}

/// A packed normal's value of `bits` (10 bits).
fn packed_value(format: Format, bits: u32) -> f32 {
    let bits = i16::try_from(bits).unwrap_or(0);
    if format == Format::Scmp3N {
        f32::from(bits - 511) * SCMP3N
    } else {
        f32::from(bits) * UCMP3N
    }
}

/// The 10 bits of a packed normal's value.
fn packed_bits(format: Format, value: f32) -> Result<u32, Error> {
    if format == Format::Scmp3N {
        let stored = quantise(value, 511.0, -511, 512)?;
        Ok((stored.cast_signed() + 511).cast_unsigned() & TEN_BITS)
    } else {
        quantise(value, 1023.0, 0, 1023)
    }
}

/// A PC packed normal's value of `byte`: `IEF_SCMP3N` as `IEF_S8N`, `IEF_UCMP3N` as `IEF_U8N`.
fn packed_byte_value(format: Format, byte: u8) -> f32 {
    if format == Format::Scmp3N {
        f32::from(i16::from(byte) - S8N_BIAS) * S8N
    } else {
        f32::from(byte) * U8N
    }
}

/// The byte of a PC packed normal's value.
fn packed_byte(format: Format, value: f32) -> Result<u32, Error> {
    if format == Format::Scmp3N {
        Ok(quantise(value, 127.0, -127, 128)?.wrapping_add(127) & 0xff)
    } else {
        quantise(value, 255.0, 0, 255)
    }
}

/// The integer nearest `value * scale`, refused outside `min..=max` or for NaN; as the low bits
/// of a word, two's complement for a negative one.
fn quantise(value: f32, scale: f64, min: i32, max: i32) -> Result<u32, Error> {
    let scaled = (f64::from(value) * scale).round();
    if !(f64::from(min)..=f64::from(max)).contains(&scaled) {
        return Err(OUT_OF_RANGE);
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the value is an integer within min..=max, both i32"
    )]
    let stored = scaled as i32;
    Ok(stored.cast_unsigned())
}

/// The byte of `IEF_U8NL` whose curve's value is nearest `value`.
fn u8nl(value: f32) -> Result<u32, Error> {
    let curve = |n: u8| {
        let c = f32::from(n) * U8N;
        f64::from(c / (U8NL_BIAS - c))
    };
    let value = f64::from(value);
    let lowest = -curve(1) / 2.0;
    let highest = curve(u8::MAX) + (curve(u8::MAX) - curve(u8::MAX - 1)) / 2.0;
    if value.is_nan() || value < lowest || value > highest {
        return Err(OUT_OF_RANGE);
    }
    let distance = |n: u8| (curve(n) - value).abs();
    let nearest = (0..=u8::MAX).min_by(|a, b| distance(*a).total_cmp(&distance(*b)));
    nearest.map(u32::from).ok_or(OUT_OF_RANGE)
}

/// An IEEE half's value; a NaN keeps its payload, quiet or signalling.
fn half_to_f32(bits: u16) -> f32 {
    let half = f16::from_bits(bits);
    if half.is_nan() {
        let sign = u32::from(bits & 0x8000) << 16;
        f32::from_bits(sign | 0x7f80_0000 | (u32::from(bits & 0x03ff) << 13))
    } else {
        half.to_f32()
    }
}

/// The IEEE half nearest `value`, ties to even; a NaN keeps the top of its payload.
fn f32_to_half(value: f32) -> u16 {
    if value.is_nan() {
        let bits = value.to_bits();
        let sign = u16::try_from((bits >> 16) & 0x8000).unwrap_or(0);
        let payload = u16::try_from((bits >> 13) & 0x03ff).unwrap_or(0);
        sign | 0x7c00 | payload.max(1)
    } else {
        f16::from_f32(value).to_bits()
    }
}
