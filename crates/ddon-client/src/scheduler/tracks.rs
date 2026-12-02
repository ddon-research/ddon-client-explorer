//! A scheduler's tracks as typed values, read from the data block [`Schedule`] keeps.
//!
//! The values are where `rScheduler::load` (`rScheduler.cpp`) points: a track's name at its
//! offset in `meta_data` (0 for none), and for a value track (`TYPE_INT` to `TYPE_MATRIX`) its
//! `key_num` keys at `key_frame` (a `KEY` each, `frame` 24 bits and `mode` 8) and its values at
//! `key_value`. A value is its type's in memory: `s32`, `s64`, an `MtVector4` (four `f32`s), an
//! `f32`, an `f64`, a `bool`, a reference or an event as a 32-bit word, an `MtMatrix` (16
//! `f32`s); a `TYPE_RESOURCE` or `TYPE_STRING` value is an offset in `meta_data` (0 for none),
//! a resource's to its class's DTI id (`u32`) and then its path to a NUL, a string's to the
//! string's bytes to a NUL. Every offset here is the PC layout's (a PS4 file's model is its PC
//! image), and the data block starts after the track table.

use super::{Schedule, Track};
use crate::dti::{ResourcePath, class_of};
use crate::{Error, Text};

/// `rScheduler::TRACK::TYPE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackType {
    Root,
    Unit,
    System,
    Scheduler,
    Object,
    Int,
    Int64,
    Vector,
    Float,
    Float64,
    Bool,
    Ref,
    Resource,
    String,
    Event,
    Matrix,
    /// `TYPE_UNKNOWN` (0) or a number the enum does not name.
    Other(u8),
}

impl TrackType {
    /// The type `track_type` names.
    pub const fn of(track_type: u8) -> Self {
        match track_type {
            1 => Self::Root,
            2 => Self::Unit,
            3 => Self::System,
            4 => Self::Scheduler,
            5 => Self::Object,
            6 => Self::Int,
            7 => Self::Int64,
            8 => Self::Vector,
            9 => Self::Float,
            10 => Self::Float64,
            11 => Self::Bool,
            12 => Self::Ref,
            13 => Self::Resource,
            14 => Self::String,
            15 => Self::Event,
            16 => Self::Matrix,
            other => Self::Other(other),
        }
    }

    /// A value's width in the data block, `None` for a track with no values.
    const fn width(self) -> Option<usize> {
        match self {
            Self::Int
            | Self::Float
            | Self::Bool
            | Self::Ref
            | Self::Event
            | Self::Resource
            | Self::String => Some(4),
            Self::Int64 | Self::Float64 => Some(8),
            Self::Vector => Some(16),
            Self::Matrix => Some(64),
            Self::Root
            | Self::Unit
            | Self::System
            | Self::Scheduler
            | Self::Object
            | Self::Other(_) => None,
        }
    }

    /// Whether the load turns the name into a pointer into `meta_data` (every type but
    /// `TYPE_SCHEDULER` and the unnamed numbers).
    const fn named(self) -> bool {
        !matches!(self, Self::Scheduler | Self::Other(_))
    }
}

/// One key's value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i32),
    Int64(i64),
    Vector([f32; 4]),
    Float(f32),
    Float64(f64),
    /// The word, true when it is not 0.
    Bool(bool),
    Ref(u32),
    /// The resource, `None` for none.
    Resource(Option<ResourcePath>),
    /// The string, `None` for none.
    String(Option<Text>),
    Event(u32),
    Matrix([f32; 16]),
}

/// One key: its frame and mode (`None` with no `key_frame`) and its value.
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    /// `KEY::frame`, 24 bits.
    pub frame: Option<u32>,
    /// `KEY::mode`, `MODE_CONSTANT` to `MODE_HERMITE`.
    pub mode: Option<u8>,
    pub value: Value,
}

/// One track with its values.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackValues {
    /// Its index in the track table.
    pub index: usize,
    pub track_type: TrackType,
    /// `track_name` or `prop_name`, `None` for none.
    pub name: Option<Text>,
    /// `parent_index`.
    pub parent_index: u32,
    /// `prop_index`, or `dti_id` for a unit's or a system's track.
    pub prop_index: u32,
    /// Its keys, empty for a track that holds none.
    pub keys: Vec<Key>,
}

/// A `TYPE_UNIT` or `TYPE_SYSTEM` track and the value tracks whose parent it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    /// The unit's own track.
    pub track: TrackValues,
    /// Its class's DTI id (`dti_id`).
    pub dti_id: u32,
    /// The value tracks whose `parent_index` is the unit's track, in the table's order.
    pub properties: Vec<TrackValues>,
}

impl Unit {
    /// The first property named `name`.
    pub fn property(&self, name: &str) -> Option<&TrackValues> {
        self.properties
            .iter()
            .find(|track| track.name.as_ref().map(Text::as_bytes) == Some(name.as_bytes()))
    }
}

