//! The motion and timeline classes: their files are counted by version status, every motion
//! list's tracks read through the view, their keys decoded and encoded back, and every list
//! comes back byte for byte through `motion export` and `motion import`: Leo's lists on his
//! body, every list with no model. On his body, his feet keep their rest height and his limbs
//! their lengths, and a joint turned by 10 degrees decodes back within its codec's step.

use ddon_client_test::fixture::motion_gltf::{edit_channel, node_numbered, walk};
use crate::support::{has_extension, listed};
use crate::support::{shown, walked};
use ddon_export::model::{self, Container, Source};
use ddon_export::motion::{
    self, ExportOptions, Exported, ImportSource, Imported, ListSource, ModelDocument, Outcome,
    RigMap, RigSource, RootChoice,
};
use ddon_client::model::ModelFile;
use ddon_client::shader::Shader;
use glam::{Mat4, Quat};
use gltf::json::animation::Property;
use crate::support::rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::motion_list::codec::{self, Key, ParamEx, RawKey, TrackType};
use ddon_client::motion_list::track::{Motion, Track};
use ddon_client::motion_list::{MotionList, Motions};
use ddon_client::motion_list::region::MotionBlock;
use std::collections::BTreeMap;
use std::fmt::Write as _;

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
        let bytes = crate::support::read(path).expect("the motion list reads");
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
#[ignore = "milestone: every motion list"]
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

/// Leo's lists under the client's `rom` folder: his own motion sets, then his event motions.
pub(crate) const LEO: [&str; 29] = [
    "npc/npc_co_fsm/obj/np/np400000/motion/np400000_fsm/np400000_fsm.lmt",
    "npc/npc_co_fsm/obj/np/np400000/motion/np400000_sp/np400000_sp_fsm.lmt",
    "npc/npc_co_fsm/obj/np/np400000/motion/np400000_ss/np400000_ss.lmt",
    "npc/npc_co_full/obj/np/np400000/motion/np400000_co/np400000_co.lmt",
    "npc/npc_co_full/obj/np/np400000/motion/np400000_sp/np400000_sp.lmt",
    "npc/npc_co_full/obj/np/np400000/motion/np400000_ss/np400000_ss.lmt",
    "npc/npc_co_lite/obj/np/np400000/motion/np400000_co/np400000_co_lite.lmt",
    "npc/npc_co_lite/obj/np/np400000/motion/np400000_sp/np400000_sp_lite.lmt",
    "npc/npc_co_lite/obj/np/np400000/motion/np400000_ss/np400000_ss_lite.lmt",
    "npc/npc_common/obj/np/np400000/motion/np400000_finger/np400000_cof.lmt",
    "npc/npc_ex_mot/obj/np/np400000/motion/np400000_fc/np400000_fc.lmt",
    "npc/npc_ex_mot/obj/np/np400000/motion/np400000_ff/np400000_ff.lmt",
    "npc/npc_ex_mot/obj/np/np400000/motion/np400000_fw/np400000_fw.lmt",
    "event/st0411/st0411ev005/event/st0411/ev005/list/motion/npc0005_000.lmt",
    "event/st0418/st0418ev015/event/st0418/ev015/list/motion/npc0005_000.lmt",
    "event/st0572/st0572ev010/event/st0572/ev010/list/motion/npc0005_000.lmt",
    "event/st0418/st0418ev020/event/st0418/ev020/list/motion/npc0005_000.lmt",
    "event/st0418/st0418ev025/event/st0418/ev025/list/motion/npc0005_000.lmt",
    "event/st0417/st0417ev015/event/st0417/ev015/list/motion/npc0005_000.lmt",
    "event/st0411/st0411ev000/event/st0411/ev000/list/motion/npc0005_000.lmt",
    "event/st0408/st0408ev005/event/st0408/ev005/list/motion/npc0005_000.lmt",
    "event/st0112/st0112ev010/event/st0112/ev010/list/motion/npc0005_000.lmt",
    "event/st0402/st0402ev005/event/st0402/ev005/list/motion/npc0005_000.lmt",
    "event/st0417/st0417ev010/event/st0417/ev010/list/motion/npc0005_000.lmt",
    "event/st0404/st0404ev005/event/st0404/ev005/list/motion/npc0005_000.lmt",
    "event/st0404/st0404ev000/event/st0404/ev000/list/motion/npc0005_000.lmt",
    "event/st0201/st0201ev010/event/st0201/ev010/list/motion/npc0005_000.lmt",
    "event/st0201/st0201ev020/event/st0201/ev020/list/motion/npc0005_000.lmt",
    "event/st0571/st0571ev016/event/st0571/ev016/list/motion/npc0005_000.lmt",
];

