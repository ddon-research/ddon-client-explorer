//! Reverse-mapping panel (`ddon_client::shader_reverse`) and `.mfx`-enriched HLSL
//! decompilation helpers for the `rShaderPackage` (`.spkg`) Inspector.

use super::SelectionKey;
use super::shader::{CodeTab, ShaderState, SpkgProgramRow};
use crate::ux::{ErrorBanner, Severity};
use ddon_client::shader::{Effect, InputLayout, ObjectBody};
use ddon_client::shader_package::program::{ConstantTable, Stage};
use ddon_client::shader_package::{Package, hlsl};
use ddon_client::shader_reverse::{ReverseReport, reverse_map};
use eframe::egui::{self, ScrollArea, TextEdit, Ui};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::JoinHandle;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReverseCacheKey {
    key: Option<SelectionKey>,
    effect_gen: Option<u64>,
}

struct CachedReverse {
    cache_key: ReverseCacheKey,
    report: ReverseReport,
}

struct InFlightReverse {
    cache_key: ReverseCacheKey,
    cancelled: Arc<AtomicBool>,
    rx: Receiver<ReverseReport>,
    handle: Option<JoinHandle<()>>,
}

/// Cached `.spkg` -> `.mfx` reverse-mapping report for the active Shader Inspector selection.
#[derive(Default)]
pub struct ShaderReverseState {
    cached: Option<CachedReverse>,
    in_flight: Option<InFlightReverse>,
}

impl ShaderReverseState {
    /// Clears any cached reverse-mapping report and cancels any in-flight computation.
    pub fn clear(&mut self) {
        self.cached = None;
        if let Some(in_flight) = self.in_flight.take() {
            in_flight.cancelled.store(true, Ordering::Release);
        }
    }

    /// Whether a background `reverse_map` calculation is currently in flight.
    #[must_use]
    pub const fn is_computing(&self) -> bool {
        self.in_flight.is_some()
    }

    /// Joins the active background worker thread if one is running (test synchronization helper).
    pub fn join_worker(&mut self) {
        if let Some(in_flight) = self.in_flight.as_mut()
            && let Some(handle) = in_flight.handle.take()
        {
            let _ = handle.join();
        }
    }

    fn report_or_spawn(
        &mut self,
        ctx: &egui::Context,
        key: Option<&SelectionKey>,
        package: &Arc<Package>,
        effect: &Arc<Effect>,
        effect_gen: Option<u64>,
    ) -> Option<&ReverseReport> {
        let target_key = ReverseCacheKey {
            key: key.cloned(),
            effect_gen,
        };
        if self
            .cached
            .as_ref()
            .is_some_and(|c| c.cache_key == target_key)
        {
            return self.cached.as_ref().map(|c| &c.report);
        }
        if let Some(in_flight) = self.in_flight.as_ref() {
            if in_flight.cache_key == target_key {
                match in_flight.rx.try_recv() {
                    Ok(report) => {
                        self.cached = Some(CachedReverse {
                            cache_key: target_key,
                            report,
                        });
                        self.in_flight = None;
                        return self.cached.as_ref().map(|c| &c.report);
                    }
                    Err(TryRecvError::Empty) => {
                        ctx.request_repaint_after(Duration::from_millis(50));
                        return None;
                    }
                    Err(TryRecvError::Disconnected) => {
                        self.in_flight = None;
                    }
                }
            } else if let Some(stale) = self.in_flight.take() {
                stale.cancelled.store(true, Ordering::Release);
            }
        }

        let (tx, rx) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancelled);
        let fx = Arc::clone(effect);
        let pkg = Arc::clone(package);
        let repaint_ctx = ctx.clone();
        let handle = std::thread::spawn(move || {
            if cancel_worker.load(Ordering::Acquire) {
                return;
            }
            let report = reverse_map(&fx, &pkg, 3);
            if !cancel_worker.load(Ordering::Acquire) {
                let _ = tx.send(report);
                repaint_ctx.request_repaint();
            }
        });
        self.in_flight = Some(InFlightReverse {
            cache_key: target_key,
            cancelled,
            rx,
            handle: Some(handle),
        });
        ctx.request_repaint_after(Duration::from_millis(50));
        None
    }
}

/// Decompiles `code` to HLSL, enriching with `.mfx` constant-buffer/sampler/input-layout
/// annotations when `effect` is available.
///
/// # Errors
///
/// Returns the decompiler's refusal message.
pub fn decompile_program_hlsl(
    code: &[u8],
    program_index: usize,
    stage: Stage,
    package: &Package,
    effect: Option<&Effect>,
) -> Result<String, String> {
    let Some(fx) = effect else {
        return hlsl::decompile(code).map_err(|error| error.to_string());
    };
    let input_layouts = if stage == Stage::Vertex {
        collect_vs_input_layouts(package, fx, program_index)
    } else {
        Vec::new()
    };
    hlsl::decompile_with_effect(code, fx, &input_layouts).map_err(|error| error.to_string())
}

