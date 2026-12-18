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
mod motion_cam;
mod navmesh;
mod scene;
mod shader_io;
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
    export_shader_package_programs, import_shader_pack_files, import_shader_replace_bytes,
    prepare_shader_pack, prepare_shader_replace,
};
pub use stage_import::{
    StageImportClient, StageImportContext, StageImportOutcome, import_stage_files,
    prepare_stage_import,
};

use crate::content::{Records, Selected};
use crate::handlers::table_enrich::client_enricher;
use crate::handlers::{SelectionKey, View2dExtra};
use crate::picture::Picture;
use crate::sound::{self, Clip};
use crate::state::{Asked, LOOSE, State};
use ddon_client::Layout;
use ddon_client::browser_font::BrowserFont;
use ddon_client::core::Resource;
use ddon_client::document::Placement;
use ddon_client::dti;
use ddon_client::gui_font::GuiFont;
use ddon_client::names;
use ddon_client::shader::{Dialect, Shader};
use ddon_client::shader_package::program::{self, Stage};
use ddon_client::shader_package::{ShaderPackage, hlsl};
use ddon_client::texture::Texture;
use ddon_export::document::{self, TextForm, Views};
use ddon_export::font::{self, browser as browser_font};
use ddon_export::sound::{self as audio, Pcm};
pub use ddon_export::texture::Coverage;
use ddon_export::texture::{self, PixelHash};
use ddon_render::{Scene, Shot};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PngPixelSidecar {
    pixels_sha256: PixelHash,
}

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

/// Exports the selected `rTexture` at the active mip level as PNG (single file with
/// `<png>.json` sidecar for one layer, folder for array/cube textures) using [`Coverage::Colour`].
pub fn export_texture_png(state: &State) -> Result<ExportPayload, String> {
    export_texture_png_with(state, Coverage::Colour)
}

/// Exports the selected `rTexture` at the active mip level as PNG using `coverage`, writing a
/// `<png>.json` pixel-hash sidecar beside each PNG.
pub fn export_texture_png_with(state: &State, coverage: Coverage) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rTexture" {
        return Err(format!(
            "PNG export requires rTexture, not {}",
            selected.entry.class
        ));
    }
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let tex = Texture::read(bytes, layout).map_err(|error| error.to_string())?;
    let mip = state.view.level;
    let image = texture::image_of(&tex).map_err(|error| error.to_string())?;
    let (_, images) = texture::Pixels::decode_mip(image, layout, mip, coverage)
        .map_err(|error| error.to_string())?;
    let stem = stem_of(&selected.entry.path);
    let mip_suffix = if mip == 0 {
        String::new()
    } else {
        format!("_mip{mip}")
    };
    if images.len() == 1 {
        if let Some(rgba) = images.into_iter().next() {
            let png_name = format!("{stem}{mip_suffix}.png");
            let png_bytes = texture::encode_png(&rgba).map_err(|e| e.to_string())?;
            let sidecar_bytes = serde_json::to_vec(&PngPixelSidecar {
                pixels_sha256: PixelHash::of(&rgba),
            })
            .map_err(|error| error.to_string())?;
            return Ok(ExportPayload::SingleFile {
                title: "Export Texture PNG".to_owned(),
                default_name: png_name.clone(),
                filter_name: "PNG Image (*.png)".to_owned(),
                extensions: vec!["png".to_owned()],
                bytes: png_bytes,
                sidecars: BTreeMap::from([(format!("{png_name}.json"), sidecar_bytes)]),
            });
        }
        return Err("texture mip produced no PNG layers".to_owned());
    }
    let mut files = BTreeMap::new();
    for (layer, rgba) in images.into_iter().enumerate() {
        let png_name = format!("{stem}{mip_suffix}_{layer}.png");
        let sidecar_bytes = serde_json::to_vec(&PngPixelSidecar {
            pixels_sha256: PixelHash::of(&rgba),
        })
        .map_err(|error| error.to_string())?;
        files.insert(format!("{png_name}.json"), sidecar_bytes);
        files.insert(
            png_name,
            texture::encode_png(&rgba).map_err(|e| e.to_string())?,
        );
    }
    Ok(ExportPayload::Folder {
        title: "Export Texture PNG Layers".to_owned(),
        files,
    })
}

