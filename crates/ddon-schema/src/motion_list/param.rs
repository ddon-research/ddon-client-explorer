//! A track, `nMotion::MOTION_PARAM`: of rMotionList, from its blocks ([`super::region`]), and of
//! rCameraList, from a whole file's image, whose load adds the file's address to every offset.
//!
//! `nMotion.h` defines the records, 4-byte offsets on the PC:
//!
//! - `MOTION_PARAM`, 0x24 bytes: `header` at 0 (`type:8 usage:8 jnt_type:8 jnt_no:8`), `weight`
//!   (f32) at 4, `param_size` at 8, `pparam` at 0xc, `value` (MtFloat4) at 0x10 and `pparamex`
//!   at 0x20.
//! - `MOTION_PARAM_EX`, 0x20 bytes: `vrange` and `vbottom`, MtFloat4 each.
//!
//! Every offset counts from the file's start. One that points before the image or past its end
//! is refused by name.
//!
//! `nMotion::calcMotionKey` samples a track: it walks the keys to the frame and takes
//! `t = (frame − key start) / key frames`; a vector is lerped, and a rotation is nlerped,
//! `normalize((1 − t)·q0 ± t·q1)` with q1 negated when the dot product is below 0. A key of
//! 0 frames, and the last key, hold.

use super::codec::{self, Key, ParamEx, TrackType};
use crate::Error;
use crate::core::model;
use std::fmt;

/// `sizeof(nMotion::MOTION_PARAM)` on the PC.
pub const MOTION_PARAM_SIZE: usize = 0x24;
/// `sizeof(nMotion::MOTION_PARAM_EX)`.
pub const MOTION_PARAM_EX_SIZE: usize = 0x20;

/// A file's bytes from an offset on, and that offset: what a record's offsets point into.
#[derive(Clone, Copy)]
pub(crate) struct Image<'a> {
    data: &'a [u8],
    start: usize,
}

impl fmt::Debug for Image<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Image")
            .field("start", &self.start)
            .field("len", &self.data.len())
            .finish()
    }
}

impl<'a> Image<'a> {
    /// The bytes `data`, the first of which lies at the file offset `start`.
    pub(crate) const fn new(data: &'a [u8], start: usize) -> Self {
        Self { data, start }
    }

    /// `len` bytes from the offset `at` into the image's bytes.
    pub(crate) fn slice(
        self,
        at: usize,
        len: usize,
        what: &'static str,
    ) -> Result<&'a [u8], Error> {
        at.checked_add(len)
            .and_then(|end| self.data.get(at..end))
            .ok_or(Error::Invalid {
                what,
                why: "it runs past the file's end",
            })
    }

    /// `len` bytes from the file offset `offset`.
    pub(crate) fn at(self, offset: u32, len: usize, what: &'static str) -> Result<&'a [u8], Error> {
        let before = Error::Invalid {
            what,
            why: "it points before the data its records point into",
        };
        let at = usize::try_from(offset)
            .ok()
            .and_then(|offset| offset.checked_sub(self.start))
            .ok_or(before)?;
        self.slice(at, len, what)
    }
}

/// The 4 bytes of `record` at `at`; the record's length is checked where it is read.
pub(crate) fn four(record: &[u8], at: usize) -> [u8; 4] {
    record
        .get(at..at.saturating_add(4))
        .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
        .unwrap_or_default()
}

pub(crate) fn u32_at(record: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(four(record, at))
}

pub(crate) fn f32_at(record: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(four(record, at))
}

pub(crate) fn float4(record: &[u8], at: usize) -> [f32; 4] {
    [0, 4, 8, 12].map(|step| f32_at(record, at + step))
}

/// `MOTION_PARAM::usage`: what a track drives (`uModel::setupMotionParam`).
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Usage {
    /// 0: a joint's local rotation.
    JointRotation,
    /// 1: a joint's local translation.
    JointTranslation,
    /// 2: a joint's scale.
    Scale,
    /// 3: the model's root rotation.
    RootRotation,
    /// 4: the model's root translation.
    RootTranslation,
    /// A value `uModel::setupMotionParam` passes over.
    Other(u8),
}

