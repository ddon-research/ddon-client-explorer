//! Classification of scheduler units and referenced resources for event dependency resolution.

use crate::catalog;
use crate::deps::ResourceKey;
use crate::dti::{class_of, name_of};
use crate::resolve::Origin;
use serde::Serialize;
use std::fmt;

/// The functional role inferred from a scheduler unit's DTI class (`Unit::class()`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitRole {
    /// Motion camera unit (`uOfsMotionCamera`).
    Camera,
    /// Character, NPC, enemy, or prop actor unit (`uDDOActorModelPl`, `uDDOActorModel`, ...).
    Actor,
    /// Subtitle or telop display unit (`uGUITelop`).
    Telop,
    /// Sound stream or sound effect unit (`uSoundStream`, `uSoundSe`, `sSound`, ...).
    Sound,
    /// Visual effect or camera effect unit (`uEffectExt`, `uCameraEffect`, ...).
    Effect,
    /// Movie playback unit (`uMovie`).
    Movie,
    /// Pad or camera vibration unit (`sVibrationExt`).
    Vibration,
    /// Another recognised DTI unit class.
    Other,
    /// A unit whose DTI id is not in the DTI name table.
    Unrecognized,
}

impl UnitRole {
    /// Classifies a scheduler unit from its DTI class name (`Unit::class()`).
    pub fn of_unit(class: Option<&str>) -> Self {
        let Some(name) = class else {
            return Self::Unrecognized;
        };
        match name {
            "uOfsMotionCamera" => Self::Camera,
            "uDDOActorModelPl" | "uDDOActorModel" | "uDDOActorModelEm" | "uDDOModel"
            | "uBaseModel" | "uScrBaseModel" | "uActorModel" | "uSkyWaterModel" => Self::Actor,
            "uGUITelop" => Self::Telop,
            "uSoundStream" | "uSoundSe" | "sSound" | "sSoundExt" => Self::Sound,
            "uEffectExt" | "uCameraEffect" | "uEffectEmitter" | "uEffect2DExt" | "uEffect"
            | "uEffect2D" => Self::Effect,
            "uMovie" => Self::Movie,
            "sVibrationExt" => Self::Vibration,
            _ => Self::Other,
        }
    }
}

impl fmt::Display for UnitRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Camera => "camera",
            Self::Actor => "actor",
            Self::Telop => "telop",
            Self::Sound => "sound",
            Self::Effect => "effect",
            Self::Movie => "movie",
            Self::Vibration => "vibration",
            Self::Other => "other",
            Self::Unrecognized => "unrecognized",
        })
    }
}

/// The domain category of a resource referenced by an event timeline or its sub-resources.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceCategory {
    /// Camera animation lists (`rCameraList`).
    Camera,
    /// Models, materials, textures, montages, and the shader package (`rModel`, `rMaterial`, ...).
    Model,
    /// Motion lists (`rMotionList`).
    Motion,
    /// Character edit and NPC equipment tables (`rCharacterEdit`, `rNpcEditData`).
    CharacterEdit,
    /// Subtitle and message packages (`rGUIMessage`, `rMsgSet`, ...).
    Telop,
    /// Sound requests, banks, waves, and streams (`rSoundStreamRequest`, `.sngw`, ...).
    Audio,
    /// Effect providers, effect lists, animations, strips, and grass winds (`rEffectList`, ...).
    Effect,
    /// On-disk or archive movies (`rMovieOnDisk`, `.wmv`, `rMovie`).
    Movie,
    /// Pad and camera vibration tables (`rVibration`).
    Vibration,
    /// Run-time render targets (`rRenderTargetTexture`), drawn at run time.
    RunTimeOnly,
    /// Another known DTI resource class.
    Other,
    /// A DTI id with no known class in the DTI tables.
    Unrecognized,
}

impl fmt::Display for ResourceCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Camera => "camera",
            Self::Model => "model",
            Self::Motion => "motion",
            Self::CharacterEdit => "character_edit",
            Self::Telop => "telop",
            Self::Audio => "audio",
            Self::Effect => "effect",
            Self::Movie => "movie",
            Self::Vibration => "vibration",
            Self::RunTimeOnly => "run_time_only",
            Self::Other => "other",
            Self::Unrecognized => "unrecognized",
        })
    }
}

/// Whether a resource lies within scene export scope, is non-exported, or is out of scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceScope {
    /// Exportable scene geometry, materials, textures, motions, or cameras.
    Exportable,
    /// Recognised event resource outside scene geometry/animation export.
    NonExported,
    /// Drawn at run time (`rRenderTargetTexture`), holding no file on disk.
    RunTimeOnly,
    /// Unrecognized DTI class or resource class without a schema reader.
    OutOfScope,
}

