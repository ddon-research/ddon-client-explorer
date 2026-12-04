//! The [`Resource`] trait: what a class is (its name, extension, PS4 route and versions) and the
//! read and write every class goes through.

use super::binary::ReadContext;
use super::crossing::Crossing;
use crate::{BuildRange, Error, Layout, VersionInfo};
use serde::Serialize;

/// A record read from the start of a file, with the offset after its last byte.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed<T> {
    /// The record.
    pub value: T,
    /// The offset after the record's last byte.
    pub end: usize,
}

impl<T> Parsed<T> {
    /// `value`, read from all of `bytes` (a reader that refuses trailing bytes itself).
    pub const fn whole(value: T, bytes: &[u8]) -> Self {
        Self {
            value,
            end: bytes.len(),
        }
    }
}

/// How a class's PS4 files relate to its PC files.
#[derive(Clone, Copy, Debug)]
pub enum Ps4Route {
    /// The PS4 file is the PC file: the layouts do not differ.
    Same,
    /// The reader and writer take the layout: the PS4 layout is the class's own.
    Direct,
    /// Through the PC image: a PS4 file narrows to its PC image, which must widen back to it
    /// byte for byte, and a write widens the PC image.
    ViaPc(&'static Crossing),
    /// No PS4 file is read or written: the explorer could not give one back identically.
    Refused {
        /// The class, as the refusal names it.
        what: &'static str,
        /// Why no PS4 file is given back identically.
        why: &'static str,
    },
}

impl Ps4Route {
    /// Whether the PS4 layout differs from the PC's, so a file converts between them.
    pub const fn differs(self) -> bool {
        matches!(self, Self::Direct | Self::ViaPc(_))
    }

    /// The route's name in reports.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Same => "same",
            Self::Direct => "direct",
            Self::ViaPc(_) => "via-pc",
            Self::Refused { .. } => "refused",
        }
    }
}

impl PartialEq for Ps4Route {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Same, Self::Same) | (Self::Direct, Self::Direct) => true,
            (Self::ViaPc(a), Self::ViaPc(b)) => std::ptr::eq(*a, *b),
            (
                Self::Refused { what, why },
                Self::Refused {
                    what: other_what,
                    why: other_why,
                },
            ) => (what, why) == (other_what, other_why),
            _ => false,
        }
    }
}

impl Eq for Ps4Route {}

impl Serialize for Ps4Route {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

/// The format family a class belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum Family {
    /// The generic `rTbl2<T>` table.
    Tbl2,
    /// `MtSerializer`'s XFS, standalone.
    Xfs,
    /// rTexture, MT's texture container.
    Texture,
    /// A class with a module of its own.
    Class,
}

impl Family {
    /// The family's name in reports.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Tbl2 => "rTbl2",
            Self::Xfs => "XFS",
            Self::Texture => "texture",
            Self::Class => "class",
        }
    }
}

/// The refusal that keeps a version with a layout out of a resource's raw `Unknown` variant, so
/// a file of that version reads by its own variant or is refused with that variant's reason.
pub const KNOWN_VERSION: Error = Error::Invalid {
    what: "the version",
    why: "a version with a layout reads by its own variant",
};

/// A file's version against the build it is read in: a fact about the file, never a refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionStatus {
    /// A version the context's build writes, a format without a version, or a cited version
    /// read where the build number is not known.
    Expected,
    /// A cited version whose layout is cited for other builds than the context's.
    OtherBuild(BuildRange),
    /// A version with no cited layout: the file is kept as bytes.
    Uncited(u32),
}

impl VersionStatus {
    /// The status of a version cited for `builds`, read in `ctx`.
    pub fn of_cited(builds: BuildRange, ctx: &ReadContext) -> Self {
        match ctx.build.number {
            Some(number) if !builds.contains(number) => Self::OtherBuild(builds),
            _ => Self::Expected,
        }
    }
}

