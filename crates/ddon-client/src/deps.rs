//! The resources a file names that the game loads with it, each a [`Reference`]: the edge from
//! the file to it and its [`ResourceKey`].
//!
//! - A model (`rModel`) loads the material file (`rMaterial`) at its own path, which names its
//!   materials, and the effect file, whose input layouts its primitives' handles index; the
//!   colour montage (`rDDOModelMontage`) at its own path applies where there is one.
//! - A material file names its textures in its `TEXTURE_INFO` table, each by its class and
//!   path (`rMaterial.h`); a lookup table is data of the file itself, not a reference.
//!
//! - A stage's files, its stage info, schedulers and layouts, name what the `stage` module
//!   reads; a layout's object unit is a record of the object parameter table, whose resources
//!   [`record_references`] reads.
//!
//! - A screen (`rGUI`) names its textures, fonts, messages, included screens and general
//!   resources, and a font (`rGUIFont`) its texture pages: the `gui` module reads them.
//!
//! - Text and message tables (`rQuestTextData`, `rMsgSet`, `rTutorialDialogMessage`,
//!   `rAreaMasterSpotData`) name their linked message files (`rGUIMessage`): the `text` module
//!   reads them.
//!
//! - Audio files (`rSoundRequest`, `rSoundBank`, `rSoundStreamRequest`) name their banks, waves
//!   and streams: the `audio` module reads them.
//!
//! - Effect files (`rEffectProvider`, `rEffectList`) name their effect lists, 2D effects and
//!   effect resources: the `effect` module reads them.
//!
//! Every other class names nothing here.

mod audio;
mod effect;
mod gui;
mod stage;
pub(crate) mod text;

pub use gui::{
    LANGUAGE_SHORT_NAMES, PLATFORM_NAMES, language_path, loaded_variant, platform_name,
    platform_path,
};
pub(crate) use stage::scheduler_resource_key;
pub use stage::{MODE_DEFAULT, OM_PARAM, record_references, scheduler_unit_draw_modes};

use crate::core::Resource;
use crate::core::model;
use crate::dti::{ResPathId, class_of, extension_of, type_id_of_class};
use crate::effect_list::EffectList;
use crate::effect_provider::EffectProvider;
use crate::framed::TutorialDialogMessage;
use crate::gui::Gui;
use crate::gui_font::GuiFont;
use crate::material::{Material, Materials, TextureData};
use crate::model::ModelFile;
use crate::montage::ModelMontage;
use crate::msg_set::MsgSet;
use crate::om_param::Table;
use crate::quest_text::QuestText;
use crate::scheduler::Scheduler;
use crate::shader::Effect;
use crate::sound_bank::SoundBank;
use crate::sound_request::SoundRequest;
use crate::stage_info::StageInfo;
use crate::stage_layout::StageLayout;
use crate::stream_request::SoundStreamRequest;
use crate::tbl2::AreaMasterSpotData;
use crate::{Error, Layout};
use std::collections::BTreeMap;
use std::fmt;

/// The effect file's path under a client's native folder: the input layouts and the shaders.
pub const EFFECT_FILE: &str = "usershader/DDOShaderPackage.mfx";

/// A resource another names: by its class and path in the archives, by the `u64` id a
/// `cResPath` holds, or as a file of the client's native folder outside the archives.
#[model]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKey {
    /// A resource of the archives by its class's DTI id and its path, without the extension,
    /// its folders separated by backslashes.
    Path {
        /// The class's DTI id.
        type_id: u32,
        /// The path.
        path: String,
    },
    /// A resource by its `cResPath` id ([`ResPathId`]).
    Id(ResPathId),
    /// A file of the client's native folder, by its path in it with `/` between folders.
    File(String),
    /// A record of a table resource by its id: an object unit's record of the object
    /// parameter table, or a layout's record.
    Record {
        /// The table.
        table: Box<ResourceKey>,
        /// The record's id.
        id: i64,
    },
}

