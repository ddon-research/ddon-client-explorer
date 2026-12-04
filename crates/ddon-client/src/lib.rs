//! The resource file types of Dragon's Dogma Online.
//!
//! Each class family gets its module, and every module follows the same conventions. The
//! [`core`] module holds what they share: the binary building blocks, the [`core::Resource`]
//! trait each class implements, and its PS4 route.
//!
//! # The conventions
//!
//! - **A [`Layout`] argument.** Every reader and writer takes the client layout it reads or
//!   writes: the PC client's 32-bit files or the PS4 client's 64-bit ones. A model is the same
//!   for both, so reading one layout and writing the other converts a file; where a layout
//!   cannot hold a value, the writer refuses it ([`Error::Overflow`]).
//! - **Fail closed, byte for byte.** A reader refuses what its writer would not give back:
//!   a non-zero byte no field holds ([`Error::NonZero`]), bytes after the last field
//!   ([`Error::Trailing`]), a version the game refuses. So `write(read(f)) == f` for every
//!   file a reader accepts, and the writer's layout pass computes every offset, count and size
//!   from the model instead of keeping them.
//! - **`#[model]` on every model type**: `Serialize`, `Deserialize` refusing a key the type
//!   does not have, and `JsonSchema`, so the values a file holds export to JSON or YAML, import
//!   back, and have a schema an editor checks a document against. A schema's static
//!   description (its classes and fields, `&'static` tables) is `Serialize` only.
//! - **A field table** ([`FieldRow`]): each format describes its records' fields, with each
//!   one's name, type, offset and width in a given layout, for the documentation check and the
//!   view that shows a file's values beside its schema.
//! - **Cited layouts.** Each layout cites, where it is defined, the header or function that
//!   defines it (`rMaterial.h`, `cTextData::load`) or a documented format; never a guess from
//!   a sample.
//!
//! # Example
//!
//! A resource written in one layout reads back as the same model and writes the same bytes;
//! an ability list's two layouts are the same bytes:
//!
//! ```
//! use ddon_client::Layout;
//! use ddon_client::ability_list::{Abilities, AbilityList};
//! use ddon_client::core::{Resource, VersionStatus};
//!
//! # fn main() -> Result<(), ddon_client::Error> {
//! let list = AbilityList::V8(Abilities::default());
//! let bytes = list.write(Layout::Pc)?;
//! assert_eq!(&bytes[..4], b"abl0");
//!
//! let read = AbilityList::read(&bytes, Layout::Pc)?;
//! assert_eq!(read, list);
//! assert_eq!(read.version_status(), VersionStatus::Season2);
//! assert_eq!(read.write(Layout::Ps4)?, bytes);
//! # Ok(())
//! # }
//! ```
//!
//! # The modules
//!
//! One line per module, in the modules' order:
//!
//! - [`ability_list`] (rAbilityList)
//! - [`archive_list`] (rArchiveListArray)
//! - [`browser_font`] (rBrowserFont)
//! - [`camera_list`] (rCameraList, an event's camera cuts)
//! - [`catalog`], which class reads which file
//! - [`char_param_enemy`] (rCharParamEnemy)
//! - [`character_edit`] (rCharacterEdit)
//! - [`collision`] (rCollision)
//! - [`container`], the archives (ARC, ARCC and ARCS) that hold the files
//! - [`core`], what every class shares
//! - [`deform_weight_map`] (rDeformWeightMap)
//! - [`deps`], the resources a file names that load with it
//! - [`dti`], the class and extension an entry's DTI id names
//! - [`edit_stage`] (rEditStageParam)
//! - [`effect_2d`] (rEffect2D)
//! - [`effect_anim`] (rEffectAnim)
//! - [`effect_list`] (rEffectList)
//! - [`effect_provider`] (rEffectProvider)
//! - [`effect_strip`] (rEffectStrip)
//! - [`emote_group`] (rEmoteGroup)
//! - [`enrich`], names for a document's stage numbers and quest ids
//! - [`event_list`] (rEventParam's event register as a list of events)
//! - [`field_area`] (rFieldAreaAdjoinList, rFieldAreaList)
//! - [`framed`], the classes whose own load reads a magic, a version and their members
//! - [`free_f32_tbl`] (rFreeF32Tbl)
//! - [`grass`] (rGrass)
//! - [`grass_wind`] (rGrassWind)
//! - [`gui`] (rGUI)
//! - [`gui_font`] (rGUIFont)
//! - [`gui_icon_info`] (rGUIIconInfo)
//! - [`gui_message`] (rGUIMessage)
//! - [`item_list`] (rItemList)
//! - [`language_res_id`] (rLanguageResIDConverter)
//! - [`layout_group`] (rLayoutGroupParamList)
//! - [`linkage_enemy`] (rLinkageEnemy)
//! - [`location`] (rLocationData)
//! - [`magic_command`] (rMagicCommandList)
//! - [`map`] (rGUIMapSetting, rFieldMapData, rMapSpotData, rMapSpotStageList)
//! - [`material`] (rMaterial)
//! - [`model`](mod@model) (rModel)
//! - [`montage`] (rDDOModelMontage)
//! - [`montage_em`] (rDDOModelMontageEm)
//! - [`motion_list`] (rMotionList)
//! - [`msg_set`] (rMsgSet)
//! - [`navigation`] (rNavigationMesh)
//! - [`npc_edit`] (rNpcEditData)
//! - [`npc_emo_my_room`] (rNPCEmoMyRoom)
//! - [`npc_ledger_list`] (rNpcLedgerList)
//! - [`npc_mot_my_room`] (rNPCMotMyRoom)
//! - [`npc_motion_set`] (rNPCMotionSet)
//! - [`obj_collision`] (rObjCollision)
//! - [`occluder`] (rOccluder)
//! - [`om_param`] (rOmParam)
//! - [`parts_display`], which parts a character draws
//! - [`parts_info`] (rPlPartsInfo, rEquipPartsInfo)
//! - [`partner_pawn_talk`] (rPartnerPawnTalk)
//! - [`plant_tree`] (rPlantTree)
//! - [`pose`], a model posed by a motion
//! - [`quest_text`] (rQuestTextData)
//! - [`render_target`] (rRenderTargetTexture)
//! - [`rigid_body`] (rRigidBody)
//! - [`scheduler`] (rScheduler)
//! - [`shader`] (rShader2, the effect file)
//! - [`shader_package`] (rShaderPackage)
//! - [`sky`] (rSky, rStarCatalog)
//! - [`sound_bank`] (rSoundBank)
//! - [`sound_boss_bgm`] (rSoundBossBgm)
//! - [`sound_eq`] (rSoundEQ)
//! - [`sound_hit_info`] (rSoundHitInfo)
//! - [`sound_request`] (rSoundRequest)
//! - [`sound_reverb`] (rSoundReverb)
//! - [`sound_set`] (rSoundDirectionalSet, rSoundCurveSet)
//! - [`sound_source_ogg`] (rSoundSourceOggVorbis)
//! - [`sound_sub_mixer`] (rSoundSubMixer)
//! - [`stage_adjoin`] (rStageAdjoinList)
//! - [`stage_connect`] (rStageConnect, rStageJoint)
//! - [`stage_custom`] (rStageCustom, rStageCustomParts, rStageCustomPartsEx)
//! - [`stage_info`] (rStageInfo)
//! - [`stage_layout`] (rLayout)
//! - [`stage_list`] (rStageList)
//! - [`stamina_dec_tbl`] (rStaminaDecTbl)
//! - [`stream_request`] (rSoundStreamRequest)
//! - [`swing_model`] (rSwingModel)
//! - [`tbl2`], the generic `rTbl2<T>` table
//! - [`texture`] (rTexture)
//! - [`think_data`] (rkThinkData)
//! - [`tiny_chain`] (rCnsTinyChain)
//! - [`vibration`] (rVibration)
//! - [`wave`] (rSoundSourceMSADPCM)
//! - [`xfs`], `MtSerializer`'s binary object graph
//! - [`zone`] (rZone)

