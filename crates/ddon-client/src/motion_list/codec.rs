//! A motion track's keys: each `nMotion::MOTION_PARAM::TYPE`'s key layout, decoded into its
//! values and encoded back.
//!
//! `nMotion::MotKeyFuncList` holds each type's key size (`paramSize`) and its decoders; the bit
//! layouts, the bias of 8 and the scales are those of `nMotion::fromQuat32`, `fromQuat40`,
//! `fromQuat48`, `fromQuat64`, `fromQAxisX32` and `getFrame_KEY<T>`. Bit 0 is the least
//! significant. A quantised component `v` decodes as `bottom + range · (v − 8) / S`, with the
//! range and bottom of the track's `MOTION_PARAM_EX`, taken as the nearest `f32` to the exact
//! value, and encodes back as `round((value − bottom) / range · S) + 8`; a component whose
//! range is 0 encodes as 8. Where a range's step `range / S` is finer than the `f32` spacing
//! near its bottom, neighbouring stored values decode to the same `f32`, and encoding gives the
//! one the rounding picks. Each key stores the number of frames to the next key, 0 for a key
//! that holds.
//!
//! A rotation key's components are normalised where they are used (`nMotion::calcMotionKey`),
//! so [`Key::value`] holds them as stored, which is the value [`encode`] gives the key's bytes
//! back from.

use crate::Error;
use crate::core::model;

/// `nMotion::MOTION_PARAM::TYPE`: how a track stores its values.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackType {
    /// `T_UNKNOWN` (0).
    TUnknown,
    /// `T_VECTOR3_CONST` (1): one vector in `MOTION_PARAM::value`.
    Vector3Const,
    /// `T_QUATERNION3_CONST` (2): one rotation in `MOTION_PARAM::value`.
    Quaternion3Const,
    /// `T_LINEARKEY` (3): a vector of three `f32` and a `u32` frame count.
    LinearKey,
    /// `T_LINEARKEY_16` (4): a vector of three quantised `u16` and a `u16` frame count.
    LinearKey16,
    /// `T_LINEARKEY_8` (5): a vector of three quantised `u8` and a `u8` frame count.
    LinearKey8,
    /// `T_POLAR3KEY` (6): a rotation of four signed 14-bit components and a `u8` frame count.
    Polar3Key,
    /// `T_POLAR3KEY_32` (7): a rotation of four quantised 7-bit components.
    Polar3Key32,
    /// `T_VECTOR3` (8): a vector of three `f32`, one key per frame.
    Vector3,
    /// `T_QUATERNION4` (9): a rotation of four `f32`, one key per frame.
    Quaternion4,
    /// `T_POLAR3` (10).
    Polar3,
    /// `T_QAXIS_X_32` (11): a rotation about x, its x and w quantised to 14 bits.
    QAxisX32,
    /// `T_QAXIS_Y_32` (12): a rotation about y, its y and w quantised to 14 bits.
    QAxisY32,
    /// `T_QAXIS_Z_32` (13): a rotation about z, its z and w quantised to 14 bits.
    QAxisZ32,
    /// `T_QUATKEY_48` (14): a rotation of four quantised 11-bit components.
    QuatKey48,
    /// `T_QUATKEY_40` (15): a rotation of four quantised 9-bit components.
    QuatKey40,
    /// `T_HERMITE3` (16).
    Hermite3,
    /// `T_SMALLEST3` (17).
    Smallest3,
    /// A value `nMotion.h` does not name.
    Unknown(u8),
}

impl TrackType {
    /// The type `MOTION_PARAM::header`'s low byte names.
    pub const fn from_code(code: u8) -> Self {
        match code {
            0 => Self::TUnknown,
            1 => Self::Vector3Const,
            2 => Self::Quaternion3Const,
            3 => Self::LinearKey,
            4 => Self::LinearKey16,
            5 => Self::LinearKey8,
            6 => Self::Polar3Key,
            7 => Self::Polar3Key32,
            8 => Self::Vector3,
            9 => Self::Quaternion4,
            10 => Self::Polar3,
            11 => Self::QAxisX32,
            12 => Self::QAxisY32,
            13 => Self::QAxisZ32,
            14 => Self::QuatKey48,
            15 => Self::QuatKey40,
            16 => Self::Hermite3,
            17 => Self::Smallest3,
            other => Self::Unknown(other),
        }
    }