impl ResourceKey {
    /// The key of the resource of class `class` at `path`; `None` for a class the DTI table
    /// does not name.
    pub fn of_class(class: &str, path: &str) -> Option<Self> {
        Some(Self::Path {
            type_id: type_id_of_class(class)?,
            path: path.to_owned(),
        })
    }

    /// The class's DTI id, where the key names one.
    pub fn type_id(&self) -> Option<u32> {
        match self {
            Self::Path { type_id, .. } => Some(*type_id),
            Self::Id(id) => Some(id.type_id()),
            Self::File(_) | Self::Record { .. } => None,
        }
    }
}

impl fmt::Display for ResourceKey {
    /// A path with its class's extension, an id with its class's name, or a file's path.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Path { type_id, path } => write!(f, "{path}.{}", extension_of(*type_id)),
            Self::Id(id) => {
                let class = class_of(id.type_id()).map_or_else(
                    || format!("{:08x}", id.type_id()),
                    |class| class.name.to_owned(),
                );
                write!(f, "{class} 0x{:016x}", id.0)
            }
            Self::File(path) => f.write_str(path),
            Self::Record { table, id } => write!(f, "{table} #{id}"),
        }
    }
}

/// How a file names a resource it loads.
#[model]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    /// A model's material file, at the model's path.
    Material,
    /// A model's effect file, whose input layouts its primitives' handles index.
    Effect,
    /// A model's colour montage, at the model's path.
    Montage,
    /// A material file's texture: the effect-file objects its materials' states set it as
    /// (`tAlbedoMap`…, joined by `+`), or `table <n>` (1-based) where no state sets it.
    Texture {
        /// The objects, or the texture's place in the table.
        slot: String,
    },
    /// A stage info's scheduler: `model`, `filter`, `light`, `effect` or `lantern`.
    Scheduler {
        /// Which of the stage's schedulers.
        role: String,
    },
    /// A stage info's collision mesh: `mprScrSbc[index]` (`scr`) or `mprEffSbc[index]`
    /// (`eff`).
    Collision {
        /// `scr` or `eff`.
        role: String,
        /// The mesh's index.
        index: u8,
    },
    /// A stage info's navigation mesh.
    NaviMesh,
    /// A stage info's way points.
    WayPoint,
    /// A stage info's occluders.
    Occluder,
    /// A stage info's start positions.
    StartPos,
    /// A stage info's camera parameters: `fld` or `evt`.
    Camera {
        /// `fld` or `evt`.
        role: String,
    },
    /// A stage info's zone: its role, and its index for a member that is an array.
    Zone {
        /// `list`, `indoor scr`, `indoor efc`, `unit ctrl`, `status` or `sound`.
        role: String,
        /// The index in the member's array.
        index: Option<u8>,
    },
    /// A stage info's weather file: `stage info`, `param info`, `param effect` or `wep`.
    Weather {
        /// Which weather file.
        role: String,
    },
    /// A stage info's effect provider.
    EffectProvider,
    /// A stage info's location list.
    Location,
    /// A stage info's sound area information.
    SoundArea,
    /// A scheduler unit's resource-typed value track.
    SchedulerUnit {
        /// The unit's track's name.
        name: String,
        /// The value track's name (`mpModel`…).
        prop: String,
    },
    /// A layout file of the stage's layout archives.
    LayoutFile {
        /// The archive, relative to the client's `rom` folder.
        archive: String,
    },
    /// An object unit a layout places, by its unit id: its object parameter record.
    LayoutUnit {
        /// The unit id (`mUnitID`, the record's `mOmID`).
        id: i32,
    },
    /// A layout's non-player character record, by its `mID`.
    Npc {
        /// The record's `mID`.
        id: i32,
    },
    /// A layout's enemy record, by its `mID`.
    Enemy {
        /// The record's `mID`.
        id: i32,
    },
    /// A layout record's quest flag, by the record's `mID`: the condition it is placed under.
    Condition {
        /// The record's `mID`.
        id: i32,
    },
    /// An object parameter record's model (`mrModel`).
    OmModel,
    /// An object parameter record's object collision (`mrObjCollision`).
    OmCollision,
    /// An object parameter record's other resource, by its member.
    OmResource {
        /// The member (`mrMotionList`…).
        member: String,
    },
    /// A character's model in one of its slots: `body`, `hair`, `beard`, or an equipment
    /// slot's name (`mArmorBody`…).
    EquipModel {
        /// The slot.
        slot: String,
    },
    /// A character's edit palette or table, by what it gives: `hair`, `beard`, `items`,
    /// `weapon resources`, `ledger`, `edit`.
    Palette {
        /// What the file gives.
        kind: String,
    },
    /// The weapon offsets a weapon slot attaches by: `primary` or `secondary`.
    WeaponOffset {
        /// The table.
        table: String,
    },
    /// A part list of the parts display: `body` (`rPlPartsInfo`) or `equipment`
    /// (`rEquipPartsInfo`).
    PartsList {
        /// Which list.
        kind: String,
    },
    /// A face joint preset of a character's face edit: `normal`, `eye`, `nose` or `mouth`.
    FacePreset {
        /// Which preset.
        part: String,
    },
    /// A body preset of a character's body edit: `edit` (`rCharacterEdit`, the body type's
    /// constant values) or `muscle` (`rCharacterEditMuscle`).
    BodyPreset {
        /// Which preset.
        part: String,
    },
    /// The archive list that names an enemy's resources by its tag.
    ArchiveList,
    /// A resource an archive list's node names: the resource type whose name's jamcrc is the
    /// node's `mSearchId` (`RES_ID_MODEL`…), or the `mSearchId` where no name is known.
    ListNode {
        /// The resource type's name.
        name: String,
    },
    /// A screen's texture (`nGUI::TEXTURE`), by its id.
    GuiTexture {
        /// The record's `id`.
        id: u32,
    },
    /// A screen's font (`nGUI::FONT`), by its id.
    GuiFont {
        /// The record's `id`.
        id: u32,
    },
    /// A font's texture page, by its number.
    FontPage {
        /// The page's number, from 0.
        index: u32,
    },
    /// A screen's message file (`nGUI::MESSAGE`), by its id.
    GuiMessage {
        /// The record's `id`.
        id: u32,
    },
    /// A screen a screen includes (`nGUI::GUIRESOURCE`), by its id.
    GuiResource {
        /// The record's `id`.
        id: u32,
    },
    /// A screen's resource of any class (`nGUI::GENERALRESOURCE`), by its id and its class's
    /// DTI id.
    GuiGeneral {
        /// The record's `id`.
        id: u32,
        /// The record's `dtiId`.
        dti: u32,
    },
    /// A text or message table's linked message file (`rGUIMessage`).
    MessageFile,
    /// A tutorial dialog's shared title message file (`tutorial_guide.gmd`).
    TutorialGuide,
    /// A sound request's bank (`rSoundBank`).
    SoundBank,
    /// A sound bank's wave source (`rSoundSourceMSADPCM`…).
    SoundWave,
    /// A stream request's stream source (`rSoundSourceOggVorbis`…).
    SoundStream,
    /// An effect provider's effect list (`rEffectList`).
    EffectList,
    /// An effect provider's 2D effect (`rEffect2D`).
    Effect2D,
    /// A resource named by an effect list record (`texture`, `anim`, `model`, `effect`, `strip`,
    /// `vibration`, `sound`, `wind`).
    EffectResource {
        /// The resource's role in the effect list.
        role: String,
    },
}

