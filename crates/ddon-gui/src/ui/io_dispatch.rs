//! Context menu items, 3D export/import toolbar, and export/import action dispatchers.

use super::Request;
use crate::edit::{IoNotice, key_of_selected};
use crate::export_io::{
    self, BatchExportKind, Coverage, ModelContainer, ModelStatusPreset, ShaderFormat, SoundFormat,
};
use crate::handlers::{HandlerState, SelectionKey, View2dExtra, motion3d::Active3d};
use crate::objects::Kind;
use crate::palette::{Action, ExportAction, ImportAction};
use crate::pick::{self, Choices};
use crate::state::{Asked, PreviewKind, State};
use ddon_export::document::TextForm;
use eframe::egui::{self, Ui};
use std::sync::Arc;

struct DispatchContext<'a> {
    bound_model: Option<usize>,
    shader_program: usize,
    coverage: Coverage,
    extra: Option<&'a View2dExtra>,
}

impl<'a> DispatchContext<'a> {
    fn from_handlers(state: &State, handlers: &'a HandlerState) -> Self {
        let bound_model = match handlers.scene3d.active.as_ref() {
            Some(Active3d::Motion(player)) => player.bound_model,
            _ => None,
        };
        Self {
            bound_model,
            shader_program: handlers.shader.selected_program,
            coverage: selected_coverage(state, &handlers.view2d_extra),
            extra: Some(&handlers.view2d_extra),
        }
    }
}

/// Dispatches an export or import [`Action`] against `state` and `handlers`, storing any
/// resulting [`Request`] or recording an [`IoNotice`] error banner on failure.
pub(super) fn dispatch_io_action(
    state: &mut State,
    request: &mut Option<Request>,
    handlers: &HandlerState,
    action: Action,
) {
    let ctx = DispatchContext::from_handlers(state, handlers);
    dispatch_with_context(state, request, &ctx, action);
}

fn dispatch_with_context(
    state: &mut State,
    request: &mut Option<Request>,
    ctx: &DispatchContext<'_>,
    action: Action,
) {
    match action {
        Action::Export(export) => run_export(state, request, ctx, export),
        Action::Import(import) => run_import(state, request, ctx, import),
        _ => {}
    }
}

/// Context menu items for a resource tree entry of `class`.
pub(super) fn entry_context_menu(
    class: &str,
    entry: usize,
    multi_count: usize,
    chosen: &mut Option<(usize, Action)>,
    batch: &mut Option<BatchExportKind>,
    ui: &mut Ui,
) {
    const COMMON: [(&str, Action); 4] = [
        ("Extract Raw...", Action::Export(ExportAction::Raw)),
        ("Export JSON...", Action::Export(ExportAction::Json)),
        ("Export YAML...", Action::Export(ExportAction::Yaml)),
        (
            "Import JSON / YAML...",
            Action::Import(ImportAction::Document),
        ),
    ];
    if multi_count > 1 {
        ui.strong(format!("{multi_count} selected entries"));
        for (label, kind) in [
            ("Extract Selected Raw...", BatchExportKind::Raw),
            ("Batch Export Selected JSON...", BatchExportKind::Json),
            ("Batch Export Selected YAML...", BatchExportKind::Yaml),
            ("Batch Export Selected PNG...", BatchExportKind::TexturePng),
            ("Batch Export Selected WAV...", BatchExportKind::SoundWav),
        ] {
            if ui.button(label).clicked() {
                *batch = Some(kind);
                ui.close();
            }
        }
        ui.separator();
    }
    if class == crate::tree::OTHER_CLASS {
        if ui.button("Extract Raw...").clicked() {
            *chosen = Some((entry, Action::Export(ExportAction::Raw)));
            ui.close();
        }
        return;
    }
    for &(label, action) in &COMMON {
        if ui.button(label).clicked() {
            *chosen = Some((entry, action));
            ui.close();
        }
    }
    let extra = class_context_items(class);
    if !extra.is_empty() {
        ui.separator();
        for &(label, action) in extra {
            if ui.button(label).clicked() {
                *chosen = Some((entry, action));
                ui.close();
            }
        }
    }
}