    /// The type's value in `MOTION_PARAM::header`.
    pub const fn code(self) -> u8 {
        match self {
            Self::TUnknown => 0,
            Self::Vector3Const => 1,
            Self::Quaternion3Const => 2,
            Self::LinearKey => 3,
            Self::LinearKey16 => 4,
            Self::LinearKey8 => 5,
            Self::Polar3Key => 6,
            Self::Polar3Key32 => 7,
            Self::Vector3 => 8,
            Self::Quaternion4 => 9,
            Self::Polar3 => 10,
            Self::QAxisX32 => 11,
            Self::QAxisY32 => 12,
            Self::QAxisZ32 => 13,
            Self::QuatKey48 => 14,
            Self::QuatKey40 => 15,
            Self::Hermite3 => 16,
            Self::Smallest3 => 17,
            Self::Unknown(code) => code,
        }
    }

    /// The type's name in `nMotion.h`, without its `T_`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::TUnknown => "UNKNOWN",
            Self::Vector3Const => "VECTOR3_CONST",
            Self::Quaternion3Const => "QUATERNION3_CONST",
            Self::LinearKey => "LINEARKEY",
            Self::LinearKey16 => "LINEARKEY_16",
            Self::LinearKey8 => "LINEARKEY_8",
            Self::Polar3Key => "POLAR3KEY",
            Self::Polar3Key32 => "POLAR3KEY_32",
            Self::Vector3 => "VECTOR3",
            Self::Quaternion4 => "QUATERNION4",
            Self::Polar3 => "POLAR3",
            Self::QAxisX32 => "QAXIS_X_32",
            Self::QAxisY32 => "QAXIS_Y_32",
            Self::QAxisZ32 => "QAXIS_Z_32",
            Self::QuatKey48 => "QUATKEY_48",
            Self::QuatKey40 => "QUATKEY_40",
            Self::Hermite3 => "HERMITE3",
            Self::Smallest3 => "SMALLEST3",
            Self::Unknown(_) => "(unnamed)",
        }
    }

    /// Whether the track's values are rotations, which `nMotion::calcMotionKey` normalises and
    /// interpolates by nlerp.
    pub const fn is_rotation(self) -> bool {
        matches!(
            self,
            Self::Quaternion3Const
                | Self::Polar3Key
                | Self::Polar3Key32
                | Self::Quaternion4
                | Self::QAxisX32
                | Self::QAxisY32
                | Self::QAxisZ32
                | Self::QuatKey48
                | Self::QuatKey40
        )
    }

    /// Whether the track carries a `MOTION_PARAM_EX`: `rMotionList::load` moves `pparamex` for
    /// every named type outside its mask 0x34f (types 0, 1, 2, 3, 6, 8 and 9).
    pub const fn has_ex(self) -> bool {
        match self {
            Self::Unknown(_) => false,
            named => PARAMEX_KEPT >> named.code() & 1 == 0,
        }
    }

    /// `nMotion::MotKeyFuncList[type].paramSize`: the size of one key, 0 for a constant type.
    /// A type with no key decoder in the list is refused by name.
    pub fn key_size(self) -> Result<usize, Error> {
        Ok(match self {
            Self::Vector3Const | Self::Quaternion3Const => 0,
            Self::LinearKey | Self::Quaternion4 => 16,
            Self::LinearKey16 | Self::Polar3Key => 8,
            Self::LinearKey8
            | Self::Polar3Key32
            | Self::QAxisX32
            | Self::QAxisY32
            | Self::QAxisZ32 => 4,
            Self::Vector3 => 12,
            Self::QuatKey48 => 6,
            Self::QuatKey40 => 5,
            Self::TUnknown => return Err(no_codec("T_UNKNOWN has no key decoder")),
            Self::Polar3 => return Err(no_codec("T_POLAR3 has no key decoder")),
            Self::Hermite3 => return Err(no_codec("T_HERMITE3 has no key decoder")),
            Self::Smallest3 => return Err(no_codec("T_SMALLEST3 has no key decoder")),
            Self::Unknown(_) => return Err(no_codec("a type nMotion.h does not name")),
        })
    }
}

/// `rMotionList::load`'s mask of the types whose `pparamex` it leaves as it is.
const PARAMEX_KEPT: u32 = 0x34f;

/// The refusal of a type with no key codec.
const fn no_codec(why: &'static str) -> Error {
    Error::Invalid {
        what: "a track's type",
        why,
    }
}