impl Edge {
    /// Whether the edge is a screen's or a font's, whose resource the game takes from what is
    /// already loaded where it can: which copy that is depends on what is loaded, so every
    /// holder is compared.
    pub fn is_gui(&self) -> bool {
        matches!(
            self,
            Self::GuiTexture { .. }
                | Self::GuiFont { .. }
                | Self::FontPage { .. }
                | Self::GuiMessage { .. }
                | Self::GuiResource { .. }
                | Self::GuiGeneral { .. }
        )
    }
}

impl fmt::Display for Edge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Material => f.write_str("material"),
            Self::Effect => f.write_str("effect"),
            Self::Montage => f.write_str("montage"),
            Self::Texture { slot } => write!(f, "texture {slot}"),
            Self::Scheduler { role } => write!(f, "scheduler {role}"),
            Self::Collision { role, index } => write!(f, "collision {role} {index}"),
            Self::NaviMesh => f.write_str("navigation mesh"),
            Self::WayPoint => f.write_str("way points"),
            Self::Occluder => f.write_str("occluder"),
            Self::StartPos => f.write_str("start positions"),
            Self::Camera { role } => write!(f, "camera {role}"),
            Self::Zone { role, index: None } => write!(f, "zone {role}"),
            Self::Zone {
                role,
                index: Some(index),
            } => write!(f, "zone {role} {index}"),
            Self::Weather { role } => write!(f, "weather {role}"),
            Self::EffectProvider => f.write_str("effect provider"),
            Self::Location => f.write_str("location"),
            Self::SoundArea => f.write_str("sound area"),
            Self::SchedulerUnit { name, prop } => write!(f, "unit {name} {prop}"),
            Self::LayoutFile { archive } => write!(f, "layout {archive}"),
            Self::LayoutUnit { id } => write!(f, "object {id}"),
            Self::Npc { id } => write!(f, "npc {id}"),
            Self::Enemy { id } => write!(f, "enemy {id}"),
            Self::Condition { id } => write!(f, "condition {id}"),
            Self::OmModel => f.write_str("model"),
            Self::OmCollision => f.write_str("collision"),
            Self::OmResource { member } => f.write_str(member),
            Self::EquipModel { slot } => write!(f, "model {slot}"),
            Self::Palette { kind } => f.write_str(kind),
            Self::WeaponOffset { table } => write!(f, "weapon offset {table}"),
            Self::PartsList { kind } => write!(f, "parts list {kind}"),
            Self::FacePreset { part } => write!(f, "face preset {part}"),
            Self::BodyPreset { part } => write!(f, "body preset {part}"),
            Self::ArchiveList => f.write_str("archive list"),
            Self::ListNode { name } => f.write_str(name),
            Self::GuiTexture { id } => write!(f, "gui texture {id}"),
            Self::GuiFont { id } => write!(f, "gui font {id}"),
            Self::FontPage { index } => write!(f, "page {index}"),
            Self::GuiMessage { id } => write!(f, "gui message {id}"),
            Self::GuiResource { id } => write!(f, "gui screen {id}"),
            Self::GuiGeneral { id, dti } => write!(f, "gui resource {id} {dti:08x}"),
            Self::MessageFile => f.write_str("message file"),
            Self::TutorialGuide => f.write_str("tutorial guide"),
            Self::SoundBank => f.write_str("sound bank"),
            Self::SoundWave => f.write_str("sound wave"),
            Self::SoundStream => f.write_str("sound stream"),
            Self::EffectList => f.write_str("effect list"),
            Self::Effect2D => f.write_str("effect 2d"),
            Self::EffectResource { role } => write!(f, "effect {role}"),
        }
    }
}

