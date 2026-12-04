//! A motion and its tracks, read from the blocks [`Motions`] holds.
//!
//! `nMotion.h` defines `MOTION_INFO` ([`MotionInfo`]); its tracks are the `MOTION_PARAM`s of the
//! block its `param` names ([`super::param`]). The file offsets a motion and its tracks give are
//! those of the PC layout, where the writer places the blocks ([`Motions::places`]).

use super::Motions;
use super::codec::TrackType;
use super::param::TrackFields;
use super::region::{MotionBlock, MotionInfo, MotionParam};
use crate::Error;

pub use super::param::{Track, Usage};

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
    /// The file offsets of the `MOTION_INFO` and of its tracks (`param`).
    info_at: u32,
    param: u32,
    params: &'a [MotionParam],
    motions: &'a Motions,
}

/// The refusal of a block number that names no block of its kind.
const fn no_block(what: &'static str) -> Error {
    Error::Invalid {
        what,
        why: "it names no block of its kind",
    }
}

/// The block `number` names, `None` for none.
fn block(motions: &Motions, number: Option<u32>) -> Option<&MotionBlock> {
    motions.blocks.get(usize::try_from(number?).ok()?)
}

/// The file offset of the block `number`, 0 for none.
fn place(places: &[u64], number: Option<u32>) -> u32 {
    number
        .and_then(|number| places.get(usize::try_from(number).ok()?))
        .and_then(|&at| u32::try_from(at).ok())
        .unwrap_or(0)
}

impl<'a> Motion<'a> {
    /// The motion at `index` of the list's table, `None` for a null entry or an index past the
    /// table.
    pub(super) fn read(motions: &'a Motions, index: usize) -> Result<Option<Self>, Error> {
        let Some(number) = motions.motions.get(index).copied().flatten() else {
            return Ok(None);
        };
        let Some(MotionBlock::Motion(info)) = block(motions, Some(number)) else {
            return Err(no_block("pmotion"));
        };
        let params: &[MotionParam] = match (info.param, block(motions, info.param)) {
            (None, _) => &[],
            (Some(_), Some(MotionBlock::Params(params))) => params,
            (Some(_), _) => return Err(no_block("param")),
        };
        let kf_num = match block(motions, info.kf_info) {
            Some(MotionBlock::Keyframes(keyframes)) => keyframes.len(),
            _ => 0,
        };
        let places = motions.places();
        Ok(Some(Self::of(
            info,
            params,
            kf_num,
            &places,
            (number, motions),
        )))
    }

    fn of(
        info: &MotionInfo,
        params: &'a [MotionParam],
        kf_num: usize,
        places: &[u64],
        (number, motions): (u32, &'a Motions),
    ) -> Self {
        Self {
            param_num: u32::try_from(params.len()).unwrap_or(u32::MAX),
            frame_num: info.frame_num,
            loop_frame: info.loop_frame,
            base_trans: info.base_trans,
            base_quat: info.base_quat,
            attr: info.attr,
            kf_num: u8::try_from(kf_num).unwrap_or(u8::MAX),
            seq_num: info.seq_num,
            duplicate: info.duplicate,
            info_at: place(places, Some(number)),
            param: place(places, info.param),
            params,
            motions,
        }
    }

    /// `param`: the file offset of the motion's first `MOTION_PARAM`.
    pub const fn param_offset(&self) -> u32 {
        self.param
    }

    /// The file offset of the motion's `MOTION_INFO`.
    pub const fn info_offset(&self) -> u32 {
        self.info_at
    }

    /// The motion's tracks, `MOTION_PARAM` after `MOTION_PARAM`. A track whose keys or
    /// `MOTION_PARAM_EX` name no block of their kind is refused by name.
    pub fn tracks(&self) -> Result<Vec<Track<'a>>, Error> {
        if self.params.is_empty() {
            return Ok(Vec::new());
        }
        let places = self.motions.places();
        let motions: &'a Motions = self.motions;
        self.params
            .iter()
            .map(|param| {
                let keys: &'a [u8] = match (param.keys, block(motions, param.keys)) {
                    (None, _) => &[],
                    (Some(_), Some(MotionBlock::Keys(bytes))) => &bytes.0,
                    (Some(_), _) => return Err(no_block("pparam")),
                };
                let ex = match (param.ex, block(motions, param.ex)) {
                    (None, _) => None,
                    (Some(_), Some(MotionBlock::ParamEx(ex))) => Some(*ex),
                    (Some(_), _) => return Err(no_block("pparamex")),
                };
                let has_ex = TrackType::from_code(param.kind).has_ex();
                Ok(Track::of(&TrackFields {
                    param,
                    keys,
                    ex,
                    pparam: place(&places, param.keys),
                    pparamex: has_ex.then(|| place(&places, param.ex)),
                }))
            })
            .collect()
    }
}
