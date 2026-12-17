//! Shader package (`rShaderPackage`, `.spkg`) and effect file (`rShader2`, `.mfx`) inspector:
//! program table with stage/target/offset/size, `D3DXSHADER_CONSTANTTABLE`, HLSL decompilation
//! and `ddon_export::shader::translate` WGSL translation tabs, plus `.mfx` technique/pass and
//! render-state browser.

use super::SelectionKey;
use super::shader_replace::{self, ShaderReplaceState};
use crate::content::Selected;
use crate::edit::IoNotice;
use crate::export_io::{self, ExportPayload};
use crate::state::State;
use crate::ui::Request;
use crate::ux::{ErrorBanner, Severity};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::{self as mfx, Effect, ObjectBody, PASS_TYPES, Shader};
use ddon_client::shader_package::program::{self, ConstantTable, Stage};
use ddon_client::shader_package::{ShaderPackage, hlsl};
use eframe::egui::{self, ScrollArea, TextEdit, Ui};
use std::collections::BTreeMap;

/// Active code tab inside the `.spkg` program inspector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CodeTab {
    /// Decompiled HLSL (`ddon_client::shader_package::hlsl::decompile`).
    #[default]
    Hlsl,
    /// Translated WGSL (`ddon_export::shader::translate`).
    Wgsl,
}

/// Summary row for one program inside an `rShaderPackage` (`.spkg`).
#[derive(Debug, Clone)]
pub struct SpkgProgramRow {
    /// Program index across vertex, pixel, and geometry lists.
    pub index: usize,
    /// Shader stage (`Vertex`, `Pixel`, `Geometry`).
    pub stage: Stage,
    /// Target version string (`vs_3_0`, `ps_3_0`, or error note).
    pub target: String,
    /// Byte offset inside the package body.
    pub offset: u64,
    /// Byte length of the program code.
    pub size: usize,
    /// Declared register count from `nDraw::SHADER_CODE`.
    pub regcount: u8,
    /// CRC stored in `nDraw::SHADER_CODE`.
    pub crc: u32,
    /// Parsed `D3DXSHADER_CONSTANTTABLE`, when present.
    pub constants: Option<ConstantTable>,
    /// Raw program bytes for on-demand HLSL and WGSL translation.
    pub code: Vec<u8>,
}

/// Parsed `.spkg` inspector model.
#[derive(Debug, Clone)]
pub struct SpkgInspect {
    /// Effect file shader version stored in header.
    pub shader_version: u32,
    /// Total shader entries in `nDraw::SHADER` list.
    pub shader_count: usize,
    /// Total input layout entries in `ia_list`.
    pub input_count: usize,
    /// All programs listed in vertex -> pixel -> geometry order.
    pub programs: Vec<SpkgProgramRow>,
}

/// Decoded pass inside an `.mfx` technique.
#[derive(Debug, Clone)]
pub struct MfxPassInfo {
    /// Pass index within the technique.
    pub index: usize,
    /// Pass name, when present.
    pub name: String,
    /// Resolved vertex, hull, domain, geometry, pixel, compute function names.
    pub stages: [Option<String>; 6],
    /// Resolved blend state name (or index).
    pub blend: String,
    /// Resolved rasterizer state name (or index).
    pub rasterizer: String,
    /// Resolved depth-stencil state name (or index).
    pub depth_stencil: String,
    /// Pass type name from `PASS_TYPES`, when in range.
    pub pass_type: String,
}

/// Decoded technique inside an `.mfx` effect file.
#[derive(Debug, Clone)]
pub struct MfxTechniqueInfo {
    /// Object index in `Effect::objects`.
    pub object_index: usize,
    /// Technique name.
    pub name: String,
    /// Whether `segmentation` bit is set.
    pub segmentation: bool,
    /// Technique passes.
    pub passes: Vec<MfxPassInfo>,
}

/// Parsed `.mfx` inspector model.
#[derive(Debug, Clone)]
pub struct MfxInspect {
    /// Shader version word.
    pub shader_version: u32,
    /// Object kind histogram.
    pub kinds: BTreeMap<String, usize>,
    /// All techniques with their passes.
    pub techniques: Vec<MfxTechniqueInfo>,
    /// Constant buffer summaries `(name, word_count, variable_names)`.
    pub cbuffers: Vec<(String, usize, Vec<String>)>,
    /// Total non-null objects in the effect table.
    pub object_count: usize,
}