/// Whether a file needs the resource it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Need {
    /// The file needs it: where no route finds it, it is missing.
    Required,
    /// It applies where there is one: where no route finds it, there is nothing to apply.
    WherePresent,
    /// It is placed and not followed here, for the reason given: its node is found where it
    /// is and marked not applied, and what it names is not walked.
    NotApplied(&'static str),
}

/// A resource a file names: the edge from the file, the resource's key and whether the file
/// needs it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Reference {
    /// How the file names it.
    pub edge: Edge,
    /// The resource.
    pub key: ResourceKey,
    /// Whether the file needs it.
    pub need: Need,
}

/// A file whose references are read: its class's DTI id, its path (without the extension) and
/// its bytes.
#[derive(Clone, Copy, Debug)]
pub struct Named<'a> {
    /// The class's DTI id.
    pub type_id: u32,
    /// The path, as the archives name it.
    pub path: &'a str,
    /// The file's bytes.
    pub bytes: &'a [u8],
}

/// What a reading of references needs beside the file: the layout it is in, and the effect
/// file that names a material state's object.
#[derive(Clone, Copy, Debug)]
pub struct Reading<'a> {
    /// The layout the file is in.
    pub layout: Layout,
    /// The effect file; without it a texture's slot is its place in the table.
    pub effect: Option<&'a Effect>,
    /// The object parameter table a layout's object units are records of; without it, an
    /// object unit's record does not read.
    pub objects: Option<&'a Table>,
}

