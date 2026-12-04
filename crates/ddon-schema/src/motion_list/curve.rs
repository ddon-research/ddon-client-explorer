//! A curve, `nMotion::CURVE_PARAM`, and its keys: one value over the frames.
//!
//! `nMotion.h` defines `CURVE_PARAM`, 0x14 bytes on the PC: `header` at 0
//! (`type:8 usage:8 curve_type:8 curve_no:8`), `param_size` at 4, `fbottom` (f32) at 8,
//! `frange` (f32) at 0xc and `pparam` at 0x10, an offset from the file's start. Its keys, by
//! `TYPE`:
//!
//! - `T_FLOAT_CONST`: none; the value is `fbottom`.
//! - `T_FLOATKEY`: `CPARAM_FLOATKEY`, an `f32 v` and a `u32 frame`.
//! - `T_FLOATKEY_16`: `CPARAM_FLOATKEY_16`, a `u16 v` and a `u16 frame`; `v` decodes as
//!   `fbottom + frange · (v − 8) / 65520` (`nMotion::fromFloat16`).
//! - `T_FLOATKEY_8`: `CPARAM_FLOATKEY_8`, a `u8 v` and a `u8 frame`; `v` decodes with a scale
//!   of 240 (`nMotion::fromFloat8`).
//!
//! `T_FLOAT` has no key record in `nMotion.h` and is refused by name. A quantised value decodes
//! to the nearest `f32` to the exact value, and encodes back as
//! `round((value − fbottom) / frange · S) + 8`; a `frange` of 0 encodes as 8. Each key's `frame`
//! is the number of frames to the next key, as a motion track's.
//!
//! `nMotion::calcCurveKey` samples a curve as `nMotion::calcMotionKey` samples a vector track:
//! the two keys around the frame lerped, a key of 0 frames and the last key held.

use super::param::{Image, f32_at, four, u32_at};
use crate::Error;
use crate::core::model;

/// `sizeof(nMotion::CURVE_PARAM)` on the PC.
pub const CURVE_PARAM_SIZE: usize = 0x14;

/// `nMotion::CURVE_PARAM::TYPE`: how a curve stores its value.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CurveType {
    /// `T_UNKNOWN` (0).
    TUnknown,
    /// `T_FLOAT` (1).
    Float,
    /// `T_FLOAT_CONST` (2): the value in `fbottom`.
    FloatConst,
    /// `T_FLOATKEY` (3): an `f32` and a `u32` frame count.
    FloatKey,
    /// `T_FLOATKEY_16` (4): a quantised `u16` and a `u16` frame count.
    FloatKey16,
    /// `T_FLOATKEY_8` (5): a quantised `u8` and a `u8` frame count.
    FloatKey8,
    /// A value `nMotion.h` does not name.
    Unknown(u8),
}

impl CurveType {
    /// The type `CURVE_PARAM::header`'s low byte names.
    pub const fn from_code(code: u8) -> Self {
        match code {
            0 => Self::TUnknown,
            1 => Self::Float,
            2 => Self::FloatConst,
            3 => Self::FloatKey,
            4 => Self::FloatKey16,
            5 => Self::FloatKey8,
            other => Self::Unknown(other),
        }
    }

    /// The type's value in `CURVE_PARAM::header`.
    pub const fn code(self) -> u8 {
        match self {
            Self::TUnknown => 0,
            Self::Float => 1,
            Self::FloatConst => 2,
            Self::FloatKey => 3,
            Self::FloatKey16 => 4,
            Self::FloatKey8 => 5,
            Self::Unknown(code) => code,
        }
    }

    /// The size of one key, 0 for `T_FLOAT_CONST`. A type with no key record is refused by
    /// name.
    pub const fn key_size(self) -> Result<usize, Error> {
        match self {
            Self::FloatConst => Ok(0),
            Self::FloatKey => Ok(8),
            Self::FloatKey16 => Ok(4),
            Self::FloatKey8 => Ok(2),
            Self::TUnknown => Err(no_codec("T_UNKNOWN has no key record")),
            Self::Float => Err(no_codec("T_FLOAT has no key record in nMotion.h")),
            Self::Unknown(_) => Err(no_codec("a type nMotion.h does not name")),
        }
    }

    /// The scale and largest stored value of a quantised type's `v`.
    const fn field(self) -> Option<(f64, u32)> {
        match self {
            Self::FloatKey16 => Some((65520.0, 0xffff)),
            Self::FloatKey8 => Some((240.0, 0xff)),
            _ => None,
        }
    }
}

const fn no_codec(why: &'static str) -> Error {
    Error::Invalid {
        what: "a curve's type",
        why,
    }
}