/// Exports the selected `rTexture` as a DDS container holding every stored mip level.
pub fn export_texture_dds(state: &State) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rTexture" {
        return Err(format!(
            "DDS export requires rTexture, not {}",
            selected.entry.class
        ));
    }
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let tex = Texture::read(bytes, layout).map_err(|error| error.to_string())?;
    let dds = texture::to_dds(&tex, layout).map_err(|error| error.to_string())?;
    let stem = stem_of(&selected.entry.path);
    Ok(ExportPayload::SingleFile {
        title: "Export Texture DDS".to_owned(),
        default_name: format!("{stem}.dds"),
        filter_name: "DirectDraw Surface (*.dds)".to_owned(),
        extensions: vec!["dds".to_owned()],
        bytes: dds,
        sidecars: BTreeMap::new(),
    })
}

/// Exports the selected `rGUIFont` (`.gfd`) or `rBrowserFont` (`.bft`) as BMFont text, XML,
/// sidecar JSON, and PNG pages.
pub fn export_font_bmfont(state: &State) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let stem = stem_of(&selected.entry.path);
    let exported = match selected.entry.class {
        "rGUIFont" => {
            let records = open_records(state)?;
            let gui_font = GuiFont::read(bytes, layout).map_err(|error| error.to_string())?;
            let textures =
                resolve_gui_font_textures(&gui_font, records, &selected.archive, layout)?;
            font::export(&gui_font, &stem, &textures, layout).map_err(|error| error.to_string())?
        }
        "rBrowserFont" => {
            let bft = BrowserFont::read(bytes, layout).map_err(|error| error.to_string())?;
            let index = browser_font::file_index(&stem).unwrap_or(0);
            let file = browser_font::BrowserFile {
                index,
                name: &stem,
                font: &bft,
            };
            browser_font::export(&[file], &stem).map_err(|error| error.to_string())?
        }
        other => {
            return Err(format!(
                "BMFont export requires rGUIFont or rBrowserFont, not {other}"
            ));
        }
    };
    let mut files = BTreeMap::new();
    files.insert(format!("{stem}.fnt"), exported.text);
    files.insert(format!("{stem}.xml"), exported.xml);
    files.insert(format!("{stem}.ddon.json"), exported.sidecar);
    for page in exported.pages {
        files.insert(page.file, page.png);
    }
    Ok(ExportPayload::Folder {
        title: "Export BMFont + PNG Pages".to_owned(),
        files,
    })
}

/// Exports the active frame of the selected `rGUI` screen as a PNG image using default view
/// settings.
pub fn export_screen_png(state: &State) -> Result<ExportPayload, String> {
    export_screen_png_with(state, &View2dExtra::default())
}

/// Exports the active frame of the selected `rGUI` screen as a PNG image, respecting the active
/// custom `Sequence`, `Language`, and hidden `GUI Nodes` state in `extra`.
pub fn export_screen_png_with(state: &State, extra: &View2dExtra) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rGUI" {
        return Err(format!(
            "Screen PNG export requires rGUI, not {}",
            selected.entry.class
        ));
    }
    let matches_selection = extra
        .key
        .as_ref()
        .is_none_or(|key| *key == SelectionKey::of(selected));
    let (sequence, hidden, language) = if matches_selection {
        (
            extra.gui_sequence.as_str(),
            extra.gui_hidden.iter().cloned().collect::<Vec<_>>(),
            extra.gui_language.as_deref(),
        )
    } else {
        ("DEFAULT", Vec::new(), None)
    };
    let loaded_screen = match &state.picture {
        Some(Some(Ok(pic))) => match pic.as_ref() {
            Picture::Screen(screen) => Some(screen.clone()),
            _ => None,
        },
        _ => None,
    };
    let screen = if let Some(screen) = loaded_screen {
        screen
    } else {
        let records = open_records(state)?;
        let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
        match crate::screen2d::screen(selected, bytes, records)? {
            Picture::Screen(screen) => screen,
            _ => return Err("rGUI did not decode to a screen".to_owned()),
        }
    };
    let max_frames = screen
        .sequences
        .iter()
        .find(|(name, _)| name == sequence)
        .map_or(0, |(_, count)| *count);
    let frame = state.view.level.min(max_frames);
    let is_default = sequence == screen.layered.format && hidden.is_empty() && language.is_none();
    let rgba = if is_default
        && let Some((level, Ok(images))) = &state.images
        && *level == frame
        && let Some(image) = images.get(state.view.layer)
    {
        image.clone()
    } else {
        (screen.render)(sequence, frame, &hidden, language)?
    };
    let png = texture::encode_rgba_png(rgba.width, rgba.height, rgba.pixels)
        .map_err(|e| e.to_string())?;
    let stem = stem_of(&selected.entry.path);
    Ok(ExportPayload::SingleFile {
        title: "Export Screen PNG".to_owned(),
        default_name: format!("{stem}_frame{frame}.png"),
        filter_name: "PNG Image (*.png)".to_owned(),
        extensions: vec!["png".to_owned()],
        bytes: png,
        sidecars: BTreeMap::new(),
    })
}

