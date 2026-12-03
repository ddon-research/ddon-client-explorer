//! A motion and its tracks, read from the bytes [`Motions`] keeps in the PC layout.
//!
//! `nMotion.h` defines `MOTION_INFO`, 0x3c bytes on the PC: `param` at 0, `param_num` at 4,
//! `frame_num` at 8, `loop_frame` (s32) at 0xc, `base_trans` at 0x10, `base_quat` at 0x20,
//! `info` at 0x30 (`attr:16 kf_num:5 seq_num:3 duplicate:3`), `seq_info` at 0x34 and `kf_info`
//! at 0x38. Its tracks are `param_num` `MOTION_PARAM`s at `param` ([`super::param`]).
//!
//! Every offset counts from the file's start, since `rMotionList::load` adds the header's
//! address to each. One that points before the motions or past their end is refused by name.

use super::Motions;
use super::param::{ExRule, Image, MOTION_PARAM_SIZE, float4, four, u32_at};
use crate::Error;

pub use super::param::{Track, Usage};

/// `sizeof(nMotion::MOTION_INFO)` on the PC.
const MOTION_INFO_SIZE: usize = 0x3c;
/// `MOTION_LIST_HDR`'s size before its `pmotion` table, and a PC pointer's width.
const HEADER: usize = 8;
const POINTER: usize = 4;

/// The motions' bytes, from the end of the `pmotion` table.
fn image(motions: &Motions) -> Image<'_> {
    Image::new(
        &motions.data.0,
        POINTER
            .saturating_mul(motions.motions.len())
            .saturating_add(HEADER),
    )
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
        let image = image(motions);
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

    /// `param`: the file offset of the motion's first `MOTION_PARAM`.
    pub const fn param_offset(&self) -> u32 {
        self.param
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
            .map(|record| Track::read(record, self.image, ExRule::TypeMask))
            .collect()
    }
}