/// Parsed shader inspector payload.
#[derive(Debug, Clone)]
pub enum ShaderInspect {
    /// `rShaderPackage` (`.spkg`).
    Package(SpkgInspect),
    /// `rShader2` (`.mfx`).
    Effect(MfxInspect),
}

/// Parses an `rShaderPackage` (`.spkg`) into [`SpkgInspect`].
///
/// # Errors
///
/// Returns an explanation if the file does not read or is an unsupported version.
pub fn parse_spkg(bytes: &[u8]) -> Result<SpkgInspect, String> {
    let package = ShaderPackage::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let Some(v36) = package.package() else {
        return Err("shader package version has no layout here".to_owned());
    };
    let mut programs = Vec::new();
    for listed in v36.listed() {
        let code = &listed.program.code;
        let (target, constants) = match program::read_token_stream(code) {
            Ok(stream) => (stream.version.to_string(), stream.constants),
            Err(_) => (format!("{}_raw", listed.stage.short()), None),
        };
        programs.push(SpkgProgramRow {
            index: listed.index,
            stage: listed.stage,
            target,
            offset: listed.offset,
            size: code.len(),
            regcount: listed.program.regcount,
            crc: listed.program.crc,
            constants,
            code: code.clone(),
        });
    }
    Ok(SpkgInspect {
        shader_version: package.shader_version,
        shader_count: v36.shaders.len(),
        input_count: v36.inputs.len(),
        programs,
    })
}

/// Decompiles `code` to HLSL using `ddon_client::shader_package::hlsl::decompile`.
///
/// # Errors
///
/// Returns the decompiler's refusal message.
pub fn decompile_hlsl(code: &[u8]) -> Result<String, String> {
    hlsl::decompile(code).map_err(|error| error.to_string())
}

/// Translates `code` (a Direct3D 9 SM3 token stream) to validated WGSL via
/// `ddon_export::shader::translate`.
///
/// # Errors
///
/// Returns the translator or validator refusal message.
pub fn translate_wgsl(code: &[u8]) -> Result<String, String> {
    let translated = ddon_export::shader::translate(code).map_err(|error| error.to_string())?;
    translated.wgsl().map_err(|error| error.to_string())
}

/// Parses an `rShader2` (`.mfx`) effect file into [`MfxInspect`].
///
/// # Errors
///
/// Returns an explanation if the file does not read or is an unsupported version.
pub fn parse_mfx(bytes: &[u8]) -> Result<MfxInspect, String> {
    let shader = Shader::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let Some(effect) = shader.effect() else {
        return Err("effect file version has no layout here".to_owned());
    };
    Ok(inspect_effect(effect))
}

fn inspect_effect(effect: &Effect) -> MfxInspect {
    let kinds: BTreeMap<String, usize> = effect
        .kinds()
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect();
    let mut techniques = Vec::new();
    let mut cbuffers = Vec::new();
    let mut object_count = 0;
    for (idx, slot) in effect.objects.iter().enumerate() {
        let Some(obj) = slot.as_ref() else {
            continue;
        };
        object_count += 1;
        let name = obj.name.as_ref().map_or_else(
            || format!("object_{idx}"),
            |t| String::from_utf8_lossy(t.as_bytes()).into_owned(),
        );
        match &obj.body {
            ObjectBody::Technique(tech) => {
                let passes = tech
                    .passes
                    .iter()
                    .enumerate()
                    .map(|(p_idx, tp)| decode_pass(effect, p_idx, tp))
                    .collect();
                techniques.push(MfxTechniqueInfo {
                    object_index: idx,
                    name,
                    segmentation: tech.segmentation,
                    passes,
                });
            }
            ObjectBody::ConstantBuffer(cb) => {
                let vars = cb
                    .variables
                    .iter()
                    .map(|v| {
                        v.name.as_ref().map_or_else(
                            || "<unnamed>".to_owned(),
                            |t| String::from_utf8_lossy(t.as_bytes()).into_owned(),
                        )
                    })
                    .collect();
                cbuffers.push((name, cb.initial_values.len(), vars));
            }
            _ if obj.kind == mfx::TECHNIQUE => {
                if let Ok(raw_passes) = obj.passes() {
                    let passes = raw_passes
                        .into_iter()
                        .enumerate()
                        .map(|(p_idx, pass)| decode_raw_pass(effect, p_idx, &pass, None))
                        .collect();
                    techniques.push(MfxTechniqueInfo {
                        object_index: idx,
                        name,
                        segmentation: false,
                        passes,
                    });
                }
            }
            _ => {}
        }
    }
    MfxInspect {
        shader_version: effect.shader_version,
        kinds,
        techniques,
        cbuffers,
        object_count,
    }
}

