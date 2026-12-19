//! Pure in-memory export and import pipelines for the window.
//!
//! Every function here converts between client resources and external interchange formats
//! without touching the file system or OS dialogs: exports return an [`ExportPayload`] that
//! the composition root writes after picking a destination, and imports accept raw external
//! bytes and produce [`StagedImport`] payloads ready for the in-memory edit buffer.

mod batch;
mod gui_doc;
mod import;
mod map_io;
mod media;
mod motion_cam;
mod navmesh;
mod scene;
mod shader_io;
mod sound_io;
mod stage_import;

pub use batch::{
    BatchExportKind, export_batch, export_table_delimited, import_table_delimited_bytes,
    prepare_table_import,
};
pub use gui_doc::{export_gui_document, import_gui_document_bytes, prepare_gui_import};
pub use import::{
    FontImportContext, ImportRequest, StagedImport, TextureLayer, import_collision_files,
    import_font_files, import_model_files, import_sound_bytes, import_texture_bytes,
    import_texture_layers, prepare_collision_import, prepare_font_import, prepare_model_import,
    prepare_sound_import, prepare_texture_import, prepare_texture_import_with, texture_layer_index,
    texture_layer_names,
};
pub use map_io::{export_stitched_map_png, markers_for_floor, stitch_map_view_png};
pub use media::{
    export_font_bmfont, export_screen_png, export_screen_png_with, export_texture_dds,
    export_texture_png, export_texture_png_with,
};
pub use motion_cam::{
    export_camera, export_event, export_motion, export_motion_with_model, import_camera_files,
    import_motion_files, prepare_camera_import, prepare_motion_import,
};
pub use navmesh::{export_navmesh, import_navmesh_files, prepare_navmesh_import};
pub use scene::{
    ModelContainer, ModelStatusPreset, export_active_3d, export_collision, export_enemy,
    export_enemy_with_erosion, export_model, export_model_with_status, export_npc, export_stage,
    render_screenshot_png, screenshot_3d,
};
pub use shader_io::{
    export_shader, export_shader_package_programs, import_shader_pack_files,
    import_shader_replace_bytes, prepare_shader_pack, prepare_shader_replace,
};
pub use sound_io::{encode_pcm, export_selected_sound, export_sound_clip, export_sound_clips};
pub use stage_import::{
    StageImportClient, StageImportContext, StageImportOutcome, import_stage_files,
    prepare_stage_import,
};

use crate::content::{Records, Selected};
use crate::handlers::table_enrich::client_enricher;
use crate::state::State;
use ddon_client::document::Placement;
use ddon_client::dti;
use ddon_client::names;
use ddon_export::document::{self, TextForm, Views};
pub use ddon_export::texture::Coverage;
use ddon_render::{Scene, Shot};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::sync::Arc;

/// Output container format for audio exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundFormat {
    /// 16-bit PCM RIFF WAVE (`.wav`).
    Wav,
    /// 16-bit lossless FLAC (`.flac`).
    Flac,
}

impl SoundFormat {
    /// File extension without leading dot.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
        }
    }

    /// Display label used in dialogs and notices.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Wav => "WAV",
            Self::Flac => "FLAC",
        }
    }
}

/// Target language for shader exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderFormat {
    /// High-Level Shading Language (`.hlsl`).
    Hlsl,
    /// WebGPU Shading Language (`.wgsl`).
    Wgsl,
}

impl ShaderFormat {
    /// File extension without leading dot.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Hlsl => "hlsl",
            Self::Wgsl => "wgsl",
        }
    }

    /// Display label used in dialogs and notices.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Hlsl => "HLSL",
            Self::Wgsl => "WGSL",
        }
    }
}