/// Leo's body, `Human/obj/pl/pl000000/model/pl000000_00.mod`, as the GLB document `model
/// export` writes, through the effect file of the client's native folder.
fn body(rom: &Path) -> Vec<u8> {
    let path = rom.join("Human/obj/pl/pl000000/model/pl000000_00.mod");
    let bytes = crate::support::read(&path).expect("the body reads");
    let model = match ModelFile::read(&bytes, Layout::Pc).expect("the body's model reads") {
        ModelFile::V210(model) => Some(model),
        ModelFile::Unknown { .. } => None,
    }
    .expect("a version 210 model");
    let native = rom.parent().expect("rom's native folder");
    let effect = crate::support::read(native.join("usershader/DDOShaderPackage.mfx")).expect("effect");
    let shader = Shader::read(&effect, Layout::Pc).expect("the effect file reads");
    let no_texture = |path: &str| {
        ddon_export::model::TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(
            format!("no {path}.tex"),
        )))
    };
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect: shader.effect().expect("an effect"),
        materials: None,
        texture: &no_texture,
    };
    model::export(&source, Container::Glb, "pl000000_00")
        .expect("the body exports")
        .document
}

/// `lists` exported on `rig` with `motions`, as a GLB file.
fn motion_export(
    lists: &[(String, Vec<u8>)],
    rig: &RigSource<'_>,
    motions: Option<Vec<usize>>,
) -> Exported {
    let sources: Vec<ListSource<'_>> = lists
        .iter()
        .map(|(path, bytes)| ListSource {
            path: path.clone(),
            name: Path::new(path)
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .expect("a stem"),
            bytes,
        })
        .collect();
    let options = ExportOptions {
        motions,
        root: RootChoice::Travel,
        layout: Layout::Pc,
        container: Container::Glb,
        name: "motion".to_owned(),
        uri_prefix: String::new(),
    };
    motion::export(&sources, rig, &options).expect("the lists export")
}

/// The lists of `document` and `exported`'s sidecar.
fn motion_import(document: &[u8], exported: &Exported) -> Imported {
    motion::import(&ImportSource {
        document,
        buffer: &no_buffer,
        sidecar: &exported.sidecar,
    })
    .expect("the lists import")
}

fn no_buffer(uri: &str) -> Result<Vec<u8>, ddon_export::gltf_builder::BufferError> {
    Err(ddon_export::gltf_builder::BufferError::Missing(format!(
        "no {uri}"
    )))
}

/// A list's path and bytes.
type Read = (String, Vec<u8>);

/// Leo's body and his lists, with their bytes.
fn leo() -> Option<(Vec<u8>, Vec<Read>)> {
    let (rom, _) = walked()?;
    let lists = LEO
        .iter()
        .map(|path| {
            let bytes = crate::support::read(rom.join(path)).expect("the list reads");
            ((*path).to_owned(), bytes)
        })
        .collect();
    Some((body(&rom), lists))
}