fn decode_pass(effect: &Effect, index: usize, tp: &mfx::TechniquePass) -> MfxPassInfo {
    let name = tp
        .name
        .as_ref()
        .map(|t| String::from_utf8_lossy(t.as_bytes()).into_owned());
    decode_raw_pass(effect, index, &tp.pass, name)
}

fn decode_raw_pass(
    effect: &Effect,
    index: usize,
    pass: &mfx::Pass,
    name: Option<String>,
) -> MfxPassInfo {
    let stage_names = pass.stages().map(|handle| {
        if handle == 0 {
            None
        } else {
            Some(resolve_handle_name(effect, handle))
        }
    });
    let blend_idx = (pass.states & 0x3ff) as usize;
    let rast_idx = ((pass.states >> 10) & 0x3ff) as usize;
    let ds_idx = ((pass.states >> 20) & 0xfff) as usize;
    let name_or = |slot: usize, label: &str| {
        effect
            .object(slot)
            .and_then(|o| o.name.as_ref())
            .map_or_else(
                || format!("{label} #{slot}"),
                |t| String::from_utf8_lossy(t.as_bytes()).into_owned(),
            )
    };
    let pass_type = PASS_TYPES
        .get(usize::from(pass.technique))
        .map_or_else(|| format!("pass {}", pass.technique), |s| (*s).to_owned());
    MfxPassInfo {
        index,
        name: name.unwrap_or_else(|| format!("Pass {index}")),
        stages: stage_names,
        blend: name_or(blend_idx, "blend"),
        rasterizer: name_or(rast_idx, "rasterizer"),
        depth_stencil: name_or(ds_idx, "depth_stencil"),
        pass_type,
    }
}

fn resolve_handle_name(effect: &Effect, handle: u32) -> String {
    let obj = effect
        .object_by_handle(handle)
        .ok()
        .or_else(|| effect.object((handle & 0xfff) as usize));
    obj.and_then(|o| o.name.as_ref()).map_or_else(
        || format!("0x{handle:08x}"),
        |t| String::from_utf8_lossy(t.as_bytes()).into_owned(),
    )
}

/// Interactive state for the shader inspector.
#[derive(Default)]
pub struct ShaderState {
    key: Option<SelectionKey>,
    /// Parsed shader payload or refusal.
    pub parsed: Option<Result<ShaderInspect, String>>,
    /// Filter query for `.spkg` programs or `.mfx` techniques.
    pub filter: String,
    /// Optional stage filter for `.spkg` (`None` = all stages).
    pub stage_filter: Option<Stage>,
    /// Selected `.spkg` program index.
    pub selected_program: usize,
    /// Active code view (`HLSL` or `WGSL`).
    pub code_tab: CodeTab,
    /// Cached HLSL/WGSL translation for the selected `.spkg` program.
    cached_code: Option<CachedShaderCode>,
    /// Interactive HLSL compile & replacement preview state.
    pub replace: ShaderReplaceState,
    /// Selected `.mfx` technique index.
    pub selected_technique: usize,
}

#[derive(Debug, Clone)]
struct CachedShaderCode {
    index: usize,
    hlsl: Result<String, String>,
    wgsl: Result<String, String>,
}

impl ShaderState {
    /// Ensures the cached shader model matches `selected`.
    pub fn ensure(&mut self, selected: &Selected) {
        let key = SelectionKey::of(selected);
        if self.key.as_ref() == Some(&key) && self.parsed.is_some() {
            return;
        }
        let parsed = match &selected.bytes {
            Err(why) => Err(why.clone()),
            Ok(bytes) => match selected.entry.class {
                "rShaderPackage" => parse_spkg(bytes).map(ShaderInspect::Package),
                "rShader2" => parse_mfx(bytes).map(ShaderInspect::Effect),
                other => Err(format!("unsupported shader class {other}")),
            },
        };
        self.key = Some(key);
        self.parsed = Some(parsed);
        self.selected_program = 0;
        self.selected_technique = 0;
        self.cached_code = None;
        self.replace.clear_for_selection();
    }