const SHORT: Error = Error::Invalid {
    what: "a curve key",
    why: "its bytes are not its type's key size",
};
const CONSTANT: Error = Error::Invalid {
    what: "a curve's type",
    why: "T_FLOAT_CONST has no keys",
};
const OUTSIDE: Error = Error::Invalid {
    what: "a curve key's value",
    why: "it lies outside what its field holds",
};
const FRAMES_PAST: Error = Error::Invalid {
    what: "a curve key's frames",
    why: "it is past what its frames field holds",
};
const NOT_STORED: Error = Error::Invalid {
    what: "a curve key",
    why: "its value, raw form or frames are not what its stored value decodes to",
};
const NOT_WHOLE: Error = Error::Invalid {
    what: "a curve's param_size",
    why: "it is not a whole number of its type's keys",
};
const NO_KEYS: Error = Error::Invalid {
    what: "a curve",
    why: "it has no keys to sample",
};

/// The bias every quantised value carries.
const BIAS: f64 = 8.0;

/// One key of a curve.
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveKey {
    /// The number of frames to the next key; 0 holds the key.
    pub frames: u32,
    /// The key's value.
    #[serde(with = "crate::float")]
    pub value: f32,
    /// The value as a quantised key stores it, `None` for a `T_FLOATKEY`.
    pub raw: Option<u16>,
}

/// The key `kind` stores in `key`, `bottom` and `range` the curve's `fbottom` and `frange`. A
/// key whose length is not the type's key size, and a type with no keys, are refused by name.
pub fn decode(kind: CurveType, key: &[u8], bottom: f32, range: f32) -> Result<CurveKey, Error> {
    let size = kind.key_size()?;
    if size == 0 {
        return Err(CONSTANT);
    }
    if key.len() != size {
        return Err(SHORT);
    }
    let (stored, frames) = match kind {
        CurveType::FloatKey => {
            return Ok(CurveKey {
                frames: u32_at(key, 4),
                value: f32_at(key, 0),
                raw: None,
            });
        }
        CurveType::FloatKey16 => {
            let [v0, v1, f0, f1] = four(key, 0);
            (u16::from_le_bytes([v0, v1]), u16::from_le_bytes([f0, f1]))
        }
        _ => {
            let (v, frames) = key.split_first().ok_or(SHORT)?;
            (u16::from(*v), frames.first().copied().map_or(0, u16::from))
        }
    };
    let (scale, _) = kind.field().ok_or(CONSTANT)?;
    let exact = f64::from(bottom) + f64::from(range) * (f64::from(stored) - BIAS) / scale;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the nearest f32 to the exact value is the decoded value"
    )]
    let value = exact as f32;
    Ok(CurveKey {
        frames: frames.into(),
        value,
        raw: Some(stored),
    })
}

/// The bytes of a key of `kind` that holds `value` for `frames` frames: [`decode`]'s inverse
/// for every stored value. A frame count past its field, a value its field cannot hold, and a
/// type with no keys are refused by name.
pub fn encode(
    kind: CurveType,
    value: f32,
    frames: u32,
    bottom: f32,
    range: f32,
) -> Result<Vec<u8>, Error> {
    if kind.key_size()? == 0 {
        return Err(CONSTANT);
    }
    let Some((scale, max)) = kind.field() else {
        let mut key = value.to_le_bytes().to_vec();
        key.extend(frames.to_le_bytes());
        return Ok(key);
    };
    let stored = if range == 0.0 {
        BIAS
    } else {
        ((f64::from(value) - f64::from(bottom)) / f64::from(range) * scale).round() + BIAS
    };
    if !(0.0..=f64::from(max)).contains(&stored) {
        return Err(OUTSIDE);
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the value is a whole number within the field's range, checked above"
    )]
    let stored = stored as u32;
    if frames > max {
        return Err(FRAMES_PAST);
    }
    Ok(pack(kind, stored, frames))
}

/// A quantised key's bytes from its stored value and frame count, each within its field.
fn pack(kind: CurveType, stored: u32, frames: u32) -> Vec<u8> {
    let le = |value: u32| value.to_le_bytes();
    if kind == CurveType::FloatKey16 {
        let (v, f) = (le(stored), le(frames));
        vec![v[0], v[1], f[0], f[1]]
    } else {
        vec![le(stored)[0], le(frames)[0]]
    }
}

