//! A motion and its tracks, read from the bytes [`Motions`] keeps in the PC layout.
//!
//! `nMotion.h` defines the records, 4-byte offsets on the PC:
//!
//! - `MOTION_INFO`, 0x3c bytes: `param` at 0, `param_num` at 4, `frame_num` at 8, `loop_frame`
//!   (s32) at 0xc, `base_trans` at 0x10, `base_quat` at 0x20, `info` at 0x30
//!   (`attr:16 kf_num:5 seq_num:3 duplicate:3`), `seq_info` at 0x34 and `kf_info` at 0x38.
//! - `MOTION_PARAM`, 0x24 bytes: `header` at 0 (`type:8 usage:8 jnt_type:8 jnt_no:8`), `weight`
//!   (f32) at 4, `param_size` at 8, `pparam` at 0xc, `value` (MtFloat4) at 0x10 and `pparamex`
//!   at 0x20.
//! - `MOTION_PARAM_EX`, 0x20 bytes: `vrange` and `vbottom`, MtFloat4 each.
//!
//! Every offset counts from the file's start, since `rMotionList::load` adds the header's
//! address to each. One that points before the motions or past their end is refused by name.
//!
//! `nMotion::calcMotionKey` samples a track: it walks the keys to the frame and takes
//! `t = (frame − key start) / key frames`; a vector is lerped, and a rotation is nlerped,
//! `normalize((1 − t)·q0 ± t·q1)` with q1 negated when the dot product is below 0. A key of
//! 0 frames, and the last key, hold.

use super::Motions;
use super::codec::{self, Key, ParamEx, TrackType};
use crate::Error;
use std::fmt;

/// `sizeof(nMotion::MOTION_INFO)` on the PC.
const MOTION_INFO_SIZE: usize = 0x3c;
/// `sizeof(nMotion::MOTION_PARAM)` on the PC.
const MOTION_PARAM_SIZE: usize = 0x24;
/// `sizeof(nMotion::MOTION_PARAM_EX)`.
const MOTION_PARAM_EX_SIZE: usize = 0x20;
/// `MOTION_LIST_HDR`'s size before its `pmotion` table, and a PC pointer's width.
const HEADER: usize = 8;
const POINTER: usize = 4;

/// The motions' bytes and the file offset of their first byte.
#[derive(Clone, Copy)]
struct Image<'a> {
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
    fn new(motions: &'a Motions) -> Self {
        Self {
            data: &motions.data.0,
            start: POINTER
                .saturating_mul(motions.motions.len())
                .saturating_add(HEADER),
        }
    }

    /// `len` bytes from the offset `at` into the motions.
    fn slice(self, at: usize, len: usize, what: &'static str) -> Result<&'a [u8], Error> {
        at.checked_add(len)
            .and_then(|end| self.data.get(at..end))
            .ok_or(Error::Invalid {
                what,
                why: "it runs past the motions' end",
            })
    }

    /// `len` bytes from the file offset `offset`.
    fn at(self, offset: u32, len: usize, what: &'static str) -> Result<&'a [u8], Error> {
        let before = Error::Invalid {
            what,
            why: "it points before the motions",
        };
        let at = usize::try_from(offset)
            .ok()
            .and_then(|offset| offset.checked_sub(self.start))
            .ok_or(before)?;
        self.slice(at, len, what)
    }
}

/// The 4 bytes of `record` at `at`; the record's length is checked where it is read.
fn four(record: &[u8], at: usize) -> [u8; 4] {
    record
        .get(at..at.saturating_add(4))
        .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
        .unwrap_or_default()
}

fn u32_at(record: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(four(record, at))
}

fn float4(record: &[u8], at: usize) -> [f32; 4] {
    [0, 4, 8, 12].map(|step| f32::from_le_bytes(four(record, at + step)))
}

/// The byte of `word` from bit `shift`, `mask` its bits.
fn byte(word: u32, shift: u32, mask: u32) -> u8 {
    u8::try_from(word >> shift & mask).unwrap_or(u8::MAX)
}

/// One motion of the list: `nMotion::MOTION_INFO`.
#[derive(Clone, Copy, Debug)]
pub struct Motion<'a> {
    /// `param_num`: the number of tracks.
    pub param_num: u32,
    /// `frame_num`.
    pub frame_num: u32,
    /// `loop_frame`, −1 for a motion that does not loop.
    pub loop_frame: i32,
    /// `base_trans`.
    pub base_trans: [f32; 4],
    /// `base_quat`.
    pub base_quat: [f32; 4],
    /// `info.attr`.
    pub attr: u16,
    /// `info.kf_num`: the number of key frame records.
    pub kf_num: u8,
    /// `info.seq_num`: the number of sequence records.
    pub seq_num: u8,
    /// `info.duplicate`: `D_MOTION` (1), `D_SEQUENCE` (2) and `D_KEYFRAME` (4), the records
    /// this motion shares with another.
    pub duplicate: u8,
    /// `param`: the file offset of the tracks.
    param: u32,
    image: Image<'a>,
}