/// What a data check found.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Problem {
    /// An offset, or the array it starts, runs past the data block.
    Outside { what: &'static str, at: usize },
    /// A string with no NUL before the data block's end.
    Unended { what: &'static str, at: usize },
    /// A resource value whose DTI id names no class the table knows.
    UnknownClass { type_id: u32 },
}

/// A data check's finding on one track.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Warning {
    /// The track's index in the table.
    pub track: usize,
    pub problem: Problem,
}

impl Problem {
    /// The refusal a strict read gives, at its file offset.
    fn error(&self) -> Error {
        match *self {
            Self::Outside { what, at } => Error::Truncated { what, at },
            Self::Unended { what, .. } => Error::Invalid {
                what,
                why: "no NUL ends it before the end of the data",
            },
            Self::UnknownClass { .. } => Error::Invalid {
                what: "a resource value",
                why: "its DTI id names no class",
            },
        }
    }
}

/// The data block with where it starts in the file and where `meta_data` lies in it.
struct Block<'a> {
    data: &'a [u8],
    start: usize,
    meta: Option<usize>,
}

impl Block<'_> {
    fn bytes(&self, at: usize, len: usize, what: &'static str) -> Result<&[u8], Problem> {
        at.checked_add(len)
            .and_then(|end| self.data.get(at..end))
            .ok_or(Problem::Outside {
                what,
                at: self.start.saturating_add(at),
            })
    }

    fn word(&self, at: usize, what: &'static str) -> Result<u32, Problem> {
        let bytes = self.bytes(at, 4, what)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn floats<const N: usize>(&self, at: usize, what: &'static str) -> Result<[f32; N], Problem> {
        let mut floats = [0.0; N];
        for (index, float) in floats.iter_mut().enumerate() {
            *float = f32::from_bits(self.word(at + 4 * index, what)?);
        }
        Ok(floats)
    }

    fn wide(&self, at: usize, what: &'static str) -> Result<u64, Problem> {
        let low = self.word(at, what)?;
        let high = self.word(at + 4, what)?;
        Ok(u64::from(high) << 32 | u64::from(low))
    }

    /// Where `offset` in `meta_data` lies in the block.
    fn in_meta(&self, offset: u32, what: &'static str) -> Result<usize, Problem> {
        let meta = self.meta.ok_or(Problem::Outside {
            what: "meta_data",
            at: self.start,
        })?;
        usize::try_from(offset)
            .ok()
            .and_then(|offset| meta.checked_add(offset))
            .ok_or(Problem::Outside {
                what,
                at: self.start,
            })
    }

    /// The bytes at `at` to their NUL.
    fn string(&self, at: usize, what: &'static str) -> Result<Text, Problem> {
        let rest = self.data.get(at..).ok_or(Problem::Outside {
            what,
            at: self.start.saturating_add(at),
        })?;
        let end = rest
            .iter()
            .position(|&byte| byte == 0)
            .ok_or(Problem::Unended {
                what,
                at: self.start.saturating_add(at),
            })?;
        Ok(Text::from(&rest[..end]))
    }

    /// The string at `offset` in `meta_data`, `None` for 0.
    fn meta_string(&self, offset: u32, what: &'static str) -> Result<Option<Text>, Problem> {
        if offset == 0 {
            return Ok(None);
        }
        self.string(self.in_meta(offset, what)?, what).map(Some)
    }
}

/// The checks a walk makes: a strict one stops at the first problem, a lenient one notes each
/// and goes on without the value.
struct Walk<'a> {
    block: Block<'a>,
    warnings: Option<Vec<Warning>>,
}

