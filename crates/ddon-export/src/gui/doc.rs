//! Document types for editable `rGUI` screens.

use ddon_client::Text;
use ddon_client::gui::extend::{AnimControl, HermiteCurve, TextureSet};
use ddon_client::gui::font_filters::{Border, Shadow};
use ddon_client::gui::values::{Horizontal, Vertical};
pub use ddon_client::gui::{KeyMode, ParamType, PoolKind};
use ddon_client::tbl2::types::F32;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// `rGUI::HEADER` fields.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeaderDoc {
    /// `attr`.
    pub attr: u32,
    /// `updateTime`.
    pub update_time: u64,
    /// `instanceId`.
    pub instance_id: u32,
    /// `flowId`.
    pub flow_id: u32,
    /// `variableId`.
    pub variable_id: u32,
    /// `startInstanceIndex`.
    pub start_instance_index: u32,
    /// `startFlowIndex`.
    pub start_flow_index: u32,
    /// `vertexBufferSize`.
    pub vertex_buffer_size: u32,
    /// `baseZ`.
    pub base_z: u8,
    /// `framerateMode`.
    pub framerate_mode: u8,
    /// `languageSettingNo`.
    pub language_setting_no: u8,
    /// `viewSize`.
    pub view_size: [i32; 2],
}

/// Resolved client paths for a screen's resource records (view-only, ignored on import).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResolvedPaths {
    /// Resolved paths for `TEXTURE` records by `id`.
    pub textures: BTreeMap<u32, String>,
    /// Resolved paths for `FONT` records by `id`.
    pub fonts: BTreeMap<u32, String>,
    /// Resolved paths for `MESSAGE` records by `id`.
    pub messages: BTreeMap<u32, String>,
    /// Resolved paths for `GUIRESOURCE` records by `id`.
    pub gui_resources: BTreeMap<u32, String>,
    /// Resolved paths for `GENERALRESOURCE` records by `(id, dti_id)`.
    pub general_resources: BTreeMap<(u32, u32), String>,
}

/// Resource sections of a screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResourcesDoc {
    /// `TEXTURE` records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub textures: Vec<TextureDoc>,
    /// `FONT` records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fonts: Vec<LinkedDoc>,
    /// `MESSAGE` records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<LinkedDoc>,
    /// `GUIRESOURCE` records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gui_resources: Vec<LinkedDoc>,
    /// `GENERALRESOURCE` records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub general_resources: Vec<GeneralResourceDoc>,
    /// Font filters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub font_filters: Vec<FontFilterDoc>,
    /// 3D camera settings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub camera_settings: Vec<CameraSettingDoc>,
}

/// `nGUI::TEXTURE` record with resolved name, path, and optional client resolution.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextureDoc {
    /// Record id.
    pub id: u32,
    /// Texture name from the string pool.
    pub name: Option<Text>,
    /// Resource path from the string pool.
    pub path: Option<Text>,
    /// View-only resolved archive/file path when exported with a client resolver.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved: Option<String>,
    /// `rtype`: 0 texture, 1 render target.
    pub rtype: u8,
    /// `resize` flag.
    pub resize: bool,
    /// Atlas rectangle `[l, t, r, b]`.
    pub rect: [i16; 4],
    /// UV clamp `[l, t, r, b]`.
    pub clamp: [f32; 4],
    /// Reciprocal size `[1/w, 1/h]`.
    pub inv_size: [f32; 2],
}

/// `nGUI::FONT`, `nGUI::MESSAGE`, or `nGUI::GUIRESOURCE` record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkedDoc {
    /// Record id.
    pub id: u32,
    /// Resource path from the string pool (`None` for runtime-bound).
    pub path: Option<Text>,
    /// View-only resolved archive/file path when exported with a client resolver.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved: Option<String>,
}

/// `nGUI::GENERALRESOURCE` record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneralResourceDoc {
    /// Record id.
    pub id: u32,
    /// Resource class name (or hex id when unknown).
    pub class: String,
    /// Explicit DTI id when `class` is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dti_id: Option<u32>,
    /// Resource path from the string pool.
    pub path: Option<Text>,
    /// View-only resolved archive/file path when exported with a client resolver.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved: Option<String>,
}

/// A font filter's texture property.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilterTextureDoc {
    /// Resource class name (`None` for `0xffffffff`).
    pub class: Option<String>,
    /// Explicit DTI id when `class` is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dti_id: Option<u32>,
    /// Texture path from the string pool.
    pub path: Option<Text>,
}