/// Prepared export data handed to the composition root for saving.
#[derive(Debug, Clone, PartialEq)]
pub enum ExportPayload {
    /// One primary file picked via Save File dialog, plus optional sibling sidecars written
    /// in the same directory.
    SingleFile {
        /// Dialog window title.
        title: String,
        /// Suggested file name.
        default_name: String,
        /// Filter label in the Save dialog.
        filter_name: String,
        /// Allowed extensions without leading dots.
        extensions: Vec<String>,
        /// Primary file bytes.
        bytes: Vec<u8>,
        /// Optional sibling sidecars keyed by relative file name.
        sidecars: BTreeMap<String, Vec<u8>>,
    },
    /// A multi-file bundle written under a directory picked via Pick Folder dialog.
    Folder {
        /// Dialog window title.
        title: String,
        /// Relative file paths (`/` separators) mapped to their bytes.
        files: BTreeMap<String, Vec<u8>>,
    },
    /// Offscreen 3D viewport capture rendered from the active scene and camera shot.
    Screenshot3d {
        /// Dialog window title.
        title: String,
        /// Suggested PNG file name.
        default_name: String,
        /// Scene geometry, materials and textures to render.
        scene: Arc<Scene>,
        /// Camera, shading/fill look, and background colour.
        shot: Shot,
        /// Output width in pixels.
        width: u32,
        /// Output height in pixels.
        height: u32,
    },
}

/// Exports the selected record's raw bytes (respecting any staged edit overlay).
pub fn export_raw(selected: &Selected) -> Result<ExportPayload, String> {
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let default_name = selected.entry.name();
    let ext = selected.entry.extension.clone();
    let extensions = if ext.is_empty() {
        Vec::new()
    } else {
        vec![ext.clone()]
    };
    Ok(ExportPayload::SingleFile {
        title: "Extract Raw File".to_owned(),
        default_name,
        filter_name: format!("{} (*.{ext})", selected.entry.class),
        extensions,
        bytes: bytes.as_ref().clone(),
        sidecars: BTreeMap::new(),
    })
}

/// Exports the selected record as a JSON or YAML document, enriched with the client's
/// effect file and active translation when available.
pub fn export_document(state: &State, form: TextForm) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    if selected.entry.class == "rGUI" {
        return gui_doc::export_gui_document(state, form, false);
    }
    let records = open_records(state)?;
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let class = selected
        .class()
        .ok_or_else(|| format!("no schema class for {}", selected.entry.class))?;
    let effect = crate::model3d::effect(records).ok();
    let enricher = client_enricher(records, state.translating.translation(), Placement::Inline);
    let slashed = selected.entry.slashed();
    let views = Views {
        effect: effect.as_ref(),
        enricher: Some(&enricher),
        file: Some(&slashed),
    };
    let entry_name = selected.entry.name();
    let pixels_file = format!("{entry_name}.pixels");
    let exported = document::export_viewed(
        class,
        bytes,
        state.client_build(),
        form,
        &pixels_file,
        &views,
    )
    .map_err(|error| format!("{}: {error}", selected.entry.class))?;
    let ext = form.extension();
    let (title, filter_name) = match form {
        TextForm::Json => ("Export JSON Document", "JSON (*.json)"),
        TextForm::Yaml => ("Export YAML Document", "YAML (*.yaml)"),
    };
    let mut sidecars = BTreeMap::new();
    if let Some(pixels) = exported.pixels {
        sidecars.insert(pixels_file, pixels);
    }
    Ok(ExportPayload::SingleFile {
        title: title.to_owned(),
        default_name: format!("{entry_name}.{ext}"),
        filter_name: filter_name.to_owned(),
        extensions: vec![ext.to_owned()],
        bytes: exported.document,
        sidecars,
    })
}

/// Exports the open client's full name tables as `names.tsv`.
pub fn export_names_tsv(state: &State) -> Result<ExportPayload, String> {
    let records = open_records(state)?;
    let mut holders = HashMap::new();
    for holder in records.index.entries() {
        let archive = records.index.archive_of(holder);
        let archive = archive.strip_suffix(".arc").unwrap_or(archive);
        let ext = dti::extension_of(holder.info.type_id);
        let path = format!("{archive}/{}.{ext}", holder.info.path_text())
            .replace('\\', "/")
            .to_ascii_lowercase();
        holders.entry(path).or_insert(holder);
    }
    let paths: Vec<String> = holders.keys().cloned().collect();
    let read = |path: &str| {
        let holder = holders.get(&path.to_ascii_lowercase())?;
        records.read(holder).ok()
    };
    let found = names::names(&read, &paths);
    let tsv = names::to_tsv(&found.rows);
    Ok(ExportPayload::SingleFile {
        title: "Export Names TSV".to_owned(),
        default_name: "names.tsv".to_owned(),
        filter_name: "Tab-Separated Values (*.tsv)".to_owned(),
        extensions: vec!["tsv".to_owned()],
        bytes: tsv.into_bytes(),
        sidecars: BTreeMap::new(),
    })
}

