//! The kernel every resource class of Dragon's Dogma Online is built on.
//!
//! - The [`core::Resource`] trait each class implements: its name, extension, PS4 route and
//!   cited versions, with the read and write every file of it goes through.
//! - The client build a file belongs to ([`ClientBuild`]: its [`Platform`] and its
//!   [`BuildNumber`]) and the context a read takes ([`core::ReadContext`]).
//! - The binary building blocks a class's records are made of ([`core::Magic`],
//!   [`core::Word`], [`core::RelOffset`], [`core::Zeros`], …), the [`Layout`] they are read in,
//!   and the [`Error`] a read or write refuses with.
//! - [`Text`] as a file holds it, and the field tables ([`FieldRow`], [`core::FieldTable`]).
//! - The derives: `#[resource]`, `#[model]` and `#[derive(FieldTable)]`, under [`core`].
//!
//! ```
//! use ddon_schema_api::BuildNumber;
//!
//! let build: BuildNumber = "02030004".parse().expect("eight digits");
//! assert_eq!(build.get(), 2_030_004);
//! assert_eq!(build.to_string(), "02030004");
//! assert!("2030004".parse::<BuildNumber>().is_err());
//! ```

// The derives name this crate by its path, inside it as outside.
extern crate self as ddon_schema_api;

mod build;
#[doc(hidden)]
pub mod bytes;
pub mod core;
#[doc(hidden)]
pub mod float;

pub use build::{
    BuildNumber, BuildRange, ClientBuild, MalformedBuild, Platform, SEASON1, SEASON1_TO_2, SEASON2,
    VersionInfo,
};

use crate::core::model;
use serde::Serialize;
use std::fmt;
use std::str::FromStr;

/// The pointer width a file's records are laid out in: the two clients differ in it and in
/// some classes' fields, so every reader and writer takes one.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// The Windows client.
    Pc,
    /// The PlayStation 4 client.
    Ps4,
}

impl Layout {
    /// Every layout, in a fixed order.
    pub const ALL: [Self; 2] = [Self::Pc, Self::Ps4];

    /// The layout's name on the command line and in reports.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pc => "pc",
            Self::Ps4 => "ps4",
        }
    }

    /// A pointer's width in bytes: the PC client is 32-bit, the PS4 client 64-bit.
    pub const fn pointer_width(self) -> usize {
        match self {
            Self::Pc => 4,
            Self::Ps4 => 8,
        }
    }
}

impl fmt::Display for Layout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A layout name that is not one of [`Layout::ALL`]'s.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown layout `{0}`: expected `pc` or `ps4`")]
pub struct UnknownLayout(pub String);

impl FromStr for Layout {
    type Err = UnknownLayout;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|layout| layout.name() == text)
            .ok_or_else(|| UnknownLayout(text.to_owned()))
    }
}