/// The bytes of `key` exactly as it stores them: a quantised key from its stored value, a
/// `T_FLOATKEY` from its value. The bytes must decode back to `key`; a key that does not, and
/// everything [`encode`] refuses, are refused by name.
pub fn encode_key(
    kind: CurveType,
    key: &CurveKey,
    bottom: f32,
    range: f32,
) -> Result<Vec<u8>, Error> {
    let bytes = match (key.raw, kind.field()) {
        (Some(stored), Some((_, max))) => {
            if u32::from(stored) > max || key.frames > max {
                return Err(NOT_STORED);
            }
            pack(kind, stored.into(), key.frames)
        }
        (None, None) => encode(kind, key.value, key.frames, bottom, range)?,
        _ => return Err(NOT_STORED),
    };
    let back = decode(kind, &bytes, bottom, range)?;
    if back.frames == key.frames
        && back.raw == key.raw
        && back.value.to_bits() == key.value.to_bits()
    {
        Ok(bytes)
    } else {
        Err(NOT_STORED)
    }
}

/// A curve as a document holds it: `nMotion::CURVE_PARAM`'s fields and its keys as values.
/// `param_size` and `pparam` follow from where a writer places the keys.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    /// `type`.
    pub kind: CurveType,
    /// `usage`.
    pub usage: u8,
    /// `curve_type`.
    pub curve_type: u8,
    /// `curve_no`.
    pub curve_no: u8,
    /// `fbottom`: a constant curve's value, and the bottom quantised keys scale from.
    #[serde(with = "crate::float")]
    pub bottom: f32,
    /// `frange`: the range quantised keys scale over.
    #[serde(with = "crate::float")]
    pub range: f32,
    /// The keys at `pparam`, none for a constant curve.
    pub keys: Vec<CurveKey>,
}

impl Curve {
    /// The curve the `CURVE_PARAM` `record` holds, its keys read from `image`. A type with no
    /// key record, and a `param_size` that is not a whole number of keys, are refused by name.
    pub(crate) fn read(record: &[u8], image: Image<'_>) -> Result<Self, Error> {
        let [kind, usage, curve_type, curve_no] = four(record, 0);
        let kind = CurveType::from_code(kind);
        let (bottom, range) = (f32_at(record, 8), f32_at(record, 0xc));
        let size = kind.key_size()?;
        let param_size = usize::try_from(u32_at(record, 4)).map_err(|_| NOT_WHOLE)?;
        let keys = if size == 0 || param_size == 0 {
            Vec::new()
        } else {
            if param_size % size != 0 {
                return Err(NOT_WHOLE);
            }
            image
                .at(u32_at(record, 0x10), param_size, "a curve's pparam")?
                .chunks_exact(size)
                .map(|key| decode(kind, key, bottom, range))
                .collect::<Result<_, _>>()?
        };
        Ok(Self {
            kind,
            usage,
            curve_type,
            curve_no,
            bottom,
            range,
            keys,
        })
    }

    /// The keys' bytes, each key's as it stores it ([`encode_key`]). Keys on a constant curve,
    /// and a type with no key record, are refused by name.
    pub fn key_bytes(&self) -> Result<Vec<u8>, Error> {
        if self.kind.key_size()? == 0 && !self.keys.is_empty() {
            return Err(CONSTANT);
        }
        let mut bytes = Vec::new();
        for key in &self.keys {
            bytes.extend(encode_key(self.kind, key, self.bottom, self.range)?);
        }
        Ok(bytes)
    }

    /// The `CURVE_PARAM` record with `param_size` bytes of keys at `pparam`.
    pub fn record(&self, param_size: u32, pparam: u32) -> Vec<u8> {
        let header =
            u32::from_le_bytes([self.kind.code(), self.usage, self.curve_type, self.curve_no]);
        let mut record = Vec::with_capacity(CURVE_PARAM_SIZE);
        record.extend(header.to_le_bytes());
        record.extend(param_size.to_le_bytes());
        record.extend(self.bottom.to_le_bytes());
        record.extend(self.range.to_le_bytes());
        record.extend(pparam.to_le_bytes());
        record
    }

    /// The curve's value at `frame`, the way `nMotion::calcCurveKey` takes it: a constant
    /// curve's `fbottom`, or its keys lerped. A keyed curve with no keys, and a type with no key
    /// record, are refused by name.
    pub fn sample(&self, frame: f32) -> Result<f32, Error> {
        if self.kind.key_size()? == 0 {
            return Ok(self.bottom);
        }
        let frame = f64::from(frame);
        let mut start = 0.0;
        for (key, next) in self.keys.iter().zip(self.keys.iter().skip(1)) {
            let frames = f64::from(key.frames);
            if key.frames == 0 {
                return Ok(key.value);
            }
            if frame < start + frames {
                let t = ((frame - start) / frames).clamp(0.0, 1.0);
                let value = f64::from(key.value) * (1.0 - t) + f64::from(next.value) * t;
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a value between two f32 keys is the f32 the curve takes"
                )]
                return Ok(value as f32);
            }
            start += frames;
        }
        self.keys.last().map(|key| key.value).ok_or(NO_KEYS)
    }
}
