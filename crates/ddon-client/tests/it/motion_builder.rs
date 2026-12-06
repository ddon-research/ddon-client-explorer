//! A synthetic motion list laid out as the PC files are, written and read back through the
//! schema: each motion's `MOTION_INFO`, its `MOTION_PARAM`s, their `MOTION_PARAM_EX` records and
//! their keys follow one another, every offset from the file's start.

use ddon_client::core::Resource;
use ddon_client::motion_list::codec::ParamEx;
use ddon_client::motion_list::{MotionList, Motions};
use ddon_client::{Error, Layout};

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

/// Zeros to the next multiple of `align`.
fn pad(file: &mut Vec<u8>, align: usize) {
    file.resize(file.len().next_multiple_of(align), 0);
}

/// The PC file of a list whose table entry `k` is `table[k]`'s motion, `None` for a null entry:
/// each motion's `MOTION_INFO` from a multiple of 16, its `MOTION_PARAM`s straight after, their
/// `MOTION_PARAM_EX` records from the next multiple of 16 and each track's keys from the next
/// multiple of 4.
pub(crate) fn file(specs: &[MotionSpec], table: &[Option<usize>]) -> Vec<u8> {
    let mut file = Vec::new();
    file.extend(0x0054_4d4c_u32.to_le_bytes());
    file.extend(67u16.to_le_bytes());
    file.extend(u16::try_from(table.len()).unwrap_or(u16::MAX).to_le_bytes());
    file.resize(8 + 4 * table.len(), 0);
    let mut at = Vec::new();
    for spec in specs {
        pad(&mut file, 16);
        let motion = file.len();
        at.push(motion);
        let params = motion + 0x3c;
        let mut cursor = params + 0x24 * spec.tracks.len();
        let mut ex_at = Vec::new();
        for track in &spec.tracks {
            if track.ex.is_some() {
                cursor = cursor.next_multiple_of(16);
                ex_at.push(cursor);
                cursor += 0x20;
            } else {
                ex_at.push(0);
            }
        }
        let mut key_at = Vec::new();
        for track in &spec.tracks {
            cursor = cursor.next_multiple_of(4);
            key_at.push(cursor);
            cursor += track.keys.len();
        }
        file.extend(spec.param.unwrap_or(small(params)).to_le_bytes());
        file.extend(small(spec.tracks.len()).to_le_bytes());
        file.extend(spec.frame_num.to_le_bytes());
        file.extend(spec.loop_frame.to_le_bytes());
        file.extend(floats([1.0, 2.0, 3.0, 0.0]));
        file.extend(floats([0.0, 0.0, 0.0, 1.0]));
        file.extend(spec.info.to_le_bytes());
        file.extend([0; 8]);
        for (track, (&key, &ex)) in spec.tracks.iter().zip(key_at.iter().zip(&ex_at)) {
            file.extend([track.kind, track.usage, track.jnt_type, track.jnt_no]);
            file.extend(0.5f32.to_le_bytes());
            file.extend(
                track
                    .param_size
                    .unwrap_or(small(track.keys.len()))
                    .to_le_bytes(),
            );
            file.extend(track.pparam.unwrap_or(small(key)).to_le_bytes());
            file.extend(floats(track.value));
            file.extend(small(ex).to_le_bytes());
        }
        for (track, &ex) in spec.tracks.iter().zip(&ex_at) {
            if let Some(values) = track.ex {
                file.resize(ex, 0);
                file.extend(floats(values.range));
                file.extend(floats(values.bottom));
            }
        }
        for (track, &key) in spec.tracks.iter().zip(&key_at) {
            file.resize(key, 0);
            file.extend(&track.keys);
        }
    }
    for (slot, entry) in table.iter().enumerate() {
        let offset = entry
            .and_then(|index| at.get(index).copied())
            .map_or(0, small);
        file[8 + 4 * slot..12 + 4 * slot].copy_from_slice(&offset.to_le_bytes());
    }
    file
}

/// The motions of [`file`]'s list, read, or the read's refusal.
pub(crate) fn read(specs: &[MotionSpec], table: &[Option<usize>]) -> Result<Motions, Error> {
    match MotionList::read(&file(specs, table), Layout::Pc)? {
        MotionList::V67(motions) => Ok(motions),
        MotionList::Unknown { .. } => Err(Error::Invalid {
            what: "the motion list",
            why: "another version",
        }),
    }
}

/// The motions of [`file`]'s list, which must read.
pub(crate) fn motions(specs: &[MotionSpec], table: &[Option<usize>]) -> Motions {
    read(specs, table).expect("the list reads")
}

/// The motions of a list of one motion.
pub(crate) fn one(spec: MotionSpec) -> Motions {
    motions(&[spec], &[Some(0)])
}