/// `nMotion::MOTION_PARAM_EX`: the range and bottom a quantised track's components scale into.
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamEx {
    /// `vrange`.
    #[serde(with = "crate::float::array")]
    pub range: [f32; 4],
    /// `vbottom`.
    #[serde(with = "crate::float::array")]
    pub bottom: [f32; 4],
}

/// One key of a track.
#[model]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    /// The number of frames to the next key; 0 holds the key.
    pub frames: u32,
    /// The key's x, y, z and w as stored, before a rotation is normalised; a vector's w is 0,
    /// and a rotation about one axis takes the other two components from its bottom.
    #[serde(with = "crate::float::array")]
    pub value: [f32; 4],
    /// The components as the key stores them.
    pub raw: RawKey,
}

/// A key's components as it stores them.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawKey {
    /// `T_LINEARKEY`, `T_VECTOR3` and `T_QUATERNION4`: the values are the stored floats.
    Float,
    /// `T_POLAR3KEY`: x, y, z and w as signed 14-bit values.
    Signed([i16; 4]),
    /// The quantised types: x, y, z and w's stored values, `None` for one the key does not
    /// store.
    Quantised([Option<u16>; 4]),
}

/// The bias every quantised component carries (`nMotion::fromQuat32`, `getFrame_KEY<T>`).
const BIAS: f64 = 8.0;
/// `T_LINEARKEY_16`'s scale (`getFrame_KEY<LINEARKEY_16>`).
const LINEAR_16: f32 = 65520.0;
/// `T_LINEARKEY_8`'s scale (`getFrame_KEY<LINEARKEY_8>`).
const LINEAR_8: f32 = 240.0;
/// `T_POLAR3KEY_32`'s scale (`nMotion::fromQuat32`).
const QUAT_32: f32 = 112.0;
/// `T_QAXIS_*_32`'s scale (`nMotion::fromQAxisX32`).
const QAXIS_32: f32 = 16368.0;
/// `T_QUATKEY_48`'s scale (`nMotion::fromQuat48`).
const QUAT_48: f32 = 2032.0;
/// `T_QUATKEY_40`'s scale (`nMotion::fromQuat40`).
const QUAT_40: f32 = 496.0;
/// `T_POLAR3KEY`'s steps per unit: a signed 14-bit value times 4 · 2⁻¹⁴ (`nMotion::fromQuat64`).
const POLAR_64: f32 = 4096.0;

/// A quantised component's field: its scale and the largest value its bits hold.
#[derive(Clone, Copy)]
struct Field {
    scale: f32,
    max: u16,
}

const FIELD_16: Field = Field {
    scale: LINEAR_16,
    max: u16::MAX,
};
const FIELD_8: Field = Field {
    scale: LINEAR_8,
    max: 0xff,
};
const FIELD_7: Field = Field {
    scale: QUAT_32,
    max: 0x7f,
};
const FIELD_14: Field = Field {
    scale: QAXIS_32,
    max: 0x3fff,
};
const FIELD_11: Field = Field {
    scale: QUAT_48,
    max: 0x7ff,
};
const FIELD_9: Field = Field {
    scale: QUAT_40,
    max: 0x1ff,
};

/// The largest frame count of a 4-bit field (`getFrame_KEY<T>`: the key's top nibble).
const FRAMES_4: u32 = 0xf;
/// The largest frame count of a `u8` field.
const FRAMES_8: u32 = 0xff;
/// The largest frame count of a `u16` field.
const FRAMES_16: u32 = 0xffff;

const SHORT: Error = Error::Invalid {
    what: "a key",
    why: "its bytes are not its type's key size",
};
const NO_EX: Error = Error::Invalid {
    what: "a track's pparamex",
    why: "its type's keys need a range and bottom",
};
const OUTSIDE: Error = Error::Invalid {
    what: "a key component",
    why: "it lies outside what its field holds",
};
const CONSTANT: Error = Error::Invalid {
    what: "a track's type",
    why: "a constant type has no keys",
};
const ONE_FRAME: Error = Error::Invalid {
    what: "a key's frames",
    why: "a T_VECTOR3 or T_QUATERNION4 key lasts one frame",
};

/// The `N` bytes of `key` at `at`.
fn array<const N: usize>(key: &[u8], at: usize) -> Result<[u8; N], Error> {
    key.get(at..at.checked_add(N).ok_or(SHORT)?)
        .and_then(|bytes| <[u8; N]>::try_from(bytes).ok())
        .ok_or(SHORT)
}

