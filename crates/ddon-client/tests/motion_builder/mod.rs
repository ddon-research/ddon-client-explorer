//! A synthetic motion list laid out as the PC files are, written and read back through the
//! schema: each motion's `MOTION_INFO`, its `MOTION_PARAM`s, their `MOTION_PARAM_EX` records and
//! their keys follow one another, every offset from the file's start.

use ddon_client::Layout;
use ddon_client::core::{RelOffset, Resource, Rest};
use ddon_client::motion_list::codec::ParamEx;
use ddon_client::motion_list::{MotionList, Motions};

/// One track: its `MOTION_PARAM` header bytes, value, range and bottom, and keys.
#[derive(Clone, Debug)]
pub(crate) struct TrackSpec {
    pub(crate) kind: u8,
    pub(crate) usage: u8,
    pub(crate) jnt_type: u8,
    pub(crate) jnt_no: u8,
    pub(crate) value: [f32; 4],
    /// Written after the motion's tracks, `pparamex` pointing at it; absent writes 0.
    pub(crate) ex: Option<ParamEx>,
    pub(crate) keys: Vec<u8>,
    /// `param_size` when it is not the keys' length.
    pub(crate) param_size: Option<u32>,
    /// `pparam` when it is not the keys' file offset.
    pub(crate) pparam: Option<u32>,
}

impl TrackSpec {
    /// A track of `kind` with `keys`, joint 3's rotation, and `ex` as its range and bottom.
    pub(crate) fn keyed(kind: u8, keys: Vec<u8>, ex: Option<ParamEx>) -> Self {
        Self {
            kind,
            usage: 0,
            jnt_type: 0,
            jnt_no: 3,
            value: [0.0; 4],
            ex,
            keys,
            param_size: None,
            pparam: None,
        }
    }
}

/// One motion: its `MOTION_INFO` fields and tracks.
#[derive(Clone, Debug)]
pub(crate) struct MotionSpec {
    pub(crate) frame_num: u32,
    pub(crate) loop_frame: i32,
    /// `info`: `attr:16 kf_num:5 seq_num:3 duplicate:3`.
    pub(crate) info: u32,
    pub(crate) tracks: Vec<TrackSpec>,
    /// `param` when it is not the tracks' file offset.
    pub(crate) param: Option<u32>,
}

impl MotionSpec {
    pub(crate) fn of(frame_num: u32, tracks: Vec<TrackSpec>) -> Self {
        Self {
            frame_num,
            loop_frame: -1,
            info: 0,
            tracks,
            param: None,
        }
    }
}

/// A small test value as a `u32`.
fn small(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn floats(values: [f32; 4]) -> impl Iterator<Item = u8> {
    values.into_iter().flat_map(f32::to_le_bytes)
}

/// The motions of a list whose table entry `k` is `table[k]`'s motion, `None` for a null entry,
/// written as a PC file and read back.
pub(crate) fn motions(specs: &[MotionSpec], table: &[Option<usize>]) -> Motions {
    let start = 8 + 4 * table.len();
    let mut data = Vec::new();
    let mut at = Vec::new();
    for spec in specs {
        at.push(data.len());
        let params = data.len() + 0x3c;
        let exes = params + 0x24 * spec.tracks.len();
        let with_ex = spec
            .tracks
            .iter()
            .filter(|track| track.ex.is_some())
            .count();
        let mut keys = exes + 0x20 * with_ex;
        data.extend(spec.param.unwrap_or(small(start + params)).to_le_bytes());
        data.extend(small(spec.tracks.len()).to_le_bytes());
        data.extend(spec.frame_num.to_le_bytes());
        data.extend(spec.loop_frame.to_le_bytes());
        data.extend(floats([1.0, 2.0, 3.0, 0.0]));
        data.extend(floats([0.0, 0.0, 0.0, 1.0]));
        data.extend(spec.info.to_le_bytes());
        data.extend([0; 8]);
        let mut ex_at = exes;
        for track in &spec.tracks {
            data.extend([track.kind, track.usage, track.jnt_type, track.jnt_no]);
            data.extend(0.5f32.to_le_bytes());
            data.extend(
                track
                    .param_size
                    .unwrap_or(small(track.keys.len()))
                    .to_le_bytes(),
            );
            data.extend(track.pparam.unwrap_or(small(start + keys)).to_le_bytes());
            data.extend(floats(track.value));
            let pparamex = track.ex.map_or(0, |_| small(start + ex_at));
            data.extend(pparamex.to_le_bytes());
            ex_at += track.ex.map_or(0, |_| 0x20);
            keys += track.keys.len();
        }
        for ex in spec.tracks.iter().filter_map(|track| track.ex) {
            data.extend(floats(ex.range));
            data.extend(floats(ex.bottom));
        }
        for track in &spec.tracks {
            data.extend(&track.keys);
        }
    }
    let model = MotionList::V67(Motions {
        motions: table
            .iter()
            .map(|entry| RelOffset(entry.and_then(|index| at.get(index).copied()).map(small)))
            .collect(),
        data: Rest(data),
    });
    let bytes = model.write(Layout::Pc).expect("the list writes");
    match MotionList::read(&bytes, Layout::Pc).expect("and reads back") {
        MotionList::V67(motions) => motions,
        MotionList::Unknown { .. } => Motions {
            motions: Vec::new(),
            data: Rest(Vec::new()),
        },
    }
}

/// The motions of a list of one motion.
pub(crate) fn one(spec: MotionSpec) -> Motions {
    motions(&[spec], &[Some(0)])
}
