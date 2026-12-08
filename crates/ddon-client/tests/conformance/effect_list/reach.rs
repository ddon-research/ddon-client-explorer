//! rEffectList's reach census: which bytes of a parameter buffer the typed records reach.
//!
//! The walk starts at the index (`ListNum` `EFL_INDEX` entries, 16 bytes each), the joint index
//! (`JointNum` words) and the header's
//! four head offsets, types each record the index names at its DWARF size
//! ([`STRUCTS`](super::table::STRUCTS)), and follows the offsets each record holds, from the
//! record's start: keyframe blocks (`nEffect::KEYFRAME_INDEX`), paths (`EFL_PARAM_RPATH`, 64
//! bytes) and the parameter structs a getter names. A keyframe block's keys have the width of
//! the evaluator that reads them, which no record states, so the census measures the span up
//! to the next reached byte and counts which key widths of `nEffect` fill it.

use super::table::STRUCTS;
use std::collections::{BTreeMap, BTreeSet};

/// What an offset names.
pub(crate) enum Target {
    /// A parameter struct, by name.
    Struct(&'static str),
    /// A keyframe block.
    Keyframes,
    /// An `EFL_PARAM_RPATH`.
    Path,
}

/// An offset a struct holds: where, its bit field and what it names.
pub(crate) struct Offset {
    /// The member's name.
    pub field: &'static str,
    /// Its word's offset in the struct.
    pub at: u32,
    /// Its bit field's low bit.
    pub shift: u32,
    /// Its bit field's width.
    pub bits: u32,
    /// What it names.
    pub target: Target,
    /// Whether the target was taken from the member's name (`Keyframe…ParamOffset`) where no
    /// getter names it.
    pub by_name: bool,
}

/// A struct of the buffer.
pub(crate) struct Struct {
    /// `EFL_…`.
    pub name: &'static str,
    /// Its DWARF size.
    pub size: u32,
    /// The offsets it holds.
    pub offsets: &'static [Offset],
}

/// The widths of the keys of `nEffect`'s evaluators: U32, F32 or COLOR, VECTOR2, VECTOR3.
const KEY_WIDTHS: [usize; 4] = [8, 12, 20, 28];

/// A record's line.
const LINE: usize = 16;

/// The header's fields the walk reads.
pub(crate) struct Buffer<'a> {
    /// `mpParamBuff`.
    pub params: &'a [u8],
    /// `ListNum`.
    pub list_num: u16,
    /// `JointNum`.
    pub joint_num: u16,
    /// `UnitGeneratorType`.
    pub unit_generator_type: u8,
    /// `UnitMoveType`.
    pub unit_move_type: u8,
    /// The four head offsets.
    pub heads: [u32; 4],
}

