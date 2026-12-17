//! Material (`rMaterial`, `.mrl`) inspector: clickable texture slots (jumping straight to the
//! `.tex` record), scalar/vector constant-buffer parameters with colour swatches, function and
//! sampler switches, and decoded blend, rasterizer/cull, and depth-stencil render states.

use super::material_edit::{
    PendingMaterialPatch, build_material_patch, decode_patch_texture, is_color_constant,
    is_integer_constant, parse_materials_for_edit, texture_table_choices, update_blend_factor,
    update_constant_member, update_material_texture_slot, update_texture_table_path,
};
use super::material_states::{cmp_name, decode_blend, decode_depth_stencil, decode_rasterizer};
use super::{JumpTarget, SelectionKey, jump_to_key, resource_key_of};
use crate::content::{Records, Selected};
use crate::edit::key_of_selected;
use crate::model3d;
use crate::pick::{self, Choices};
use crate::state::State;
use crate::ux::{ErrorBanner, Severity};
use ddon_client::Layout;
use ddon_client::catalog::AnyResource;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::material::{
    EffectNames, Material, MaterialClass, MaterialInfo, Materials, TextureData, TextureRef,
};
use ddon_client::shader::{Effect, PASS_TYPES};
use eframe::egui::{self, ScrollArea, Ui};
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
    let draw_pass = PASS_TYPES
        .get(usize::from(info.draw_pass))
        .map_or_else(|| format!("pass {}", info.draw_pass), |s| (*s).to_owned());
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
}

#[derive(Debug, Clone)]
enum MaterialEditAction {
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

/// Draws the material inspector pane for `rMaterial`.
pub fn tab(
    state: &mut State,
    mat_state: &mut MaterialState,
    shader_state: &mut super::shader::ShaderState,
    ui: &mut Ui,
) {
    let (Some(selected), Some(records)) = (state.selected.clone(), state.records.clone()) else {
        ui.label("No record selected");
        return;
    };
    mat_state.ensure(&selected, &records);
    let mut parsed = match &mat_state.parsed {
        None => return drop(ui.spinner()),
        Some(Err(why)) => {
            ErrorBanner::show(ui, Severity::Error, &format!("Material refused: {why}"));
            return;
        }
        Some(Ok(parsed)) => parsed.clone(),
    };
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!(
            "rMaterial (shader_version {:#x}): {} materials, {} textures",
            parsed.shader_version,
            parsed.materials.len(),
            parsed.texture_table.len()
        ));
        if !parsed.has_effect {
            ui.weak("(no DDOShaderPackage.mfx in client — showing raw slots)");
        }
    });
    if let Some(err) = &mat_state.edit_error {
        ErrorBanner::show(ui, Severity::Error, err);
    }
    ui.separator();
    let mut jump: Option<ResourceKey> = None;
    let mut edit_action: Option<MaterialEditAction> = None;
    draw_texture_table(ui, &parsed, mat_state, &mut jump, &mut edit_action);
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        for mat in &parsed.materials {
            let label = format!(
                "#{} {} ({:#010x})",
                mat.index, mat.class_label, mat.name_hash
            );
            if ui
                .selectable_label(mat_state.selected_material == mat.index, label)
                .clicked()
            {
                mat_state.selected_material = mat.index;
            }
        }
    });
    ui.separator();
    let choices = texture_table_choices(&parsed);
    let mat_idx = mat_state.selected_material;
    let target = if mat_idx < parsed.materials.len() {
        mat_idx
    } else {
        0
    };
    if let Some(mat) = parsed.materials.get_mut(target) {
        let diag_idx = mat.index;
        ScrollArea::vertical()
            .id_salt("material_detail")
            .show(ui, |ui| {
                draw_material_entry(ui, mat, &choices, &mut jump, &mut edit_action);
                ui.separator();
                super::shader_diag::draw_mrl_material_diag(
                    state,
                    shader_state,
                    &selected,
                    &records,
                    diag_idx,
                    ui,
                );
            });
    }
    mat_state.parsed = Some(Ok(parsed));
    if let Some(action) = edit_action {
        apply_edit_action(state, mat_state, &selected, &records, mat_idx, action);
    }
    if let Some(key) = jump {
        let _ = jump_to_key(state, &key);
    }
}

fn draw_texture_table(
    ui: &mut Ui,
    parsed: &MaterialInspect,
    mat_state: &mut MaterialState,
    jump: &mut Option<ResourceKey>,
    action: &mut Option<MaterialEditAction>,
) {
    ui.collapsing(
        format!("Texture Table ({})", parsed.texture_table.len()),
        |ui| {
            for (idx, slot) in parsed.texture_table.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.monospace(&slot.slot);
                    if !slot.value.starts_with("LUT ")
                        && let Some(draft) = mat_state.texture_drafts.get_mut(&idx)
                    {
                        let resp = ui
                            .add(egui::TextEdit::singleline(draft).desired_width(240.0))
                            .accessible_name(format!("Texture path {}", slot.slot));
                        let enter =
                            resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if (enter || ui.small_button("Apply").clicked()) && *draft != slot.value {
                            *action = Some(MaterialEditAction::TextureTablePath {
                                tex_idx: idx,
                                path: draft.clone(),
                            });
                        }
                    } else {
                        ui.monospace(&slot.value);
                    }
                    if let Some(target) = &slot.jump
                        && ui.button(format!("Jump -> {}", target.label)).clicked()
                    {
                        *jump = Some(target.key.clone());
                    }
                });
            }
        },
    );
}

