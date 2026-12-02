//! The motion and timeline classes: their files are counted by version status, and every
//! motion list's tracks read through the view, their keys decoded and encoded back.

use crate::parts::{has_extension, listed};
use crate::support::{FamilyInfo, shown, walked};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::motion_list::codec::{self, Key, ParamEx, RawKey, TrackType};
use ddon_client::motion_list::track::{Motion, Track};
use ddon_client::motion_list::{MotionList, Motions};
use std::collections::BTreeMap;
use std::fmt::Write as _;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &["rMotionList", "rScheduler"],
    ..FamilyInfo::NONE
};

/// One codec's keys over the folder.
#[derive(Default)]
struct CodecCounts {
    tracks: usize,
    keys: usize,
    /// The least and the greatest stored value of any component.
    least: Option<i32>,
    most: Option<i32>,
    /// The keys `encode(decode(raw))` gives back byte for byte.
    encoded_back: usize,
    /// The keys that encode to other stored values whose value is the same `f32`s: the
    /// decoded value cannot tell the two apart.
    collapsed: usize,
    /// The stored components whose range is 0.
    zero_range: usize,
}

/// What the motion lists hold.
#[derive(Default)]
struct Counts {
    files: usize,
    slots: usize,
    motions: usize,
    duplicate: BTreeMap<u8, usize>,
    tracks: BTreeMap<TrackType, usize>,
    codecs: BTreeMap<TrackType, CodecCounts>,
    /// Keyed tracks whose key frames add up to `frame_num − 1`, to `frame_num`, or to neither.
    frames_less_one: usize,
    frames_whole: usize,
    frames_other: usize,
    /// Files that do not read, or whose motions, tracks or keys do not.
    unread: Vec<String>,
    /// Keys that do not encode back, the first few.
    not_back: Vec<String>,
    /// Keys whose stored values the decoded value cannot tell from others, the first few.
    collapsed: Vec<String>,
}

/// Whether two values are the same `f32`s, bit for bit.
fn same_bits(a: [f32; 4], b: [f32; 4]) -> bool {
    a.map(f32::to_bits) == b.map(f32::to_bits)
}

impl Counts {
    fn add_file(&mut self, motions: &Motions, shown: &str) {
        self.files += 1;
        self.slots += motions.motions.len();
        for index in 0..motions.motions.len() {
            let read = motions
                .motion(index)
                .and_then(|motion| motion.map_or(Ok(()), |motion| self.add_motion(&motion, shown)));
            if let Err(error) = read {
                self.unread.push(format!("{shown} motion {index}: {error}"));
            }
        }
    }

    fn add_motion(&mut self, motion: &Motion<'_>, shown: &str) -> Result<(), ddon_client::Error> {
        self.motions += 1;
        *self.duplicate.entry(motion.duplicate).or_default() += 1;
        for track in motion.tracks()? {
            *self.tracks.entry(track.kind).or_default() += 1;
            if track.kind.key_size()? > 0 {
                self.add_keyed(motion, &track, shown)?;
            }
        }
        Ok(())
    }

    fn add_keyed(
        &mut self,
        motion: &Motion<'_>,
        track: &Track<'_>,
        shown: &str,
    ) -> Result<(), ddon_client::Error> {
        let keys = track.keys()?;
        let bytes = track.key_bytes()?;
        let total: u64 = keys.iter().map(|key| u64::from(key.frames)).sum();
        let frame_num = u64::from(motion.frame_num);
        if total + 1 == frame_num {
            self.frames_less_one += 1;
        } else if total == frame_num {
            self.frames_whole += 1;
        } else {
            self.frames_other += 1;
        }
        let counts = self.codecs.entry(track.kind).or_default();
        counts.tracks += 1;
        counts.keys += keys.len();
        let size = track.kind.key_size()?;
        for (key, raw) in keys.iter().zip(bytes.chunks_exact(size)) {
            for value in stored(key) {
                counts.least = Some(counts.least.map_or(value, |least| least.min(value)));
                counts.most = Some(counts.most.map_or(value, |most| most.max(value)));
            }
            counts.zero_range += zero_range(key, track.ex.as_ref());
            let back = codec::encode(track.kind, key.value, key.frames, track.ex.as_ref());
            let again = back
                .as_deref()
                .ok()
                .and_then(|back| codec::decode(track.kind, back, track.ex.as_ref()).ok());
            if back.as_deref() == Ok(raw) {
                counts.encoded_back += 1;
            } else if again.is_some_and(|again| same_bits(again.value, key.value)) {
                counts.collapsed += 1;
                if self.collapsed.len() < 4 {
                    self.collapsed.push(format!(
                        "{shown} {}: {raw:02x?} and {back:02x?} both decode to {:?} \
                         (range {:?}, bottom {:?})",
                        track.kind.name(),
                        key.value,
                        track.ex.map(|ex| ex.range),
                        track.ex.map(|ex| ex.bottom)
                    ));
                }
            } else if self.not_back.len() < 8 {
                self.not_back.push(format!(
                    "{shown} {}: {raw:02x?} gives {back:02x?}",
                    track.kind.name()
                ));
            }
        }
        Ok(())
    }
}