#[test]
#[ignore = "milestone: every motion of Leo's lists, through glTF"]
fn leo_s_lists_come_back_byte_for_byte_on_his_body() {
    let Some((body, lists)) = leo() else {
        return;
    };
    let rig = RigSource::Model(ModelDocument {
        document: &body,
        buffer: &no_buffer,
    });
    let exported = motion_export(&lists, &rig, None);
    for summary in &exported.lists {
        let unmatched: Vec<String> = summary.unmatched.iter().map(u8::to_string).collect();
        eprintln!(
            "conformance: motion gltf: {}: {} motions, {} tracks, {} D_MOTION, joint numbers \
             the body lacks [{}], {} motions not exported",
            summary.name,
            summary.motions,
            summary.tracks,
            summary.d_motion,
            unmatched.join(","),
            summary.refused.len()
        );
    }
    let back = motion_import(&exported.document, &exported);
    let identical = back
        .lists
        .iter()
        .zip(&lists)
        .filter(|(list, (_, original))| list.bytes == *original)
        .count();
    let kept = back.report.iter().filter(|r| r.outcome == Outcome::Kept).count();
    eprintln!(
        "conformance: motion gltf: on the body, {identical} of {} lists byte for byte, {kept} of \
         {} tracks kept",
        lists.len(),
        back.report.len()
    );
    assert_eq!(identical, LEO.len());
    assert_eq!(kept, back.report.len());
    assert!(exported.lists.iter().all(|list| list.refused.is_empty()));
}

/// np400000_co, Leo's common motions, and its motions 0 and 2 exported on his body.
fn common_motions() -> Option<(Exported, Vec<u8>)> {
    let (body, lists) = leo()?;
    let co = lists
        .into_iter()
        .filter(|(path, _)| path.ends_with("/np400000_co.lmt"))
        .collect::<Vec<_>>();
    let rig = RigSource::Model(ModelDocument {
        document: &body,
        buffer: &no_buffer,
    });
    let original = co.first().map(|(_, bytes)| bytes.clone())?;
    Some((motion_export(&co, &rig, Some(vec![0, 2])), original))
}

#[test]
fn leo_s_feet_stay_at_their_rest_height_and_his_limbs_keep_their_lengths() {
    let Some((exported, _)) = common_motions() else {
        return;
    };
    let document = &exported.document;
    for (index, motion) in [(0, "np400000_co_000"), (2, "np400000_co_002")] {
        let walked = walk(document, motion);
        let mut highest = 0.0f32;
        for no in [16, 20] {
            let node = node_numbered(document, no);
            let rest = walked.rest[node].w_axis.y;
            for frame in &walked.frames {
                highest = highest.max((frame[node].w_axis.y - rest).abs());
            }
        }
        let chains = &exported.sidecar.lists[0].motions[index].chains;
        let mut stretched = 0.0f32;
        for chain in chains {
            let nodes = [chain.root_no, chain.mid_no, chain.end_no].map(|no| node_numbered(document, no));
            for pair in nodes.windows(2) {
                let length = |worlds: &[Mat4]| {
                    worlds[pair[0]].w_axis.truncate().distance(worlds[pair[1]].w_axis.truncate())
                };
                let rest = length(&walked.rest);
                for frame in &walked.frames {
                    stretched = stretched.max((length(frame) - rest).abs());
                }
            }
        }
        eprintln!(
            "conformance: motion gltf: {motion}: {} frames, feet (16, 20) at most {highest} cm \
             from their rest height, {} limbs at most {stretched} cm from their rest lengths",
            walked.frames.len(),
            chains.len()
        );
        assert!(highest <= 0.5, "{motion}: {highest}");
        assert!(stretched <= 0.1, "{motion}: {stretched}");
        assert_ne!(chains.len(), 0);
    }
}

/// The track of motion 0 the edit turns: a keyed rotation of a joint outside every limb and
/// above none of their ends, in a codec that holds a turn about the joint's x.
fn turned_track(exported: &Exported) -> Option<(usize, u8)> {
    let RigMap::Model { joints, .. } = &exported.sidecar.rig else {
        return None;
    };
    let motion = &exported.sidecar.lists[0].motions[0];
    let mut limb = BTreeSet::new();
    for chain in &motion.chains {
        limb.extend([chain.root_no, chain.mid_no]);
        let mut at = joints.iter().position(|joint| joint.no == chain.end_no);
        while let Some(index) = at {
            limb.insert(joints[index].no);
            at = joints[index].parent;
        }
    }
    let codecs = ["QUATKEY_48", "QUATKEY_40", "POLAR3KEY_32", "POLAR3KEY", "QAXIS_X_32"];
    motion.tracks.iter().position(|track| {
        track.usage == 0
            && track.jnt_type == 0
            && !track.keys.is_empty()
            && codecs.contains(&track.codec.as_str())
            && !limb.contains(&track.jnt_no)
            && joints.iter().any(|joint| joint.no == track.jnt_no)
    })
    .map(|index| (index, motion.tracks[index].jnt_no))
}