/// Why a file was refused, or a model could not be written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// A value that runs past the end of the file.
    #[error("{what} at byte 0x{at:x} runs past the end")]
    Truncated {
        /// The value.
        what: &'static str,
        /// Its first byte.
        at: usize,
    },
    /// A byte no field holds that is not zero, which the writer would not give back.
    #[error("{what}: byte 0x{at:x}, which no field holds, is not zero")]
    NonZero {
        /// The record the byte lies in.
        what: &'static str,
        /// The byte's offset.
        at: usize,
    },
    /// Bytes after the last field.
    #[error("{count} bytes follow the last field, from byte 0x{at:x}")]
    Trailing {
        /// The first byte after the last field.
        at: usize,
        /// How many bytes follow it.
        count: usize,
    },
    /// A value other than the one the format fixes (a magic, a version, a constant).
    #[error("{what} at byte 0x{at:x} is 0x{found:x}, not 0x{expected:x}")]
    Unexpected {
        /// The value.
        what: &'static str,
        /// Its first byte.
        at: usize,
        /// The value the file holds.
        found: u64,
        /// The value the format fixes.
        expected: u64,
    },
    /// A model value too wide for the layout it is written in.
    #[error("{what} does not fit the layout's width")]
    Overflow {
        /// The value.
        what: &'static str,
    },
    /// A value the format does not allow.
    #[error("{what}: {why}")]
    Invalid {
        /// The value.
        what: &'static str,
        /// Why it is refused.
        why: &'static str,
    },
    /// A record whose field disagrees with what the rest of the model gives, or names past
    /// the list it indexes.
    #[error("{record}: {field} {why}")]
    Field {
        /// The record.
        record: String,
        /// The field.
        field: &'static str,
        /// What it disagrees with.
        why: String,
    },
    /// A binary record's refusal: its reason, at its position where the read knows it.
    #[error("{why}{}", at.map_or_else(String::new, |at| format!(" at byte 0x{at:x}")))]
    Binary {
        /// The position of the refusal, where the read knows it.
        at: Option<usize>,
        /// The reason.
        why: String,
    },
    /// A class whose layout depends on the build, read in a build no cited range covers.
    #[error("{class}: no cited layout of its version covers build {build}")]
    UnknownBuild {
        /// The class.
        class: &'static str,
        /// The build read.
        build: ClientBuild,
    },
    /// A typed view of a file kept as bytes: its version has no cited layout.
    #[error(
        "{class}: version {word} has no cited layout (build {build}); the file is kept as bytes"
    )]
    UncitedVersion {
        /// The class.
        class: &'static str,
        /// The file's version word.
        word: u32,
        /// The build read.
        build: ClientBuild,
    },
}

impl Error {
    /// The error with its byte offset moved by `by`: a part read on its own (a database, an
    /// archive entry) reports its offsets from the file's start.
    #[doc(hidden)]
    #[must_use]
    pub fn moved(self, by: usize) -> Self {
        match self {
            Self::Truncated { what, at } => Self::Truncated { what, at: at + by },
            Self::NonZero { what, at } => Self::NonZero { what, at: at + by },
            Self::Trailing { at, count } => Self::Trailing { at: at + by, count },
            Self::Unexpected {
                what,
                at,
                found,
                expected,
            } => Self::Unexpected {
                what,
                at: at + by,
                found,
                expected,
            },
            Self::Binary { at, why } => Self::Binary {
                at: at.map(|at| at + by),
                why,
            },
            Self::Overflow { .. }
            | Self::Invalid { .. }
            | Self::Field { .. }
            | Self::UnknownBuild { .. }
            | Self::UncitedVersion { .. } => self,
        }
    }
}

/// A count or offset in an error's `u64`: a `usize` fits on every target this builds for.
#[doc(hidden)]
pub fn wide(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

/// Text as a file holds it: UTF-8 where its bytes are, the bytes otherwise (the PC client
/// writes some names in code page 932), so that writing it back gives the same bytes.
#[model]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(untagged)]
pub enum Text {
    /// Bytes that are UTF-8.
    Utf8(String),
    /// Bytes that are not UTF-8, as the file holds them.
    Bytes(Vec<u8>),
}

impl Text {
    /// The bytes as written, without a terminator.
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Utf8(text) => text.as_bytes(),
            Self::Bytes(bytes) => bytes,
        }
    }
}

/// The empty text.
impl Default for Text {
    fn default() -> Self {
        Self::Utf8(String::new())
    }
}

impl From<&[u8]> for Text {
    fn from(bytes: &[u8]) -> Self {
        match std::str::from_utf8(bytes) {
            Ok(text) => Self::Utf8(text.to_owned()),
            Err(_) => Self::Bytes(bytes.to_vec()),
        }
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Self {
        Self::Utf8(text.to_owned())
    }
}

/// One row of a format's field table: a field of one of its records, in one layout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldRow {
    /// The record the field belongs to: the file's header, or a record type's name.
    pub record: &'static str,
    /// The field's name, as its source spells it.
    pub name: &'static str,
    /// The field's type: `u32`, `f32`, `vector3`, `string`, …
    pub kind: &'static str,
    /// Its offset from the record's start in the file, where every field before it has a fixed
    /// width; `None` after one that has not.
    pub offset: Option<usize>,
    /// Its width in the file, `None` for a variable one (a string, a counted list).
    pub width: Option<usize>,
    /// Its offset in the class in memory where the source gives one.
    pub member_offset: Option<usize>,
}
