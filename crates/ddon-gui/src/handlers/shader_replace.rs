//! Off-UI-thread HLSL compilation and L1–L3 replacement verification for `rShaderPackage`
//! (`.spkg`) programs in the Shader Inspector.

use super::SelectionKey;
use super::shader::{SpkgProgramRow, decompile_hlsl};
pub use super::shader_replace_fxc::{compile_and_verify_hlsl, discover_fxc_path};
use crate::content::Selected;
use crate::edit::{InterchangeMetadata, IoNotice, key_of_selected};
use crate::export_io;
use crate::state::State;
use crate::ux::{ErrorBanner, Severity};
use ddon_client::shader_package::sm3::canonical::CanonicalVerdict;
use ddon_client::shader_package::sm3::eval::SemanticResult;
use ddon_client::shader_package::sm3::replace::ReplacementReport;
use eframe::egui::{self, ScrollArea, TextEdit, Ui};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::JoinHandle;
use std::time::Duration;

enum FilePickOutcome {
    HlslSource(Result<(PathBuf, String), String>),
    FxcExecutable(PathBuf),
}

/// Identity of the `.spkg` record, program, and compile generation a verification result
/// belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileTargetTag {
    /// Monotonic generation counter from [`ShaderReplaceState`] when compilation started.
    pub compile_gen: u64,
    /// Selected `.spkg` record fingerprint when compilation started (`None` in standalone calls).
    pub selection: Option<SelectionKey>,
    /// Program index inside the `.spkg`.
    pub program_index: usize,
    /// Original program CRC (`0` when not known in standalone calls).
    pub original_crc: u32,
    /// Original program token-stream byte length.
    pub original_len: usize,
}

struct InFlightCompile {
    tag: CompileTargetTag,
    rx: Receiver<Result<VerificationPreview, String>>,
}

/// Verified HLSL compilation output ready to stage into the active `.spkg` record.
#[derive(Debug, Clone)]
pub struct VerificationPreview {
    /// Target program index inside the `.spkg`.
    pub program_index: usize,
    /// Record, program, and generation stamp guarding against stale async completions.
    pub tag: CompileTargetTag,
    /// Target shader profile (e.g. `vs_3_0`, `ps_3_0`).
    pub target: String,
    /// `fxc.exe` switches mapped from the original `CTAB.flags`.
    pub flags_used: Vec<&'static str>,
    /// Compiled SM3 token stream bytes.
    pub compiled_bytes: Vec<u8>,
    /// L1–L3 replacement verification report.
    pub report: ReplacementReport,
}

/// Interactive state for compiling and verifying an HLSL replacement in the `.spkg` inspector.
pub struct ShaderReplaceState {
    /// Whether the inline HLSL replacement panel is open.
    pub open: bool,
    /// Program index currently loaded in the replacement editor.
    pub program_index: Option<usize>,
    /// HLSL entry point function name.
    pub entry: String,
    /// Optional user-configured `fxc.exe` path (empty uses auto-discovery).
    pub fxc_path: String,
    /// Editable HLSL source text.
    pub hlsl_source: String,
    /// Allows applying a compiled shader when L1 ABI verification reports differences.
    pub force_abi_mismatch: bool,
    /// Latest compilation/verification preview or error.
    pub preview: Option<Result<VerificationPreview, String>>,
    compile_gen: u64,
    active_selection: Option<SelectionKey>,
    in_flight: Option<InFlightCompile>,
    worker_handle: Option<JoinHandle<()>>,
    file_pick_rx: Option<Receiver<FilePickOutcome>>,
}

impl Default for ShaderReplaceState {
    fn default() -> Self {
        Self {
            open: false,
            program_index: None,
            entry: "main".to_owned(),
            fxc_path: String::new(),
            hlsl_source: String::new(),
            force_abi_mismatch: false,
            preview: None,
            compile_gen: 0,
            active_selection: None,
            in_flight: None,
            worker_handle: None,
            file_pick_rx: None,
        }
    }
}

impl ShaderReplaceState {
    /// Current monotonic compile generation counter.
    #[must_use]
    pub const fn compile_gen(&self) -> u64 {
        self.compile_gen
    }

    /// Waits for the most recently spawned background compile thread to exit, if any.
    pub fn join_worker(&mut self) {
        if let Some(handle) = self.worker_handle.take() {
            let _ = handle.join();
        }
    }