#[test]
fn a_joint_turned_by_10_degrees_decodes_back_within_its_codec_s_step() {
    let Some((exported, original)) = common_motions() else {
        return;
    };
    let (index, no) = turned_track(&exported).expect("a track to turn");
    let node = node_numbered(&exported.document, no);
    let turn = Quat::from_rotation_x(10f32.to_radians());
    let document = edit_channel(&exported.document, "np400000_co_000", node, Property::Rotation, |_, q| {
        q.copy_from_slice(&(Quat::from_slice(q) * turn).to_array());
    });
    let back = motion_import(&document, &exported);
    let motion_0: Vec<&Outcome> = back
        .report
        .iter()
        .filter(|report| report.motion == 0)
        .map(|report| &report.outcome)
        .collect();
    assert_eq!(*motion_0[index], Outcome::ReEncoded, "{:?}", motion_0[index]);
    let others = back.report.iter().filter(|r| r.outcome == Outcome::Kept).count();
    assert_eq!(others, back.report.len() - 1);
    let read = |bytes: &[u8]| match MotionList::read(bytes, Layout::Pc).expect("reads") {
        MotionList::V67(motions) => Some(motions),
        MotionList::Unknown { .. } => None,
    };
    let (before, after) = (read(&original).expect("v67"), read(&back.lists[0].bytes).expect("v67"));
    let old = before.motion(0).expect("reads").expect("motion 0").tracks().expect("tracks");
    let new = after.motion(0).expect("reads").expect("motion 0").tracks().expect("tracks");
    let edited = &new[index];
    let steps = codec::steps(edited.kind, edited.ex.as_ref()).expect("steps");
    let mut farthest = 0.0f32;
    for (was, now) in old[index].keys().expect("keys").iter().zip(edited.keys().expect("keys")) {
        let wanted = (Quat::from_array(was.value).normalize() * turn).to_array();
        let sign = if wanted.iter().zip(now.value).map(|(a, b)| a * b).sum::<f32>() < 0.0 { -1.0 } else { 1.0 };
        for at in 0..4 {
            let off = (now.value[at] - sign * wanted[at]).abs();
            let step = steps[at].unwrap_or(0.0).max(1e-6);
            farthest = farthest.max(off / step);
        }
    }
    eprintln!(
        "conformance: motion gltf: np400000_co_000 joint {no} ({}) turned 10 degrees: keys at \
         most {farthest} steps from the turned values; {others} other tracks kept",
        edited.kind.name()
    );
    assert!(farthest <= 1.0, "{farthest}");
    for (at, (old, new)) in old.iter().zip(&new).enumerate() {
        if at != index {
            assert_eq!(old.key_bytes().expect("keys"), new.key_bytes().expect("keys"));
        }
    }
    assert_eq!(back.lists[0].bytes.len(), original.len());
}

#[test]
#[ignore = "milestone: every motion list"]
fn every_motion_list_comes_back_byte_for_byte_with_no_model() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let lists: Vec<&PathBuf> = paths.iter().filter(|path| has_extension(path, "lmt")).collect();
    let failed: Vec<String> = lists
        .par_iter()
        .filter_map(|path| {
            let bytes = crate::support::read(path).expect("the list reads");
            let shown = shown(path, &rom);
            let pair = [(shown.clone(), bytes.clone())];
            let exported = motion_export(&pair, &RigSource::None, None);
            let back = motion_import(&exported.document, &exported);
            (back.lists[0].bytes != bytes).then_some(shown)
        })
        .collect();
    eprintln!(
        "conformance: motion gltf: with no model, {} of {} motion lists byte for byte{}",
        lists.len() - failed.len(),
        lists.len(),
        listed(&failed)
    );
    assert_ne!(lists.len(), 0);
    assert!(failed.is_empty(), "{failed:?}");
}