fn u32_at(key: &[u8], at: usize) -> Result<u32, Error> {
    array(key, at).map(u32::from_le_bytes)
}

fn f32_at(key: &[u8], at: usize) -> Result<f32, Error> {
    array(key, at).map(f32::from_le_bytes)
}

/// `count` floats from the key's start, the rest of x, y, z and w 0.
fn floats(key: &[u8], count: usize) -> Result<[f32; 4], Error> {
    let mut value = [0.0; 4];
    for (at, component) in value.iter_mut().enumerate().take(count) {
        *component = f32_at(key, 4 * at)?;
    }
    Ok(value)
}

/// `bits` bits of `word` from `shift`.
fn bits(word: u32, shift: u32, mask: u32) -> u16 {
    u16::try_from(word >> shift & mask).unwrap_or(u16::MAX)
}

/// The track's range and bottom, refused when it has none.
fn ex_of(ex: Option<&ParamEx>) -> Result<&ParamEx, Error> {
    ex.ok_or(NO_EX)
}

/// The stored components of a quantised key decoded with the track's range and bottom; a
/// component the key does not store is the bottom's.
fn dequantise(raw: [Option<u16>; 4], scale: f32, ex: &ParamEx) -> [f32; 4] {
    let mut value = ex.bottom;
    for (at, stored) in raw.iter().enumerate() {
        if let Some(stored) = stored {
            let exact = f64::from(ex.bottom[at])
                + f64::from(ex.range[at]) * (f64::from(*stored) - BIAS) / f64::from(scale);
            #[expect(
                clippy::cast_possible_truncation,
                reason = "the nearest f32 to the exact value is the decoded component"
            )]
            let nearest = exact as f32;
            value[at] = nearest;
        }
    }
    value
}

/// A quantised key's stored components and its frame count.
struct Packed {
    raw: [Option<u16>; 4],
    frames: u32,
}

/// The field of a quantised type's components.
fn field(kind: TrackType) -> Result<Field, Error> {
    match kind {
        TrackType::LinearKey16 => Ok(FIELD_16),
        TrackType::LinearKey8 => Ok(FIELD_8),
        TrackType::Polar3Key32 => Ok(FIELD_7),
        TrackType::QAxisX32 | TrackType::QAxisY32 | TrackType::QAxisZ32 => Ok(FIELD_14),
        TrackType::QuatKey48 => Ok(FIELD_11),
        TrackType::QuatKey40 => Ok(FIELD_9),
        _ => Err(CONSTANT),
    }
}

/// The components a quantised type stores, by their index in x, y, z and w.
const fn stored_components(kind: TrackType) -> &'static [usize] {
    match kind {
        TrackType::LinearKey16 | TrackType::LinearKey8 => &[0, 1, 2],
        TrackType::QAxisX32 => &[0, 3],
        TrackType::QAxisY32 => &[1, 3],
        TrackType::QAxisZ32 => &[2, 3],
        _ => &[0, 1, 2, 3],
    }
}

/// The key `kind` stores in `key`, `ex` the track's `MOTION_PARAM_EX`. A key whose length is
/// not the type's key size, a quantised key with no range and bottom, and a type with no key
/// codec are refused by name.
pub fn decode(kind: TrackType, key: &[u8], ex: Option<&ParamEx>) -> Result<Key, Error> {
    let size = kind.key_size()?;
    if size == 0 {
        return Err(CONSTANT);
    }
    if key.len() != size {
        return Err(SHORT);
    }
    let float = |count: usize, frames: u32| -> Result<Key, Error> {
        Ok(Key {
            frames,
            value: floats(key, count)?,
            raw: RawKey::Float,
        })
    };
    match kind {
        TrackType::LinearKey => float(3, u32_at(key, 0xc)?),
        TrackType::Vector3 => float(3, 1),
        TrackType::Quaternion4 => float(4, 1),
        TrackType::Polar3Key => Ok(polar(u64::from_le_bytes(array(key, 0)?))),
        _ => {
            let packed = unpack(kind, key)?;
            let mut value = dequantise(packed.raw, field(kind)?.scale, ex_of(ex)?);
            if !kind.is_rotation() {
                value[3] = 0.0;
            }
            Ok(Key {
                frames: packed.frames,
                value,
                raw: RawKey::Quantised(packed.raw),
            })
        }
    }
}