/// One font filter record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontFilterDoc {
    /// `cGUIFontFilterBorder`.
    Border(Border),
    /// `cGUIFontFilterGradationOverlay`.
    GradationOverlay {
        /// Filter id.
        id: u32,
        /// Gradient texture.
        texture: FilterTextureDoc,
    },
    /// `cGUIFontFilterShadow`.
    Shadow(Shadow),
    /// `cGUIFontFilterTextureBlend`.
    TextureBlend {
        /// Filter id.
        id: u32,
        /// Blend type.
        blend_type: u32,
        /// Blended texture.
        texture: FilterTextureDoc,
    },
    /// Empty slot (`dtiId == 0`).
    Empty {
        /// Padding word.
        padding: u32,
    },
}

/// `nGUI::CAMERA_SETTING` with resolved name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraSettingDoc {
    /// Camera id.
    pub id: u32,
    /// Camera name.
    pub name: Option<Text>,
    /// Near clip plane.
    pub near_plane: f32,
    /// Far clip plane.
    pub far_plane: f32,
    /// Eye position.
    pub camera_pos: [f32; 3],
    /// Look-at target.
    pub target_pos: [f32; 3],
    /// Up vector.
    pub camera_up: [f32; 3],
}

/// An animation, its sequences, and its object tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnimationDoc {
    /// Animation id.
    pub id: u32,
    /// Animation name.
    pub name: Option<Text>,
    /// Sequences belonging to this animation.
    pub sequences: Vec<SequenceDoc>,
    /// Root object(s) of this animation's object tree (`cGUIObjRoot` first).
    pub objects: Vec<ObjectDoc>,
    /// Unlinked objects inside this animation's slice, if any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlinked_objects: Vec<ObjectDoc>,
}

/// `nGUI::SEQUENCE` with resolved name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SequenceDoc {
    /// Sequence id.
    pub id: u32,
    /// Sequence name.
    pub name: Option<Text>,
    /// Frame count.
    pub frame_count: u32,
}

/// An object node in an animation's hierarchy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectDoc {
    /// Object id.
    pub id: u32,
    /// Object name.
    pub name: Option<Text>,
    /// Class name (`cGUIObjTexture`, `cGUIObjPolygon`, ...) or hex DTI id.
    pub class: String,
    /// Explicit DTI id when `class` is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dti_id: Option<u32>,
    /// Initial property values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub init_params: Vec<InitParamDoc>,
    /// Per-sequence overrides and animated parameters (one per sequence of the animation).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sequences: Vec<ObjSequenceDoc>,
    /// Class-specific extend data block (`ChildAnimationRoot`, `TextureSet`, or raw).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extend: Option<ExtendDoc>,
    /// Child objects in sibling order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<ObjectDoc>,
}

/// `nGUI::OBJ_SEQUENCE` for one object in one sequence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjSequenceDoc {
    /// Sequence name for readability (view/reference).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sequence: Option<Text>,
    /// `attr`: `ATTR_LOOP` 1, `ATTR_FIX_FRAME` 2.
    pub attr: u16,
    /// `loopStart`.
    pub loop_start: u16,
    /// `frameCount`.
    pub frame_count: u16,
    /// Sequence-start init parameters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub init_params: Vec<InitParamDoc>,
    /// Keyed animated parameters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<KeyedParamDoc>,
}

/// An initial parameter (`nGUI::INIT_PARAM`) with resolved name and inline typed value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InitParamDoc {
    /// Property name (`PosX`, `Size`, `VertexColor`, `ControlPoint`, ...).
    pub name: Option<Text>,
    /// Parameter type (`nGUI::PARAM_TYPE`).
    #[serde(rename = "type")]
    pub param_type: ParamType,
    /// Inline typed value.
    pub value: ParamValueDoc,
    /// Source pool reference (`pool` and byte `offset`) when exported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pool_ref: Option<PoolRef>,
}

/// An animated parameter (`nGUI::PARAM`) with its keys and values inline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeyedParamDoc {
    /// Property name.
    pub name: Option<Text>,
    /// Parameter type (`nGUI::PARAM_TYPE`).
    #[serde(rename = "type")]
    pub param_type: ParamType,
    /// `parentId`.
    pub parent_id: u32,
    /// Inline value word when `param_type` is not stored in a value pool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inline_value: Option<u32>,
    /// Keyframes (`nGUI::KEY`) with each key's value inline.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<KeyDoc>,
    /// Source pool reference (`pool` and byte `offset`) when exported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pool_ref: Option<PoolRef>,
}

/// One keyframe of a [`KeyedParamDoc`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeyDoc {
    /// Frame number (24-bit).
    pub frame: u32,
    /// Interpolation mode (`nGUI::KEY::MODE`).
    pub mode: KeyMode,
    /// Key value (present for pool-backed parameter types).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<ParamValueDoc>,
    /// `MtHermiteCurve` when `mode` is `Hermite2`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curve: Option<HermiteCurve>,
    /// Raw `curveOffset` when non-zero on non-`Hermite2` keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curve_offset: Option<u32>,
}

