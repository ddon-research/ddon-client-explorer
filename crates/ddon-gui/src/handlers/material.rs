//! Material (`rMaterial`, `.mrl`) inspector: clickable texture slots (jumping straight to the
//! `.tex` record), scalar/vector constant-buffer parameters with colour swatches, function and
//! sampler switches, and decoded blend, rasterizer/cull, and depth-stencil render states.

use super::{JumpTarget, SelectionKey, jump_to_key, resource_key_of};
use crate::content::{Records, Selected};
use crate::model3d;
use crate::state::State;
use crate::ux::{ErrorBanner, Severity};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::material::{
    EffectNames, Material, MaterialClass, MaterialInfo, Materials, TextureData, TextureRef,
};
use ddon_client::shader::{
    BlendDesc, BlendFactor, BlendOp, ComparisonFunc, DepthStencilDesc, Effect, ObjectBody,
    PASS_TYPES, Rasterizer,
};
use eframe::egui::{self, Color32, ScrollArea, Ui};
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

fn decode_blend(handle: u32, effect: Option<&Effect>) -> DecodedBlend {
    let fallback = DecodedBlend {
        name: format!("handle 0x{handle:08x}"),
        summary: "unresolved (no effect file or non-blend handle)".to_owned(),
    };
    let Some(obj) = effect.and_then(|e| resolve_state_object(e, handle)) else {
        return fallback;
    };
    let name = obj_name(obj, handle);
    let summary = match &obj.body {
        ObjectBody::Blend(desc) => format_blend(desc),
        ObjectBody::Kept(kept) => BlendDesc::read(&kept.bytes, Layout::Pc).map_or_else(
            || format!("kept ({} B)", kept.bytes.len()),
            |d| format_blend(&d),
        ),
        _ => format!("object kind {}", obj.kind),
    };
    DecodedBlend { name, summary }
}

fn format_blend(desc: &BlendDesc) -> String {
    let enabled = desc.blends(0);
    let color = format!(
        "{:?} {:?} {:?}",
        BlendFactor::of(desc.blend_src),
        BlendOp::of(desc.blend_op),
        BlendFactor::of(desc.blend_dest)
    );
    let alpha = format!(
        "{:?} {:?} {:?}",
        BlendFactor::of(desc.blend_asrc),
        BlendOp::of(desc.blend_aop),
        BlendFactor::of(desc.blend_adest)
    );
    format!(
        "blend={} atc={} color=({color}) alpha=({alpha}) rt_mask={:#04x}",
        if enabled { "on" } else { "off" },
        if desc.atc_enable { "on" } else { "off" },
        desc.blend_enable
    )
}

fn decode_rasterizer(handle: u32, effect: Option<&Effect>) -> DecodedRasterizer {
    let fallback = DecodedRasterizer {
        name: format!("handle 0x{handle:08x}"),
        summary: "unresolved (no effect file or non-rasterizer handle)".to_owned(),
    };
    let Some(obj) = effect.and_then(|e| resolve_state_object(e, handle)) else {
        return fallback;
    };
    let name = obj_name(obj, handle);
    let summary = match &obj.body {
        ObjectBody::Rasterizer(rast) => format_rasterizer(rast),
        ObjectBody::Kept(kept) => format!("kept ({} B)", kept.bytes.len()),
        _ => format!("object kind {}", obj.kind),
    };
    DecodedRasterizer { name, summary }
}

fn format_rasterizer(r: &Rasterizer) -> String {
    let fill = match r.fill_mode {
        0 | 3 => "Solid",
        2 => "Wireframe",
        1 => "Point",
        other => return format!("fill={other} cull={}", cull_name(r.cull_mode)),
    };
    format!(
        "fill={fill} cull={} front_ccw={} scissor={} msaa={} dbias={} slope={:.3}",
        cull_name(r.cull_mode),
        r.switches.front_counter,
        r.switches.scissor_enable,
        r.switches.msaa_enable,
        r.dbias,
        r.dbias_slope
    )
}

const fn cull_name(mode: u8) -> &'static str {
    match mode {
        0 | 1 => "None",
        2 => "Front",
        3 => "Back",
        _ => "Other",
    }
}

fn decode_depth_stencil(handle: u32, effect: Option<&Effect>) -> DecodedDepthStencil {
    let fallback = DecodedDepthStencil {
        name: format!("handle 0x{handle:08x}"),
        summary: "unresolved (no effect file or non-depth-stencil handle)".to_owned(),
    };
    let Some(obj) = effect.and_then(|e| resolve_state_object(e, handle)) else {
        return fallback;
    };
    let name = obj_name(obj, handle);
    let summary = match &obj.body {
        ObjectBody::DepthStencil(ds) => format_depth_stencil(ds),
        ObjectBody::Kept(kept) => DepthStencilDesc::read(&kept.bytes).map_or_else(
            || format!("kept ({} B)", kept.bytes.len()),
            |d| format_depth_stencil(&d),
        ),
        _ => format!("object kind {}", obj.kind),
    };
    DecodedDepthStencil { name, summary }
}

