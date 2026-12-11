//! Export and import actions registered in the command palette and `Export` menu.

use super::{Selection, StageShown};
use crate::objects::Kind;

/// An export action run from the command palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportAction {
    /// Extract the selected record's raw bytes.
    Raw,
    /// Export the selected record as an enriched JSON document (or GUI document for `rGUI`).
    Json,
    /// Export the selected record as an enriched YAML document (or GUI document for `rGUI`).
    Yaml,
    /// Export the selected texture's active mip level as PNG.
    TexturePng,
    /// Export the selected texture as a DDS container.
    TextureDds,
    /// Export the selected GUI or browser font as BMFont + PNG pages.
    FontBmfont,
    /// Export the selected GUI screen's active frame as PNG.
    ScreenPng,
    /// Export the selected `rGUI` screen as JSON document alongside cut sprite PNGs.
    GuiDocSprites,
    /// Export the active 3D model, collision, stage, NPC, or enemy as glTF + sidecar.
    ModelGltf,
    /// Export the active 3D model or collision as GLB + sidecar.
    ModelGlb,
    /// Export the selected `rMotionList` as glTF + `.ddon-motion.json` sidecar.
    MotionGltf,
    /// Export the selected `rMotionList` as GLB + `.ddon-motion.json` sidecar.
    MotionGlb,
    /// Export the selected `rCameraList` as glTF + `.ddon-camera.json` sidecar.
    CameraGltf,
    /// Export the selected `rCameraList` as GLB + `.ddon-camera.json` sidecar.
    CameraGlb,
    /// Export the selected `rNavigationMesh` as glTF + `.ddon-navmesh.json` sidecar.
    NavmeshGltf,
    /// Export the selected `rNavigationMesh` as GLB + `.ddon-navmesh.json` sidecar.
    NavmeshGlb,
    /// Export the chosen `Objects -> Maps` floor stitched as a PNG.
    StitchedMapPng,
    /// Export the chosen `Event` bundle (timeline JSON, glTF, subtitles, audio cues/WAV).
    EventBundle,
    /// Render the active 3D viewport shot offscreen to a PNG screenshot.
    Screenshot3d,
    /// Export the active sound clip as 16-bit WAV.
    SoundWav,
    /// Export the active sound clip as 16-bit FLAC.
    SoundFlac,
    /// Export the selected shader package or effect file as HLSL.
    ShaderHlsl,
    /// Export the selected shader package's programs as WGSL.
    ShaderWgsl,
    /// Extract the selected shader package's compiled programs and `programs.json`.
    ShaderPrograms,
    /// Export the open client's full name tables as `names.tsv`.
    NamesTsv,
    /// Export the loaded game-object catalogue as `catalogue.tsv`.
    CatalogueTsv,
}

impl ExportAction {
    /// Every export action, in palette order.
    pub const ALL: [Self; 26] = [
        Self::Raw,
        Self::Json,
        Self::Yaml,
        Self::TexturePng,
        Self::TextureDds,
        Self::FontBmfont,
        Self::ScreenPng,
        Self::GuiDocSprites,
        Self::ModelGltf,
        Self::ModelGlb,
        Self::MotionGltf,
        Self::MotionGlb,
        Self::CameraGltf,
        Self::CameraGlb,
        Self::NavmeshGltf,
        Self::NavmeshGlb,
        Self::StitchedMapPng,
        Self::EventBundle,
        Self::Screenshot3d,
        Self::SoundWav,
        Self::SoundFlac,
        Self::ShaderHlsl,
        Self::ShaderWgsl,
        Self::ShaderPrograms,
        Self::NamesTsv,
        Self::CatalogueTsv,
    ];