impl Usage {
    /// The usage `MOTION_PARAM::header`'s second byte names.
    pub const fn from_code(code: u8) -> Self {
        match code {
            0 => Self::JointRotation,
            1 => Self::JointTranslation,
            2 => Self::Scale,
            3 => Self::RootRotation,
            4 => Self::RootTranslation,
            other => Self::Other(other),
        }
    }

    /// The usage's value in `MOTION_PARAM::header`.
    pub const fn code(self) -> u8 {
        match self {
            Self::JointRotation => 0,
            Self::JointTranslation => 1,
            Self::Scale => 2,
            Self::RootRotation => 3,
            Self::RootTranslation => 4,
            Self::Other(code) => code,
        }
    }
}

/// One track: `nMotion::MOTION_PARAM`, its keys still in the file.
#[derive(Clone, Copy, Debug)]
pub struct Track<'a> {
    /// `type`: how the track stores its values.
    pub kind: TrackType,
    /// `usage`.
    pub usage: Usage,
    /// `jnt_type`: the joint type the track writes.
    pub jnt_type: u8,
    /// `jnt_no`: the joint's number in the model.
    pub jnt_no: u8,
    /// `weight`.
    pub weight: f32,
    /// `param_size`: the bytes of the track's keys.
    pub param_size: u32,
    /// `value`: a constant track's value.
    pub value: [f32; 4],
    /// The `MOTION_PARAM_EX` the load follows.
    pub ex: Option<ParamEx>,
    /// `pparam`: the file offset of the keys.
    pparam: u32,
    /// `pparamex`: the file offset of the `MOTION_PARAM_EX`, where the load follows one.
    pparamex: Option<u32>,
    keys: KeySource<'a>,
}

/// Where a track's keys are: in the file's image at `pparam`, or the bytes of its keys block.
#[derive(Clone, Copy, Debug)]
enum KeySource<'a> {
    Image(Image<'a>),
    Block(&'a [u8]),
}

/// A motion list track's `MOTION_PARAM`, the bytes of its keys block, its `MOTION_PARAM_EX`, and
/// the file offsets of the two.
pub(crate) struct TrackFields<'a> {
    pub(crate) param: &'a super::region::MotionParam,
    pub(crate) keys: &'a [u8],
    pub(crate) ex: Option<ParamEx>,
    pub(crate) pparam: u32,
    pub(crate) pparamex: Option<u32>,
}

const NOT_WHOLE: Error = Error::Invalid {
    what: "a track's param_size",
    why: "it is not a whole number of its type's keys",
};
const NO_KEYS: Error = Error::Invalid {
    what: "a track",
    why: "it has no keys to sample",
};
const CONSTANT_KEYS: Error = Error::Invalid {
    what: "a track's keys",
    why: "a constant type has no keys",
};

impl<'a> Track<'a> {
    /// The `MOTION_PARAM` `record` (0x24 bytes), its offsets into `image`, its `pparamex`
    /// followed when it is not 0, as `rCameraList::load` does.
    pub(crate) fn read(record: &[u8], image: Image<'a>) -> Result<Self, Error> {
        let [kind, usage, jnt_type, jnt_no] = four(record, 0);
        let kind = TrackType::from_code(kind);
        let pparamex = u32_at(record, 0x20);
        let pparamex = (pparamex != 0).then_some(pparamex);
        let ex = if let Some(pparamex) = pparamex {
            let ex = image.at(pparamex, MOTION_PARAM_EX_SIZE, "a track's pparamex")?;
            Some(ParamEx {
                range: float4(ex, 0),
                bottom: float4(ex, 0x10),
            })
        } else {
            None
        };
        Ok(Self {
            kind,
            usage: Usage::from_code(usage),
            jnt_type,
            jnt_no,
            weight: f32_at(record, 4),
            param_size: u32_at(record, 8),
            value: float4(record, 0x10),
            ex,
            pparam: u32_at(record, 0xc),
            pparamex,
            keys: KeySource::Image(image),
        })
    }