/// The census's counts over many buffers.
#[derive(Default)]
pub(crate) struct Census {
    /// Buffers walked.
    pub files: usize,
    /// Their bytes.
    pub bytes: usize,
    /// Bytes a typed record, the index, a path or a keyframe index word reaches.
    pub typed: usize,
    /// Bytes of keyframe keys, the span after a keyframe index word that a key width fills.
    pub keys: usize,
    /// Distinct records by the kind that names them and their struct.
    pub records: BTreeMap<(&'static str, &'static str), usize>,
    /// Type codes with no struct here, by kind.
    pub untyped: BTreeMap<(&'static str, u8), usize>,
    /// Files with a record two references name.
    pub shared_files: usize,
    /// Records two or more references name.
    pub shared_records: BTreeMap<&'static str, usize>,
    /// Offsets two references give two structs.
    pub conflicts: usize,
    /// Records whose bytes another record of the struct repeats at another offset.
    pub repeated_records: BTreeMap<&'static str, usize>,
    /// Records that overlap another, or run past the buffer.
    pub overlaps: BTreeMap<&'static str, usize>,
    /// Offsets past the buffer, by member.
    pub past_end: BTreeMap<&'static str, usize>,
    /// Keyframe offsets followed by their member's name, where no getter names them.
    pub by_name: BTreeMap<&'static str, usize>,
    /// Keyframe blocks by member, and which key widths fill the span (`0` for none).
    pub key_widths: BTreeMap<(&'static str, Vec<usize>), usize>,
    /// Unreached regions by place and whether all their bytes are zero: count and bytes.
    pub unreached: BTreeMap<(String, bool), (usize, usize)>,
    /// The unreached bytes after the index, by length.
    pub after_index: BTreeMap<usize, usize>,
    /// The unreached bytes after a record that a selector chooses the layout of, by struct, the
    /// selector's value and the length.
    pub after_selected: BTreeMap<(&'static str, u32, usize), usize>,
    /// The model's bytes: the index, the joint index with its fill, and the typed regions.
    pub model_typed: usize,
    /// The model's typed regions, by struct.
    pub model_records: BTreeMap<String, usize>,
    /// The model's regions of bytes by place (the struct the walk types there, or the region
    /// before it): count and bytes.
    pub model_bytes: BTreeMap<String, (usize, usize)>,
}

/// What reaches a byte.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reach {
    None,
    Typed,
    Keys,
}

/// One buffer's walk.
struct Walk<'a> {
    params: &'a [u8],
    reach: Vec<Reach>,
    /// Each record's start, its struct and the references that name it.
    records: BTreeMap<usize, (&'static str, usize)>,
    /// What ends at an offset, for an unreached region's place.
    ends: BTreeMap<usize, &'static str>,
    /// Keyframe index words: their offset, the member and the key count.
    keyframes: Vec<(usize, &'static str, usize)>,
}

fn word(params: &[u8], at: usize) -> Option<u32> {
    let bytes = params.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

fn struct_named(name: &str) -> Option<&'static Struct> {
    STRUCTS.iter().find(|s| s.name == name)
}

/// The struct a particle type code names (`PARTICLE_TYPE`), the cloth kinds sharing their line
/// kind's struct; a light of `LIGHT_TYPE_SPOT` is `EFL_PARTICLE_SPOT_LIGHT`.
fn particle(code: u8, params: &[u8], at: usize) -> Option<&'static str> {
    Some(match code {
        0 => "EFL_PARTICLE_BILLBOARD",
        1 | 12 => "EFL_PARTICLE_POLYLINE",
        2 => "EFL_PARTICLE_POLYGON",
        3 | 13 => "EFL_PARTICLE_TEXLINE",
        4 | 14 => "EFL_PARTICLE_LINE",
        5 => "EFL_PARTICLE_MODEL",
        6 => "EFL_PARTICLE_PRIM_MODEL",
        7 => "EFL_PARTICLE_LENS_FLARE",
        8 => "EFL_PARTICLE_MASS_BILLBOARD",
        9 => "EFL_PARTICLE_FILTER",
        10 => {
            let light_type = word(params, at + 0x44).map_or(0, |w| (w >> 8) & 0xf);
            if light_type == 1 {
                "EFL_PARTICLE_SPOT_LIGHT"
            } else {
                "EFL_PARTICLE_LIGHT"
            }
        }
        11 => "EFL_PARTICLE_HIT",
        15 => "EFL_PARTICLE_POLYGON_STRIP",
        16 => "EFL_PARTICLE_CUSTOM",
        17 => "EFL_PARTICLE_CLOTH_POLYGON",
        18 => "EFL_PARTICLE_ADHESION",
        19 => "EFL_PARTICLE_BILLBOARD_STRIP",
        20 => "EFL_PARTICLE_SIZE_BILLBOARD",
        21 => "EFL_PARTICLE_LIGHT_SHAFT",
        22 => "EFL_PARTICLE_POINT",
        23 => "EFL_PARTICLE_AXIS_POLYGON",
        24 => "EFL_PARTICLE_FORCE",
        25 => "EFL_PARTICLE_NODE_BILLBOARD",
        26 => "EFL_PARTICLE_TRAIL",
        _ => return None,
    })
}

/// The struct a move type code names (`MOVE_TYPE`); `MOVE_TYPE_NONE` with an offset is
/// `EFL_MOVE_COMMON`.
fn movement(code: u8) -> Option<&'static str> {
    Some(match code {
        0 => "EFL_MOVE_COMMON",
        1 => "EFL_MOVE_ADD",
        2 => "EFL_MOVE_MUL",
        3 => "EFL_MOVE_PATH_STRIP",
        4 => "EFL_MOVE_PATH_CHAIN",
        5 => "EFL_MOVE_PATH_KEYFRAME",
        6 => "EFL_MOVE_PATH_LINE",
        8 => "EFL_MOVE_SPIN",
        _ => return None,
    })
}

/// The struct a life type code names (`LIFE_TYPE`).
fn life(code: u8) -> Option<&'static str> {
    Some(match code {
        1 | 2 => "EFL_LIFE_FRAME",
        3 | 4 => "EFL_LIFE_KEYFRAME",
        5 | 6 => "EFL_LIFE_HIDEFRAME",
        7 | 8 => "EFL_LIFE_CURVEFRAME",
        _ => return None,
    })
}

