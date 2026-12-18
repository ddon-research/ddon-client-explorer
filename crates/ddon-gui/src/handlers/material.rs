//! Material (`rMaterial`, `.mrl`) inspector: clickable texture slots (jumping straight to the
//! `.tex` record), scalar/vector constant-buffer parameters with colour swatches, function and
//! sampler switches, and decoded blend, rasterizer/cull, and depth-stencil render states.

use super::material_edit::{
    PendingMaterialPatch, build_material_patch, decode_patch_texture, parse_materials_for_edit,
    update_blend_factor, update_constant_member, update_material_texture_slot,
    update_texture_table_path,
};
use super::material_states::{cmp_name, decode_blend, decode_depth_stencil, decode_rasterizer};
pub use super::material_ui::tab;
use super::{JumpTarget, SelectionKey, resource_key_of};
use crate::content::{Records, Selected};
use crate::edit::key_of_selected;
use crate::model3d;
use crate::state::State;
use ddon_client::Layout;
use ddon_client::catalog::AnyResource;
use ddon_client::core::Resource;
use ddon_client::material::{
    EffectNames, Material, MaterialClass, MaterialInfo, Materials, TextureData, TextureRef,
};
use ddon_client::shader::{Effect, PassType};
use std::collections::BTreeMap;

/// One decoded texture slot on a material.
#[derive(Debug, Clone)]
pub struct TextureSlot {
    /// Shader slot name (e.g. `tAlbedoMap`) or table index fallback.
    pub slot: String,
    /// Displayed path or description.
    pub value: String,
    /// Clickable `.tex` resource jump when the slot names a texture path.
    pub jump: Option<JumpTarget>,
}

/// Decoded blend state summary from `rMaterial::MATERIAL_INFO::bsstate` and `DDOShaderPackage.mfx`.
#[derive(Debug, Clone)]
pub struct DecodedBlend {
    /// State object name in the effect file, or raw handle.
    pub name: String,
    /// Human-readable blend equation and write-mask summary.
    pub summary: String,
}

/// Decoded rasterizer/cull state summary from `rsstate`.
#[derive(Debug, Clone)]
pub struct DecodedRasterizer {
    /// State object name in the effect file, or raw handle.
    pub name: String,
    /// Fill mode, cull mode, and depth-bias summary.
    pub summary: String,
}

/// Decoded depth-stencil state summary from `dsstate`.
#[derive(Debug, Clone)]
pub struct DecodedDepthStencil {
    /// State object name in the effect file, or raw handle.
    pub name: String,
    /// Depth test/write/func and stencil summary.
    pub summary: String,
}

/// Inspected material entry inside an `.mrl` file.
#[derive(Debug, Clone)]
pub struct MaterialEntry {
    /// Material index in the file.
    pub index: usize,
    /// Class/technique label.
    pub class_label: String,
    /// Material name CRC hash (`MATERIAL_INFO::name`).
    pub name_hash: u32,
    /// Material id (`MATERIAL_INFO::id`).
    pub id: u16,
    /// Render pass label (`PASS_TYPES`).
    pub draw_pass: String,
    /// Layer id (`MATERIAL_INFO::layer_id`).
    pub layer_id: u8,
    /// Flag badges (fog, tangent, half_lambert, alphatest, deferred_lighting).
    pub flags: Vec<String>,
    /// `blend_factor` RGBA floats.
    pub blend_factor: [f32; 4],
    /// Texture slots with clickable jumps.
    pub textures: Vec<TextureSlot>,
    /// Function switch bindings (`switch -> function`).
    pub functions: BTreeMap<String, String>,
    /// Sampler slot bindings (`slot -> sampler`).
    pub samplers: BTreeMap<String, String>,
    /// Scalar and vector constant buffer parameters (`buffer.member -> f32s`).
    pub constants: BTreeMap<String, Vec<f32>>,
    /// Decoded blend state.
    pub blend: DecodedBlend,
    /// Decoded rasterizer/cull state.
    pub rasterizer: DecodedRasterizer,
    /// Decoded depth-stencil state.
    pub depth_stencil: DecodedDepthStencil,
}

/// Parsed `.mrl` file inspector payload.
#[derive(Debug, Clone)]
pub struct MaterialInspect {
    /// Shader archive version word stored in the header.
    pub shader_version: u32,
    /// Whether `DDOShaderPackage.mfx` was available to resolve named slots and states.
    pub has_effect: bool,
    /// Texture table entries in file order, each with a clickable jump when it is a path.
    pub texture_table: Vec<TextureSlot>,
    /// Inspected materials.
    pub materials: Vec<MaterialEntry>,
}

/// Parses `bytes` as an `rMaterial` (`.mrl`) and resolves names and render states using
/// `effect` when available.
///
/// # Errors
///
/// Returns an explanation if the file fails to parse or is an unsupported version.
pub fn inspect(bytes: &[u8], effect: Option<&Effect>) -> Result<MaterialInspect, String> {
    let material = Material::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let Material::V34(mats) = material else {
        return Err("material version has no layout here".to_owned());
    };
    Ok(inspect_materials(&mats, effect))
}