/// The attacks of the enemy em010100, a list the PS4 layout holds.
const ATTACKS: &str = "EM/EM010100/obj/em/em010100/motion/em010100_at/em010100_at.lmt";

/// The attack list's bytes and fields, under the client's `rom` folder.
fn attacks(rom: &Path) -> (Vec<u8>, Motions) {
    let bytes = crate::support::read(rom.join(ATTACKS)).expect("the list reads");
    let motions = match MotionList::read(&bytes, Layout::Pc).expect("the list parses") {
        MotionList::V67(motions) => Some(motions),
        MotionList::Unknown { .. } => None,
    };
    (bytes, motions.expect("a version 67 list"))
}

/// The name of a block's kind.
const fn block_kind(block: &MotionBlock) -> &'static str {
    match block {
        MotionBlock::Motion(_) => "MOTION_INFO",
        MotionBlock::Params(_) => "MOTION_PARAMs",
        MotionBlock::ParamEx(_) => "MOTION_PARAM_EX",
        MotionBlock::Keys(_) => "keys",
        MotionBlock::Sequences(_) => "SEQUENCE_INFOs",
        MotionBlock::Sequence(_) => "seq",
        MotionBlock::Keyframes(_) => "KEYFRAME_INFOs",
        MotionBlock::KeyframeKeys(_) => "KEYINFO_U32s",
        MotionBlock::Unreferenced(_) => "unreferenced",
    }
}

#[test]
fn an_enemy_s_attacks_read_as_fields_the_writer_places_where_the_file_has_them() {
    let Some(rom) = crate::support::rom() else {
        return;
    };
    let (bytes, motions) = attacks(&rom);
    let mut kinds = BTreeMap::new();
    for block in &motions.blocks {
        *kinds.entry(block_kind(block)).or_insert(0) += 1;
    }
    let entries = motions.motions.iter().flatten().count();
    let first = motions
        .blocks
        .iter()
        .find_map(|block| match block {
            MotionBlock::Motion(info) => Some(*info),
            _ => None,
        })
        .expect("a motion");
    assert_eq!(
        format!("{} slots, {entries} motions; {kinds:?}", motions.motions.len()),
        "43 slots, 11 motions; {\"MOTION_INFO\": 11, \"MOTION_PARAM_EX\": 216, \"MOTION_PARAMs\": 9, \"SEQUENCE_INFOs\": 11, \"keys\": 216, \"seq\": 44}"
    );
    assert_eq!(
        (first.frame_num, first.loop_frame, first.attr, first.seq_num, first.duplicate),
        (80, -1, 1, 4, 0)
    );
    let places = motions.places();
    for (slot, entry) in motions.motions.iter().enumerate() {
        let at = 8 + 4 * slot;
        let word = u32::from_le_bytes(bytes[at..at + 4].try_into().expect("a word"));
        let place = entry.map_or(0, |number| places[number as usize]);
        assert_eq!(u64::from(word), place, "slot {slot}");
    }
    assert_eq!(MotionList::V67(motions).write(Layout::Pc), Ok(bytes));
}

#[test]
fn an_enemy_s_attacks_cross_to_the_ps4_layout_and_back() {
    let Some(rom) = crate::support::rom() else {
        return;
    };
    let (bytes, motions) = attacks(&rom);
    let pc = MotionList::V67(motions);
    let ps4 = pc.write(Layout::Ps4).expect("crosses to the PS4 layout");
    assert_ne!(ps4, bytes);
    let back = MotionList::read(&ps4, Layout::Ps4).expect("the PS4 file reads");
    assert_eq!(back, pc);
    assert_eq!(back.write(Layout::Pc), Ok(bytes));
}

