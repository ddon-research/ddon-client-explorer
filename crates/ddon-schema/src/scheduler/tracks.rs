//! A scheduler's tracks as typed values: each track's name and keys, and the offsets where the
//! file places them.
//!
//! The values are where `rScheduler::load` (`rScheduler.cpp`) points: a track's name at its
//! offset in `meta_data`, and for a value track (`TYPE_INT` to `TYPE_MATRIX`) its `key_num` keys
//! at `key_frame` (a `KEY` each, `frame` 24 bits and `mode` 8) and its values at `key_value`. A
//! value is its type's in memory: `s32`, `s64`, an `MtVector4` (four `f32`s), an `f32`, an
//! `f64`, a `bool` (one byte), a reference or an event as a 32-bit word, an `MtMatrix` (16
//! `f32`s); a `TYPE_RESOURCE` or `TYPE_STRING` value is an offset in `meta_data` (0 for none), a
//! resource's to its class's DTI id (`u32`) and then its path to a NUL, a string's to the
//! string's bytes to a NUL. Every offset here is the PC layout's (a PS4 file's model is its PC
//! image), and the data starts after the track table.

use crate::Text;
use crate::core::RelOffset;
use crate::core::model;
use crate::dti::name_of;

use super::Schedule;

/// `rScheduler::TRACK::TYPE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(rename_all = "snake_case")]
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

    /// A value's width in the data, `None` for a track with no values.
    pub const fn width(self) -> Option<usize> {
        match self {
            Self::Bool => Some(1),
            Self::Int | Self::Float | Self::Ref | Self::Event | Self::Resource | Self::String => {
                Some(4)
            }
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
    pub const fn named(self) -> bool {
        !matches!(self, Self::Scheduler | Self::Other(_))
    }
}

/// A text in `meta_data`: where it lies and its bytes before their NUL.
#[model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaText {
    /// Its offset in `meta_data`; `None` places it at the end of the data.
    #[serde(default)]
    pub at: Option<u32>,
    pub text: Text,
}

/// A track's name.
#[model]
#[derive(Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Name {
    /// The name in `meta_data` the load points to; offset 0 is the block's first entry.
    Meta(MetaText),
    /// The word of a track the load gives no name (`TYPE_SCHEDULER`, the unnamed numbers).
    Word(u32),
}

/// A resource value: its entry in `meta_data`, the class's DTI id and then its path.
#[model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    /// Its offset in `meta_data`; `None` places it at the end of the data.
    #[serde(default)]
    pub at: Option<u32>,
    /// The class's DTI id.
    pub type_id: u32,
    /// The class `type_id` names, when the DTI table knows it: written out, checked when given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// The path, its folders separated by backslashes.
    pub path: Text,
}

impl Resource {
    /// The resource of class `type_id` at `path`, with its class's name.
    pub fn new(at: Option<u32>, type_id: u32, path: Text) -> Self {
        Self {
            at,
            type_id,
            class: name_of(type_id).map(str::to_owned),
            path,
        }
    }
}