/// A quantised key's stored components and frame count, by its type's bit layout.
fn unpack(kind: TrackType, key: &[u8]) -> Result<Packed, Error> {
    let some = |values: [u32; 4], mask: u32| values.map(|value| Some(bits(value, 0, mask)));
    Ok(match kind {
        TrackType::LinearKey16 => {
            let half = |at: usize| array::<2>(key, at).map(u16::from_le_bytes);
            Packed {
                raw: [Some(half(0)?), Some(half(2)?), Some(half(4)?), None],
                frames: half(6)?.into(),
            }
        }
        TrackType::LinearKey8 => {
            let [x, y, z, frames] = array::<4>(key, 0)?.map(u16::from);
            Packed {
                raw: [Some(x), Some(y), Some(z), None],
                frames: frames.into(),
            }
        }
        TrackType::Polar3Key32 => {
            let word = u32_at(key, 0)?;
            Packed {
                raw: [21, 14, 7, 0].map(|shift| Some(bits(word, shift, 0x7f))),
                frames: word >> 28,
            }
        }
        TrackType::QAxisX32 | TrackType::QAxisY32 | TrackType::QAxisZ32 => {
            let word = u32_at(key, 0)?;
            let mut raw = [None; 4];
            raw[axis(kind)] = Some(bits(word, 0, 0x3fff));
            raw[3] = Some(bits(word, 14, 0x3fff));
            Packed {
                raw,
                frames: word >> 28,
            }
        }
        TrackType::QuatKey48 => {
            let d = u32_at(key, 0)?;
            let h = u32::from(u16::from_le_bytes(array(key, 4)?));
            let raw = [
                d & 0x7ff,
                (d >> 5 & 0x7c0) | (d >> 16 & 0x3f),
                (d >> 21 & 0x7fe) | (h & 1),
                h >> 1 & 0x7ff,
            ];
            Packed {
                raw: some(raw, 0x7ff),
                frames: h >> 12,
            }
        }
        TrackType::QuatKey40 => {
            let b0 = u32::from(array::<1>(key, 0)?[0]);
            let d = u32_at(key, 1)?;
            let raw = [
                (b0 << 1) | (d & 1),
                (d << 1 & 0x1fc) | (d >> 8 & 3),
                (d >> 7 & 0x1f8) | (d >> 16 & 7),
                (d >> 15 & 0x1f0) | (d >> 24 & 0xf),
            ];
            Packed {
                raw: some(raw, 0x1ff),
                frames: d >> 28,
            }
        }
        _ => return Err(CONSTANT),
    })
}

/// The component a `T_QAXIS_*_32` key stores beside w.
const fn axis(kind: TrackType) -> usize {
    match kind {
        TrackType::QAxisY32 => 1,
        TrackType::QAxisZ32 => 2,
        _ => 0,
    }
}

/// A `T_POLAR3KEY`: x at bit 42, y at 28, z at 14 and w at 0, signed 14 bits each, and the
/// frame count in the top byte.
fn polar(word: u64) -> Key {
    let signed = |shift: u32| -> i16 {
        let stored = i16::try_from(word >> shift & 0x3fff).unwrap_or(0);
        if stored & 0x2000 == 0 {
            stored
        } else {
            stored - 0x4000
        }
    };
    let raw = [42, 28, 14, 0].map(signed);
    Key {
        frames: u32::try_from(word >> 56).unwrap_or(0),
        value: raw.map(|stored| f32::from(stored) / POLAR_64),
        raw: RawKey::Signed(raw),
    }
}

/// `frames` when it fits a field whose largest value is `max`, refused by name otherwise.
fn frames_within(frames: u32, max: u32, why: &'static str) -> Result<u32, Error> {
    if frames <= max {
        Ok(frames)
    } else {
        Err(Error::Invalid {
            what: "a key's frames",
            why,
        })
    }
}

/// The largest frame count one key of `kind` holds: a `u32` for `T_LINEARKEY`, a `u16` for
/// `T_LINEARKEY_16`, a `u8` for `T_LINEARKEY_8` and `T_POLAR3KEY`, 4 bits for the other
/// quantised types, and one frame for `T_VECTOR3` and `T_QUATERNION4`. A constant type and a
/// type with no key codec are refused by name.
pub fn frame_limit(kind: TrackType) -> Result<u32, Error> {
    if kind.key_size()? == 0 {
        return Err(CONSTANT);
    }
    Ok(match kind {
        TrackType::LinearKey => u32::MAX,
        TrackType::LinearKey16 => FRAMES_16,
        TrackType::LinearKey8 | TrackType::Polar3Key => FRAMES_8,
        TrackType::Vector3 | TrackType::Quaternion4 => 1,
        _ => FRAMES_4,
    })
}