impl Walk<'_> {
    /// `result`'s value, or its problem noted (lenient) or returned (strict).
    fn take<T>(&mut self, track: usize, result: Result<T, Problem>) -> Result<Option<T>, Error> {
        match (result, &mut self.warnings) {
            (Ok(value), _) => Ok(Some(value)),
            (Err(problem), Some(warnings)) => {
                warnings.push(Warning { track, problem });
                Ok(None)
            }
            (Err(problem), None) => Err(problem.error()),
        }
    }

    fn track(&mut self, index: usize, track: &Track) -> Result<TrackValues, Error> {
        let track_type = TrackType::of(track.track_type);
        let name = if track_type.named() {
            let read = self.block.meta_string(track.name, "a track's name");
            self.take(index, read)?.flatten()
        } else {
            None
        };
        let mut keys = Vec::new();
        if let Some(width) = track_type.width() {
            for key in 0..usize::from(track.key_num) {
                let read = self.key(track, track_type, width, key);
                let Some(read) = self.take(index, read)? else {
                    break;
                };
                if let Value::Resource(Some(resource)) = &read.value
                    && class_of(resource.type_id).is_none()
                {
                    let unknown = Problem::UnknownClass {
                        type_id: resource.type_id,
                    };
                    if let Some(warnings) = &mut self.warnings {
                        warnings.push(Warning {
                            track: index,
                            problem: unknown,
                        });
                    }
                }
                keys.push(read);
            }
        }
        Ok(TrackValues {
            index,
            track_type,
            name,
            parent_index: track.parent_index,
            prop_index: track.prop_index,
            keys,
        })
    }

    fn key(
        &self,
        track: &Track,
        track_type: TrackType,
        width: usize,
        key: usize,
    ) -> Result<Key, Problem> {
        let block = &self.block;
        let (frame, mode) = match track.key_frame.0 {
            Some(at) => {
                let word = block.word(to_usize(at) + 4 * key, "a track's key_frame")?;
                let [_, _, _, mode] = word.to_le_bytes();
                (Some(word & 0x00ff_ffff), Some(mode))
            }
            None => (None, None),
        };
        let at = track
            .key_value
            .0
            .map(|at| to_usize(at) + width * key)
            .ok_or(Problem::Outside {
                what: "a track's key_value",
                at: block.start,
            })?;
        let what = "a track's key_value";
        let value = match track_type {
            TrackType::Int => Value::Int(i32::from_le_bytes(block.word(at, what)?.to_le_bytes())),
            TrackType::Int64 => {
                Value::Int64(i64::from_le_bytes(block.wide(at, what)?.to_le_bytes()))
            }
            TrackType::Vector => Value::Vector(block.floats(at, what)?),
            TrackType::Float => Value::Float(f32::from_bits(block.word(at, what)?)),
            TrackType::Float64 => Value::Float64(f64::from_bits(block.wide(at, what)?)),
            TrackType::Bool => Value::Bool(block.word(at, what)? != 0),
            TrackType::Ref => Value::Ref(block.word(at, what)?),
            TrackType::Event => Value::Event(block.word(at, what)?),
            TrackType::Matrix => Value::Matrix(block.floats(at, what)?),
            TrackType::String => {
                Value::String(block.meta_string(block.word(at, what)?, "a string value")?)
            }
            TrackType::Resource => Value::Resource(self.resource(block.word(at, what)?)?),
            TrackType::Root
            | TrackType::Unit
            | TrackType::System
            | TrackType::Scheduler
            | TrackType::Object
            | TrackType::Other(_) => {
                return Err(Problem::Outside { what, at });
            }
        };
        Ok(Key { frame, mode, value })
    }

    /// The resource at `offset` in `meta_data`: its DTI id, then its path.
    fn resource(&self, offset: u32) -> Result<Option<ResourcePath>, Problem> {
        if offset == 0 {
            return Ok(None);
        }
        let what = "a resource value";
        let at = self.block.in_meta(offset, what)?;
        let type_id = self.block.word(at, what)?;
        let path = self.block.string(at + 4, what)?;
        Ok(Some(ResourcePath { type_id, path }))
    }
}

fn to_usize(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

impl Schedule {
    fn walk(&self, warnings: Option<Vec<Warning>>) -> Walk<'_> {
        let start = self.tracks.len().saturating_mul(super::TRACK) + super::HEADER;
        Walk {
            block: Block {
                data: &self.data.0,
                start,
                meta: self.meta_data.0.map(to_usize),
            },
            warnings,
        }
    }

    /// Every track with its name and values; a name, key or value outside the data block, or a
    /// string with no NUL, is refused by name.
    pub fn track_values(&self) -> Result<Vec<TrackValues>, Error> {
        let mut walk = self.walk(None);
        self.tracks
            .iter()
            .enumerate()
            .map(|(index, track)| walk.track(index, track))
            .collect()
    }

    /// Each `TYPE_UNIT` and `TYPE_SYSTEM` track with its value tracks, in the table's order.
    pub fn units(&self) -> Result<Vec<Unit>, Error> {
        let tracks = self.track_values()?;
        let mut units: Vec<Unit> = tracks
            .iter()
            .filter(|track| matches!(track.track_type, TrackType::Unit | TrackType::System))
            .map(|track| Unit {
                dti_id: track.prop_index,
                track: track.clone(),
                properties: Vec::new(),
            })
            .collect();
        for track in tracks {
            if track.track_type.width().is_none() {
                continue;
            }
            let parent = to_usize(track.parent_index);
            if let Some(unit) = units.iter_mut().find(|unit| unit.track.index == parent) {
                unit.properties.push(track);
            }
        }
        Ok(units)
    }

    /// The data checks over every track: each offset inside the data block, each string ended by
    /// a NUL, each resource value's DTI id a known class. Empty for a clean file.
    pub fn warnings(&self) -> Vec<Warning> {
        let mut walk = self.walk(Some(Vec::new()));
        for (index, track) in self.tracks.iter().enumerate() {
            // A lenient walk notes each problem and returns no error.
            let _ = walk.track(index, track);
        }
        walk.warnings.unwrap_or_default()
    }
}
