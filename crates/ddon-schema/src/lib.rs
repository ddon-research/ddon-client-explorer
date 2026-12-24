//! The resource file types of Dragon's Dogma Online.
//!
//! Each class family gets its module, and every module follows the same conventions. What
//! they share, the binary building blocks, the [`core::Resource`] trait each class implements
//! and its PS4 route, comes from `ddon-schema-api` and is re-exported here.
//!
//! # The conventions
//!
//! - **A [`core::ReadContext`] argument.** Every reader and writer takes the client build it
//!   reads or writes, whose platform gives the layout: the PC client's 32-bit files or the
//!   PS4 client's 64-bit ones; a [`Layout`] alone reads as a build whose number is not known. A model is the same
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
//! use ddon_schema::Layout;
//! use ddon_schema::ability_list::{Abilities, AbilityList};
//! use ddon_schema::core::{Resource, VersionStatus};
//!
//! # fn main() -> Result<(), ddon_schema::Error> {
//! let list = AbilityList::V8(Abilities::default());
//! let bytes = list.write(Layout::Pc)?;
//! assert_eq!(&bytes[..4], b"abl0");
//!
//! let read = AbilityList::read(&bytes, Layout::Pc)?;
//! assert_eq!(read, list);
//! assert_eq!(read.version_status(&Layout::Pc.into()), VersionStatus::Expected);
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
//! - [`craft_s1`] (season 1 `rCraft*` tables and `rCraftRecipe`)
//! - [`deform_weight_map`] (rDeformWeightMap)
//! - [`document`] (the feature `document`), a file's values as a JSON or YAML document
//! - [`dti`], the class and extension an entry's DTI id names
//! - [`edit_stage`] (rEditStageParam)
//! - [`effect_2d`] (rEffect2D)
//! - [`effect_anim`] (rEffectAnim)
//! - [`effect_list`] (rEffectList)
//! - [`effect_provider`] (rEffectProvider)
//! - [`effect_strip`] (rEffectStrip)
//! - [`emote_group`] (rEmoteGroup)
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

pub use ddon_schema_api::core;
pub use ddon_schema_api::{
    BuildNumber, BuildRange, ClientBuild, Error, FieldRow, Layout, MalformedBuild, Platform,
    SEASON1, SEASON1_TO_2, SEASON2, Text, UnknownLayout, VersionInfo,
};
use ddon_schema_api::{bytes, float, wide};

#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod ability_list;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod archive_list;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
mod area_info;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod browser_font;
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
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod craft_s1;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod deform_weight_map;
#[cfg(feature = "document")]
pub mod document;
pub mod dti;
// Generated with one row a line, some past the width rustfmt would wrap.
#[rustfmt::skip]
mod dti_names;
mod dti_table;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod edit_stage;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod effect_2d;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod effect_anim;
pub mod effect_buffer;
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
pub mod event_list;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod field_area;
mod four_cc;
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
mod key_word;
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
mod small_ints;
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
pub mod wave;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod xfs;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod zone;
