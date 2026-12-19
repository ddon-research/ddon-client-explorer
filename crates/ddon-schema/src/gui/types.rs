//! Parameter types, keyframe interpolation modes, and value-pool classifications (`nGUI.h`).

use crate::core::model;

/// `nGUI::PARAM_TYPE`.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ParamType {
    /// `PARAM_TYPE_UNKNOWN` (0).
    Unknown,
    /// `PARAM_TYPE_INT` (1).
    Int,
    /// `PARAM_TYPE_FLOAT` (2).
    Float,
    /// `PARAM_TYPE_BOOL` (3).
    Bool,
    /// `PARAM_TYPE_VECTOR` (4).
    Vector,
    /// `PARAM_TYPE_RESOURCE` (5).
    Resource,
    /// `PARAM_TYPE_STRING` (6).
    String,
    /// `PARAM_TYPE_TEXTURE` (7).
    Texture,
    /// `PARAM_TYPE_FONT` (8).
    Font,
    /// `PARAM_TYPE_MESSAGE` (9).
    Message,
    /// `PARAM_TYPE_VARIABLE` (10).
    Variable,
    /// `PARAM_TYPE_ANIMATION` (11).
    Animation,
    /// `PARAM_TYPE_EVENT` (12).
    Event,
    /// `PARAM_TYPE_GUIRESOURCE` (13).
    GuiResource,
    /// `PARAM_TYPE_FONT_FILTER` (14).
    FontFilter,
    /// `PARAM_TYPE_ANIMEVENT` (15).
    AnimEvent,
    /// `PARAM_TYPE_SEQUENCE` (16).
    Sequence,
    /// `PARAM_TYPE_INIT_BOOL` (17).
    InitBool,
    /// `PARAM_TYPE_INIT_INT` (18).
    InitInt,
    /// `PARAM_TYPE_GENERALRESOURCE` (19).
    GeneralResource,
    /// Any other type code.
    Other(u8),
}

impl ParamType {
    /// Converts a raw `u8` parameter type into [`ParamType`].
    #[must_use]
    pub const fn from_raw(raw: u8) -> Self {
        match raw {
            0 => Self::Unknown,
            1 => Self::Int,
            2 => Self::Float,
            3 => Self::Bool,
            4 => Self::Vector,
            5 => Self::Resource,
            6 => Self::String,
            7 => Self::Texture,
            8 => Self::Font,
            9 => Self::Message,
            10 => Self::Variable,
            11 => Self::Animation,
            12 => Self::Event,
            13 => Self::GuiResource,
            14 => Self::FontFilter,
            15 => Self::AnimEvent,
            16 => Self::Sequence,
            17 => Self::InitBool,
            18 => Self::InitInt,
            19 => Self::GeneralResource,
            other => Self::Other(other),
        }
    }

    /// Returns the raw `u8` parameter type code.
    #[must_use]
    pub const fn to_raw(self) -> u8 {
        match self {
            Self::Unknown => 0,
            Self::Int => 1,
            Self::Float => 2,
            Self::Bool => 3,
            Self::Vector => 4,
            Self::Resource => 5,
            Self::String => 6,
            Self::Texture => 7,
            Self::Font => 8,
            Self::Message => 9,
            Self::Variable => 10,
            Self::Animation => 11,
            Self::Event => 12,
            Self::GuiResource => 13,
            Self::FontFilter => 14,
            Self::AnimEvent => 15,
            Self::Sequence => 16,
            Self::InitBool => 17,
            Self::InitInt => 18,
            Self::GeneralResource => 19,
            Self::Other(other) => other,
        }
    }

    /// Which value pool this parameter type resolves into.
    #[must_use]
    pub const fn pool_kind(self) -> PoolKind {
        match self.to_raw() {
            3 => PoolKind::Values8,
            4 => PoolKind::Values128,
            1 | 2 | 6..=14 | 16 | 19 => PoolKind::Values32,
            _ => PoolKind::Inline,
        }
    }
}

/// `nGUI::KEY::MODE`.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum KeyMode {
    /// `MODE_CONSTANT` (0).
    Constant,
    /// `MODE_OFFSET` (1).
    Offset,
    /// `MODE_TRIGGER` (2).
    Trigger,
    /// `MODE_LINEAR` (3).
    Linear,
    /// `MODE_OFFSET_F` (4).
    OffsetF,
    /// `MODE_HERMITE` (5).
    Hermite,
    /// `MODE_EASEIN` (6).
    EaseIn,
    /// `MODE_EASEOUT` (7).
    EaseOut,
    /// `MODE_HERMITE2` (8).
    Hermite2,
    /// Any other key mode code.
    Other(u8),
}

impl KeyMode {
    /// Converts a raw `u8` key mode into [`KeyMode`].
    #[must_use]
    pub const fn from_raw(raw: u8) -> Self {
        match raw {
            0 => Self::Constant,
            1 => Self::Offset,
            2 => Self::Trigger,
            3 => Self::Linear,
            4 => Self::OffsetF,
            5 => Self::Hermite,
            6 => Self::EaseIn,
            7 => Self::EaseOut,
            8 => Self::Hermite2,
            other => Self::Other(other),
        }
    }

    /// Returns the raw `u8` key mode code.
    #[must_use]
    pub const fn to_raw(self) -> u8 {
        match self {
            Self::Constant => 0,
            Self::Offset => 1,
            Self::Trigger => 2,
            Self::Linear => 3,
            Self::OffsetF => 4,
            Self::Hermite => 5,
            Self::EaseIn => 6,
            Self::EaseOut => 7,
            Self::Hermite2 => 8,
            Self::Other(other) => other,
        }
    }

    /// Whether this mode interpolates toward the next keyframe (`LINEAR`, `HERMITE`, `EASEIN`,
    /// `EASEOUT`, or `HERMITE2`); `CONSTANT` and `TRIGGER` hold, and `OFFSET`/`OFFSET_F` add the
    /// frame delta.
    #[must_use]
    pub const fn is_interpolated(self) -> bool {
        matches!(
            self,
            Self::Linear | Self::Hermite | Self::EaseIn | Self::EaseOut | Self::Hermite2
        )
    }
}

/// Which value pool (or inline word) holds a parameter's value.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum PoolKind {
    /// `pKeyValue8`.
    Values8,
    /// `pKeyValue32`.
    Values32,
    /// `pKeyValue128`.
    Values128,
    /// Stored directly in `valueOffset`.
    Inline,
}
