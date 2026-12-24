//! The classes whose files are standalone XFS, each a [`Resource`] over [`XfsFile`] with its
//! class, extension and the minor version the season 2 build's class writes. rZone holds its
//! graphs inside a container of its own and is [`crate::zone`]'s.

use super::XfsFile;
use crate::core::model;
use crate::core::{
    Family, FieldTable, Parsed, Ps4Route, ReadContext, Resource, VersionStatus, emit_binrw,
    parse_binrw,
};
use crate::{Error, FieldRow, Layout, SEASON1_TO_2, SEASON2, VersionInfo};

/// One newtype per class over [`XfsFile`]: the class, its extension, its season 2 minor and the
/// builds its version is cited for.
macro_rules! classes {
    ($($(#[$doc:meta])* $name:ident => $class:literal, $ext:literal, $minor:literal, $builds:expr;)*) => {$(
        $(#[$doc])*
        #[model]
        #[derive(Debug, Clone, PartialEq)]
        #[serde(transparent)]
        pub struct $name(pub XfsFile);

        impl Resource for $name {
            const CLASS: &'static str = $class;
            const EXTENSION: &'static str = $ext;
            const PS4: Ps4Route = Ps4Route::Direct;
            const VERSIONS: &'static [VersionInfo] = &[VersionInfo {
                word: $minor,
                builds: $builds,
                source: module_path!(),
            }];
            const FAMILY: Family = Family::Xfs;

            fn parse(bytes: &[u8], ctx: &ReadContext) -> Result<Parsed<Self>, Error> {
                parse_binrw::<XfsFile>(bytes, *ctx, $class)
                    .map(|Parsed { value, end }| Parsed { value: Self(value), end })
            }

            fn emit(&self, ctx: &ReadContext) -> Result<Vec<u8>, Error> {
                emit_binrw(&self.0, *ctx)
            }

            fn version_status(&self, ctx: &ReadContext) -> VersionStatus {
                match &self.0 {
                    XfsFile::V15(_) => VersionStatus::of_cited($builds, ctx),
                    XfsFile::Unknown { version, .. } => VersionStatus::Uncited((*version).into()),
                }
            }
        }

        impl FieldTable for $name {
            fn field_table(layout: Layout) -> Vec<FieldRow> {
                XfsFile::field_table(layout)
            }
        }
    )*};
}

classes! {
    /// rAIFSM (`.fsm`).
    AiFsm => "rAIFSM", "fsm", 2, SEASON1_TO_2;
    /// rBowActParamList (`.bap`).
    BowActParamList => "rBowActParamList", "bap", 20, SEASON1_TO_2;
    /// rCameraParamList (`.cpl`).
    CameraParamList => "rCameraParamList", "cpl", 6, SEASON1_TO_2;
    /// rCameraQuakeList (`.cql`).
    CameraQuakeList => "rCameraQuakeList", "cql", 1, SEASON1_TO_2;
    /// rCnsIK (`.ik`).
    CnsIk => "rCnsIK", "ik", 4, SEASON1_TO_2;
    /// rFullbodyIKHuman2 (`.fbik_human2`).
    FullbodyIkHuman2 => "rFullbodyIKHuman2", "fbik_human2", 0, SEASON1_TO_2;
    /// rLoadingParam (`.ldp`).
    LoadingParam => "rLoadingParam", "ldp", 4, SEASON1_TO_2;
    /// rOccluderEx (`.oce`).
    OccluderEx => "rOccluderEx", "oce", 1, SEASON1_TO_2;
    /// rOmKey (`.omk`).
    OmKey => "rOmKey", "omk", 0, SEASON2;
    /// rOutlineParamList (`.olp`).
    OutlineParamList => "rOutlineParamList", "olp", 1, SEASON1_TO_2;
    /// rQuestList (`.qst`). Its load compares the minor with a value it holds at run time,
    /// not a constant: 117 is the minor of the season 2 client's files.
    QuestList => "rQuestList", "qst", 117, SEASON1_TO_2;
    /// rScenario (`.sce`).
    Scenario => "rScenario", "sce", 6, SEASON1_TO_2;
    /// rShlParamList (`.shl`).
    ShlParamList => "rShlParamList", "shl", 31, SEASON1_TO_2;
    /// rSoundAttributeSe (`.aser`).
    SoundAttributeSe => "rSoundAttributeSe", "aser", 3, SEASON1_TO_2;
    /// rSoundMotionSe (`.mser`).
    SoundMotionSe => "rSoundMotionSe", "mser", 9, SEASON1_TO_2;
    /// rSoundSequenceSe (`.ssqr`).
    SoundSequenceSe => "rSoundSequenceSe", "ssqr", 1, SEASON1_TO_2;
    /// rSoundSubMixerSet (`.sms`).
    SoundSubMixerSet => "rSoundSubMixerSet", "sms", 1, SEASON1_TO_2;
    /// rTblMenuComm (`.tmc`).
    TblMenuComm => "rTblMenuComm", "tmc", 3, SEASON1_TO_2;
    /// rTblMenuOption (`.tmo`).
    TblMenuOption => "rTblMenuOption", "tmo", 4, SEASON1_TO_2;
    /// rTexDetailEdit (`.tde`).
    TexDetailEdit => "rTexDetailEdit", "tde", 6, SEASON1_TO_2;
}