    /// The track of a motion list's `MOTION_PARAM`, read from its fields.
    pub(crate) fn of(fields: &TrackFields<'a>) -> Self {
        let param = fields.param;
        Self {
            kind: TrackType::from_code(param.kind),
            usage: Usage::from_code(param.usage),
            jnt_type: param.jnt_type,
            jnt_no: param.jnt_no,
            weight: param.weight,
            param_size: u32::try_from(fields.keys.len()).unwrap_or(u32::MAX),
            value: param.value,
            ex: fields.ex,
            pparam: fields.pparam,
            pparamex: fields.pparamex,
            keys: KeySource::Block(fields.keys),
        }
    }

    /// `pparam`: the file offset of the keys.
    pub const fn key_offset(&self) -> u32 {
        self.pparam
    }

    /// `pparamex`: the file offset of the track's `MOTION_PARAM_EX`, where the load follows
    /// one.
    pub const fn ex_offset(&self) -> Option<u32> {
        self.pparamex
    }

    /// The track's keys, none for a constant track. A type with no key codec, and a
    /// `param_size` that is not a whole number of keys, are refused by name.
    pub fn keys(&self) -> Result<Vec<Key>, Error> {
        let size = self.kind.key_size()?;
        self.key_bytes()?
            .chunks_exact(size.max(1))
            .map(|key| codec::decode(self.kind, key, self.ex.as_ref()))
            .collect()
    }

    /// The bytes of the track's keys as the file stores them, `param_size` bytes at `pparam`;
    /// none for a constant track. A type with no key codec, and a `param_size` that is not a
    /// whole number of keys, are refused by name.
    pub fn key_bytes(&self) -> Result<&'a [u8], Error> {
        let size = self.kind.key_size()?;
        if size == 0 || self.param_size == 0 {
            return Ok(&[]);
        }
        let len = usize::try_from(self.param_size).map_err(|_| NOT_WHOLE)?;
        if len % size != 0 {
            return Err(NOT_WHOLE);
        }
        match self.keys {
            KeySource::Image(image) => image.at(self.pparam, len, "a track's pparam"),
            KeySource::Block(bytes) => Ok(bytes),
        }
    }

    /// The track's value at `frame`, the way `nMotion::calcMotionKey` takes it: a constant
    /// track's value, or its keys interpolated, a rotation normalised. A keyed track with no
    /// keys is refused by name.
    pub fn sample(&self, frame: f32) -> Result<[f32; 4], Error> {
        if self.kind.key_size()? == 0 {
            return Ok(self.value);
        }
        sample(self.kind, &self.keys()?, frame)
    }
}

/// The value of a keyed track of `kind` at `frame` from its `keys`, the way
/// `nMotion::calcMotionKey` takes it; no keys are refused by name.
pub fn sample(kind: TrackType, keys: &[Key], frame: f32) -> Result<[f32; 4], Error> {
    let rotation = kind.is_rotation();
    let frame = f64::from(frame);
    let mut start = 0.0;
    for (key, next) in keys.iter().zip(keys.iter().skip(1)) {
        let frames = f64::from(key.frames);
        if key.frames == 0 || frame < start + frames {
            if key.frames == 0 {
                return Ok(held(key, rotation));
            }
            let t = ((frame - start) / frames).clamp(0.0, 1.0);
            #[expect(
                clippy::cast_possible_truncation,
                reason = "t lies in [0, 1], which f32 holds"
            )]
            let t = t as f32;
            return Ok(between(key.value, next.value, t, rotation));
        }
        start += frames;
    }
    keys.last().map(|key| held(key, rotation)).ok_or(NO_KEYS)
}

/// A key's value as it holds.
fn held(key: &Key, rotation: bool) -> [f32; 4] {
    if rotation {
        normalize(key.value)
    } else {
        key.value
    }
}