/// A resource class: its files' extension, how its PS4 files relate to its PC files, its cited
/// versions, and the read and write every file of it goes through.
pub trait Resource: Sized {
    /// The class's name (`rMotionList`).
    const CLASS: &'static str;
    /// Its files' extension, without the dot (`getExt()`, or the archives' for a PC-only class).
    const EXTENSION: &'static str;
    /// How its PS4 files relate to its PC files.
    const PS4: Ps4Route;
    /// Each version word with a cited layout, the builds it is cited for and where; empty for a
    /// format without a version.
    const VERSIONS: &'static [VersionInfo];
    /// Its format family.
    const FAMILY: Family = Family::Class;

    /// Reads the resource from the start of `bytes` in `ctx`'s layout (the PC layout for a
    /// class read [`Ps4Route::ViaPc`]).
    fn parse(bytes: &[u8], ctx: &ReadContext) -> Result<Parsed<Self>, Error>;

    /// Writes the resource in `ctx`'s layout (the PC layout for a class written
    /// [`Ps4Route::ViaPc`]).
    fn emit(&self, ctx: &ReadContext) -> Result<Vec<u8>, Error>;

    /// The file's version against the build `ctx` names.
    fn version_status(&self, ctx: &ReadContext) -> VersionStatus {
        let _ = ctx;
        VersionStatus::Expected
    }

    /// The resource, refused where its version has no cited layout and the file is kept as
    /// bytes: a typed view needs the class's own layout.
    fn cited(self, ctx: &ReadContext) -> Result<Self, Error> {
        match self.version_status(ctx) {
            VersionStatus::Uncited(word) => Err(Error::UncitedVersion {
                class: Self::CLASS,
                word,
                build: ctx.build,
            }),
            VersionStatus::Expected | VersionStatus::OtherBuild(_) => Ok(self),
        }
    }

    /// Reads a whole file in `ctx`: through the class's PS4 route, refusing bytes after the
    /// resource's last. A [`Layout`] reads as a context whose build number is not known.
    fn read(bytes: &[u8], ctx: impl Into<ReadContext>) -> Result<Self, Error> {
        let ctx = ctx.into();
        match (Self::PS4, ctx.layout()) {
            (Ps4Route::ViaPc(crossing), Layout::Ps4) => {
                crossing.read(bytes, Layout::Ps4, |pc| whole(pc, &ctx.as_pc()))
            }
            (Ps4Route::Refused { what, why }, Layout::Ps4) => Err(Error::Invalid { what, why }),
            _ => whole(bytes, &ctx),
        }
    }

    /// Writes the whole file in `ctx`, through the class's PS4 route.
    fn write(&self, ctx: impl Into<ReadContext>) -> Result<Vec<u8>, Error> {
        let ctx = ctx.into();
        match (Self::PS4, ctx.layout()) {
            (Ps4Route::ViaPc(crossing), Layout::Ps4) => {
                crossing.write(self.emit(&ctx.as_pc())?, Layout::Ps4)
            }
            (Ps4Route::Refused { what, why }, Layout::Ps4) => Err(Error::Invalid { what, why }),
            _ => self.emit(&ctx),
        }
    }
}

/// A `u16` version as the `u32` a [`VersionInfo`] holds (`u32::from` is not `const`).
pub const fn version16(version: u16) -> u32 {
    version as u32
}

/// `R` read from all of `bytes` in `ctx`, or the bytes after it refused.
fn whole<R: Resource>(bytes: &[u8], ctx: &ReadContext) -> Result<R, Error> {
    let Parsed { value, end } = R::parse(bytes, ctx)?;
    match bytes.len().checked_sub(end) {
        Some(0) => Ok(value),
        Some(count) => Err(Error::Trailing { at: end, count }),
        None => Err(Error::Invalid {
            what: R::CLASS,
            why: "its read ended past the file's end",
        }),
    }
}