fn inspect_materials(mats: &Materials, effect: Option<&Effect>) -> MaterialInspect {
    let texture_table: Vec<TextureSlot> = mats
        .textures
        .iter()
        .enumerate()
        .map(|(idx, tex)| match &tex.data {
            TextureData::Path { path } => {
                let text = String::from_utf8_lossy(path.as_bytes()).into_owned();
                let jump = resource_key_of("rTexture", &text).map(|key| JumpTarget {
                    label: text.clone(),
                    key,
                });
                TextureSlot {
                    slot: format!("#{idx}"),
                    value: text,
                    jump,
                }
            }
            TextureData::Lut(lut) => TextureSlot {
                slot: format!("#{idx}"),
                value: format!(
                    "LUT kind={} format={} {}x{} [{:.3}..{:.3}]",
                    lut.kind, lut.format, lut.width, lut.height, lut.min_value, lut.max_value
                ),
                jump: None,
            },
        })
        .collect();
    let names = effect.map(EffectNames::new);
    let mut materials = Vec::with_capacity(mats.materials.len());
    for (idx, info) in mats.materials.iter().enumerate() {
        materials.push(inspect_one(mats, idx, info, effect, names.as_ref()));
    }
    MaterialInspect {
        shader_version: mats.shader_version,
        has_effect: effect.is_some(),
        texture_table,
        materials,
    }
}

fn inspect_one(
    mats: &Materials,
    index: usize,
    info: &MaterialInfo,
    effect: Option<&Effect>,
    names: Option<&EffectNames<'_>>,
) -> MaterialEntry {
    let mut class_label = format!("dti {:#010x}", info.dti);
    let mut textures = Vec::new();
    let mut functions = BTreeMap::new();
    let mut samplers = BTreeMap::new();
    let mut constants = BTreeMap::new();
    if let Some(names) = names
        && let Ok(named) = mats.named(index, names)
    {
        class_label = match named.class {
            MaterialClass::Named(c) => format!("{} ({})", c.class, c.technique),
            MaterialClass::Unnamed(id) => format!("dti {id:#010x}"),
        };
        for (slot, tref) in named.textures {
            textures.push(texture_slot_of(slot, &tref));
        }
        functions = named.functions;
        samplers = named.samplers;
        constants = named.constants;
    } else if let Ok(raw_states) = mats.states(index) {
        for state in raw_states {
            if state.kind == ddon_client::material::StateKind::Texture {
                let tref = raw_texture_ref(mats, state.value);
                textures.push(texture_slot_of(
                    format!("slot 0x{:08x}", state.handle),
                    &tref,
                ));
            }
        }
    }
    let mut flags = Vec::new();
    if info.fog {
        flags.push("fog".to_owned());
    }
    if info.tangent {
        flags.push("tangent".to_owned());
    }
    if info.half_lambert {
        flags.push("half_lambert".to_owned());
    }
    if info.alphatest {
        flags.push(format!(
            "alphatest(ref={}, func={})",
            info.alphatest_ref,
            cmp_name(info.alphatest_func)
        ));
    }
    if info.deferred_lighting {
        flags.push("deferred_lighting".to_owned());
    }
    if info.polygon_offset != 0 {
        flags.push(format!("polygon_offset={}", info.polygon_offset));
    }
    let draw_pass = PassType(info.draw_pass).to_string();
    MaterialEntry {
        index,
        class_label,
        name_hash: info.name,
        id: info.id,
        draw_pass,
        layer_id: info.layer_id,
        flags,
        blend_factor: info.blend_factor,
        textures,
        functions,
        samplers,
        constants,
        blend: decode_blend(info.bsstate, effect),
        rasterizer: decode_rasterizer(info.rsstate, effect),
        depth_stencil: decode_depth_stencil(info.dsstate, effect),
    }
}

fn raw_texture_ref(mats: &Materials, value: u32) -> TextureRef {
    let Some(idx) = value.checked_sub(1).and_then(|v| usize::try_from(v).ok()) else {
        return TextureRef::ShaderDefault;
    };
    match mats.textures.get(idx).map(|t| &t.data) {
        Some(TextureData::Path { path }) => TextureRef::Path(path.clone()),
        Some(TextureData::Lut(_)) => TextureRef::Lookup(idx),
        None => TextureRef::PastTheTable(value),
    }
}

fn texture_slot_of(slot: String, tref: &TextureRef) -> TextureSlot {
    match tref {
        TextureRef::Path(path) => {
            let text = String::from_utf8_lossy(path.as_bytes()).into_owned();
            let jump = resource_key_of("rTexture", &text).map(|key| JumpTarget {
                label: text.clone(),
                key,
            });
            TextureSlot {
                slot,
                value: text,
                jump,
            }
        }
        TextureRef::Lookup(idx) => TextureSlot {
            slot,
            value: format!("LUT #{idx}"),
            jump: None,
        },
        TextureRef::ShaderDefault => TextureSlot {
            slot,
            value: "<shader default>".to_owned(),
            jump: None,
        },
        TextureRef::PastTheTable(val) => TextureSlot {
            slot,
            value: format!("<out of range {val}>"),
            jump: None,
        },
    }
}