    /// Drops any in-flight compile job and advances `compile_gen` so stale results are rejected.
    pub fn invalidate_compile(&mut self) {
        self.in_flight = None;
        self.compile_gen = self.compile_gen.wrapping_add(1);
    }

    const fn has_state(&self) -> bool {
        self.open
            || self.program_index.is_some()
            || self.active_selection.is_some()
            || self.preview.is_some()
            || self.in_flight.is_some()
            || self.file_pick_rx.is_some()
    }

    /// Clears replacement state when selection leaves shader packages or changes record.
    pub fn sync_selection(&mut self, selected: Option<&Selected>) {
        let Some(sel) = selected else {
            if self.has_state() {
                self.clear_for_selection();
            }
            return;
        };
        if !matches!(sel.entry.class, "rShaderPackage" | "rShader2") {
            if self.has_state() {
                self.clear_for_selection();
            }
            return;
        }
        let key = SelectionKey::of(sel);
        if let Some(active) = &self.active_selection
            && active != &key
        {
            self.clear_for_selection();
        }
    }

    /// Resets transient replacement state when the selected `.spkg` record changes.
    pub fn clear_for_selection(&mut self) {
        self.open = false;
        self.program_index = None;
        self.active_selection = None;
        self.hlsl_source.clear();
        self.force_abi_mismatch = false;
        self.preview = None;
        self.invalidate_compile();
        self.file_pick_rx = None;
    }

    /// Opens the replacement panel for `row`, seeding it with decompiled HLSL when switching
    /// programs or opening for the first time.
    pub fn open_for_row(&mut self, row: &SpkgProgramRow) {
        self.open = true;
        if self.program_index != Some(row.index) {
            self.program_index = Some(row.index);
            "main".clone_into(&mut self.entry);
            self.hlsl_source = decompile_hlsl(&row.code).unwrap_or_default();
            self.force_abi_mismatch = false;
            self.preview = None;
            self.invalidate_compile();
            self.file_pick_rx = None;
        }
        if self.fxc_path.trim().is_empty() {
            match discover_fxc_path() {
                Ok(Some(found)) => self.fxc_path = found.display().to_string(),
                Ok(None) => {}
                Err(err) => self.preview = Some(Err(err)),
            }
        }
    }

    /// Whether a background `fxc.exe` compile job is currently running.
    #[must_use]
    pub const fn is_compiling(&self) -> bool {
        self.in_flight.is_some()
    }