    fn code_for<'a>(
        &'a mut self,
        row: &SpkgProgramRow,
    ) -> (&'a Result<String, String>, &'a Result<String, String>) {
        let needs_build = self
            .cached_code
            .as_ref()
            .is_none_or(|cached| cached.index != row.index);
        if needs_build {
            let hlsl = decompile_hlsl(&row.code);
            let wgsl = translate_wgsl(&row.code);
            self.cached_code = Some(CachedShaderCode {
                index: row.index,
                hlsl,
                wgsl,
            });
        }
        match self.cached_code.as_ref() {
            Some(cached) => (&cached.hlsl, &cached.wgsl),
            None => unreachable_fallback(),
        }
    }
}

fn unreachable_fallback() -> (
    &'static Result<String, String>,
    &'static Result<String, String>,
) {
    static EMPTY: std::sync::LazyLock<Result<String, String>> =
        std::sync::LazyLock::new(|| Err("no shader program selected".to_owned()));
    (&EMPTY, &EMPTY)
}

/// Draws the shader inspector pane for `rShaderPackage` or `rShader2`.
pub fn tab(
    state: &mut State,
    shader_state: &mut ShaderState,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
    let Some(selected) = state.selected.clone() else {
        ui.label("No record selected");
        return;
    };
    shader_state.ensure(&selected);
    let parsed = match &shader_state.parsed {
        None => return drop(ui.spinner()),
        Some(Err(why)) => {
            ErrorBanner::show(ui, Severity::Error, &format!("Shader refused: {why}"));
            return;
        }
        Some(Ok(parsed)) => parsed.clone(),
    };
    match parsed {
        ShaderInspect::Package(spkg) => draw_spkg(ui, state, request, &spkg, shader_state),
        ShaderInspect::Effect(mfx) => draw_mfx(ui, &mfx, shader_state),
    }
}

fn draw_spkg(
    ui: &mut Ui,
    state: &mut State,
    request: &mut Option<Request>,
    spkg: &SpkgInspect,
    shader_state: &mut ShaderState,
) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!(
            "rShaderPackage (version {:#x}): {} programs, {} shaders, {} input layouts",
            spkg.shader_version,
            spkg.programs.len(),
            spkg.shader_count,
            spkg.input_count
        ));
        ui.separator();
        ui.selectable_value(&mut shader_state.stage_filter, None, "All");
        ui.selectable_value(&mut shader_state.stage_filter, Some(Stage::Vertex), "VS");
        ui.selectable_value(&mut shader_state.stage_filter, Some(Stage::Pixel), "PS");
        ui.selectable_value(&mut shader_state.stage_filter, Some(Stage::Geometry), "GS");
        ui.label("Filter");
        ui.add(TextEdit::singleline(&mut shader_state.filter).desired_width(140.0))
            .accessible_name("Shader filter");
    });
    let active_idx = spkg
        .programs
        .iter()
        .find(|row| row.index == shader_state.selected_program)
        .map(|row| row.index);
    let q = shader_state.filter.trim().to_lowercase();
    let filtered: Vec<&SpkgProgramRow> = spkg
        .programs
        .iter()
        .filter(|row| {
            shader_state
                .stage_filter
                .is_none_or(|stage| row.stage == stage)
                && (q.is_empty()
                    || row.target.to_lowercase().contains(&q)
                    || row.index.to_string().contains(&q)
                    || format!("{:#x}", row.crc).contains(&q))
        })
        .collect();
    let current_row = active_idx
        .and_then(|idx| spkg.programs.iter().find(|row| row.index == idx))
        .or_else(|| filtered.first().copied());
    spkg_package_actions(
        ui,
        state,
        shader_state.selected_program,
        current_row,
        &mut shader_state.replace,
        request,
    );
    ui.separator();
    draw_spkg_program_table(ui, &filtered, &mut shader_state.selected_program);
    ui.separator();
    let Some(active_row) = spkg
        .programs
        .iter()
        .find(|row| row.index == shader_state.selected_program)
        .or_else(|| filtered.first().copied())
    else {
        ui.label("No matching shader program");
        return;
    };
    shader_replace::draw_panel(ui, state, active_row, &mut shader_state.replace);
    if let Some(ctab) = &active_row.constants {
        draw_ctab(ui, ctab);
    } else {
        ui.weak("No D3DXSHADER_CONSTANTTABLE comment in this program");
    }
    ui.separator();
    draw_spkg_source(ui, active_row, shader_state);
}