/// Interactive state for the material inspector.
#[derive(Default)]
pub struct MaterialState {
    key: Option<SelectionKey>,
    /// Parsed material inspector payload.
    pub parsed: Option<Result<MaterialInspect, String>>,
    /// Selected material index.
    pub selected_material: usize,
    /// Editable texture-table path drafts keyed by texture index.
    texture_drafts: BTreeMap<usize, String>,
    /// Last staging error notice for inline feedback.
    pub edit_error: Option<String>,
}

impl MaterialState {
    /// Ensures the cached material view matches `selected`.
    pub fn ensure(&mut self, selected: &Selected, records: &Records) {
        let key = SelectionKey::of(selected);
        if self.key.as_ref() == Some(&key) && self.parsed.is_some() {
            return;
        }
        let effect = model3d::effect(records).ok();
        let parsed = match &selected.bytes {
            Err(why) => Err(why.clone()),
            Ok(bytes) => inspect(bytes, effect.as_ref()),
        };
        let keep_sel = self
            .key
            .as_ref()
            .is_some_and(|prev| prev.archive == key.archive && prev.path == key.path);
        self.key = Some(key);
        self.texture_drafts.clear();
        if let Ok(inspect) = &parsed {
            for (idx, slot) in inspect.texture_table.iter().enumerate() {
                self.texture_drafts.insert(idx, slot.value.clone());
            }
            if !keep_sel || self.selected_material >= inspect.materials.len() {
                self.selected_material = 0;
            }
        } else {
            self.selected_material = 0;
        }
        self.parsed = Some(parsed);
        self.edit_error = None;
    }

    pub(super) fn texture_draft_mut(&mut self, tex_idx: usize) -> Option<&mut String> {
        self.texture_drafts.get_mut(&tex_idx)
    }
}

#[derive(Debug, Clone)]
pub(super) enum MaterialEditAction {
    TextureTablePath {
        tex_idx: usize,
        path: String,
    },
    TextureSlot {
        slot_name: String,
        table_value: u32,
        stage: bool,
    },
    BlendFactor {
        rgba: [f32; 4],
        stage: bool,
    },
    Constant {
        name: String,
        values: Vec<f32>,
        stage: bool,
    },
}

pub(super) fn apply_edit_action(
    state: &mut State,
    mat_state: &mut MaterialState,
    selected: &Selected,
    records: &Records,
    mat_idx: usize,
    action: MaterialEditAction,
) {
    let Ok(bytes) = &selected.bytes else {
        return;
    };
    let effect = model3d::effect(records).ok();
    let mut mats = match parse_materials_for_edit(bytes) {
        Ok(m) => m,
        Err(why) => return mat_state.edit_error = Some(why),
    };
    let mut texture_images = BTreeMap::new();
    let (stage, apply_res) = match action {
        MaterialEditAction::TextureTablePath { tex_idx, path } => {
            (true, update_texture_table_path(&mut mats, tex_idx, &path))
        }
        MaterialEditAction::TextureSlot {
            slot_name,
            table_value,
            stage,
        } => {
            if let Some(idx) = table_value
                .checked_sub(1)
                .and_then(|i| usize::try_from(i).ok())
                && let Some(tex) = mats.textures.get(idx)
                && let TextureData::Path { path } = &tex.data
                && let Some(img) = decode_patch_texture(
                    records,
                    selected.own_archive(),
                    &String::from_utf8_lossy(path.as_bytes()),
                )
            {
                texture_images.insert(slot_name.clone(), img);
            }
            (
                stage,
                update_material_texture_slot(
                    &mut mats,
                    mat_idx,
                    &slot_name,
                    effect.as_ref(),
                    table_value,
                ),
            )
        }
        MaterialEditAction::BlendFactor { rgba, stage } => {
            (stage, update_blend_factor(&mut mats, mat_idx, rgba))
        }
        MaterialEditAction::Constant {
            name,
            values,
            stage,
        } => (
            stage,
            update_constant_member(&mut mats, mat_idx, effect.as_ref(), &name, &values),
        ),
    };
    if let Err(why) = apply_res {
        mat_state.edit_error = Some(why);
        return;
    }
    let updated_inspect = inspect_materials(&mats, effect.as_ref());
    if let Some(entry) = updated_inspect.materials.get(mat_idx) {
        let patch = build_material_patch(entry, &texture_images);
        state
            .edits
            .pending_material_patches
            .push(PendingMaterialPatch {
                material_index: mat_idx,
                material_name_hash: entry.name_hash,
                patch,
            });
    }
    mat_state.parsed = Some(Ok(updated_inspect));
    mat_state.edit_error = None;
    if stage {
        let key = key_of_selected(selected);
        if let Err(why) =
            state.stage_resource_edit(key, "rMaterial", AnyResource::Material(Material::V34(mats)))
        {
            mat_state.edit_error = Some(why);
        }
    }
}