    /// Polls any pending background compile or file-picker worker, rejecting stale completions.
    pub fn poll(
        &mut self,
        active_selection: Option<&SelectionKey>,
        active_row: Option<&SpkgProgramRow>,
        ctx: &egui::Context,
    ) {
        if let Some(in_flight) = &self.in_flight {
            let expected = active_selection.and_then(|sel| {
                active_row.map(|row| CompileTargetTag {
                    compile_gen: self.compile_gen,
                    selection: Some(sel.clone()),
                    program_index: row.index,
                    original_crc: row.crc,
                    original_len: row.code.len(),
                })
            });
            if expected.as_ref() == Some(&in_flight.tag) {
                match in_flight.rx.try_recv() {
                    Ok(Ok(preview)) => {
                        if preview.tag == in_flight.tag {
                            self.preview = Some(Ok(preview));
                        }
                        self.in_flight = None;
                    }
                    Ok(Err(err)) => {
                        self.preview = Some(Err(err));
                        self.in_flight = None;
                    }
                    Err(TryRecvError::Disconnected) => {
                        self.preview =
                            Some(Err("shader compiler worker stopped unexpectedly".into()));
                        self.in_flight = None;
                    }
                    Err(TryRecvError::Empty) => {
                        ctx.request_repaint_after(Duration::from_millis(50));
                    }
                }
            } else {
                self.in_flight = None;
            }
        }
        if let Some(rx) = &self.file_pick_rx {
            match rx.try_recv() {
                Ok(FilePickOutcome::HlslSource(Ok((_path, text)))) => {
                    self.hlsl_source = text;
                    self.preview = None;
                    self.invalidate_compile();
                    self.file_pick_rx = None;
                }
                Ok(FilePickOutcome::HlslSource(Err(err))) => {
                    self.preview = Some(Err(err));
                    self.invalidate_compile();
                    self.file_pick_rx = None;
                }
                Ok(FilePickOutcome::FxcExecutable(path)) => {
                    self.fxc_path = path.display().to_string();
                    self.file_pick_rx = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.file_pick_rx = None;
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(50));
                }
            }
        }
    }

    /// Spawns off-UI-thread compilation and L1–L3 verification of `self.hlsl_source` against
    /// `row`.
    pub fn start_compile(
        &mut self,
        selection: SelectionKey,
        row: &SpkgProgramRow,
        ctx: &egui::Context,
    ) {
        if self.in_flight.is_some() {
            return;
        }
        self.compile_gen = self.compile_gen.wrapping_add(1);
        self.active_selection = Some(selection.clone());
        let tag = CompileTargetTag {
            compile_gen: self.compile_gen,
            selection: Some(selection),
            program_index: row.index,
            original_crc: row.crc,
            original_len: row.code.len(),
        };
        let worker_tag = tag.clone();
        let source = self.hlsl_source.clone();
        let entry = if self.entry.trim().is_empty() {
            "main".to_owned()
        } else {
            self.entry.trim().to_owned()
        };
        let configured_fxc = self.fxc_path.trim().to_owned();
        let original = row.code.clone();
        let program_index = row.index;
        let (tx, rx) = mpsc::channel();
        let repaint_ctx = ctx.clone();
        self.in_flight = Some(InFlightCompile { tag, rx });
        self.preview = None;
        self.worker_handle = Some(std::thread::spawn(move || {
            let fxc = if configured_fxc.is_empty() {
                None
            } else {
                Some(PathBuf::from(configured_fxc))
            };
            let result =
                compile_and_verify_hlsl(program_index, &original, &source, &entry, fxc.as_deref())
                    .map(|mut preview| {
                        preview.tag = worker_tag;
                        preview
                    });
            let _ = tx.send(result);
            repaint_ctx.request_repaint();
        }));
    }

    fn start_pick_hlsl(&mut self, ctx: &egui::Context) {
        if self.file_pick_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let repaint_ctx = ctx.clone();
        self.file_pick_rx = Some(rx);
        std::thread::spawn(move || {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Load HLSL Shader Source")
                .add_filter("HLSL Source", &["hlsl", "fx", "txt"])
                .pick_file()
            {
                let res = std::fs::read_to_string(&path)
                    .map(|text| (path.clone(), text))
                    .map_err(|err| format!("{}: {err}", path.display()));
                let _ = tx.send(FilePickOutcome::HlslSource(res));
                repaint_ctx.request_repaint();
            }
        });
    }

    fn start_pick_fxc(&mut self, ctx: &egui::Context) {
        if self.file_pick_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let repaint_ctx = ctx.clone();
        self.file_pick_rx = Some(rx);
        std::thread::spawn(move || {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Select fxc.exe Compiler")
                .add_filter("FXC Compiler", &["exe", "cmd", "bat", "sh"])
                .pick_file()
            {
                let _ = tx.send(FilePickOutcome::FxcExecutable(path));
                repaint_ctx.request_repaint();
            }
        });
    }
}

/// Draws the HLSL replacement editor, off-thread compile controls, and L1–L3 verification preview.
pub(super) fn draw_panel(
    ui: &mut Ui,
    state: &mut State,
    active_row: &SpkgProgramRow,
    replace: &mut ShaderReplaceState,
) {
    replace.sync_selection(state.selected.as_ref());
    let active_selection = state.selected.as_ref().map(SelectionKey::of);
    if !replace.open {
        replace.poll(active_selection.as_ref(), Some(active_row), ui.ctx());
        return;
    }
    replace.active_selection.clone_from(&active_selection);
    if replace.program_index != Some(active_row.index) {
        replace.open_for_row(active_row);
    }
    replace.poll(active_selection.as_ref(), Some(active_row), ui.ctx());

    ui.separator();
    egui::Frame::group(ui.style()).show(ui, |ui| {
        draw_header(ui, active_row, replace);
        draw_compiler_controls(ui, active_row, replace);
        draw_source_editor(ui, replace);
        draw_compile_bar(ui, active_selection.as_ref(), active_row, replace);
        draw_preview(ui, state, active_row, replace);
    });
}

fn draw_header(ui: &mut Ui, active_row: &SpkgProgramRow, replace: &mut ShaderReplaceState) {
    ui.horizontal(|ui| {
        ui.strong(format!(
            "Replace Program #{} ({}) with HLSL",
            active_row.index, active_row.target
        ));
        if ui.button("Close").clicked() {
            replace.open = false;
        }
    });
}