/// The selector of the layout after a record, where one chooses it: the member's word offset,
/// shift and width.
fn selector(name: &str) -> Option<(usize, u32, u32)> {
    Some(match name {
        "EFL_PARTICLE_LINE" => (0x50, 0, 8),
        "EFL_PARTICLE_POLYLINE" | "EFL_PARTICLE_TEXLINE" => (0x170, 0, 8),
        "EFL_PARTICLE_BILLBOARD_STRIP" => (0x1a0, 0, 8),
        "EFL_PARTICLE_FILTER" | "EFL_PARTICLE_LENS_FLARE" => (0x40, 0, 8),
        _ => return None,
    })
}

impl Walk<'_> {
    fn mark(&mut self, start: usize, len: usize, how: Reach) {
        let end = start.saturating_add(len).min(self.params.len());
        for byte in self.reach.iter_mut().take(end).skip(start) {
            if *byte == Reach::None {
                *byte = how;
            }
        }
    }

    /// A record of `name` at `at`, named by one more reference.
    fn record(&mut self, census: &mut Census, kind: &'static str, name: &'static str, at: usize) {
        if let Some((known, refs)) = self.records.get_mut(&at) {
            *refs += 1;
            if *known != name {
                census.conflicts += 1;
            }
            return;
        }
        let Some(s) = struct_named(name) else {
            return;
        };
        self.records.insert(at, (name, 1));
        *census.records.entry((kind, name)).or_default() += 1;
        let size = s.size as usize;
        if at + size > self.params.len()
            || self.reach[at..(at + size).min(self.params.len())]
                .iter()
                .any(|r| *r != Reach::None)
        {
            *census.overlaps.entry(name).or_default() += 1;
        }
        self.mark(at, size, Reach::Typed);
        self.ends.insert(at + size, name);
        for offset in s.offsets {
            let Some(w) = word(self.params, at + offset.at as usize) else {
                continue;
            };
            let mask = if offset.bits == 32 { u32::MAX } else { (1 << offset.bits) - 1 };
            let value = (w >> offset.shift) & mask;
            if value == 0 {
                continue;
            }
            let target = at + value as usize;
            if target >= self.params.len() {
                *census.past_end.entry(offset.field).or_default() += 1;
                continue;
            }
            match offset.target {
                Target::Struct(child) => self.record(census, "sub-record", child, target),
                Target::Path => {
                    if let Some((_, refs)) = self.records.get_mut(&target) {
                        *refs += 1;
                        continue;
                    }
                    self.records.insert(target, ("EFL_PARAM_RPATH", 1));
                    *census.records.entry(("path", "EFL_PARAM_RPATH")).or_default() += 1;
                    self.mark(target, 64, Reach::Typed);
                    self.ends.insert(target + 64, "EFL_PARAM_RPATH");
                }
                Target::Keyframes => {
                    if let Some((_, refs)) = self.records.get_mut(&target) {
                        *refs += 1;
                        continue;
                    }
                    self.records.insert(target, ("KEYFRAME_INDEX", 1));
                    *census.records.entry(("keyframes", "KEYFRAME_INDEX")).or_default() += 1;
                    let num = word(self.params, target).map_or(0, |w| (w & 0xff) as usize);
                    if offset.by_name {
                        *census.by_name.entry(offset.field).or_default() += 1;
                    }
                    self.keyframes.push((target, offset.field, num));
                    self.mark(target, 4, Reach::Typed);
                    self.ends.insert(target + 4, "KEYFRAME_INDEX");
                }
            }
        }
    }
}