/// Right-click context menu for a folder row in the resource tree.
pub(super) fn folder_context_menu(
    folder_path: &str,
    batch: &mut Option<(String, BatchExportKind)>,
    ui: &mut Ui,
) {
    for (label, kind) in [
        ("Extract Folder Raw...", BatchExportKind::Raw),
        ("Batch Export Folder JSON...", BatchExportKind::Json),
        ("Batch Export Folder YAML...", BatchExportKind::Yaml),
        ("Batch Export Folder PNG...", BatchExportKind::TexturePng),
        ("Batch Export Folder WAV...", BatchExportKind::SoundWav),
    ] {
        if ui.button(label).clicked() {
            *batch = Some((folder_path.to_owned(), kind));
            ui.close();
        }
    }
}

/// Dispatches a batch folder or multi-selection export into `request`, recording any failure
/// banner in `state.edits.last_io_notice`.
pub(super) fn dispatch_batch_export(
    state: &mut State,
    request: &mut Option<Request>,
    entries: &[usize],
    kind: BatchExportKind,
) {
    match export_io::export_batch(state, entries, kind) {
        Ok(payload) => *request = Some(Request::Export(payload)),
        Err(message) => {
            state.edits.last_io_notice = Some(IoNotice {
                is_error: true,
                message,
            });
        }
    }
}

fn class_context_items(class: &str) -> &'static [(&'static str, Action)] {
    let scene = scene_context_items(class);
    if !scene.is_empty() {
        return scene;
    }
    media_context_items(class)
}

fn scene_context_items(class: &str) -> &'static [(&'static str, Action)] {
    match class {
        "rModel" => &[
            (
                "Export glTF + Sidecar...",
                Action::Export(ExportAction::ModelGltf),
            ),
            (
                "Export GLB + Sidecar...",
                Action::Export(ExportAction::ModelGlb),
            ),
            (
                "Import glTF + Sidecar...",
                Action::Import(ImportAction::ModelGltf),
            ),
        ],
        "rCollision" | "rObjCollision" => &[
            ("Export glTF...", Action::Export(ExportAction::ModelGltf)),
            ("Export GLB...", Action::Export(ExportAction::ModelGlb)),
            (
                "Import glTF / GLB...",
                Action::Import(ImportAction::CollisionGltf),
            ),
        ],
        "rMotionList" => &[
            (
                "Export Motion glTF + Sidecar...",
                Action::Export(ExportAction::MotionGltf),
            ),
            (
                "Export Motion GLB + Sidecar...",
                Action::Export(ExportAction::MotionGlb),
            ),
            (
                "Import Motion glTF / GLB...",
                Action::Import(ImportAction::MotionGltf),
            ),
        ],
        "rCameraList" => &[
            (
                "Export Camera glTF + Sidecar...",
                Action::Export(ExportAction::CameraGltf),
            ),
            (
                "Export Camera GLB + Sidecar...",
                Action::Export(ExportAction::CameraGlb),
            ),
            (
                "Import Camera glTF / GLB...",
                Action::Import(ImportAction::CameraGltf),
            ),
        ],
        "rNavigationMesh" => &[
            (
                "Export Navmesh glTF + Sidecar...",
                Action::Export(ExportAction::NavmeshGltf),
            ),
            (
                "Export Navmesh GLB + Sidecar...",
                Action::Export(ExportAction::NavmeshGlb),
            ),
            (
                "Import Navmesh glTF / GLB...",
                Action::Import(ImportAction::NavmeshGltf),
            ),
        ],
        "rLayout" | "rStageInfo" => &[(
            "Import Stage glTF / GLB...",
            Action::Import(ImportAction::StageGltf),
        )],
        _ => &[],
    }
}