/// The value `t` of the way from `from` to `to`: a lerp, or an nlerp for a rotation.
fn between(from: [f32; 4], to: [f32; 4], t: f32, rotation: bool) -> [f32; 4] {
    if !rotation {
        return [0, 1, 2, 3].map(|at| (1.0 - t) * from[at] + t * to[at]);
    }
    let (from, to) = (normalize(from), normalize(to));
    let dot: f32 = from.iter().zip(to).map(|(a, b)| a * b).sum();
    let toward = if dot >= 0.0 { t } else { -t };
    normalize([0, 1, 2, 3].map(|at| (1.0 - t) * from[at] + toward * to[at]))
}

/// `q` at unit length; a zero `q` stays as it is.
fn normalize(q: [f32; 4]) -> [f32; 4] {
    let length = q.iter().map(|c| c * c).sum::<f32>().sqrt();
    if length > 0.0 {
        q.map(|c| c / length)
    } else {
        q
    }
}

/// A track as a document holds it: `nMotion::MOTION_PARAM`'s fields, its `MOTION_PARAM_EX` and
/// its keys as values. `param_size`, `pparam` and `pparamex` follow from where a writer places
/// them.
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    /// `type`.
    pub kind: TrackType,
    /// `usage`.
    pub usage: Usage,
    /// `jnt_type`.
    pub jnt_type: u8,
    /// `jnt_no`.
    pub jnt_no: u8,
    /// `weight`.
    #[serde(with = "crate::float")]
    pub weight: f32,
    /// `value`: a constant track's value.
    #[serde(with = "crate::float::array")]
    pub value: [f32; 4],
    /// The `MOTION_PARAM_EX` `pparamex` points to, `None` for a `pparamex` of 0.
    pub ex: Option<ParamEx>,
    /// The keys at `pparam`, none for a constant track.
    pub keys: Vec<Key>,
}

impl Param {
    /// The track `record` holds, its keys and `MOTION_PARAM_EX` read from `image`.
    pub(crate) fn read(record: &[u8], image: Image<'_>) -> Result<Self, Error> {
        let track = Track::read(record, image)?;
        Ok(Self {
            kind: track.kind,
            usage: track.usage,
            jnt_type: track.jnt_type,
            jnt_no: track.jnt_no,
            weight: track.weight,
            value: track.value,
            ex: track.ex,
            keys: track.keys()?,
        })
    }

    /// The track's value at `frame`, as [`Track::sample`] takes it.
    pub fn sample(&self, frame: f32) -> Result<[f32; 4], Error> {
        if self.kind.key_size()? == 0 {
            return Ok(self.value);
        }
        sample(self.kind, &self.keys, frame)
    }

    /// The keys' bytes, each key's from its stored components ([`codec::encode_key`]). Keys on
    /// a constant type, and a type with no key codec, are refused by name.
    pub fn key_bytes(&self) -> Result<Vec<u8>, Error> {
        if self.kind.key_size()? == 0 && !self.keys.is_empty() {
            return Err(CONSTANT_KEYS);
        }
        let mut bytes = Vec::new();
        for key in &self.keys {
            bytes.extend(codec::encode_key(self.kind, key, self.ex.as_ref())?);
        }
        Ok(bytes)
    }

    /// The `MOTION_PARAM` record with `param_size` bytes of keys at `pparam` and the
    /// `MOTION_PARAM_EX` at `pparamex` (0 for none).
    pub fn record(&self, param_size: u32, pparam: u32, pparamex: u32) -> Vec<u8> {
        let header = u32::from_le_bytes([
            self.kind.code(),
            self.usage.code(),
            self.jnt_type,
            self.jnt_no,
        ]);
        let mut record = Vec::with_capacity(MOTION_PARAM_SIZE);
        record.extend(header.to_le_bytes());
        record.extend(self.weight.to_le_bytes());
        record.extend(param_size.to_le_bytes());
        record.extend(pparam.to_le_bytes());
        record.extend(self.value.iter().flat_map(|value| value.to_le_bytes()));
        record.extend(pparamex.to_le_bytes());
        record
    }
}

impl ParamEx {
    /// `MOTION_PARAM_EX`'s bytes: `vrange`, then `vbottom`.
    pub fn bytes(&self) -> Vec<u8> {
        self.range
            .iter()
            .chain(&self.bottom)
            .flat_map(|value| value.to_le_bytes())
            .collect()
    }
}