fn format_depth_stencil(ds: &DepthStencilDesc) -> String {
    format!(
        "depth_test={} depth_write={} func={} stencil={} rmask={:#04x} wmask={:#04x}",
        if ds.depth_enable { "on" } else { "off" },
        if ds.depth_wmask { "on" } else { "off" },
        cmp_name(ds.depth_func),
        if ds.stencil_enable { "on" } else { "off" },
        ds.stencil_rmask,
        ds.stencil_wmask
    )
}

fn cmp_name(value: u8) -> String {
    format!("{:?}", ComparisonFunc::of(value))
}

fn resolve_state_object(effect: &Effect, handle: u32) -> Option<&ddon_client::shader::Object> {
    effect
        .object_by_handle(handle)
        .ok()
        .or_else(|| effect.object((handle & 0xfff) as usize))
}

fn obj_name(obj: &ddon_client::shader::Object, handle: u32) -> String {
    obj.name.as_ref().map_or_else(
        || format!("handle 0x{handle:08x}"),
        |t| String::from_utf8_lossy(t.as_bytes()).into_owned(),
    )
}

/// Interactive state for the material inspector.
#[derive(Default)]
pub struct MaterialState {
    key: Option<SelectionKey>,
    /// Parsed material inspector payload.
    pub parsed: Option<Result<MaterialInspect, String>>,
    /// Selected material index.
    pub selected_material: usize,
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
        self.key = Some(key);
        self.parsed = Some(parsed);
        self.selected_material = 0;
    }
}

/// Draws the material inspector pane for `rMaterial`.
pub fn tab(state: &mut State, mat_state: &mut MaterialState, ui: &mut Ui) {
    let (Some(selected), Some(records)) = (state.selected.clone(), state.records.clone()) else {
        ui.label("No record selected");
        return;
    };
    mat_state.ensure(&selected, &records);
    let parsed = match &mat_state.parsed {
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
    ui.separator();
    let mut jump: Option<ResourceKey> = None;
    ui.collapsing(
        format!("Texture Table ({})", parsed.texture_table.len()),
        |ui| {
            for slot in &parsed.texture_table {
                ui.horizontal(|ui| {
                    ui.monospace(&slot.slot);
                    if let Some(target) = &slot.jump {
                        if ui.button(format!("Jump -> {}", target.label)).clicked() {
                            jump = Some(target.key.clone());
                        }
                    } else {
                        ui.monospace(&slot.value);
                    }
                });
            }
        },
    );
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
    if let Some(mat) = parsed
        .materials
        .get(mat_state.selected_material)
        .or_else(|| parsed.materials.first())
    {
        ScrollArea::vertical()
            .id_salt("material_detail")
            .show(ui, |ui| {
                draw_material_entry(ui, mat, &mut jump);
            });
    }
    if let Some(key) = jump {
        let _ = jump_to_key(state, &key);
    }
}

fn draw_material_entry(ui: &mut Ui, mat: &MaterialEntry, jump: &mut Option<ResourceKey>) {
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
    draw_render_states(ui, mat);
    ui.separator();
    draw_texture_slots(ui, &mat.textures, jump);
    ui.separator();
    draw_constants(ui, &mat.constants);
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

fn draw_render_states(ui: &mut Ui, mat: &MaterialEntry) {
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
            ui.monospace(format!(
                "({:.3}, {:.3}, {:.3}, {:.3})",
                mat.blend_factor[0], mat.blend_factor[1], mat.blend_factor[2], mat.blend_factor[3]
            ));
            draw_color_swatch(ui, mat.blend_factor);
            ui.end_row();
        });
}

fn draw_texture_slots(ui: &mut Ui, textures: &[TextureSlot], jump: &mut Option<ResourceKey>) {
    ui.strong(format!("Texture Slots ({})", textures.len()));
    if textures.is_empty() {
        ui.weak("No texture slots bound");
        return;
    }
    egui::Grid::new("mat_textures")
        .striped(true)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            for slot in textures {
                ui.monospace(&slot.slot);
                if let Some(target) = &slot.jump {
                    if ui.button(format!("Jump -> {}", target.label)).clicked() {
                        *jump = Some(target.key.clone());
                    }
                } else {
                    ui.monospace(&slot.value);
                }
                ui.end_row();
            }
        });
}

fn draw_constants(ui: &mut Ui, constants: &BTreeMap<String, Vec<f32>>) {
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
                ui.monospace(name);
                let formatted: Vec<String> = values.iter().map(|v| format!("{v:.4}")).collect();
                ui.monospace(formatted.join(", "));
                if values.len() == 4
                    && values
                        .iter()
                        .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
                {
                    draw_color_swatch(ui, [values[0], values[1], values[2], values[3]]);
                }
                ui.end_row();
            }
        });
}

fn draw_color_swatch(ui: &mut Ui, rgba: [f32; 4]) {
    let to_u8 = |v: f32| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 0.0..=255.0 before rounding"
        )]
        let byte = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        byte
    };
    let color = Color32::from_rgba_unmultiplied(
        to_u8(rgba[0]),
        to_u8(rgba[1]),
        to_u8(rgba[2]),
        to_u8(rgba[3]),
    );
    let (rect, _) = ui.allocate_exact_size(egui::vec2(24.0, 14.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 2.0, color);
}