// The derives name this crate by its path, inside it as outside.
extern crate self as ddon_client;

#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod ability_list;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod archive_list;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod browser_font;
mod bytes;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod camera_list;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod catalog;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod char_param_enemy;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod character_edit;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod collision;
pub mod container;
pub mod core;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod deform_weight_map;
pub mod deps;
pub mod dti;
mod dti_table;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod edit_stage;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod effect_2d;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod effect_anim;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod effect_list;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod effect_provider;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod effect_strip;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod emote_group;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod enemy;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod enrich;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod event_list;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod field_area;
mod float;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod framed;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod free_f32_tbl;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod grass;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod grass_wind;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod gui;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod gui_font;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod gui_icon_info;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod gui_message;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod item_list;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod language_res_id;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod layout_group;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod linkage_enemy;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod location;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod magic_command;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod map;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod material;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod model;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod montage;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod montage_em;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod motion_list;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod msg_set;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod navigation;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod npc_edit;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod npc_emo_my_room;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod npc_ledger_list;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod npc_mot_my_room;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod npc_motion_set;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod obj_collision;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod occluder;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod om_param;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod partner_pawn_talk;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod parts_display;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod parts_info;
mod pc32;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod plant_tree;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod pose;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod quest_text;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod render_target;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod rigid_body;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod scheduler;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod shader;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod shader_package;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod sky;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod sound_bank;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod sound_boss_bgm;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod sound_eq;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod sound_hit_info;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod sound_request;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod sound_reverb;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod sound_set;
pub mod sound_source_ogg;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod sound_sub_mixer;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod stage_adjoin;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod stage_connect;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod stage_custom;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod stage_info;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod stage_layout;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod stage_list;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod stamina_dec_tbl;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod stream_request;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod swing_model;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod tbl2;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod texture;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod think_data;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod tiny_chain;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod vibration;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod wave;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod xfs;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod zone;