fn media_context_items(class: &str) -> &'static [(&'static str, Action)] {
    match class {
        "rTexture" => &[
            ("Export PNG...", Action::Export(ExportAction::TexturePng)),
            ("Export DDS...", Action::Export(ExportAction::TextureDds)),
            ("Import PNG / DDS...", Action::Import(ImportAction::Texture)),
        ],
        "rGUIFont" | "rBrowserFont" => &[
            (
                "Export BMFont + PNG Pages...",
                Action::Export(ExportAction::FontBmfont),
            ),
            ("Import BMFont...", Action::Import(ImportAction::FontBmfont)),
        ],
        "rGUI" => &[
            (
                "Export Screen PNG...",
                Action::Export(ExportAction::ScreenPng),
            ),
            (
                "Export GUI Document + Sprites...",
                Action::Export(ExportAction::GuiDocSprites),
            ),
            (
                "Import GUI Document...",
                Action::Import(ImportAction::GuiDocument),
            ),
        ],
        "rShaderPackage" => &[
            ("Export HLSL...", Action::Export(ExportAction::ShaderHlsl)),
            ("Export WGSL...", Action::Export(ExportAction::ShaderWgsl)),
            (
                "Extract Shader Programs...",
                Action::Export(ExportAction::ShaderPrograms),
            ),
            (
                "Replace Shader Program...",
                Action::Import(ImportAction::ShaderReplace),
            ),
            (
                "Pack Shader Folder...",
                Action::Import(ImportAction::ShaderPack),
            ),
        ],
        "rShader2" => &[("Export HLSL...", Action::Export(ExportAction::ShaderHlsl))],
        "rSoundSourceMSADPCM" | "rSoundSourceOggVorbis" => &[
            ("Export WAV...", Action::Export(ExportAction::SoundWav)),
            ("Export FLAC...", Action::Export(ExportAction::SoundFlac)),
            (
                "Import WAV / FLAC / OGG...",
                Action::Import(ImportAction::Sound),
            ),
        ],
        c if crate::sound::plays(c) => &[
            ("Export WAV...", Action::Export(ExportAction::SoundWav)),
            ("Export FLAC...", Action::Export(ExportAction::SoundFlac)),
        ],
        _ => &[],
    }
}