/// Walks `buffer` into `census`; each record's start and its struct.
pub(crate) fn walk(buffer: &Buffer<'_>, census: &mut Census) -> BTreeMap<usize, &'static str> {
    let params = buffer.params;
    let mut walk = Walk {
        params,
        reach: vec![Reach::None; params.len()],
        records: BTreeMap::new(),
        ends: BTreeMap::new(),
        keyframes: Vec::new(),
    };
    census.files += 1;
    census.bytes += params.len();
    let joints_end = walk.index(buffer, census);
    walk.heads(buffer, census);
    walk.keys(census);
    walk.count(census);
    walk.unreached(census, joints_end);
    walk.records.into_iter().map(|(at, (name, _))| (at, name)).collect()
}

impl Walk<'_> {
    /// The index, the joint index after it and the records they name; the joint index's end.
    fn index(&mut self, buffer: &Buffer<'_>, census: &mut Census) -> usize {
        let params = self.params;
        let list = usize::from(buffer.list_num);
        let index_end = LINE * list;
        self.mark(0, index_end, Reach::Typed);
        self.ends.insert(index_end, "EFL_INDEX[ListNum]");
        // After the index, `EFL_JOINT_INDEX[JointNum]`: each joint's `EFL_JOINT`, from the
        // buffer's start.
        let joints = usize::from(buffer.joint_num);
        let joints_end = index_end + 4 * joints;
        self.mark(index_end, joints_end - index_end, Reach::Typed);
        self.ends.insert(joints_end, "EFL_JOINT_INDEX[JointNum]");
        for joint in 0..joints {
            let at = word(params, index_end + 4 * joint).unwrap_or(0) as usize;
            if at >= params.len() {
                *census.past_end.entry("JointParamOffset").or_default() += 1;
            } else if at != 0 {
                self.record(census, "joint", "EFL_JOINT", at);
            }
        }
        for entry in 0..list {
            let words: Vec<u32> = (0..4)
                .map(|n| word(params, LINE * entry + 4 * n).unwrap_or(0))
                .collect();
            let generator = (words[2] & 0xf) as u8;
            let life_type = ((words[2] >> 4) & 0xf) as u8;
            let particle_type = (words[1] & 0xff) as u8;
            let move_type = (words[3] & 0xf) as u8;
            let refs = [
                ("generator", words[0], (generator > 0).then_some("EFL_GENERATOR"), generator),
                ("particle", words[1], None, particle_type),
                ("life", words[2], life(life_type), life_type),
                ("move", words[3], movement(move_type), move_type),
            ];
            for (kind, word, name, code) in refs {
                let at = (word >> 8) as usize;
                if at == 0 {
                    continue;
                }
                if at >= params.len() {
                    *census.past_end.entry(kind).or_default() += 1;
                    continue;
                }
                let name = if kind == "particle" { particle(code, params, at) } else { name };
                match name {
                    Some(name) => self.record(census, kind, name, at),
                    None => *census.untyped.entry((kind, code)).or_default() += 1,
                }
            }
        }
        joints_end
    }

    /// The records the header's four head offsets name.
    fn heads(&mut self, buffer: &Buffer<'_>, census: &mut Census) {
        let [unit_generator, unit_move, unit_joint, unit] = buffer.heads.map(|h| h as usize);
        if unit_generator != 0 {
            if buffer.unit_generator_type == 0 {
                *census.untyped.entry(("unit generator", 0)).or_default() += 1;
            }
            self.record(census, "unit generator", "EFL_GENERATOR", unit_generator);
        }
        if unit_move != 0 {
            match movement(buffer.unit_move_type) {
                Some(name) => self.record(census, "unit move", name, unit_move),
                None => {
                    *census.untyped.entry(("unit move", buffer.unit_move_type)).or_default() += 1;
                }
            }
        }
        if unit_joint != 0 {
            self.record(census, "unit joint", "EFL_JOINT", unit_joint);
        }
        if unit != 0 {
            self.record(census, "unit", "EFL_UNIT", unit);
        }
    }

    /// Keyframe keys: the span to the next reached byte, and which key widths fill it.
    fn keys(&mut self, census: &mut Census) {
        let len = self.params.len();
        let mut keyframes = std::mem::take(&mut self.keyframes);
        keyframes.sort_unstable();
        for (at, field, num) in keyframes {
            let start = at + 4;
            let next = (start..len)
                .find(|&b| self.reach[b] != Reach::None)
                .unwrap_or(len);
            let span = next - at;
            let fits: Vec<usize> = KEY_WIDTHS
                .iter()
                .copied()
                .filter(|w| (4 + num * w).div_ceil(LINE) * LINE == span)
                .collect();
            let fitted = !fits.is_empty();
            *census.key_widths.entry((field, fits)).or_default() += 1;
            if fitted {
                self.mark(start, span - 4, Reach::Keys);
                self.ends.insert(next, "keyframe keys");
            }
        }
    }

    /// Shared and repeated records, and the reached bytes.
    fn count(&self, census: &mut Census) {
        let params = self.params;
        let mut seen = BTreeSet::new();
        for (&at, &(name, refs)) in &self.records {
            if refs > 1 {
                *census.shared_records.entry(name).or_default() += 1;
            }
            if let Some(s) = struct_named(name) {
                let end = (at + s.size as usize).min(params.len());
                if !seen.insert((name, &params[at..end])) {
                    *census.repeated_records.entry(name).or_default() += 1;
                }
            }
        }
        if self.records.values().any(|(_, refs)| *refs > 1) {
            census.shared_files += 1;
        }
        census.typed += self.reach.iter().filter(|r| **r == Reach::Typed).count();
        census.keys += self.reach.iter().filter(|r| **r == Reach::Keys).count();
    }

    /// The unreached regions, by what ends where they start.
    fn unreached(&self, census: &mut Census, joints_end: usize) {
        let params = self.params;
        let mut b = 0;
        while b < params.len() {
            if self.reach[b] != Reach::None {
                b += 1;
                continue;
            }
            let start = b;
            while b < params.len() && self.reach[b] == Reach::None {
                b += 1;
            }
            let len = b - start;
            let zero = params[start..b].iter().all(|byte| *byte == 0);
            let place = self.ends.get(&start).copied().unwrap_or("inside or between records");
            let place = if start == joints_end {
                *census.after_index.entry(len).or_default() += 1;
                "after the joint index".to_owned()
            } else if b == params.len() {
                format!("at the buffer's end, after {place}")
            } else {
                format!("after {place}")
            };
            if let Some((&s, &(name, _))) = self.records.range(..start).next_back()
                && s + struct_named(name).map_or(0, |x| x.size as usize) == start
                && let Some((at, shift, bits)) = selector(name)
            {
                let value = word(params, s + at).map_or(0, |w| (w >> shift) & ((1 << bits) - 1));
                *census.after_selected.entry((name, value, len)).or_default() += 1;
            }
            let entry = census.unreached.entry((place, zero)).or_default();
            entry.0 += 1;
            entry.1 += len;
        }
    }
}
