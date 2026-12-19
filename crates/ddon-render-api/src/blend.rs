//! Hardware blend factor, operation, and equation descriptors shared between format exporters
//! and GPU renderers.

use std::fmt;
use std::str::FromStr;

/// Error returned when parsing an unrecognized [`BlendFactor`] name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ParseBlendFactorError(pub String);

impl fmt::Display for ParseBlendFactorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown blend factor '{}'", self.0)
    }
}

impl std::error::Error for ParseBlendFactorError {}

/// Error returned when parsing an unrecognized [`BlendOp`] name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ParseBlendOpError(pub String);

impl fmt::Display for ParseBlendOpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown blend operation '{}'", self.0)
    }
}

impl std::error::Error for ParseBlendOpError {}

/// Hardware blend factor (`nDraw::BLEND_DESC`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlendFactor {
    /// Constant `0`.
    Zero,
    /// Constant `1`.
    One,
    /// Source RGB colour.
    SrcColor,
    /// `1 -` source RGB colour.
    OneMinusSrcColor,
    /// Source alpha.
    SrcAlpha,
    /// `1 -` source alpha.
    OneMinusSrcAlpha,
    /// Destination alpha.
    DestAlpha,
    /// `1 -` destination alpha.
    OneMinusDestAlpha,
    /// Destination RGB colour.
    DestColor,
    /// `1 -` destination RGB colour.
    OneMinusDestColor,
    /// `min(source alpha, 1 - destination alpha)`.
    SrcAlphaSaturate,
    /// Constant blend colour factor.
    ConstantColor,
    /// `1 -` constant blend colour factor.
    OneMinusConstantColor,
    /// Value outside the named factor table.
    Other(u8),
}

impl BlendFactor {
    /// Returns the serialized name for named variants, or `None` for [`Self::Other`].
    #[must_use]
    pub const fn as_str(self) -> Option<&'static str> {
        match self {
            Self::Zero => Some("Zero"),
            Self::One => Some("One"),
            Self::SrcColor => Some("SrcColor"),
            Self::OneMinusSrcColor => Some("OneMinusSrcColor"),
            Self::SrcAlpha => Some("SrcAlpha"),
            Self::OneMinusSrcAlpha => Some("OneMinusSrcAlpha"),
            Self::DestAlpha => Some("DestAlpha"),
            Self::OneMinusDestAlpha => Some("OneMinusDestAlpha"),
            Self::DestColor => Some("DestColor"),
            Self::OneMinusDestColor => Some("OneMinusDestColor"),
            Self::SrcAlphaSaturate => Some("SrcAlphaSaturate"),
            Self::ConstantColor => Some("ConstantColor"),
            Self::OneMinusConstantColor => Some("OneMinusConstantColor"),
            Self::Other(_) => None,
        }
    }

    /// Parses a serialized blend factor name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "Zero" => Self::Zero,
            "One" => Self::One,
            "SrcColor" => Self::SrcColor,
            "OneMinusSrcColor" => Self::OneMinusSrcColor,
            "SrcAlpha" => Self::SrcAlpha,
            "OneMinusSrcAlpha" => Self::OneMinusSrcAlpha,
            "DestAlpha" => Self::DestAlpha,
            "OneMinusDestAlpha" => Self::OneMinusDestAlpha,
            "DestColor" => Self::DestColor,
            "OneMinusDestColor" => Self::OneMinusDestColor,
            "SrcAlphaSaturate" => Self::SrcAlphaSaturate,
            "ConstantColor" => Self::ConstantColor,
            "OneMinusConstantColor" => Self::OneMinusConstantColor,
            _ => return None,
        })
    }
}

impl fmt::Display for BlendFactor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.as_str() {
            Some(name) => f.write_str(name),
            None => match self {
                Self::Other(value) => write!(f, "Other({value})"),
                _ => Ok(()),
            },
        }
    }
}

impl FromStr for BlendFactor {
    type Err = ParseBlendFactorError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| ParseBlendFactorError(s.to_owned()))
    }
}

/// Hardware blend operation (`nDraw::BLEND_DESC`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlendOp {
    /// `src + dest`.
    Add,
    /// `src - dest`.
    Subtract,
    /// `dest - src`.
    ReverseSubtract,
    /// `min(src, dest)`.
    Min,
    /// `max(src, dest)`.
    Max,
    /// Value outside the named operation table.
    Other(u8),
}

impl BlendOp {
    /// Returns the serialized name for named variants, or `None` for [`Self::Other`].
    #[must_use]
    pub const fn as_str(self) -> Option<&'static str> {
        match self {
            Self::Add => Some("Add"),
            Self::Subtract => Some("Subtract"),
            Self::ReverseSubtract => Some("ReverseSubtract"),
            Self::Min => Some("Min"),
            Self::Max => Some("Max"),
            Self::Other(_) => None,
        }
    }

    /// Parses a serialized blend operation name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "Add" => Self::Add,
            "Subtract" => Self::Subtract,
            "ReverseSubtract" => Self::ReverseSubtract,
            "Min" => Self::Min,
            "Max" => Self::Max,
            _ => return None,
        })
    }
}

impl fmt::Display for BlendOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.as_str() {
            Some(name) => f.write_str(name),
            None => match self {
                Self::Other(value) => write!(f, "Other({value})"),
                _ => Ok(()),
            },
        }
    }
}

impl FromStr for BlendOp {
    type Err = ParseBlendOpError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| ParseBlendOpError(s.to_owned()))
    }
}

/// One blend equation (`src * source op dest * destination`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlendEquation {
    /// Factor applied to the source colour or alpha.
    pub src: BlendFactor,
    /// Factor applied to the destination colour or alpha.
    pub dest: BlendFactor,
    /// Combining operation.
    pub op: BlendOp,
}

impl fmt::Display for BlendEquation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.src, self.op, self.dest)
    }
}
