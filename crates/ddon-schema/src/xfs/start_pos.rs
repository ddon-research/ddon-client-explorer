//! rStartPos (`.stp`): a stage's start positions, a standalone XFS graph read as a
//! [`TypedXfs`], each property's values typed by the type its file's database declares.
//!
//! The season 2 client's files declare three types: `rStartPos` (`mQuality`, a u32, and
//! `InfoList`, a class), its `InfoList` an `MtArray` (`mAutoDelete`, a bool, and `mpArray`,
//! class references) and each item of the array an `rStartPos::Info` (`Pos` and `OfsPos`,
//! vector3s, and `Ang` and `OfsAng`, f32s). The model reads by the file's own database, not by
//! these names.

use super::typed::TypedXfs;
use super::{MAJOR_VERSION, XfsFile};
use crate::core::model;
use crate::core::{
    Family, FieldTable, KNOWN_VERSION, Parsed, Ps4Route, ReadContext, Resource, Rest,
    VersionStatus, emit_binrw, parse_binrw,
};
use crate::{Error, FieldRow, Layout, SEASON1_TO_2, VersionInfo};

/// rStartPos (`.stp`), its graph's values typed.
#[model]
#[derive(Debug, Clone, PartialEq)]
pub enum StartPos {
    /// `MtSerializer::MAJOR_VERSION`, the major `deserializeBinary` reads.
    V15(TypedXfs),
    /// Another major version, kept as bytes.
    Unknown { version: u16, bytes: Rest },
}

impl Resource for StartPos {
    const CLASS: &'static str = "rStartPos";
    const EXTENSION: &'static str = "stp";
    const PS4: Ps4Route = Ps4Route::Direct;
    const VERSIONS: &'static [VersionInfo] = &[VersionInfo {
        word: 2,
        builds: SEASON1_TO_2,
        source: module_path!(),
    }];
    const FAMILY: Family = Family::Class;

    fn parse(bytes: &[u8], ctx: &ReadContext) -> Result<Parsed<Self>, Error> {
        let Parsed { value, end } = parse_binrw::<XfsFile>(bytes, *ctx, Self::CLASS)?;
        let value = match value {
            XfsFile::V15(graph) => Self::V15(TypedXfs::of(&graph)?),
            XfsFile::Unknown { version, bytes } => Self::Unknown { version, bytes },
        };
        Ok(Parsed { value, end })
    }

    fn emit(&self, ctx: &ReadContext) -> Result<Vec<u8>, Error> {
        let file = match self {
            Self::V15(graph) => XfsFile::V15(graph.graph()?),
            Self::Unknown { version, .. } if *version == MAJOR_VERSION => {
                return Err(KNOWN_VERSION);
            }
            Self::Unknown { version, bytes } => XfsFile::Unknown {
                version: *version,
                bytes: bytes.clone(),
            },
        };
        emit_binrw(&file, *ctx)
    }

    fn version_status(&self, ctx: &ReadContext) -> VersionStatus {
        match self {
            Self::V15(_) => VersionStatus::of_cited(SEASON1_TO_2, ctx),
            Self::Unknown { version, .. } => VersionStatus::Uncited((*version).into()),
        }
    }
}

impl FieldTable for StartPos {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        XfsFile::field_table(layout)
    }
}