fn draw_compiler_controls(
    ui: &mut Ui,
    active_row: &SpkgProgramRow,
    replace: &mut ShaderReplaceState,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Entry");
        ui.add(TextEdit::singleline(&mut replace.entry).desired_width(90.0))
            .accessible_name("HLSL entry point");
        ui.label("fxc.exe");
        ui.add(TextEdit::singleline(&mut replace.fxc_path).desired_width(240.0))
            .accessible_name("fxc.exe path");
        if ui.button("Browse fxc...").clicked() {
            replace.start_pick_fxc(ui.ctx());
        }
        if ui.button("Auto-detect fxc").clicked() {
            match discover_fxc_path() {
                Ok(Some(path)) => replace.fxc_path = path.display().to_string(),
                Ok(None) => replace.fxc_path.clear(),
                Err(err) => {
                    replace.fxc_path.clear();
                    replace.preview = Some(Err(err));
                }
            }
        }
        if ui.button("Load .hlsl...").clicked() {
            replace.start_pick_hlsl(ui.ctx());
        }
        if ui.button("Reset to Decompiled").clicked() {
            replace.hlsl_source = decompile_hlsl(&active_row.code).unwrap_or_default();
            replace.preview = None;
            replace.force_abi_mismatch = false;
            replace.invalidate_compile();
        }
    });
}

fn draw_source_editor(ui: &mut Ui, replace: &mut ShaderReplaceState) {
    ScrollArea::both()
        .id_salt("spkg_hlsl_replace_editor")
        .max_height(220.0)
        .show(ui, |ui| {
            ui.add(
                TextEdit::multiline(&mut replace.hlsl_source)
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .desired_rows(10),
            )
            .accessible_name("Replacement HLSL source");
        });
}

fn draw_compile_bar(
    ui: &mut Ui,
    selection: Option<&SelectionKey>,
    active_row: &SpkgProgramRow,
    replace: &mut ShaderReplaceState,
) {
    let compiling = replace.is_compiling();
    ui.horizontal(|ui| {
        let compile_btn = ui.add_enabled(!compiling, egui::Button::new("Compile & Verify"));
        if compile_btn.clicked()
            && let Some(key) = selection
        {
            replace.start_compile(key.clone(), active_row, ui.ctx());
        }
        if compiling {
            ui.spinner();
            ui.label("Compiling & verifying with fxc...");
        }
    });
}

fn draw_preview(
    ui: &mut Ui,
    state: &mut State,
    active_row: &SpkgProgramRow,
    replace: &mut ShaderReplaceState,
) {
    let Some(outcome) = replace.preview.clone() else {
        return;
    };
    ui.separator();
    ui.strong("Verification Preview");
    let preview = match outcome {
        Ok(preview) => preview,
        Err(why) => {
            ErrorBanner::show(ui, Severity::Error, &why);
            return;
        }
    };
    ui.monospace(format!(
        "Target: {}   Flags: {}",
        preview.target,
        preview.flags_used.join(" ")
    ));
    draw_l1_summary(ui, &preview.report);
    draw_l2_summary(ui, &preview.report.semantic);
    draw_l3_summary(ui, &preview.report);

    let l1_ok = preview.report.l1_passed();
    let target_ok = verify_preview_target(state, active_row, replace, &preview).is_ok();
    ui.horizontal_wrapped(|ui| {
        if !l1_ok {
            ui.checkbox(
                &mut replace.force_abi_mismatch,
                "Force despite ABI mismatch",
            );
        }
        let can_apply = target_ok && (l1_ok || replace.force_abi_mismatch);
        if ui
            .add_enabled(can_apply, egui::Button::new("Apply Replacement"))
            .clicked()
            && apply_replacement(state, active_row, replace, &preview)
        {
            replace.open = false;
            replace.preview = None;
            replace.force_abi_mismatch = false;
        }
    });
}

fn draw_l1_summary(ui: &mut Ui, report: &ReplacementReport) {
    if report.l1_passed() {
        ui.label("L1 ABI: Pass");
        return;
    }
    ErrorBanner::show(
        ui,
        Severity::Warning,
        &format!("L1 ABI: Fail ({} difference(s))", report.abi_diffs.len()),
    );
    if !report.stage_match {
        ui.monospace("  - shader stage mismatch");
    }
    for diff in &report.abi_diffs {
        ui.monospace(format!("  - {diff}"));
    }
}