/// Reference to a parameter's source pool and byte offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoolRef {
    /// Pool kind.
    pub pool: PoolKind,
    /// Byte offset in the pool (or inline word).
    pub offset: u32,
}

/// Named alignment value (`ControlPoint` or text `Layout`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlignmentValue {
    /// Horizontal alignment.
    pub horizontal: Horizontal,
    /// Vertical alignment.
    pub vertical: Vertical,
}

/// Inline editable parameter value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ParamValueDoc {
    /// Boolean (`PARAM_TYPE_BOOL` or `PARAM_TYPE_INIT_BOOL`).
    Bool(bool),
    /// Signed/unsigned integer (`PARAM_TYPE_INT`, `INIT_INT`, resource ids, inline words).
    Int(i64),
    /// Float (`PARAM_TYPE_FLOAT`).
    Float(F32),
    /// 4-float vector (`PARAM_TYPE_VECTOR`: size, colour, rect).
    Vector([F32; 4]),
    /// `ControlPoint` or text `Layout` alignment pair.
    Alignment(AlignmentValue),
    /// String value (`PARAM_TYPE_STRING`).
    Text(Text),
}

/// Resolved extend data block on an object or instance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtendDoc {
    /// `cGUIObjChildAnimationRoot`: target animation id.
    ChildAnimationRoot {
        /// Animation id.
        animation_id: u32,
    },
    /// `cGUIObjTextureSet`: vertex buffer offset and quad rectangles.
    TextureSet(TextureSet),
    /// `cGUIInstAnimControl`: animation sections.
    AnimControl(AnimControl),
    /// Unparsed extend block bytes.
    Unknown(Vec<u8>),
}

/// An instance node in the screen's instance hierarchy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InstanceDoc {
    /// Instance id.
    pub id: u32,
    /// `attr` (`ATTR_HITTEST` 1).
    pub attr: u32,
    /// Instance name.
    pub name: Option<Text>,
    /// Class name (`cGUIInstAnimation`, `cGUIInstNull`, ...) or hex DTI id.
    pub class: String,
    /// Explicit DTI id when `class` is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dti_id: Option<u32>,
    /// Initial property values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub init_params: Vec<InitParamDoc>,
    /// Extend data (`AnimControl` or unknown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extend: Option<ExtendDoc>,
    /// Child instances in sibling order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<InstanceDoc>,
}

/// Flow graph, actions, conditions, operators, and variables.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FlowSectionDoc {
    /// `FLOW` nodes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flows: Vec<FlowDoc>,
    /// `FLOW_PROCESS` nodes with inline parameters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flow_processes: Vec<FlowProcessDoc>,
    /// `FLOW_INPUT` ranges.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flow_inputs: Vec<FlowConditionsDoc>,
    /// `FLOW_SWITCH` ranges.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flow_switches: Vec<FlowConditionsDoc>,
    /// `FLOW_FUNCTION` calls.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flow_functions: Vec<FlowFunctionDoc>,
    /// `ACTION` records with resolved property names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<ActionDoc>,
    /// `INPUT_CONDITION` records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub input_conditions: Vec<u32>,
    /// `SWITCH_OPERATOR` records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub switch_operators: Vec<SwitchOperatorDoc>,
    /// `SWITCH_CONDITION` records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub switch_conditions: Vec<SwitchConditionDoc>,
    /// `VARIABLE` records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<VariableDoc>,
}

/// `nGUI::FLOW`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowDoc {
    /// Flow id.
    pub id: u32,
    /// `nGUI::FLOW_TYPE`.
    pub flow_type: u32,
    /// `attr`.
    pub attr: u32,
    /// Flow name.
    pub name: Option<Text>,
    /// Next/target index.
    pub next_index: u32,
}

/// `nGUI::FLOW_PROCESS` with inline parameters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlowProcessDoc {
    /// `isLoop`.
    pub is_loop: u8,
    /// `loopStart`.
    pub loop_start: u32,
    /// `totalFrame`.
    pub total_frame: u32,
    /// `actionNum`.
    pub action_num: u32,
    /// `endConditionType`.
    pub end_condition_type: u32,
    /// `endConditionParam`.
    pub end_condition_param: u32,
    /// `nextIndex`.
    pub next_index: u32,
    /// `actionIndex`.
    pub action_index: u32,
    /// Process parameters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<KeyedParamDoc>,
}

/// `nGUI::FLOW_INPUT` or `nGUI::FLOW_SWITCH`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowConditionsDoc {
    /// `conditionNum`.
    pub condition_num: u32,
    /// `conditionIndex`.
    pub condition_index: u32,
}

/// `nGUI::FLOW_FUNCTION`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowFunctionDoc {
    /// `startIndex`.
    pub start_index: u32,
    /// `nextIndex`.
    pub next_index: u32,
}