/// A key's stored components.
fn stored(key: &Key) -> Vec<i32> {
    match key.raw {
        RawKey::Float => Vec::new(),
        RawKey::Signed(raw) => raw.iter().map(|&value| i32::from(value)).collect(),
        RawKey::Quantised(raw) => raw.iter().flatten().map(|&value| i32::from(value)).collect(),
    }
}

/// The key's stored components whose range is 0.
fn zero_range(key: &Key, ex: Option<&ParamEx>) -> usize {
    let (RawKey::Quantised(raw), Some(ex)) = (key.raw, ex) else {
        return 0;
    };
    raw.iter()
        .zip(ex.range)
        .filter(|(stored, range)| stored.is_some() && *range == 0.0)
        .count()
}

/// The range a codec's stored values lie in: `[8, S + 8]`, `[−4096, 4096]` for `T_POLAR3KEY`.
fn stored_range(kind: TrackType) -> Option<(i32, i32)> {
    let top = match kind {
        TrackType::Polar3Key => return Some((-4096, 4096)),
        TrackType::LinearKey16 => 65528,
        TrackType::LinearKey8 => 248,
        TrackType::Polar3Key32 => 120,
        TrackType::QAxisX32 | TrackType::QAxisY32 | TrackType::QAxisZ32 => 16376,
        TrackType::QuatKey48 => 2040,
        TrackType::QuatKey40 => 504,
        _ => return None,
    };
    Some((8, top))
}

/// The counts by type, as `NAME×count` pairs.
fn by_type(counts: &BTreeMap<TrackType, usize>) -> String {
    counts.iter().fold(String::new(), |mut text, (kind, count)| {
        let gap = if text.is_empty() { "" } else { ", " };
        let _ = write!(text, "{gap}{}×{count}", kind.name());
        text
    })
}

/// The counts the folder's motion lists hold.
fn counted() -> Option<Counts> {
    let (rom, paths) = walked()?;
    let mut counts = Counts::default();
    for path in paths.iter().filter(|path| has_extension(path, "lmt")) {
        let shown = shown(path, &rom);
        let bytes = std::fs::read(path).expect("the motion list reads");
        match MotionList::read(&bytes, Layout::Pc) {
            Ok(MotionList::V67(motions)) => counts.add_file(&motions, &shown),
            Ok(MotionList::Unknown { version, .. }) => {
                counts.unread.push(format!("{shown}: version {version}"));
            }
            Err(error) => counts.unread.push(format!("{shown}: {error}")),
        }
    }
    Some(counts)
}

#[test]
fn every_motion_list_s_tracks_read_decode_and_encode_back() {
    let Some(counts) = counted() else {
        return;
    };
    let duplicate: Vec<String> = counts
        .duplicate
        .iter()
        .map(|(bits, count)| format!("{bits}: {count}"))
        .collect();
    eprintln!(
        "conformance: motion tracks: {} files, {} pmotion slots, {} motions, duplicate {}",
        counts.files,
        counts.slots,
        counts.motions,
        duplicate.join(", ")
    );
    eprintln!(
        "conformance: motion tracks: tracks by type {}",
        by_type(&counts.tracks)
    );
    let keyed: usize = counts.codecs.values().map(|codec| codec.tracks).sum();
    eprintln!(
        "conformance: motion tracks: {keyed} keyed tracks: key frames add up to frame_num − 1 \
         in {}, to frame_num in {}, to neither in {}",
        counts.frames_less_one, counts.frames_whole, counts.frames_other
    );
    let mut outside = Vec::new();
    for (kind, codec) in &counts.codecs {
        let range = stored_range(*kind);
        eprintln!(
            "conformance: motion tracks: {}: {} tracks, {} keys, stored values {:?}..{:?} \
             (field {range:?}), {} of {} keys encode back, {} more to stored values whose \
             decoded f32s are the same, {} zero-range components",
            kind.name(),
            codec.tracks,
            codec.keys,
            codec.least,
            codec.most,
            codec.encoded_back,
            codec.keys,
            codec.collapsed,
            codec.zero_range
        );
        let within = |value: Option<i32>| {
            value.is_none_or(|value| range.is_none_or(|(low, high)| (low..=high).contains(&value)))
        };
        if !within(codec.least) || !within(codec.most) {
            outside.push(kind.name());
        }
    }
    eprintln!(
        "conformance: motion tracks: {} files, motions or tracks that do not read{}",
        counts.unread.len(),
        listed(&counts.unread)
    );
    eprintln!(
        "conformance: motion tracks: keys that do not encode back and decode to another \
         value{}",
        listed(&counts.not_back)
    );
    eprintln!(
        "conformance: motion tracks: keys whose stored values f32 cannot tell apart{}",
        listed(&counts.collapsed)
    );
    assert!(counts.files > 0, "no motion list");
    assert!(counts.unread.is_empty(), "{:?}", counts.unread);
    assert_eq!(counts.frames_other, 0);
    assert!(outside.is_empty(), "{outside:?}");
    assert!(counts.not_back.is_empty(), "{:?}", counts.not_back);
}