const PAST_4: &str = "it is past what a 4-bit frames field holds";
const PAST_8: &str = "it is past what a u8 frames field holds";
const PAST_16: &str = "it is past what a u16 frames field holds";

/// `value`'s component `at` as the stored value of `field`, with the track's range and bottom.
fn quantise(value: [f32; 4], at: usize, field: Field, ex: &ParamEx) -> Result<u16, Error> {
    let range = ex.range[at];
    if range == 0.0 {
        return Ok(8);
    }
    let stored = ((f64::from(value[at]) - f64::from(ex.bottom[at])) / f64::from(range)
        * f64::from(field.scale))
    .round()
        + BIAS;
    if !(0.0..=f64::from(field.max)).contains(&stored) {
        return Err(OUTSIDE);
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the value is a whole number within the field's range, checked above"
    )]
    Ok(stored as u16)
}

/// The step between neighbouring stored values of each of x, y, z and w in `kind`'s keys, `ex`
/// the track's range and bottom: `range / S` for a quantised component, `4 · 2⁻¹⁴` for a
/// `T_POLAR3KEY` one and 0 for a float; `None` for a component the key does not store. A
/// quantised type with no range and bottom, and a constant type or one with no key codec, are
/// refused by name.
pub fn steps(kind: TrackType, ex: Option<&ParamEx>) -> Result<[Option<f32>; 4], Error> {
    if kind.key_size()? == 0 {
        return Err(CONSTANT);
    }
    Ok(match kind {
        TrackType::LinearKey | TrackType::Vector3 => [Some(0.0), Some(0.0), Some(0.0), None],
        TrackType::Quaternion4 => [Some(0.0); 4],
        TrackType::Polar3Key => [Some(1.0 / POLAR_64); 4],
        _ => {
            let (field, ex) = (field(kind)?, ex_of(ex)?);
            let mut steps = [None; 4];
            for &at in stored_components(kind) {
                steps[at] = Some(ex.range[at] / field.scale);
            }
            steps
        }
    })
}

/// The bytes of a key of `kind` that holds `value` for `frames` frames, `ex` the track's
/// `MOTION_PARAM_EX`: [`decode`]'s inverse for every stored value. A frame count past its
/// field, a component its field cannot hold, a quantised key with no range and bottom, and a
/// type with no key codec are refused by name.
pub fn encode(
    kind: TrackType,
    value: [f32; 4],
    frames: u32,
    ex: Option<&ParamEx>,
) -> Result<Vec<u8>, Error> {
    if kind.key_size()? == 0 {
        return Err(CONSTANT);
    }
    let floats = |count: usize| -> Vec<u8> {
        value
            .iter()
            .take(count)
            .flat_map(|v| v.to_le_bytes())
            .collect()
    };
    match kind {
        TrackType::LinearKey => {
            let mut key = floats(3);
            key.extend(frames.to_le_bytes());
            Ok(key)
        }
        TrackType::Vector3 | TrackType::Quaternion4 if frames != 1 => Err(ONE_FRAME),
        TrackType::Vector3 => Ok(floats(3)),
        TrackType::Quaternion4 => Ok(floats(4)),
        TrackType::Polar3Key => {
            let mut word = u64::from(frames_within(frames, FRAMES_8, PAST_8)?) << 56;
            for (at, shift) in [42, 28, 14, 0].into_iter().enumerate() {
                word |= signed_14(value[at])? << shift;
            }
            Ok(word.to_le_bytes().to_vec())
        }
        _ => {
            let (field, ex) = (field(kind)?, ex_of(ex)?);
            let mut raw = [0; 4];
            for &at in stored_components(kind) {
                raw[at] = u32::from(quantise(value, at, field, ex)?);
            }
            pack(kind, raw, frames)
        }
    }
}