use crate::core::model;
use serde::Serialize;
use std::fmt;
use std::str::FromStr;

/// The client build a file was written for: the two differ in pointer width and in some
/// classes' fields, so every reader and writer takes one.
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
}

impl Error {
    /// The error with its byte offset moved by `by`: a part read on its own (a database, an
    /// archive entry) reports its offsets from the file's start.
    pub(crate) fn moved(self, by: usize) -> Self {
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
            Self::Overflow { .. } | Self::Invalid { .. } | Self::Field { .. } => self,
        }
    }
}

/// A count or offset in an error's `u64`: a `usize` fits on every target this builds for.
pub(crate) fn wide(value: usize) -> u64 {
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
    /// Its offset in the class in memory (DWARF's member offset), where the source gives one.
    pub member_offset: Option<usize>,
}

#[cfg(test)]
mod tests {
    use super::{Layout, Text, UnknownLayout};
    use rstest::rstest;

    #[rstest]
    #[case::pc("pc", Ok(Layout::Pc))]
    #[case::ps4("ps4", Ok(Layout::Ps4))]
    #[case::empty("", Err(UnknownLayout(String::new())))]
    #[case::other_case("PC", Err(UnknownLayout("PC".to_owned())))]
    #[case::unknown("xbox", Err(UnknownLayout("xbox".to_owned())))]
    fn a_name_parses_to_its_layout(
        #[case] text: &str,
        #[case] expected: Result<Layout, UnknownLayout>,
    ) {
        assert_eq!(text.parse::<Layout>(), expected);
    }

    #[test]
    fn every_layout_parses_back_from_its_name() {
        for layout in Layout::ALL {
            assert_eq!(layout.to_string().parse::<Layout>(), Ok(layout));
        }
    }

    #[rstest]
    #[case::empty(b"", Text::Utf8(String::new()))]
    #[case::ascii(b"mSeqNo", Text::Utf8("mSeqNo".to_owned()))]
    #[case::code_page_932(&[0x94, 0xad], Text::Bytes(vec![0x94, 0xad]))]
    fn text_keeps_its_bytes(#[case] bytes: &[u8], #[case] expected: Text) {
        let text = Text::from(bytes);
        assert_eq!(text, expected);
        assert_eq!(text.as_bytes(), bytes);
        let json = serde_json::to_string(&text).expect("text serializes");
        assert_eq!(serde_json::from_str::<Text>(&json).expect("and back"), text);
    }
}