fn draw_material_entry(
    ui: &mut Ui,
    mat: &mut MaterialEntry,
    table_choices: &[String],
    jump: &mut Option<ResourceKey>,
    action: &mut Option<MaterialEditAction>,
) {
    ui.strong(format!(
        "Material #{}: {} (id={}, hash={:#010x})",
        mat.index, mat.class_label, mat.id, mat.name_hash
    ));
    ui.horizontal_wrapped(|ui| {
        ui.monospace(format!("pass={}", mat.draw_pass));
        ui.monospace(format!("layer={}", mat.layer_id));
        if !mat.flags.is_empty() {
            ui.label(format!("flags: {}", mat.flags.join(", ")));
        }
    });
    ui.separator();
    draw_render_states(ui, mat, action);
    ui.separator();
    draw_texture_slots(ui, &mat.textures, table_choices, jump, action);
    ui.separator();
    draw_constants(ui, &mut mat.constants, action);
    if !mat.functions.is_empty() {
        ui.separator();
        ui.collapsing(
            format!("Function Switches ({})", mat.functions.len()),
            |ui| {
                for (k, v) in &mat.functions {
                    ui.monospace(format!("{k} = {v}"));
                }
            },
        );
    }
    if !mat.samplers.is_empty() {
        ui.collapsing(format!("Samplers ({})", mat.samplers.len()), |ui| {
            for (k, v) in &mat.samplers {
                ui.monospace(format!("{k} = {v}"));
            }
        });
    }
}

fn draw_render_states(
    ui: &mut Ui,
    mat: &mut MaterialEntry,
    action: &mut Option<MaterialEditAction>,
) {
    ui.strong("Render States");
    egui::Grid::new("mat_render_states")
        .striped(true)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            ui.strong("Blend");
            ui.monospace(&mat.blend.name);
            ui.label(&mat.blend.summary);
            ui.end_row();
            ui.strong("Rasterizer / Cull");
            ui.monospace(&mat.rasterizer.name);
            ui.label(&mat.rasterizer.summary);
            ui.end_row();
            ui.strong("Depth / Stencil");
            ui.monospace(&mat.depth_stencil.name);
            ui.label(&mat.depth_stencil.summary);
            ui.end_row();
            ui.strong("Blend Factor");
            let mut changed = false;
            let mut stopped = false;
            ui.horizontal(|ui| {
                if ui
                    .color_edit_button_rgba_unmultiplied(&mut mat.blend_factor)
                    .changed()
                {
                    changed = true;
                    stopped = true;
                }
                for channel in &mut mat.blend_factor {
                    let resp = ui.add(egui::DragValue::new(channel).speed(0.01).range(0.0..=1.0));
                    if resp.changed() {
                        changed = true;
                    }
                    if resp.drag_stopped() || resp.lost_focus() {
                        stopped = true;
                    }
                }
            });
            ui.end_row();
            if changed {
                *action = Some(MaterialEditAction::BlendFactor {
                    rgba: mat.blend_factor,
                    stage: stopped,
                });
            }
        });
}

fn draw_texture_slots(
    ui: &mut Ui,
    textures: &[TextureSlot],
    table_choices: &[String],
    jump: &mut Option<ResourceKey>,
    action: &mut Option<MaterialEditAction>,
) {
    ui.strong(format!("Texture Slots ({})", textures.len()));
    if textures.is_empty() {
        ui.weak("No texture slots bound");
        return;
    }
    let choices = Choices::new(table_choices.to_vec());
    egui::Grid::new("mat_textures")
        .striped(true)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            for slot in textures {
                ui.monospace(&slot.slot);
                if let Some(at) = pick::combo(ui, &slot.slot, &slot.value, &choices) {
                    *action = Some(MaterialEditAction::TextureSlot {
                        slot_name: slot.slot.clone(),
                        table_value: u32::try_from(at).unwrap_or(0),
                        stage: true,
                    });
                }
                if let Some(target) = &slot.jump
                    && ui.button(format!("Jump -> {}", target.label)).clicked()
                {
                    *jump = Some(target.key.clone());
                }
                ui.end_row();
            }
        });
}

fn draw_constants(
    ui: &mut Ui,
    constants: &mut BTreeMap<String, Vec<f32>>,
    action: &mut Option<MaterialEditAction>,
) {
    ui.strong(format!("Scalar & Vector Parameters ({})", constants.len()));
    if constants.is_empty() {
        ui.weak("No constant buffer parameters");
        return;
    }
    egui::Grid::new("mat_constants")
        .striped(true)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            for (name, values) in constants {
                ui.monospace(name.as_str());
                let mut changed = false;
                let mut stopped = false;
                let is_color = is_color_constant(name, values);
                let is_int = is_integer_constant(name, values);
                ui.horizontal(|ui| {
                    if is_color {
                        let mut rgba = [values[0], values[1], values[2], values[3]];
                        if ui.color_edit_button_rgba_unmultiplied(&mut rgba).changed() {
                            values.copy_from_slice(&rgba);
                            changed = true;
                            stopped = true;
                        }
                    }
                    for v in values.iter_mut() {
                        let speed = if is_int { 1.0 } else { 0.01 };
                        let resp = ui.add(egui::DragValue::new(v).speed(speed));
                        if is_int && resp.changed() {
                            *v = v.round();
                        }
                        if resp.changed() {
                            changed = true;
                        }
                        if resp.drag_stopped() || resp.lost_focus() {
                            stopped = true;
                        }
                    }
                });
                ui.end_row();
                if changed {
                    *action = Some(MaterialEditAction::Constant {
                        name: name.clone(),
                        values: values.clone(),
                        stage: stopped,
                    });
                }
            }
        });
}

fn apply_edit_action(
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