fn spkg_package_actions(
    ui: &mut Ui,
    state: &mut State,
    selected_program: usize,
    active_row: Option<&SpkgProgramRow>,
    replace: &mut ShaderReplaceState,
    request: &mut Option<Request>,
) {
    let mut export = None;
    let mut import = None;
    ui.horizontal_wrapped(|ui| {
        if ui.button("Extract Programs...").clicked() {
            export = Some(export_io::export_shader_package_programs(state));
        }
        if ui.button("Replace Program...").clicked() {
            import = Some(export_io::prepare_shader_replace(state, selected_program));
        }
        if ui
            .add_enabled(
                active_row.is_some(),
                egui::Button::new("Replace with HLSL..."),
            )
            .clicked()
            && let Some(row) = active_row
        {
            replace.open_for_row(row);
        }
        if ui
            .add_enabled(active_row.is_some(), egui::Button::new("Save HLSL..."))
            .clicked()
            && let Some(row) = active_row
        {
            export = Some(
                decompile_hlsl(&row.code).map(|source| ExportPayload::SingleFile {
                    title: "Save Program HLSL".to_owned(),
                    default_name: format!("{:04}_{}.hlsl", row.index, row.stage.short()),
                    filter_name: "HLSL Shader (*.hlsl)".to_owned(),
                    extensions: vec!["hlsl".to_owned()],
                    bytes: source.into_bytes(),
                    sidecars: BTreeMap::new(),
                }),
            );
        }
        if ui.button("Pack Folder...").clicked() {
            import = Some(export_io::prepare_shader_pack(state));
        }
    });
    if let Some(result) = export {
        match result {
            Ok(payload) => *request = Some(Request::Export(payload)),
            Err(message) => {
                state.edits.last_io_notice = Some(IoNotice {
                    is_error: true,
                    message,
                });
            }
        }
    }
    if let Some(result) = import {
        match result {
            Ok(req) => *request = Some(Request::Import(req)),
            Err(message) => {
                state.edits.last_io_notice = Some(IoNotice {
                    is_error: true,
                    message,
                });
            }
        }
    }
}

fn draw_spkg_program_table(ui: &mut Ui, filtered: &[&SpkgProgramRow], selected: &mut usize) {
    ScrollArea::vertical()
        .id_salt("spkg_programs")
        .max_height(180.0)
        .show(ui, |ui| {
            egui::Grid::new("spkg_program_table")
                .striped(true)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    for head in ["Index", "Stage", "Target", "Offset", "Size", "Regs", "CTAB"] {
                        ui.strong(head);
                    }
                    ui.end_row();
                    for row in filtered {
                        let active = *selected == row.index;
                        if ui
                            .selectable_label(active, format!("#{}", row.index))
                            .clicked()
                        {
                            *selected = row.index;
                        }
                        ui.label(row.stage.to_string());
                        ui.monospace(&row.target);
                        ui.monospace(format!("{:#x}", row.offset));
                        ui.monospace(format!("{} B", row.size));
                        ui.monospace(row.regcount.to_string());
                        let ctab_count = row.constants.as_ref().map_or(0, |c| c.constants.len());
                        ui.monospace(ctab_count.to_string());
                        ui.end_row();
                    }
                });
        });
}

fn draw_spkg_source(ui: &mut Ui, active_row: &SpkgProgramRow, shader_state: &mut ShaderState) {
    let active_tab = &mut shader_state.code_tab;
    ui.horizontal(|ui| {
        ui.selectable_value(active_tab, CodeTab::Hlsl, "HLSL");
        ui.selectable_value(active_tab, CodeTab::Wgsl, "WGSL");
    });
    let chosen_tab = shader_state.code_tab;
    let (hlsl_res, wgsl_res) = shader_state.code_for(active_row);
    let shown = match chosen_tab {
        CodeTab::Hlsl => hlsl_res,
        CodeTab::Wgsl => wgsl_res,
    };
    match shown {
        Ok(source) => {
            let mut copy = source.clone();
            if ui.button("Copy shader source").clicked() {
                ui.ctx().copy_text(copy.clone());
            }
            ScrollArea::both().id_salt("spkg_source").show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut copy)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .interactive(false),
                );
            });
        }
        Err(why) => {
            ErrorBanner::show(
                ui,
                Severity::Warning,
                &format!("Translation refused: {why}"),
            );
        }
    }
}