    /// Display name in the command palette.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Raw => "Extract Raw...",
            Self::Json => "Export JSON...",
            Self::Yaml => "Export YAML...",
            Self::TexturePng => "Export PNG...",
            Self::TextureDds => "Export DDS...",
            Self::FontBmfont => "Export BMFont + PNG Pages...",
            Self::ScreenPng => "Export Screen PNG...",
            Self::GuiDocSprites => "Export GUI Document + Sprites...",
            Self::ModelGltf => "Export glTF + Sidecar...",
            Self::ModelGlb => "Export GLB + Sidecar...",
            Self::MotionGltf => "Export Motion glTF + Sidecar...",
            Self::MotionGlb => "Export Motion GLB + Sidecar...",
            Self::CameraGltf => "Export Camera glTF + Sidecar...",
            Self::CameraGlb => "Export Camera GLB + Sidecar...",
            Self::NavmeshGltf => "Export Navmesh glTF + Sidecar...",
            Self::NavmeshGlb => "Export Navmesh GLB + Sidecar...",
            Self::StitchedMapPng => "Export Stitched Map PNG...",
            Self::EventBundle => "Export Event Bundle...",
            Self::Screenshot3d => "Save 3D Screenshot PNG...",
            Self::SoundWav => "Export WAV...",
            Self::SoundFlac => "Export FLAC...",
            Self::ShaderHlsl => "Export HLSL...",
            Self::ShaderWgsl => "Export WGSL...",
            Self::ShaderPrograms => "Extract Shader Programs...",
            Self::NamesTsv => "Export Names TSV...",
            Self::CatalogueTsv => "Export Catalogue TSV...",
        }
    }

    /// Why this export does not apply to `selection`; `None` when applicable.
    pub fn refusal(self, selection: &Selection<'_>) -> Option<String> {
        match self {
            Self::Raw | Self::Json | Self::Yaml => selection
                .file
                .is_none()
                .then(|| "no file is selected".to_owned()),
            Self::TexturePng | Self::TextureDds => {
                require_class(selection, &["rTexture"], "rTexture")
            }
            Self::FontBmfont => require_class(
                selection,
                &["rGUIFont", "rBrowserFont"],
                "rGUIFont or rBrowserFont",
            ),
            Self::ScreenPng | Self::GuiDocSprites => require_class(selection, &["rGUI"], "rGUI"),
            Self::ModelGltf | Self::ModelGlb => model_refusal(selection),
            Self::MotionGltf | Self::MotionGlb => {
                require_class(selection, &["rMotionList"], "rMotionList")
            }
            Self::CameraGltf | Self::CameraGlb => {
                require_class(selection, &["rCameraList"], "rCameraList")
            }
            Self::NavmeshGltf | Self::NavmeshGlb => {
                require_class(selection, &["rNavigationMesh"], "rNavigationMesh")
            }
            Self::StitchedMapPng => object_refusal(selection, Kind::Map, "map"),
            Self::EventBundle => object_refusal(selection, Kind::Event, "event"),
            Self::Screenshot3d => {
                if selection.stage == StageShown::Shown {
                    None
                } else {
                    require_class(
                        selection,
                        &crate::model3d::CLASSES,
                        "an active 3D model, collision, or stage",
                    )
                }
            }
            Self::SoundWav | Self::SoundFlac => match &selection.file {
                None => Some("no file is selected".to_owned()),
                Some(file) if crate::sound::plays(file.class) => None,
                Some(file) => Some(format!(
                    "sound export applies to sound resources, not {}",
                    file.class
                )),
            },
            Self::ShaderHlsl => require_class(
                selection,
                &["rShaderPackage", "rShader2"],
                "rShaderPackage or rShader2",
            ),
            Self::ShaderWgsl | Self::ShaderPrograms => {
                require_class(selection, &["rShaderPackage"], "rShaderPackage")
            }
            Self::NamesTsv | Self::CatalogueTsv => selection
                .client
                .is_none()
                .then(|| "no client is open".to_owned()),
        }
    }
}

fn model_refusal(selection: &Selection<'_>) -> Option<String> {
    if matches!(selection.object, Some((Kind::Equipment | Kind::Item, _)))
        && selection.file.is_none()
    {
        return Some("equipment 3D preview has no standalone glTF export".to_owned());
    }
    if selection.stage == StageShown::Shown
        || matches!(
            selection.object,
            Some((Kind::Stage | Kind::Npc | Kind::Enemy, _))
        )
    {
        None
    } else {
        require_class(
            selection,
            &["rModel", "rCollision", "rObjCollision"],
            "rModel, rCollision, or a Stage/NPC/Enemy",
        )
    }
}

fn object_refusal(selection: &Selection<'_>, expected: Kind, noun: &str) -> Option<String> {
    match selection.object {
        Some((kind, _)) if kind == expected => None,
        Some((other, _)) => Some(format!(
            "{noun} export requires a {} in Objects, not {}",
            expected.title(),
            other.title()
        )),
        None => Some(format!("no {noun} is chosen in the Objects pane")),
    }
}