fn run_export(
    state: &mut State,
    request: &mut Option<Request>,
    ctx: &DispatchContext<'_>,
    action: ExportAction,
) {
    let default_extra = View2dExtra::default();
    let extra = ctx.extra.unwrap_or(&default_extra);
    let result = match action {
        ExportAction::Raw => state
            .selected
            .as_ref()
            .ok_or_else(|| "no record is selected".to_owned())
            .and_then(export_io::export_raw),
        ExportAction::Json => export_io::export_document(state, TextForm::Json),
        ExportAction::Yaml => export_io::export_document(state, TextForm::Yaml),
        ExportAction::TexturePng => export_io::export_texture_png_with(state, ctx.coverage),
        ExportAction::TextureDds => export_io::export_texture_dds(state),
        ExportAction::FontBmfont => export_io::export_font_bmfont(state),
        ExportAction::ScreenPng => export_io::export_screen_png_with(state, extra),
        ExportAction::GuiDocSprites => export_io::export_gui_document(state, TextForm::Json, true),
        ExportAction::ModelGltf => export_io::export_active_3d(state, ModelContainer::Gltf),
        ExportAction::ModelGlb => export_io::export_active_3d(state, ModelContainer::Glb),
        ExportAction::MotionGltf => {
            export_io::export_motion_with_model(state, ModelContainer::Gltf, ctx.bound_model)
        }
        ExportAction::MotionGlb => {
            export_io::export_motion_with_model(state, ModelContainer::Glb, ctx.bound_model)
        }
        ExportAction::CameraGltf => export_io::export_camera(state, ModelContainer::Gltf),
        ExportAction::CameraGlb => export_io::export_camera(state, ModelContainer::Glb),
        ExportAction::NavmeshGltf => export_io::export_navmesh(state, ModelContainer::Gltf),
        ExportAction::NavmeshGlb => export_io::export_navmesh(state, ModelContainer::Glb),
        ExportAction::StitchedMapPng => {
            export_io::export_stitched_map_png(state, state.game.map_export_markers)
        }
        ExportAction::EventBundle => export_chosen_event(state),
        ExportAction::Screenshot3d => active_3d_screenshot(state),
        ExportAction::SoundWav => export_io::export_selected_sound(state, SoundFormat::Wav, false),
        ExportAction::SoundFlac => {
            export_io::export_selected_sound(state, SoundFormat::Flac, false)
        }
        ExportAction::ShaderHlsl => export_io::export_shader(state, ShaderFormat::Hlsl),
        ExportAction::ShaderWgsl => export_io::export_shader(state, ShaderFormat::Wgsl),
        ExportAction::ShaderPrograms => export_io::export_shader_package_programs(state),
        ExportAction::NamesTsv => export_io::export_names_tsv(state),
        ExportAction::CatalogueTsv => export_io::export_catalogue_tsv(state),
    };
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

fn export_chosen_event(state: &State) -> Result<export_io::ExportPayload, String> {
    let chosen = state
        .game
        .chosen
        .and_then(|at| state.game.catalogue.as_ref()?.objects.get(at))
        .filter(|obj| obj.kind == Kind::Event)
        .ok_or_else(|| "no event is chosen in the Objects pane".to_owned())?;
    export_io::export_event(
        state,
        &chosen.id,
        state.game.event_stage,
        state.game.event_audio,
    )
}

fn active_3d_screenshot(state: &State) -> Result<export_io::ExportPayload, String> {
    if let Some(stage) = state.game.stage_shown()
        && let (Some(Ok(mesh)), Some(orbit)) = (&stage.mesh, &stage.orbit)
    {
        let stem = format!("st{:04}", stage.plan.number);
        let combined = if mesh.scene.draws.is_empty() && stage.instanced.is_some() {
            Some(Arc::new(crate::stage_scene::combine(
                &stage.plan,
                &stage.showing,
            )?))
        } else {
            None
        };
        let target_mesh = combined.as_deref().unwrap_or(mesh);
        return Ok(export_io::screenshot_3d(
            target_mesh,
            orbit,
            state.look,
            1280,
            720,
            &stem,
        ));
    }
    if let (Asked::Built(Some(Ok(mesh))), Some(orbit)) = (&state.mesh, &state.orbit) {
        let stem = state.selected.as_ref().map_or_else(
            || "viewport".to_owned(),
            |sel| export_io::stem_of(&sel.entry.path),
        );
        return Ok(export_io::screenshot_3d(
            mesh, orbit, state.look, 1280, 720, &stem,
        ));
    }
    Err("no 3D mesh is loaded yet".to_owned())
}

fn run_import(
    state: &mut State,
    request: &mut Option<Request>,
    ctx: &DispatchContext<'_>,
    action: ImportAction,
) {
    if action == ImportAction::Document {
        if let Some(selected) = &state.selected {
            *request = Some(Request::ImportEditFile {
                key: key_of_selected(selected),
                class: selected.entry.class,
            });
        } else {
            state.edits.last_io_notice = Some(IoNotice {
                is_error: true,
                message: "no record is selected".to_owned(),
            });
        }
        return;
    }
    let result = match action {
        ImportAction::Document => Err("document import uses ImportEditFile".to_owned()),
        ImportAction::Texture => export_io::prepare_texture_import_with(state, ctx.coverage),
        ImportAction::FontBmfont => export_io::prepare_font_import(state),
        ImportAction::GuiDocument => export_io::prepare_gui_import(state),
        ImportAction::ModelGltf => export_io::prepare_model_import(state),
        ImportAction::CollisionGltf => export_io::prepare_collision_import(state),
        ImportAction::MotionGltf => export_io::prepare_motion_import(state),
        ImportAction::CameraGltf => export_io::prepare_camera_import(state),
        ImportAction::NavmeshGltf => export_io::prepare_navmesh_import(state),
        ImportAction::StageGltf => export_io::prepare_stage_import(state),
        ImportAction::Sound => export_io::prepare_sound_import(state),
        ImportAction::ShaderReplace => export_io::prepare_shader_replace(state, ctx.shader_program),
        ImportAction::ShaderPack => export_io::prepare_shader_pack(state),
    };
    match result {
        Ok(import_req) => *request = Some(Request::Import(import_req)),
        Err(message) => {
            state.edits.last_io_notice = Some(IoNotice {
                is_error: true,
                message,
            });
        }
    }
}

fn selected_coverage(state: &State, extra: &View2dExtra) -> Coverage {
    let matches_selection = state.selected.as_ref().is_some_and(|sel| {
        extra
            .key
            .as_ref()
            .is_none_or(|key| *key == SelectionKey::of(sel))
    });
    if matches_selection {
        extra.texture_coverage
    } else {
        Coverage::Colour
    }
}

/// Applies a resource tree right-click context action, selecting the entry first when needed.
pub(super) fn apply_tree_context(
    state: &mut State,
    request: &mut Option<Request>,
    handlers: &HandlerState,
    context_act: Option<(usize, Action)>,
) {
    let Some((entry, action)) = context_act else {
        return;
    };
    let same = state
        .selected
        .as_ref()
        .is_some_and(|sel| Some(&sel.entry.held) == state.tree.entry(entry).map(|e| &e.held));
    if !same {
        state.select(entry);
        state.receive();
    }
    dispatch_io_action(state, request, handlers, action);
}

/// Export/import and screenshot toolbar rendered inside the 3D viewport tab.
pub(crate) fn export_bar_3d(
    state: &mut State,
    mesh: &crate::model3d::Mesh,
    orbit: Option<crate::orbit::Orbit>,
    size: egui::Vec2,
    bound_model: Option<usize>,
    request: &mut Option<Request>,
    ui: &mut Ui,
) {
    let is_stage_preview = state.game.stage_shown().is_some();
    let selected_class = state.selected.as_ref().map(|sel| sel.entry.class);
    let mut action = None;
    let mut screenshot = false;
    ui.horizontal_wrapped(|ui| {
        export_bar_3d_buttons(
            state,
            is_stage_preview,
            selected_class,
            orbit,
            &mut action,
            &mut screenshot,
            ui,
        );
    });
    if let Some(action) = action {
        let ctx = DispatchContext {
            bound_model,
            shader_program: 0,
            coverage: Coverage::Colour,
            extra: None,
        };
        dispatch_with_context(state, request, &ctx, action);
    } else if screenshot && let Some(orbit) = orbit {
        emit_3d_screenshot(state, mesh, orbit, size, request, ui);
    }
}

fn model_status_combo(state: &mut State, ui: &mut Ui) {
    let status_choices = Choices::new(
        ModelStatusPreset::ALL
            .iter()
            .map(|preset| preset.label().to_owned())
            .collect(),
    );
    if let Some(at) = pick::combo(
        ui,
        "Material status",
        state.model_status.label(),
        &status_choices,
    ) && let Some(&preset) = ModelStatusPreset::ALL.get(at)
    {
        state.model_status = preset;
    }
}

fn emit_3d_screenshot(
    state: &State,
    mesh: &crate::model3d::Mesh,
    orbit: crate::orbit::Orbit,
    size: egui::Vec2,
    request: &mut Option<Request>,
    ui: &Ui,
) {
    let ppp = ui.ctx().pixels_per_point();
    let (width, height) = viewport_pixels(size, ppp);
    let (stem, combined) = if let Some(stage) = state.game.stage_shown() {
        let combined = if mesh.scene.draws.is_empty() && stage.instanced.is_some() {
            crate::stage_scene::combine(&stage.plan, &stage.showing).ok()
        } else {
            None
        };
        (format!("st{:04}", stage.plan.number), combined)
    } else {
        let stem = state.selected.as_ref().map_or_else(
            || "viewport".to_owned(),
            |sel| export_io::stem_of(&sel.entry.path),
        );
        (stem, None)
    };
    let target_mesh = combined.as_ref().unwrap_or(mesh);
    let payload = export_io::screenshot_3d(target_mesh, &orbit, state.look, width, height, &stem);
    *request = Some(Request::Export(payload));
}

fn viewport_pixels(size: egui::Vec2, ppp: f32) -> (u32, u32) {
    let to_px = |pts: f32, fallback: u32| -> u32 {
        let px = (pts * ppp).round();
        if px.is_finite() && px >= 32.0 {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "bounded positive viewport size clamped below 4096"
            )]
            let value = px.min(4096.0) as u32;
            value
        } else {
            fallback
        }
    };
    (to_px(size.x, 1280), to_px(size.y, 720))
}