/// Encodes interleaved 16-bit PCM samples as WAV or FLAC.
pub fn encode_pcm(pcm: &Pcm, format: SoundFormat) -> Result<Vec<u8>, String> {
    match format {
        SoundFormat::Wav => audio::encode_wav(pcm),
        SoundFormat::Flac => audio::encode_flac(pcm),
    }
    .map_err(|error| error.to_string())
}

/// Exports one decoded sound clip as a WAV or FLAC file.
pub fn export_sound_clip(clip: &Clip, format: SoundFormat) -> Result<ExportPayload, String> {
    let sound = clip.sound.as_ref().map_err(Clone::clone)?;
    let bytes = encode_pcm(&sound.pcm, format)?;
    let stem = safe_stem(&clip.name);
    let ext = format.extension();
    Ok(ExportPayload::SingleFile {
        title: format!("Export Sound {}", format.label()),
        default_name: format!("{stem}.{ext}"),
        filter_name: format!("{} Audio (*.{ext})", format.label()),
        extensions: vec![ext.to_owned()],
        bytes,
        sidecars: BTreeMap::new(),
    })
}

/// Exports every decoded clip in `clips` (single file when one clip, folder when multiple).
pub fn export_sound_clips(clips: &[Clip], format: SoundFormat) -> Result<ExportPayload, String> {
    if clips.is_empty() {
        return Err("no decoded sound clips available".to_owned());
    }
    if clips.len() == 1 {
        return export_sound_clip(&clips[0], format);
    }
    let ext = format.extension();
    let mut files = BTreeMap::new();
    let mut first_err = None;
    for (idx, clip) in clips.iter().enumerate() {
        match &clip.sound {
            Ok(sound) => match encode_pcm(&sound.pcm, format) {
                Ok(bytes) => {
                    let base = safe_stem(&clip.name);
                    let mut name = format!("{base}.{ext}");
                    if files.contains_key(&name) {
                        name = format!("{base}_{idx:03}.{ext}");
                    }
                    files.insert(name, bytes);
                }
                Err(why) => {
                    first_err.get_or_insert(why);
                }
            },
            Err(why) => {
                first_err.get_or_insert_with(|| why.clone());
            }
        }
    }
    if files.is_empty() {
        return Err(first_err.unwrap_or_else(|| "no clips decoded".to_owned()));
    }
    Ok(ExportPayload::Folder {
        title: format!("Export Sound Clips as {}", format.label()),
        files,
    })
}

/// Exports the selected sound resource (active clip for single sounds or active bank clip;
/// when `all_clips` is true, exports every clip of a bank or request).
pub fn export_selected_sound(
    state: &State,
    format: SoundFormat,
    all_clips: bool,
) -> Result<ExportPayload, String> {
    if let Asked::Built(Some(Ok(clips))) = &state.sounds {
        return if all_clips || clips.len() <= 1 {
            export_sound_clips(clips, format)
        } else {
            let clip = clips
                .get(state.player.clip)
                .or_else(|| clips.first())
                .ok_or_else(|| "no sound clip selected".to_owned())?;
            export_sound_clip(clip, format)
        };
    }
    let selected = selected_record(state)?;
    let records = open_records(state)?;
    let clips = sound::of(selected, records)
        .ok_or_else(|| format!("{} is not a sound resource", selected.entry.class))??;
    if all_clips || clips.len() <= 1 {
        export_sound_clips(&clips, format)
    } else {
        let clip = clips
            .get(state.player.clip)
            .or_else(|| clips.first())
            .ok_or_else(|| "no sound clip selected".to_owned())?;
        export_sound_clip(clip, format)
    }
}

/// Exports shaders from the selected `rShaderPackage` (`.spkg`) as HLSL or WGSL, or an
/// `rShader2` (`.mfx`) effect file as HLSL source.
pub fn export_shader(state: &State, format: ShaderFormat) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let stem = stem_of(&selected.entry.path);
    match selected.entry.class {
        "rShader2" => export_mfx_shader(bytes, layout, &stem, format),
        "rShaderPackage" => export_spkg_shader(bytes, layout, format),
        other => Err(format!(
            "shader export requires rShaderPackage or rShader2, not {other}"
        )),
    }
}