/// Why a file's references could not be read.
#[derive(Debug, thiserror::Error)]
pub enum ReferenceError {
    /// The file did not read.
    #[error(transparent)]
    Read(#[from] Error),
    /// The file is of a version with no layout here.
    #[error("{class} version {version} has no layout here")]
    Version {
        /// The class.
        class: &'static str,
        /// The version.
        version: u32,
    },
    /// The file names a class the DTI table does not hold.
    #[error("the class {class} has no DTI id")]
    UnknownClass {
        /// The class's name.
        class: String,
    },
    /// A record was read without the table that holds it.
    #[error("no {table} table to read the record in")]
    NoTable {
        /// The table's class.
        table: &'static str,
    },
    /// A record names a string the file's string pool does not hold.
    #[error("{record}'s path at {offset:#x} is past the string pool")]
    NoString {
        /// The record.
        record: &'static str,
        /// The string's offset in the pool.
        offset: u32,
    },
}

/// The key of class `class` at `path`, refused where the class has no DTI id.
pub(super) fn class_key(class: &str, path: String) -> Result<ResourceKey, ReferenceError> {
    Ok(ResourceKey::Path {
        type_id: type_id_of_class(class).ok_or_else(|| ReferenceError::UnknownClass {
            class: class.to_owned(),
        })?,
        path,
    })
}

/// Pushes a required reference for `text` when its UTF-8 path is non-empty.
pub(super) fn push_text_ref(
    references: &mut Vec<Reference>,
    edge: Edge,
    class: &str,
    text: &crate::Text,
) -> Result<(), ReferenceError> {
    let path = String::from_utf8_lossy(text.as_bytes()).into_owned();
    if path.is_empty() {
        return Ok(());
    }
    references.push(Reference {
        edge,
        key: class_key(class, path)?,
        need: Need::Required,
    });
    Ok(())
}

/// Whether a file of class `type_id` names resources [`references`] reads.
pub fn names_references(type_id: u32) -> bool {
    [
        ModelFile::CLASS,
        Material::CLASS,
        StageInfo::CLASS,
        Scheduler::CLASS,
        StageLayout::CLASS,
        Gui::CLASS,
        GuiFont::CLASS,
        QuestText::CLASS,
        MsgSet::CLASS,
        TutorialDialogMessage::CLASS,
        AreaMasterSpotData::CLASS,
        SoundRequest::CLASS,
        SoundBank::CLASS,
        SoundStreamRequest::CLASS,
        EffectProvider::CLASS,
        EffectList::CLASS,
    ]
    .into_iter()
    .any(|class| type_id_of_class(class) == Some(type_id))
}

/// The resources `file` names, sorted by edge and key; none for a class that names none.
pub fn references(
    file: &Named<'_>,
    reading: &Reading<'_>,
) -> Result<Vec<Reference>, ReferenceError> {
    let class = class_of(file.type_id).map(|class| class.name);
    let mut references = match class {
        Some(ModelFile::CLASS) => model(file, reading)?,
        Some(Material::CLASS) => material(file, reading)?,
        Some(StageInfo::CLASS) => stage::stage_info(file.bytes, reading.layout)?,
        Some(Scheduler::CLASS) => stage::scheduler(file.bytes, reading.layout)?,
        Some(StageLayout::CLASS) => stage::layout(file, reading.layout)?,
        Some(Gui::CLASS) => gui::screen(file.bytes, reading.layout)?,
        Some(GuiFont::CLASS) => gui::font(file.bytes, reading.layout)?,
        Some(QuestText::CLASS) => text::quest_text(file, reading.layout)?,
        Some(MsgSet::CLASS) => text::msg_set(file, reading.layout)?,
        Some(TutorialDialogMessage::CLASS) => text::tutorial_dialog(file, reading.layout)?,
        Some(AreaMasterSpotData::CLASS) => text::area_master_spot(file, reading.layout)?,
        Some(SoundRequest::CLASS) => audio::sound_request(file.bytes, reading.layout)?,
        Some(SoundBank::CLASS) => audio::sound_bank(file.bytes, reading.layout)?,
        Some(SoundStreamRequest::CLASS) => audio::stream_request(file.bytes, reading.layout)?,
        Some(EffectProvider::CLASS) => effect::effect_provider(file.bytes, reading.layout)?,
        Some(EffectList::CLASS) => effect::effect_list(file.bytes, reading.layout)?,
        _ => Vec::new(),
    };
    references.sort();
    references.dedup();
    Ok(references)
}

/// A model's material and montage at its path, and the effect file.
fn model(file: &Named<'_>, reading: &Reading<'_>) -> Result<Vec<Reference>, ReferenceError> {
    if let ModelFile::Unknown { version, .. } = ModelFile::read(file.bytes, reading.layout)? {
        return Err(ReferenceError::Version {
            class: ModelFile::CLASS,
            version: version.into(),
        });
    }
    let at_path = |class: &str, edge: Edge, need: Need| {
        ResourceKey::of_class(class, file.path).map(|key| Reference { edge, key, need })
    };
    Ok([
        at_path(Material::CLASS, Edge::Material, Need::Required),
        at_path(ModelMontage::CLASS, Edge::Montage, Need::WherePresent),
        Some(Reference {
            edge: Edge::Effect,
            key: ResourceKey::File(EFFECT_FILE.to_owned()),
            need: Need::Required,
        }),
    ]
    .into_iter()
    .flatten()
    .collect())
}

/// A material file's textures, each with the objects its materials' states set it as.
fn material(file: &Named<'_>, reading: &Reading<'_>) -> Result<Vec<Reference>, ReferenceError> {
    let materials = match Material::read(file.bytes, reading.layout)? {
        Material::V34(materials) => materials,
        Material::Unknown { version, .. } => {
            return Err(ReferenceError::Version {
                class: Material::CLASS,
                version,
            });
        }
    };
    let slots = slots(&materials, reading.effect);
    Ok(materials
        .textures
        .iter()
        .enumerate()
        .filter_map(|(place, texture)| {
            let TextureData::Path { path, .. } = &texture.data else {
                return None;
            };
            let path = String::from_utf8_lossy(path.as_bytes()).into_owned();
            let slot = slots
                .get(&place)
                .map_or_else(|| format!("table {}", place + 1), |names| names.join("+"));
            Some(Reference {
                edge: Edge::Texture { slot },
                key: ResourceKey::Path {
                    type_id: texture.dti,
                    path,
                },
                need: Need::Required,
            })
        })
        .collect())
}

/// The effect-file objects each texture of the table is set as by some material's state,
/// sorted, by the texture's place; an object the effect file does not name is `object <n>`.
fn slots(materials: &Materials, effect: Option<&Effect>) -> BTreeMap<usize, Vec<String>> {
    let mut slots: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for index in 0..materials.materials.len() {
        for state in materials.states(index).unwrap_or_default() {
            let Some(texture) = state.texture() else {
                continue;
            };
            let name = effect
                .and_then(|effect| effect.objects.get(state.object()))
                .and_then(Option::as_ref)
                .and_then(|object| object.name.as_ref())
                .map_or_else(
                    || format!("object {}", state.object()),
                    |name| String::from_utf8_lossy(name.as_bytes()).into_owned(),
                );
            slots.entry(texture).or_default().push(name);
        }
    }
    for names in slots.values_mut() {
        names.sort();
        names.dedup();
    }
    slots
}