fn collect_vs_input_layouts<'e>(
    package: &Package,
    effect: &'e Effect,
    vs_index: usize,
) -> Vec<&'e InputLayout> {
    let mut resolved: BTreeMap<u32, Option<(usize, &'e InputLayout)>> = BTreeMap::new();
    let mut seen_obj = BTreeSet::new();
    let mut layouts = Vec::new();
    for shader in &package.shaders {
        if usize::try_from(shader.pvs.0).ok() != Some(vs_index) {
            continue;
        }
        let Ok(playout_idx) = usize::try_from(shader.playout.0) else {
            continue;
        };
        let Some(shader_input) = package.inputs.get(playout_idx) else {
            continue;
        };
        for handle in shader_input.layouts {
            if handle == 0 {
                continue;
            }
            let entry = resolved.entry(handle).or_insert_with(|| {
                let obj_idx = effect.object_index_by_handle(handle).ok()?;
                let obj = effect.object_by_handle(handle).ok()?;
                match &obj.body {
                    ObjectBody::InputLayout(layout) => Some((obj_idx, layout)),
                    _ => None,
                }
            });
            if let Some((obj_idx, layout)) = *entry
                && seen_obj.insert(obj_idx)
            {
                layouts.push(layout);
            }
        }
    }
    layouts
}

/// Renders the cached top-3 `.mfx` `(technique, pass)` reverse-map candidates for `program_index`.
pub fn draw_reverse_panel(
    ui: &mut Ui,
    key: Option<&SelectionKey>,
    program_index: usize,
    package: &Arc<Package>,
    effect: Option<(&Arc<Effect>, u64)>,
    reverse_state: &mut ShaderReverseState,
) {
    ui.strong("Reverse-Map Candidates (.mfx)");
    let Some((fx, fx_gen)) = effect else {
        reverse_state.clear();
        ui.weak(
            "No DDOShaderPackage.mfx loaded — open a client folder to view reverse-mapped (technique, pass) candidates.",
        );
        return;
    };
    let Some(report) = reverse_state.report_or_spawn(ui.ctx(), key, package, fx, Some(fx_gen))
    else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.weak("Computing .mfx reverse-mapping...");
        });
        return;
    };
    let Some(entry) = report
        .programs
        .iter()
        .find(|p| p.program_index == program_index)
    else {
        ui.weak(format!(
            "Program #{program_index} has no reverse-mapping entry."
        ));
        return;
    };

    let resolved_res: BTreeSet<&str> = entry
        .shader_indices
        .iter()
        .filter_map(|&si| report.shaders.get(si))
        .flat_map(|s| s.resources.iter())
        .filter_map(|r| r.name.as_deref())
        .take(6)
        .collect();
    let res_summary = if resolved_res.is_empty() {
        "none".to_owned()
    } else {
        resolved_res.into_iter().collect::<Vec<_>>().join(", ")
    };
    ui.weak(format!(
        "Program #{program_index} ({}) — {} CTAB symbols, {} referencing shaders (resources: {res_summary})",
        entry.stage,
        entry.ctab_symbols.len(),
        entry.shader_indices.len(),
    ));

    if entry.candidates.is_empty() {
        ui.weak("No matching (technique, pass) candidates found.");
        return;
    }

    draw_reverse_candidates_grid(ui, program_index, &entry.candidates);
}

fn draw_reverse_candidates_grid(
    ui: &mut Ui,
    program_index: usize,
    candidates: &[ddon_client::shader_reverse::CandidateMatch],
) {
    egui::Grid::new(("spkg_reverse_grid", program_index))
        .striped(true)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            for head in [
                "Rank",
                "Technique",
                "Pass",
                "Score",
                "Matched",
                "Inferred Slots",
            ] {
                ui.strong(head);
            }
            ui.end_row();
            for (rank, cand) in candidates.iter().take(3).enumerate() {
                ui.monospace(format!("#{}", rank + 1));
                ui.monospace(&cand.technique);
                ui.monospace(format!("pass #{}", cand.pass));
                let mode = if cand.strict_compatible {
                    "strict"
                } else {
                    "soft"
                };
                ui.monospace(format!("{:.3} ({mode})", cand.score));
                ui.monospace(format!(
                    "res={}, ctab={}, playout={:.0}%, desc={:.0}%",
                    cand.resource_overlap,
                    cand.ctab_overlap,
                    cand.playout_score * 100.0,
                    cand.desc_score * 100.0,
                ));
                let slots = if cand.inferred_slots.is_empty() {
                    "-".to_owned()
                } else {
                    cand.inferred_slots
                        .iter()
                        .map(|(k, v)| format!("{k}={v}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                ui.monospace(slots);
                ui.end_row();
            }
        });
}

/// Renders a collapsing `D3DXSHADER_CONSTANTTABLE` table for a shader program.
pub fn draw_ctab(ui: &mut Ui, ctab: &ConstantTable) {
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

/// Renders the HLSL / WGSL source tabs and copy button for the active `.spkg` program.
pub fn draw_spkg_source(
    ui: &mut Ui,
    active_row: &SpkgProgramRow,
    package: &Package,
    effect: Option<&Effect>,
    effect_gen: Option<u64>,
    shader_state: &mut ShaderState,
) {
    let active_tab = &mut shader_state.code_tab;
    ui.horizontal(|ui| {
        ui.selectable_value(active_tab, CodeTab::Hlsl, "HLSL");
        ui.selectable_value(active_tab, CodeTab::Wgsl, "WGSL");
    });
    let chosen_tab = shader_state.code_tab;
    let (hlsl_res, wgsl_res) = shader_state.code_for(active_row, package, effect, effect_gen);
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