fn export_mfx_shader(
    bytes: &[u8],
    layout: Layout,
    stem: &str,
    format: ShaderFormat,
) -> Result<ExportPayload, String> {
    if format == ShaderFormat::Wgsl {
        return Err(
            "WGSL export applies to rShaderPackage (.spkg), not rShader2 (.mfx)".to_owned(),
        );
    }
    let shader = Shader::read(bytes, layout).map_err(|error| error.to_string())?;
    let effect = shader
        .effect()
        .ok_or_else(|| "this effect file version has no layout here".to_owned())?;
    let source = effect.effect_source(Dialect::Tree);
    Ok(ExportPayload::SingleFile {
        title: "Export Effect HLSL".to_owned(),
        default_name: format!("{stem}.hlsl"),
        filter_name: "HLSL Shader (*.hlsl)".to_owned(),
        extensions: vec!["hlsl".to_owned()],
        bytes: source.text.into_bytes(),
        sidecars: BTreeMap::new(),
    })
}

fn export_spkg_shader(
    bytes: &[u8],
    layout: Layout,
    format: ShaderFormat,
) -> Result<ExportPayload, String> {
    let package = ShaderPackage::read(bytes, layout).map_err(|error| error.to_string())?;
    let package = package
        .package()
        .ok_or_else(|| "this shader package version has no layout here".to_owned())?;
    let ext = format.extension();
    let mut files = BTreeMap::new();
    let mut refusals = String::new();
    for listed in package.listed() {
        let stage_tag = match listed.stage {
            Stage::Vertex => "vs",
            Stage::Pixel => "ps",
            Stage::Geometry => "gs",
        };
        let file = format!("{:04}_{stage_tag}_{:#x}.{ext}", listed.index, listed.offset);
        let code = &listed.program.code;
        let output = match format {
            ShaderFormat::Hlsl => program::read_token_stream(code)
                .map_err(|error| error.to_string())
                .and_then(|_| hlsl::decompile(code).map_err(|error| error.to_string())),
            ShaderFormat::Wgsl => ddon_export::shader::translate(code)
                .and_then(|translated| translated.wgsl())
                .map_err(|error| error.to_string()),
        };
        match output {
            Ok(text) => {
                files.insert(file, text.into_bytes());
            }
            Err(why) => {
                let _ = writeln!(refusals, "{file}\t{why}");
            }
        }
    }
    if files.is_empty() {
        let first = refusals.lines().next().unwrap_or("no programs exported");
        return Err(format!("no {} programs exported: {first}", format.label()));
    }
    if !refusals.is_empty() {
        files.insert("refusals.tsv".to_owned(), refusals.into_bytes());
    }
    Ok(ExportPayload::Folder {
        title: format!("Export Shader Package {}", format.label()),
        files,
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

/// Resolves each texture page of a `GuiFont` from the open client (own archive first).
pub(crate) fn resolve_gui_font_textures(
    gui_font: &GuiFont,
    records: &Records,
    archive: &str,
    layout: Layout,
) -> Result<Vec<Texture>, String> {
    let paths = match gui_font {
        GuiFont::V10C06(found) => found.page_paths(),
        GuiFont::Unknown { version, .. } => {
            return Err(format!("font version {version:#x} has no layout here"));
        }
    };
    let texture_id = dti::type_id_of_class("rTexture").ok_or("no class rTexture")?;
    let own = (archive != LOOSE).then_some(archive);
    paths
        .iter()
        .map(|path| {
            let text = String::from_utf8_lossy(path.as_bytes()).into_owned();
            let stem = text
                .rsplit_once('.')
                .map_or(text.as_str(), |(stem, _)| stem);
            let holder = records
                .index
                .resolve(stem, texture_id, own)
                .ok_or_else(|| format!("font page {text} is not in the client"))?;
            let bytes = records.read(holder)?;
            Texture::read(&bytes, layout).map_err(|error| format!("{text}: {error}"))
        })
        .collect()
}

pub(crate) fn selected_record(state: &State) -> Result<&Selected, String> {
    state
        .selected
        .as_ref()
        .ok_or_else(|| "no record is selected".to_owned())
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

fn safe_stem(name: &str) -> String {
    let tail = name.rsplit(['\\', '/']).next().unwrap_or(name);
    let stem = tail.rsplit_once('.').map_or(tail, |(s, _)| s);
    let cleaned: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "sound".to_owned()
    } else {
        cleaned
    }
}