/// A quantised key's bytes from its stored components and frame count, by its type's bit
/// layout.
fn pack(kind: TrackType, raw: [u32; 4], frames: u32) -> Result<Vec<u8>, Error> {
    let narrow = |value: u32| u16::try_from(value).map_err(|_| OUTSIDE);
    let [qx, qy, qz, qw] = raw;
    Ok(match kind {
        TrackType::LinearKey16 => {
            let frames = frames_within(frames, FRAMES_16, PAST_16)?;
            [qx, qy, qz, frames]
                .into_iter()
                .map(narrow)
                .collect::<Result<Vec<u16>, Error>>()?
                .into_iter()
                .flat_map(u16::to_le_bytes)
                .collect()
        }
        TrackType::LinearKey8 => {
            let frames = frames_within(frames, FRAMES_8, PAST_8)?;
            [qx, qy, qz, frames]
                .into_iter()
                .map(|value| u8::try_from(value).map_err(|_| OUTSIDE))
                .collect::<Result<Vec<u8>, Error>>()?
        }
        TrackType::Polar3Key32 => {
            let word =
                frames_within(frames, FRAMES_4, PAST_4)? << 28 | qx << 21 | qy << 14 | qz << 7 | qw;
            word.to_le_bytes().to_vec()
        }
        TrackType::QAxisX32 | TrackType::QAxisY32 | TrackType::QAxisZ32 => {
            let word = frames_within(frames, FRAMES_4, PAST_4)? << 28 | qw << 14 | raw[axis(kind)];
            word.to_le_bytes().to_vec()
        }
        TrackType::QuatKey48 => {
            let d = qx | (qy & 0x7c0) << 5 | (qy & 0x3f) << 16 | (qz & 0x7fe) << 21;
            let h = (qz & 1) | qw << 1 | frames_within(frames, FRAMES_4, PAST_4)? << 12;
            let mut key = d.to_le_bytes().to_vec();
            key.extend(narrow(h)?.to_le_bytes());
            key
        }
        TrackType::QuatKey40 => {
            let d = (qx & 1)
                | (qy & 0x1fc) >> 1
                | (qy & 3) << 8
                | (qz & 0x1f8) << 7
                | (qz & 7) << 16
                | (qw & 0x1f0) << 15
                | (qw & 0xf) << 24
                | frames_within(frames, FRAMES_4, PAST_4)? << 28;
            let mut key = vec![u8::try_from(qx >> 1).map_err(|_| OUTSIDE)?];
            key.extend(d.to_le_bytes());
            key
        }
        _ => return Err(CONSTANT),
    })
}

/// A `T_POLAR3KEY` component as its 14 stored bits, two's complement.
fn signed_14(value: f32) -> Result<u64, Error> {
    let stored = (value * POLAR_64).round();
    if !(-8192.0..=8191.0).contains(&stored) {
        return Err(OUTSIDE);
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the value is a whole number within 14 signed bits, checked above"
    )]
    let stored = stored as i16;
    Ok(u64::from(u16::from_le_bytes(stored.to_le_bytes())) & 0x3fff)
}

const NOT_STORED: Error = Error::Invalid {
    what: "a key",
    why: "its value, raw form or frames are not what its stored components decode to",
};

/// The bytes of `key` exactly as it stores them: a quantised or `T_POLAR3KEY` key from its
/// stored components, a float key from its values. The bytes must decode back to `key` (its
/// value, raw form and frames); a key that does not, and everything [`encode`] refuses, are
/// refused by name.
pub fn encode_key(kind: TrackType, key: &Key, ex: Option<&ParamEx>) -> Result<Vec<u8>, Error> {
    let bytes = match key.raw {
        RawKey::Float => encode(kind, key.value, key.frames, ex)?,
        RawKey::Signed(raw) => encode(
            kind,
            raw.map(|stored| f32::from(stored) / POLAR_64),
            key.frames,
            ex,
        )?,
        RawKey::Quantised(raw) => {
            field(kind)?;
            let stored = stored_components(kind);
            if (0..4).any(|at| raw[at].is_some() != stored.contains(&at)) {
                return Err(NOT_STORED);
            }
            pack(
                kind,
                raw.map(|value| value.map_or(0, u32::from)),
                key.frames,
            )?
        }
    };
    let back = decode(kind, &bytes, ex)?;
    let same_value = back
        .value
        .iter()
        .zip(&key.value)
        .all(|(a, b)| a.to_bits() == b.to_bits());
    if back.frames == key.frames && back.raw == key.raw && same_value {
        Ok(bytes)
    } else {
        Err(NOT_STORED)
    }
}