impl fmt::Display for ResourceScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Exportable => "exportable",
            Self::NonExported => "non_exported",
            Self::RunTimeOnly => "run_time_only",
            Self::OutOfScope => "out_of_scope",
        })
    }
}

/// Classifies `key` (whose lookup produced `origin`) into its class name, category, and scope.
pub(super) fn classify_resource(
    key: &ResourceKey,
    origin: &Origin,
) -> (Option<String>, ResourceCategory, ResourceScope) {
    if matches!(origin, Origin::RunTimeOnly { .. }) {
        return (
            Some("rRenderTargetTexture".to_owned()),
            ResourceCategory::RunTimeOnly,
            ResourceScope::RunTimeOnly,
        );
    }
    match key {
        ResourceKey::File(path) => classify_loose_file(path),
        ResourceKey::Path { .. } | ResourceKey::Id(_) => {
            let Some(type_id) = key.type_id() else {
                return (
                    None,
                    ResourceCategory::Unrecognized,
                    ResourceScope::OutOfScope,
                );
            };
            classify_dti(type_id)
        }
        ResourceKey::Record { .. } => (None, ResourceCategory::Other, ResourceScope::NonExported),
    }
}

/// Classifies a loose native file key (`ResourceKey::File`) by its extension.
fn classify_loose_file(path: &str) -> (Option<String>, ResourceCategory, ResourceScope) {
    let ext = path
        .rsplit_once('.')
        .map_or("", |(_, ext)| ext)
        .to_ascii_lowercase();
    match ext.as_str() {
        "mfx" => (
            Some("rShader".to_owned()),
            ResourceCategory::Model,
            ResourceScope::Exportable,
        ),
        "sngw" => (
            Some("rSoundSourceOggVorbis".to_owned()),
            ResourceCategory::Audio,
            ResourceScope::NonExported,
        ),
        "wmv" => (
            Some("rMovieOnDisk".to_owned()),
            ResourceCategory::Movie,
            ResourceScope::NonExported,
        ),
        _ => (None, ResourceCategory::Other, ResourceScope::NonExported),
    }
}

/// Classifies a DTI type id using the DTI resource table and class name table.
fn classify_dti(type_id: u32) -> (Option<String>, ResourceCategory, ResourceScope) {
    if let Some(dti) = class_of(type_id) {
        let (category, scope) = classify_class_name(dti.name);
        return (Some(dti.name.to_owned()), category, scope);
    }
    if let Some(name) = name_of(type_id) {
        let (category, scope) = match name {
            "rMovieOnDisk" | "rMovie" => (ResourceCategory::Movie, ResourceScope::NonExported),
            _ => (ResourceCategory::Other, ResourceScope::OutOfScope),
        };
        return (Some(name.to_owned()), category, scope);
    }
    (
        None,
        ResourceCategory::Unrecognized,
        ResourceScope::OutOfScope,
    )
}

/// Maps a known DTI resource class name to its category and export scope.
fn classify_class_name(class: &str) -> (ResourceCategory, ResourceScope) {
    match class {
        "rCameraList" => (ResourceCategory::Camera, ResourceScope::Exportable),
        "rModel" | "rMaterial" | "rTexture" | "rDDOModelMontage" | "rDDOModelMontageEm" => {
            (ResourceCategory::Model, ResourceScope::Exportable)
        }
        "rMotionList" => (ResourceCategory::Motion, ResourceScope::Exportable),
        "rCharacterEdit" | "rNpcEditData" => {
            (ResourceCategory::CharacterEdit, ResourceScope::NonExported)
        }
        "rGUIMessage"
        | "rMsgSet"
        | "rQuestTextData"
        | "rTutorialDialogMessage"
        | "rAreaMasterSpotData" => (ResourceCategory::Telop, ResourceScope::NonExported),
        "rSoundStreamRequest"
        | "rSoundSourceOggVorbis"
        | "rSoundRequest"
        | "rSoundBank"
        | "rSoundSourceMSADPCM" => (ResourceCategory::Audio, ResourceScope::NonExported),
        "rEffectProvider" | "rEffectList" | "rEffect2D" | "rEffectAnim" | "rEffectStrip"
        | "rGrassWind" => (ResourceCategory::Effect, ResourceScope::NonExported),
        "rVibration" => (ResourceCategory::Vibration, ResourceScope::NonExported),
        "rRenderTargetTexture" => (ResourceCategory::RunTimeOnly, ResourceScope::RunTimeOnly),
        other => {
            let scope = if catalog::by_class(other).is_some() {
                ResourceScope::NonExported
            } else {
                ResourceScope::OutOfScope
            };
            (ResourceCategory::Other, scope)
        }
    }
}