fn draw_ctab(ui: &mut Ui, ctab: &ConstantTable) {
    ui.collapsing(
        format!(
            "D3DXSHADER_CONSTANTTABLE ({} constants, target {}, creator {})",
            ctab.constants.len(),
            ctab.target,
            ctab.creator
        ),
        |ui| {
            ui.monospace(format!("Flags: {:#x}", ctab.flags));
            ScrollArea::vertical()
                .id_salt("spkg_ctab_scroll")
                .max_height(150.0)
                .show(ui, |ui| {
                    egui::Grid::new("spkg_ctab_grid")
                        .striped(true)
                        .spacing([10.0, 3.0])
                        .show(ui, |ui| {
                            for head in ["Name", "RegSet", "Index", "Count", "Type", "Shape"] {
                                ui.strong(head);
                            }
                            ui.end_row();
                            for c in &ctab.constants {
                                ui.monospace(&c.name);
                                ui.monospace(format!("{:?}", c.register_set));
                                ui.monospace(c.index.to_string());
                                ui.monospace(c.count.to_string());
                                ui.monospace(format!(
                                    "{:?}/{:?}",
                                    c.type_info.class, c.type_info.kind
                                ));
                                ui.monospace(format!(
                                    "{}x{} [{}]",
                                    c.type_info.rows, c.type_info.columns, c.type_info.elements
                                ));
                                ui.end_row();
                            }
                        });
                });
        },
    );
}

fn draw_mfx(ui: &mut Ui, mfx: &MfxInspect, shader_state: &mut ShaderState) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!(
            "rShader2 (version {:#x}): {} objects, {} techniques, {} cbuffers",
            mfx.shader_version,
            mfx.object_count,
            mfx.techniques.len(),
            mfx.cbuffers.len()
        ));
        ui.separator();
        ui.label("Filter");
        ui.add(TextEdit::singleline(&mut shader_state.filter).desired_width(180.0))
            .accessible_name("Technique filter");
    });
    ui.horizontal_wrapped(|ui| {
        for (kind, count) in &mfx.kinds {
            ui.weak(format!("{kind}: {count}"));
        }
    });
    ui.separator();
    let q = shader_state.filter.trim().to_lowercase();
    let matching: Vec<(usize, &MfxTechniqueInfo)> = mfx
        .techniques
        .iter()
        .enumerate()
        .filter(|(_, tech)| q.is_empty() || tech.name.to_lowercase().contains(&q))
        .collect();
    ScrollArea::vertical()
        .id_salt("mfx_techniques")
        .max_height(180.0)
        .show(ui, |ui| {
            for &(idx, tech) in &matching {
                let label = format!(
                    "{} ({} passes{})",
                    tech.name,
                    tech.passes.len(),
                    if tech.segmentation { ", segmented" } else { "" }
                );
                if ui
                    .selectable_label(shader_state.selected_technique == idx, label)
                    .clicked()
                {
                    shader_state.selected_technique = idx;
                }
            }
        });
    ui.separator();
    if let Some(tech) = mfx
        .techniques
        .get(shader_state.selected_technique)
        .or_else(|| matching.first().map(|(_, t)| *t))
    {
        draw_mfx_technique_passes(ui, tech);
    }
    if !mfx.cbuffers.is_empty() {
        ui.separator();
        ui.collapsing(format!("Constant Buffers ({})", mfx.cbuffers.len()), |ui| {
            for (name, words, vars) in &mfx.cbuffers {
                ui.label(format!("{name} ({words} words): {}", vars.join(", ")));
            }
        });
    }
}

fn draw_mfx_technique_passes(ui: &mut Ui, tech: &MfxTechniqueInfo) {
    ui.strong(format!(
        "Technique: {} (object #{})",
        tech.name, tech.object_index
    ));
    ScrollArea::both().id_salt("mfx_passes").show(ui, |ui| {
        egui::Grid::new("mfx_pass_grid")
            .striped(true)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                for head in [
                    "Pass",
                    "Type",
                    "VS",
                    "PS",
                    "Blend",
                    "Rasterizer",
                    "DepthStencil",
                ] {
                    ui.strong(head);
                }
                ui.end_row();
                for pass in &tech.passes {
                    ui.monospace(&pass.name);
                    ui.monospace(&pass.pass_type);
                    ui.monospace(pass.stages[0].as_deref().unwrap_or("-"));
                    ui.monospace(pass.stages[4].as_deref().unwrap_or("-"));
                    ui.monospace(&pass.blend);
                    ui.monospace(&pass.rasterizer);
                    ui.monospace(&pass.depth_stencil);
                    ui.end_row();
                }
            });
    });
}