/// `nGUI::ACTION` with resolved property name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionDoc {
    /// `type`.
    pub action_type: u32,
    /// `objectIndex`.
    pub object_index: u32,
    /// `substitutionIndex` or value word.
    pub substitution_index: u32,
    /// Target property name.
    pub prop_name: Option<Text>,
}

/// `nGUI::SWITCH_OPERATOR`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchOperatorDoc {
    /// Comparison value.
    pub value: i32,
    /// `operatorType`.
    pub operator_type: u32,
    /// `objectIndex`.
    pub object_index: u32,
}

/// `nGUI::SWITCH_CONDITION`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchConditionDoc {
    /// `type`.
    pub condition_type: u32,
    /// `operatorNum`.
    pub operator_num: u32,
    /// `nextIndex`.
    pub next_index: u32,
    /// `operatorIndex`.
    pub operator_index: u32,
}

/// `nGUI::VARIABLE` with resolved name and class.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariableDoc {
    /// Variable id.
    pub id: u32,
    /// `isLoopValue`.
    pub is_loop_value: bool,
    /// Variable name.
    pub name: Option<Text>,
    /// Variable class (`cGUIVarInt` or `cGUIVarFloat`).
    pub class: String,
    /// Explicit DTI id when `class` is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dti_id: Option<u32>,
    /// Initial value bits.
    pub init: u32,
    /// Minimum value bits.
    pub min: u32,
    /// Maximum value bits.
    pub max: u32,
}

/// Output of [`export_bundle`]: editable document, serialized bytes, and optional sprite report.
#[derive(Clone, Debug)]
pub struct GuiBundle {
    /// Parsed editable screen document.
    pub document: super::GuiDocument,
    /// Serialized JSON or YAML bytes of `document`.
    pub document_bytes: Vec<u8>,
    /// Cut sprite PNGs and their pretty-printed `sprites.json` sidecar, when requested.
    pub sprites: Option<(super::SpritesReport, Vec<u8>)>,
}

impl super::GuiDocument {
    /// Serializes this document as JSON (pretty with a trailing newline) or YAML.
    ///
    /// # Errors
    ///
    /// Returns [`super::GuiError::Document`] if serialization fails.
    pub fn to_bytes(
        &self,
        form: ddon_client::document::TextForm,
    ) -> Result<Vec<u8>, super::GuiError> {
        ddon_client::document::encode_text(self, form).map_err(super::GuiError::from)
    }

    /// Deserializes a [`super::GuiDocument`] from JSON (reporting field paths on failure) or YAML.
    ///
    /// # Errors
    ///
    /// Returns [`super::GuiError::Document`] if parsing fails.
    pub fn from_bytes(
        bytes: &[u8],
        form: ddon_client::document::TextForm,
    ) -> Result<Self, super::GuiError> {
        ddon_client::document::decode_text(bytes, form).map_err(super::GuiError::from)
    }

    /// Total number of objects across every animation tree and unlinked slice.
    #[must_use]
    pub fn object_count(&self) -> usize {
        self.animations
            .iter()
            .map(|anim| count_objects(&anim.objects) + anim.unlinked_objects.len())
            .sum()
    }

    /// Total number of instances across the instance tree and unlinked slice.
    #[must_use]
    pub fn instance_count(&self) -> usize {
        count_instances(&self.instances) + self.unlinked_instances.len()
    }
}

/// Exports a binary `rGUI` screen into a serialized [`GuiBundle`] with optional cut sprites.
///
/// # Errors
///
/// Returns [`super::GuiError`] if reading the `.gui`, serializing the document, cutting sprites,
/// or serializing `sprites.json` fails.
pub fn export_bundle(
    bytes: &[u8],
    layout: ddon_client::Layout,
    form: ddon_client::document::TextForm,
    resolved: Option<&ResolvedPaths>,
    sprite_images: Option<&BTreeMap<ddon_client::gui_scene::TextureSource, image::RgbaImage>>,
) -> Result<GuiBundle, super::GuiError> {
    let document = super::export_document(bytes, layout, resolved)?;
    let document_bytes = document.to_bytes(form)?;
    let sprites = match sprite_images {
        Some(images) => {
            let report = super::cut_sprites(&document, images)?;
            let sidecar = serde_json::to_vec_pretty(&report)?;
            Some((report, sidecar))
        }
        None => None,
    };
    Ok(GuiBundle {
        document,
        document_bytes,
        sprites,
    })
}

fn count_objects(nodes: &[ObjectDoc]) -> usize {
    nodes
        .iter()
        .map(|node| 1 + count_objects(&node.children))
        .sum()
}

fn count_instances(nodes: &[InstanceDoc]) -> usize {
    nodes
        .iter()
        .map(|node| 1 + count_instances(&node.children))
        .sum()
}