impl<'a> Motion<'a> {
    /// The motion at `index` of the list's table, `None` for a null entry or an index past the
    /// table.
    pub(super) fn read(motions: &'a Motions, index: usize) -> Result<Option<Self>, Error> {
        let Some(at) = motions.motions.get(index).and_then(|entry| entry.0) else {
            return Ok(None);
        };
        let image = Image::new(motions);
        let at = usize::try_from(at).map_err(|_| Error::Overflow { what: "pmotion" })?;
        let record = image.slice(at, MOTION_INFO_SIZE, "pmotion")?;
        let info = u32_at(record, 0x30);
        Ok(Some(Self {
            param_num: u32_at(record, 4),
            frame_num: u32_at(record, 8),
            loop_frame: i32::from_le_bytes(four(record, 0xc)),
            base_trans: float4(record, 0x10),
            base_quat: float4(record, 0x20),
            attr: u16::try_from(info & 0xffff).unwrap_or(u16::MAX),
            kf_num: byte(info, 16, 0x1f),
            seq_num: byte(info, 21, 7),
            duplicate: byte(info, 24, 7),
            param: u32_at(record, 0),
            image,
        }))
    }

    /// The motion's tracks, `MOTION_PARAM` after `MOTION_PARAM`.
    pub fn tracks(&self) -> Result<Vec<Track<'a>>, Error> {
        if self.param_num == 0 {
            return Ok(Vec::new());
        }
        let len = usize::try_from(self.param_num)
            .ok()
            .and_then(|count| count.checked_mul(MOTION_PARAM_SIZE))
            .ok_or(Error::Overflow { what: "param_num" })?;
        let records = self.image.at(self.param, len, "a motion's param")?;
        records
            .as_chunks::<MOTION_PARAM_SIZE>()
            .0
            .iter()
            .map(|record| Track::read(record, self.image))
            .collect()
    }
}

/// `MOTION_PARAM::usage`: what a track drives (`uModel::setupMotionParam`).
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

/// One track of a motion: `nMotion::MOTION_PARAM`.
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
    /// The `MOTION_PARAM_EX` a type outside `rMotionList::load`'s mask carries.
    pub ex: Option<ParamEx>,
    /// `pparam`: the file offset of the keys.
    pparam: u32,
    /// `pparamex`: the file offset of the `MOTION_PARAM_EX`, for a type that carries one.
    pparamex: Option<u32>,
    image: Image<'a>,
}

const NOT_WHOLE: Error = Error::Invalid {
    what: "a track's param_size",
    why: "it is not a whole number of its type's keys",
};
const NO_KEYS: Error = Error::Invalid {
    what: "a track",
    why: "it has no keys to sample",
};

impl<'a> Track<'a> {
    fn read(record: &[u8], image: Image<'a>) -> Result<Self, Error> {
        let [kind, usage, jnt_type, jnt_no] = four(record, 0);
        let kind = TrackType::from_code(kind);
        let pparamex = kind.has_ex().then(|| u32_at(record, 0x20));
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
            weight: f32::from_le_bytes(four(record, 4)),
            param_size: u32_at(record, 8),
            value: float4(record, 0x10),
            ex,
            pparam: u32_at(record, 0xc),
            pparamex,
            image,
        })
    }

    /// `pparam`: the file offset of the keys.
    pub const fn key_offset(&self) -> u32 {
        self.pparam
    }

    /// `pparamex`: the file offset of the track's `MOTION_PARAM_EX`, for a type that carries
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
        self.image.at(self.pparam, len, "a track's pparam")
    }

    /// The track's value at `frame`, the way `nMotion::calcMotionKey` takes it: a constant
    /// track's value, or its keys interpolated, a rotation normalised. A keyed track with no
    /// keys is refused by name.
    pub fn sample(&self, frame: f32) -> Result<[f32; 4], Error> {
        if self.kind.key_size()? == 0 {
            return Ok(self.value);
        }
        let keys = self.keys()?;
        let rotation = self.kind.is_rotation();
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
