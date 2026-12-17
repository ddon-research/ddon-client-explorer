//! Shader package (`rShaderPackage`, `.spkg`) and effect file (`rShader2`, `.mfx`) inspector:
//! program table with stage/target/offset/size, `D3DXSHADER_CONSTANTTABLE`, HLSL decompilation
//! and `ddon_export::shader::translate` WGSL translation tabs, plus `.mfx` technique/pass and
//! render-state browser.

use super::SelectionKey;
use super::shader_diag::ShaderDiagCache;
use super::shader_mfx::draw_mfx;
pub use super::shader_mfx::{MfxInspect, MfxPassInfo, MfxTechniqueInfo, parse_mfx};
use super::shader_replace::{self, ShaderReplaceState};
use super::shader_reverse::{
    ShaderReverseState, decompile_program_hlsl, draw_ctab, draw_reverse_panel, draw_spkg_source,
};
use crate::content::{Records, Selected};
use crate::edit::IoNotice;
use crate::export_io::{self, ExportPayload};
use crate::state::State;
use crate::ui::Request;
use crate::ux::{ErrorBanner, Severity};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::Effect;
use ddon_client::shader_package::program::{self, ConstantTable, Stage};
use ddon_client::shader_package::{Package, PackageData, ShaderPackage, hlsl};
use eframe::egui::{self, ScrollArea, TextEdit, Ui};
use std::collections::BTreeMap;
use std::sync::Arc;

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
    /// Underlying v36 shader package used for `.mfx` input-layout enrichment and reverse-mapping.
    pub package: Arc<Package>,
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
    let shader_version = package.shader_version;
    let PackageData::V36(v36) = package.data else {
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
        shader_version,
        shader_count: v36.shaders.len(),
        input_count: v36.inputs.len(),
        programs,
        package: Arc::new(v36),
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
    pending_program: Option<PendingProgramTarget>,
    /// Active code view (`HLSL` or `WGSL`).
    pub code_tab: CodeTab,
    /// Cached HLSL/WGSL translation for the selected `.spkg` program.
    cached_code: Option<CachedShaderCode>,
    /// Cached `.mfx` reverse-mapping report.
    pub reverse: ShaderReverseState,
    /// Cached `rMaterial` shader diagnostics.
    pub mrl_diag_cache: ShaderDiagCache,
    /// Interactive HLSL compile & replacement preview state.
    pub replace: ShaderReplaceState,
    /// Selected `.mfx` technique index.
    pub selected_technique: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingProgramTarget {
    archive: String,
    path: String,
    program_index: usize,
}

#[derive(Debug, Clone)]
struct CachedShaderCode {
    key: Option<SelectionKey>,
    index: usize,
    effect_gen: Option<u64>,
    hlsl: Result<String, String>,
    wgsl: Result<String, String>,
}

impl ShaderState {
    /// Selects `program_index` in the `.spkg` Inspector, clearing active filters and scoping
    /// any deferred jump to `target` `(archive, path)` so switching packages cancels it.
    pub fn open_program_in_spkg(&mut self, target: Option<(String, String)>, program_index: usize) {
        self.filter.clear();
        self.stage_filter = None;
        if let Some((archive, path)) = target {
            self.selected_program = program_index;
            self.pending_program = Some(PendingProgramTarget {
                archive,
                path,
                program_index,
            });
        } else {
            self.selected_program = program_index;
            self.pending_program = None;
        }
    }

    /// Drops any pending `.spkg` program jump when a different record finishes loading.
    pub fn sync_pending_program(&mut self, selected: Option<&Selected>) {
        let Some(selected) = selected else {
            return;
        };
        if let Some(pending) = &self.pending_program
            && (pending.archive != selected.archive || pending.path != selected.entry.path)
        {
            self.pending_program = None;
        }
    }

    /// Ensures the cached shader model matches `selected`.
    pub fn ensure(&mut self, selected: &Selected) {
        let key = SelectionKey::of(selected);
        let matched_pending = self
            .pending_program
            .take()
            .filter(|p| p.archive == selected.archive && p.path == selected.entry.path)
            .map(|p| p.program_index);
        if self.key.as_ref() == Some(&key) && self.parsed.is_some() {
            if let Some(program_index) = matched_pending {
                self.selected_program = program_index;
            }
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
        self.selected_program = if selected.entry.class == "rShaderPackage" {
            matched_pending.unwrap_or(0)
        } else {
            0
        };
        self.selected_technique = 0;
        self.cached_code = None;
        self.reverse.clear();
        self.replace.clear_for_selection();
    }

    pub(super) fn code_for<'a>(
        &'a mut self,
        row: &SpkgProgramRow,
        package: &Package,
        effect: Option<&Effect>,
        effect_gen: Option<u64>,
    ) -> (&'a Result<String, String>, &'a Result<String, String>) {
        let current_key = self.key.as_ref();
        let needs_build = self.cached_code.as_ref().is_none_or(|cached| {
            cached.key.as_ref() != current_key
                || cached.index != row.index
                || cached.effect_gen != effect_gen
        });
        if needs_build {
            let hlsl = decompile_program_hlsl(&row.code, row.index, row.stage, package, effect);
            let wgsl = translate_wgsl(&row.code);
            self.cached_code = Some(CachedShaderCode {
                key: self.key.clone(),
                index: row.index,
                effect_gen,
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
    let records = state.records.clone();
    let effect_arc = records.as_ref().and_then(Records::effect_arc);
    let effect_gen = records.as_ref().and_then(Records::effect_id);
    match parsed {
        ShaderInspect::Package(spkg) => {
            let fx = effect_arc.as_ref().zip(effect_gen);
            draw_spkg(ui, state, request, &spkg, fx, shader_state);
        }
        ShaderInspect::Effect(mfx) => draw_mfx(ui, &mfx, shader_state),
    }
}

fn draw_spkg_toolbar(ui: &mut Ui, spkg: &SpkgInspect, shader_state: &mut ShaderState) {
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
}

fn draw_spkg(
    ui: &mut Ui,
    state: &mut State,
    request: &mut Option<Request>,
    spkg: &SpkgInspect,
    effect: Option<(&Arc<Effect>, u64)>,
    shader_state: &mut ShaderState,
) {
    let effect_ref = effect.map(|(fx, _)| fx.as_ref());
    let effect_gen = effect.map(|(_, gen_id)| gen_id);
    draw_spkg_toolbar(ui, spkg, shader_state);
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
        &spkg.package,
        effect_ref,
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
    draw_reverse_panel(
        ui,
        shader_state.key.as_ref(),
        active_row.index,
        &spkg.package,
        effect,
        &mut shader_state.reverse,
    );
    ui.separator();
    draw_spkg_source(
        ui,
        active_row,
        &spkg.package,
        effect_ref,
        effect_gen,
        shader_state,
    );
}

#[expect(
    clippy::too_many_arguments,
    reason = "package action toolbar reads active row, package, effect, and mutable UI state"
)]
fn spkg_package_actions(
    ui: &mut Ui,
    state: &mut State,
    selected_program: usize,
    active_row: Option<&SpkgProgramRow>,
    package: &Package,
    effect: Option<&Effect>,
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
                decompile_program_hlsl(&row.code, row.index, row.stage, package, effect).map(
                    |source| ExportPayload::SingleFile {
                        title: "Save Program HLSL".to_owned(),
                        default_name: format!("{:04}_{}.hlsl", row.index, row.stage.short()),
                        filter_name: "HLSL Shader (*.hlsl)".to_owned(),
                        extensions: vec!["hlsl".to_owned()],
                        bytes: source.into_bytes(),
                        sidecars: BTreeMap::new(),
                    },
                ),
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