fn draw_l2_summary(ui: &mut Ui, semantic: &SemanticResult) {
    match semantic {
        SemanticResult::Equivalent {
            cases_run,
            max_abs_err,
            max_rel_err,
            max_ulp,
        } => {
            ui.monospace(format!(
                "L2 Semantic (sm3::eval): Equivalent ({cases_run} quads, max_abs={max_abs_err:.6}, max_rel={max_rel_err:.6}, max_ulp={max_ulp})"
            ));
        }
        SemanticResult::Diverged {
            case_idx,
            lane,
            register,
            component,
            original,
            compiled,
            abs_err,
            ulp,
            reason,
        } => {
            ui.monospace(format!(
                "L2 Semantic (sm3::eval): Diverged (case {case_idx} lane {lane} {register}.{component}: orig={original}, comp={compiled}, abs_err={abs_err}, ulp={ulp} — {reason})"
            ));
        }
    }
}

fn draw_l3_summary(ui: &mut Ui, report: &ReplacementReport) {
    let label = match report.canonical.verdict {
        CanonicalVerdict::ByteIdentical => "byte-identical",
        CanonicalVerdict::InstructionIdentical => "instruction-identical",
        CanonicalVerdict::AbiDiff => "abi-diff",
        CanonicalVerdict::DefLayoutOnly => "def-layout-only",
        CanonicalVerdict::CanonicalEquivalent => "canonical-equivalent",
        CanonicalVerdict::BodyDiffers => "body-differs",
    };
    ui.monospace(format!(
        "L3 Canonical: {label} ({} -> {} instrs, delta {:+})",
        report.canonical.original_body_len,
        report.canonical.compiled_body_len,
        report.canonical.instr_delta
    ));
}

fn verify_preview_target(
    state: &State,
    active_row: &SpkgProgramRow,
    replace: &ShaderReplaceState,
    preview: &VerificationPreview,
) -> Result<(), String> {
    let Some(selected) = state.selected.as_ref() else {
        return Err("no record is selected".to_owned());
    };
    let current_key = SelectionKey::of(selected);
    if preview.tag.compile_gen != replace.compile_gen {
        return Err("shader compilation is stale; re-compile before applying".to_owned());
    }
    if preview.tag.selection.as_ref() != Some(&current_key) {
        return Err("selected record changed since shader verification".to_owned());
    }
    if preview.tag.program_index != active_row.index || preview.program_index != active_row.index {
        return Err("selected program changed since shader verification".to_owned());
    }
    if preview.tag.original_crc != active_row.crc
        || preview.tag.original_len != active_row.code.len()
    {
        return Err("target program bytes changed since shader verification".to_owned());
    }
    Ok(())
}

/// Applies a verified HLSL replacement into `state`'s edit stack if `preview` still matches
/// `active_row`, `replace.compile_gen`, and `state.selected`.
pub fn apply_replacement(
    state: &mut State,
    active_row: &SpkgProgramRow,
    replace: &ShaderReplaceState,
    preview: &VerificationPreview,
) -> bool {
    if let Err(message) = verify_preview_target(state, active_row, replace, preview) {
        state.edits.last_io_notice = Some(IoNotice {
            is_error: true,
            message,
        });
        return false;
    }
    let Some(selected) = state.selected.clone() else {
        state.edits.last_io_notice = Some(IoNotice {
            is_error: true,
            message: "no record is selected".to_owned(),
        });
        return false;
    };
    let original = match &selected.bytes {
        Ok(bytes) => bytes.clone(),
        Err(why) => {
            state.edits.last_io_notice = Some(IoNotice {
                is_error: true,
                message: why.clone(),
            });
            return false;
        }
    };
    let key = key_of_selected(&selected);
    let layout = state.client_build().layout();
    let label_name = format!("program_{}.hlsl", preview.program_index);
    let staged = match export_io::import_shader_replace_bytes(
        key,
        layout,
        &original,
        preview.program_index,
        &label_name,
        &preview.compiled_bytes,
    ) {
        Ok(staged) => staged,
        Err(message) => {
            state.edits.last_io_notice = Some(IoNotice {
                is_error: true,
                message,
            });
            return false;
        }
    };
    let meta = InterchangeMetadata {
        document_name: staged.label,
        sidecar: None,
        notes: Vec::new(),
    };
    match state.stage_raw_edit(staged.key, staged.class, staged.bytes, Some(meta)) {
        Ok(()) => {
            state.edits.last_io_notice = Some(IoNotice {
                is_error: false,
                message: format!(
                    "Staged HLSL replacement for program #{} ({})",
                    preview.program_index, preview.target
                ),
            });
            true
        }
        Err(message) => {
            state.edits.last_io_notice = Some(IoNotice {
                is_error: true,
                message,
            });
            false
        }
    }
}