/// Exports the loaded game-object catalogue as `catalogue.tsv`.
pub fn export_catalogue_tsv(state: &State) -> Result<ExportPayload, String> {
    let catalogue = state
        .game
        .catalogue
        .as_ref()
        .ok_or_else(|| "the object catalogue is not loaded yet".to_owned())?;
    let mut out = String::from("kind\tid\tname\tdetail\n");
    for object in &catalogue.objects {
        let clean = |text: &str| text.replace(['\t', '\r', '\n'], " ");
        let _ = writeln!(
            out,
            "{}\t{}\t{}\t{}",
            object.kind.title(),
            clean(&object.id),
            clean(&object.name),
            clean(&object.detail),
        );
    }
    Ok(ExportPayload::SingleFile {
        title: "Export Object Catalogue TSV".to_owned(),
        default_name: "catalogue.tsv".to_owned(),
        filter_name: "Tab-Separated Values (*.tsv)".to_owned(),
        extensions: vec!["tsv".to_owned()],
        bytes: out.into_bytes(),
        sidecars: BTreeMap::new(),
    })
}

pub(crate) fn selected_record(state: &State) -> Result<&Selected, String> {
    state
        .selected
        .as_ref()
        .ok_or_else(|| "no record is selected".to_owned())
}

pub(crate) fn require_selected_class<'a>(
    state: &'a State,
    action: &str,
    classes: &[&str],
) -> Result<&'a Selected, String> {
    let selected = selected_record(state)?;
    if !classes.contains(&selected.entry.class) {
        return Err(format!(
            "{action} requires {}, not {}",
            classes.join(" or "),
            selected.entry.class
        ));
    }
    Ok(selected)
}

pub(crate) fn package_gltf_folder(
    kind: &str,
    stem: &str,
    container: ModelContainer,
    document: Vec<u8>,
    buffer: Option<Vec<u8>>,
    sidecar: Option<(&str, Vec<u8>)>,
    mut files: BTreeMap<String, Vec<u8>>,
) -> ExportPayload {
    let (ext, fmt_label) = match container {
        ModelContainer::Gltf => ("gltf", "glTF"),
        ModelContainer::Glb => ("glb", "GLB"),
    };
    files.insert(format!("{stem}.{ext}"), document);
    if let Some(buf) = buffer {
        files.insert(format!("{stem}.bin"), buf);
    }
    let title = if let Some((suffix, bytes)) = sidecar {
        files.insert(format!("{stem}.{suffix}"), bytes);
        format!("Export {kind} {fmt_label} + Sidecar")
    } else {
        format!("Export {kind} {fmt_label}")
    };
    ExportPayload::Folder { title, files }
}

pub(crate) fn parse_sidecar<T: serde::de::DeserializeOwned>(
    label: &str,
    bytes: &[u8],
) -> Result<T, String> {
    serde_json::from_slice(bytes).map_err(|error| format!("invalid {label} sidecar: {error}"))
}

pub(crate) fn buffer_adapter(
    reader: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> impl Fn(&str) -> Result<Vec<u8>, ddon_export::gltf_builder::BufferError> {
    move |uri: &str| reader(uri).map_err(ddon_export::gltf_builder::BufferError::Missing)
}

pub(crate) fn open_records(state: &State) -> Result<&Records, String> {
    state
        .records
        .as_ref()
        .ok_or_else(|| "no client is open".to_owned())
}

pub(crate) fn stem_of(path: &str) -> String {
    let tail = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let stem = tail.rsplit_once('.').map_or(tail, |(s, _)| s);
    if stem.is_empty() {
        "export".to_owned()
    } else {
        stem.to_owned()
    }
}