fn export_bar_3d_buttons(
    state: &mut State,
    is_stage_preview: bool,
    selected_class: Option<&str>,
    orbit: Option<crate::orbit::Orbit>,
    action: &mut Option<Action>,
    screenshot: &mut bool,
    ui: &mut egui::Ui,
) {
    let is_model_file = !is_stage_preview && selected_class == Some("rModel");
    let is_collision_file =
        !is_stage_preview && matches!(selected_class, Some("rCollision" | "rObjCollision"));
    let is_motion_file = !is_stage_preview && selected_class == Some("rMotionList");
    let is_camera_file = !is_stage_preview && selected_class == Some("rCameraList");
    let is_navmesh_file = !is_stage_preview && selected_class == Some("rNavigationMesh");
    let gltf_export = if is_motion_file {
        ExportAction::MotionGltf
    } else if is_camera_file {
        ExportAction::CameraGltf
    } else if is_navmesh_file {
        ExportAction::NavmeshGltf
    } else {
        ExportAction::ModelGltf
    };
    let glb_export = if is_motion_file {
        ExportAction::MotionGlb
    } else if is_camera_file {
        ExportAction::CameraGlb
    } else if is_navmesh_file {
        ExportAction::NavmeshGlb
    } else {
        ExportAction::ModelGlb
    };
    let caps = crate::view3d::ExportBar3dCaps::from_state(
        is_stage_preview,
        state.game.preview_kind,
        selected_class,
    );
    if caps.export_gltf && ui.button("Export glTF + Sidecar...").clicked() {
        *action = Some(Action::Export(gltf_export));
    }
    if caps.export_glb && ui.button("Export GLB + Sidecar...").clicked() {
        *action = Some(Action::Export(glb_export));
    }
    for (enabled, label, imp) in [
        (
            is_model_file,
            "Import glTF + Sidecar...",
            ImportAction::ModelGltf,
        ),
        (
            is_collision_file,
            "Import glTF / GLB...",
            ImportAction::CollisionGltf,
        ),
        (
            is_motion_file,
            "Import Motion glTF / GLB...",
            ImportAction::MotionGltf,
        ),
        (
            is_camera_file,
            "Import Camera glTF / GLB...",
            ImportAction::CameraGltf,
        ),
        (
            is_navmesh_file,
            "Import Navmesh glTF / GLB...",
            ImportAction::NavmeshGltf,
        ),
        (
            is_stage_preview && state.game.preview_kind == PreviewKind::Stage,
            "Import Stage glTF...",
            ImportAction::StageGltf,
        ),
    ] {
        if enabled && ui.button(label).clicked() {
            *action = Some(Action::Import(imp));
        }
    }
    if is_model_file {
        model_status_combo(state, ui);
    }
    if ui
        .add_enabled(
            orbit.is_some(),
            egui::Button::new("Save 3D Screenshot PNG..."),
        )
        .clicked()
    {
        *screenshot = true;
    }
}
