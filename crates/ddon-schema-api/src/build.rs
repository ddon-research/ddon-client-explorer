//! The client build a file belongs to: its platform and its build number, and the ranges of
//! builds a class's version words are cited for.

use crate::Layout;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize, Serializer};
use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

/// A client build's number as the client folder's `dlinfo/versionlist` records it: exactly
/// eight decimal digits, the season, the minor version and the patch (`02030004`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BuildNumber(u32);

impl BuildNumber {
    /// The largest number eight digits hold.
    const MAX: u32 = 99_999_999;

    /// The build number `number`, `None` past eight digits.
    pub const fn new(number: u32) -> Option<Self> {
        if number <= Self::MAX {
            Some(Self(number))
        } else {
            None
        }
    }

    /// The number as an integer (`02030004` is 2,030,004).
    pub const fn get(self) -> u32 {
        self.0
    }
}

/// A build number's text that is not exactly eight ASCII digits.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("build number `{0}` is not exactly eight digits")]
pub struct MalformedBuild(pub String);

impl FromStr for BuildNumber {
    type Err = MalformedBuild;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text.len() == 8 && text.bytes().all(|byte| byte.is_ascii_digit()) {
            text.parse::<u32>()
                .ok()
                .and_then(Self::new)
                .ok_or_else(|| MalformedBuild(text.to_owned()))
        } else {
            Err(MalformedBuild(text.to_owned()))
        }
    }
}

/// The eight digits, leading zeros kept.
impl fmt::Display for BuildNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:08}", self.0)
    }
}

/// A document holds a build number as its eight digits' string.
impl Serialize for BuildNumber {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for BuildNumber {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = Cow::<str>::deserialize(deserializer)?;
        text.parse().map_err(de::Error::custom)
    }
}

impl JsonSchema for BuildNumber {
    fn schema_name() -> Cow<'static, str> {
        "BuildNumber".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "A client build's number: exactly eight digits",
            "type": "string",
            "pattern": "^[0-9]{8}$"
        })
    }
}

/// The client a file was written for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    /// The Windows client.
    Pc,
    /// The PlayStation 4 client.
    Ps4,
}

impl Platform {
    /// The pointer width the platform's files are laid out in.
    pub const fn layout(self) -> Layout {
        match self {
            Self::Pc => Layout::Pc,
            Self::Ps4 => Layout::Ps4,
        }
    }

    /// The platform whose files are laid out in `layout`.
    pub const fn of(layout: Layout) -> Self {
        match layout {
            Layout::Pc => Self::Pc,
            Layout::Ps4 => Self::Ps4,
        }
    }
}

/// A client build: its platform, and its build number where the client records one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct ClientBuild {
    /// The client it was written for.
    pub platform: Platform,
    /// Its build number, `None` where the client records none.
    pub number: Option<BuildNumber>,
}

impl ClientBuild {
    /// The pointer width the build's files are laid out in.
    pub const fn layout(self) -> Layout {
        self.platform.layout()
    }
}

/// `pc 02030004`, or `pc` alone without a number.
impl fmt::Display for ClientBuild {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.layout().name())?;
        match self.number {
            Some(number) => write!(f, " {number}"),
            None => f.write_str(" (no build number)"),
        }
    }
}

/// An inclusive range of build numbers; an absent end is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct BuildRange {
    /// The first build, `None` for an open start.
    pub from: Option<BuildNumber>,
    /// The last build, `None` for an open end.
    pub to: Option<BuildNumber>,
}

impl BuildRange {
    /// Whether `number` lies in the range.
    pub fn contains(self, number: BuildNumber) -> bool {
        self.from.is_none_or(|from| from <= number) && self.to.is_none_or(|to| number <= to)
    }

    /// Whether the two ranges share a build.
    pub fn overlaps(self, other: Self) -> bool {
        let starts_before_other_ends = match (self.from, other.to) {
            (Some(from), Some(to)) => from <= to,
            _ => true,
        };
        let other_starts_before_end = match (other.from, self.to) {
            (Some(from), Some(to)) => from <= to,
            _ => true,
        };
        starts_before_other_ends && other_starts_before_end
    }
}

/// The season 1 PC builds: 01010004 to 01020003.
pub const SEASON1: BuildRange = BuildRange {
    from: Some(BuildNumber(1_010_004)),
    to: Some(BuildNumber(1_020_003)),
};

/// The season 2 PC builds whose files the client folders hold: 02030004 to 02030010.
pub const SEASON2: BuildRange = BuildRange {
    from: Some(BuildNumber(2_030_004)),
    to: Some(BuildNumber(2_030_010)),
};

/// The season 1 and season 2 PC builds: 01010004 to 02030010.
pub const SEASON1_TO_2: BuildRange = BuildRange {
    from: Some(BuildNumber(1_010_004)),
    to: Some(BuildNumber(2_030_010)),
};

/// A version word a class's files hold, the builds whose files hold it in the layout cited,
/// and where that layout is cited.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct VersionInfo {
    /// The version word the files hold.
    pub word: u32,
    /// The builds whose files hold it in the layout cited.
    pub builds: BuildRange,
    /// Where the layout is defined and cited: its module.
    pub source: &'static str,
}