/// One key's value.
#[model]
#[derive(Debug, Clone, PartialEq)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "TrackValue")]
pub enum Value {
    Int(i32),
    Int64(i64),
    Vector(#[serde(with = "crate::float::array")] [f32; 4]),
    Float(#[serde(with = "crate::float")] f32),
    Float64(f64),
    /// The byte, true when it is not 0.
    Bool(bool),
    Ref(u32),
    /// The resource, `None` for none (offset 0).
    Resource(Option<Resource>),
    /// The string, `None` for none (offset 0).
    String(Option<MetaText>),
    Event(u32),
    Matrix(#[serde(with = "crate::float::array")] [f32; 16]),
}

impl Value {
    /// Whether a track of `track_type` holds this value.
    pub const fn fits(&self, track_type: TrackType) -> bool {
        matches!(
            (self, track_type),
            (Self::Int(_), TrackType::Int)
                | (Self::Int64(_), TrackType::Int64)
                | (Self::Vector(_), TrackType::Vector)
                | (Self::Float(_), TrackType::Float)
                | (Self::Float64(_), TrackType::Float64)
                | (Self::Bool(_), TrackType::Bool)
                | (Self::Ref(_), TrackType::Ref)
                | (Self::Resource(_), TrackType::Resource)
                | (Self::String(_), TrackType::String)
                | (Self::Event(_), TrackType::Event)
                | (Self::Matrix(_), TrackType::Matrix)
        )
    }
}

/// Keyframe curve interpolation mode (`rScheduler::KEY::MODE`).
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum KeyframeMode {
    /// Holds the keyframe's value until the next keyframe (`MODE_CONSTANT`, 0).
    Constant,
    /// Adds whole/integer frame delta since the keyframe (`MODE_OFFSET`, 1).
    Offset,
    /// Fires at the keyframe's frame and holds the value (`MODE_TRIGGER`, 2).
    Trigger,
    /// Linearly interpolates numeric values toward the next keyframe (`MODE_LINEAR`, 3).
    Linear,
    /// Adds floating-point frame delta since the keyframe (`MODE_OFFSET_F`, 4).
    OffsetFloat,
    /// Cubic Catmull-Rom / Hermite interpolation across neighboring keys (`MODE_HERMITE`, 5).
    Hermite,
    /// An unrecognized interpolation mode byte.
    Other(u8),
}

impl KeyframeMode {
    /// Maps a raw `KEY::mode` byte to [`KeyframeMode`].
    #[must_use]
    pub const fn of(raw: u8) -> Self {
        match raw {
            0 => Self::Constant,
            1 => Self::Offset,
            2 => Self::Trigger,
            3 => Self::Linear,
            4 => Self::OffsetFloat,
            5 => Self::Hermite,
            other => Self::Other(other),
        }
    }

    /// Returns the raw `KEY::mode` byte.
    #[must_use]
    pub const fn to_raw(self) -> u8 {
        match self {
            Self::Constant => 0,
            Self::Offset => 1,
            Self::Trigger => 2,
            Self::Linear => 3,
            Self::OffsetFloat => 4,
            Self::Hermite => 5,
            Self::Other(other) => other,
        }
    }
}

/// One key: its frame and mode (`None` on a track with no `key_frame`) and its value.
#[model]
#[derive(Debug, Clone, PartialEq)]
#[schemars(rename = "TrackKey")]
pub struct Key {
    /// `KEY::frame`, 24 bits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<u32>,
    /// `KEY::mode`, `MODE_CONSTANT` to `MODE_HERMITE`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<u8>,
    pub value: Value,
}

impl Key {
    /// Decoded interpolation mode (`None` when the track has no `key_frame` table).
    #[must_use]
    pub fn mode_kind(&self) -> Option<KeyframeMode> {
        self.mode.map(KeyframeMode::of)
    }
}

/// `rScheduler::TRACK` with its name and its keys.
#[model]
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    /// `track_type` ([`TrackType::of`]).
    pub track_type: u8,
    pub prop_type: u8,
    /// `key_num` of a track whose type holds no values; a value track's is its keys' count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_num: Option<u16>,
    /// `parent_index`, or `move_line` as its bits.
    pub parent_index: u32,
    /// `prop_name` or `track_name`.
    pub name: Name,
    /// `prop_index`, or `dti_id` for a unit's or a system's track.
    pub prop_index: u32,
    pub unit_group: u64,
    /// `key_frame`'s offset in the data, `None` for a null pointer.
    pub key_frame: RelOffset,
    /// `key_value`'s offset in the data, `None` for a null pointer.
    pub key_value: RelOffset,
    /// Its keys, empty for a track that holds none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<Key>,
}

impl Track {
    /// Its type.
    pub const fn kind(&self) -> TrackType {
        TrackType::of(self.track_type)
    }

    /// Its name's text, `None` for a track the load gives no name.
    pub fn name_text(&self) -> Option<&Text> {
        match &self.name {
            Name::Meta(name) => Some(&name.text),
            Name::Word(_) => None,
        }
    }
}

/// A track and its index in the table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Indexed<'a> {
    pub index: usize,
    pub track: &'a Track,
}

/// A `TYPE_UNIT` or `TYPE_SYSTEM` track and the value tracks whose parent it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Unit<'a> {
    /// The unit's own track.
    pub track: Indexed<'a>,
    /// Its class's DTI id (`dti_id`).
    pub dti_id: u32,
    /// The value tracks whose `parent_index` is the unit's track, in the table's order.
    pub properties: Vec<Indexed<'a>>,
}

impl<'a> Unit<'a> {
    /// Its class's name, when the DTI tables know it.
    pub fn class(&self) -> Option<&'static str> {
        name_of(self.dti_id)
    }

    /// The first property named `name`.
    pub fn property(&self, name: &str) -> Option<&'a Track> {
        self.properties
            .iter()
            .map(|property| property.track)
            .find(|track| track.name_text().map(Text::as_bytes) == Some(name.as_bytes()))
    }
}

/// What a data check found.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Problem {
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

impl Schedule {
    /// Each `TYPE_UNIT` and `TYPE_SYSTEM` track with its value tracks, in the table's order.
    pub fn units(&self) -> Vec<Unit<'_>> {
        let mut units: Vec<Unit> = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, track)| matches!(track.kind(), TrackType::Unit | TrackType::System))
            .map(|(index, track)| Unit {
                track: Indexed { index, track },
                dti_id: track.prop_index,
                properties: Vec::new(),
            })
            .collect();
        for (index, track) in self.tracks.iter().enumerate() {
            if track.kind().width().is_none() {
                continue;
            }
            let parent = usize::try_from(track.parent_index).ok();
            if let Some(unit) = units
                .iter_mut()
                .find(|unit| Some(unit.track.index) == parent)
            {
                unit.properties.push(Indexed { index, track });
            }
        }
        units
    }

    /// The data checks over every track: each resource value's DTI id a known class. Empty for
    /// a clean file.
    pub fn warnings(&self) -> Vec<Warning> {
        let mut warnings = Vec::new();
        for (index, track) in self.tracks.iter().enumerate() {
            for key in &track.keys {
                if let Value::Resource(Some(resource)) = &key.value
                    && name_of(resource.type_id).is_none()
                {
                    warnings.push(Warning {
                        track: index,
                        problem: Problem::UnknownClass {
                            type_id: resource.type_id,
                        },
                    });
                }
            }
        }
        warnings
    }
}