/// An import action staging external media or documents into the edit buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportAction {
    /// Import a JSON or YAML document into the edit buffer.
    Document,
    /// Import a PNG or DDS image into the selected `rTexture`.
    Texture,
    /// Import a BMFont descriptor + sidecar + PNG pages into `rGUIFont` or `rBrowserFont`.
    FontBmfont,
    /// Import an edited `.gui.json` or `.gui.yaml` document into the selected `rGUI`.
    GuiDocument,
    /// Import a glTF/GLB + sidecar into the selected `rModel`.
    ModelGltf,
    /// Import a glTF/GLB document into the selected `rCollision` or `rObjCollision`.
    CollisionGltf,
    /// Import a glTF/GLB + `.ddon-motion.json` sidecar into the selected `rMotionList`.
    MotionGltf,
    /// Import a glTF/GLB + `.ddon-camera.json` sidecar into the selected `rCameraList`.
    CameraGltf,
    /// Import a glTF/GLB + `.ddon-navmesh.json` sidecar into the selected `rNavigationMesh`.
    NavmeshGltf,
    /// Import an exported stage glTF/GLB + `stNNNN.ddon-stage.json` sidecar into staged edits.
    StageGltf,
    /// Import a WAV, FLAC, or OGG file into the selected wave or stream.
    Sound,
    /// Replace one compiled shader program slot in the selected `rShaderPackage`.
    ShaderReplace,
    /// Pack a folder with `programs.json` and compiled programs into `rShaderPackage`.
    ShaderPack,
}

impl ImportAction {
    /// Every import action, in palette order.
    pub const ALL: [Self; 13] = [
        Self::Document,
        Self::Texture,
        Self::FontBmfont,
        Self::GuiDocument,
        Self::ModelGltf,
        Self::CollisionGltf,
        Self::MotionGltf,
        Self::CameraGltf,
        Self::NavmeshGltf,
        Self::StageGltf,
        Self::Sound,
        Self::ShaderReplace,
        Self::ShaderPack,
    ];

    /// Display name in the command palette.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Document => "Import JSON / YAML into Edit Buffer...",
            Self::Texture => "Import PNG / DDS...",
            Self::FontBmfont => "Import BMFont...",
            Self::GuiDocument => "Import GUI Document...",
            Self::ModelGltf => "Import glTF + Sidecar...",
            Self::CollisionGltf => "Import Collision glTF / GLB...",
            Self::MotionGltf => "Import Motion glTF / GLB...",
            Self::CameraGltf => "Import Camera glTF / GLB...",
            Self::NavmeshGltf => "Import Navmesh glTF / GLB...",
            Self::StageGltf => "Import Stage glTF / GLB...",
            Self::Sound => "Import WAV / FLAC / OGG...",
            Self::ShaderReplace => "Replace Shader Program...",
            Self::ShaderPack => "Pack Shader Folder...",
        }
    }

    /// Why this import does not apply to `selection`; `None` when applicable.
    pub fn refusal(self, selection: &Selection<'_>) -> Option<String> {
        match self {
            Self::Document => selection
                .file
                .is_none()
                .then(|| "no file is selected".to_owned()),
            Self::Texture => require_class(selection, &["rTexture"], "rTexture"),
            Self::FontBmfont => require_class(
                selection,
                &["rGUIFont", "rBrowserFont"],
                "rGUIFont or rBrowserFont",
            ),
            Self::GuiDocument => require_class(selection, &["rGUI"], "rGUI"),
            Self::ModelGltf => require_class(selection, &["rModel"], "rModel"),
            Self::CollisionGltf => require_class(
                selection,
                &["rCollision", "rObjCollision"],
                "rCollision or rObjCollision",
            ),
            Self::MotionGltf => require_class(selection, &["rMotionList"], "rMotionList"),
            Self::CameraGltf => require_class(selection, &["rCameraList"], "rCameraList"),
            Self::NavmeshGltf => require_class(selection, &["rNavigationMesh"], "rNavigationMesh"),
            Self::StageGltf => selection
                .client
                .is_none()
                .then(|| "no client is open".to_owned()),
            Self::Sound => require_class(
                selection,
                &["rSoundSourceMSADPCM", "rSoundSourceOggVorbis"],
                "rSoundSourceMSADPCM or rSoundSourceOggVorbis",
            ),
            Self::ShaderReplace | Self::ShaderPack => {
                require_class(selection, &["rShaderPackage"], "rShaderPackage")
            }
        }
    }
}

fn require_class(selection: &Selection<'_>, allowed: &[&str], expected: &str) -> Option<String> {
    match &selection.file {
        None => Some("no file is selected".to_owned()),
        Some(file) if allowed.contains(&file.class) => None,
        Some(file) => Some(format!("requires {expected}, not {}", file.class)),
    }
}
