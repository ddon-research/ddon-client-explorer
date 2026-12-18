//! Pure external-format importers (PNG/DDS, BMFont, glTF + sidecar, WAV/FLAC/OGG) producing
//! compiled resource bytes ready to stage into the in-memory edit buffer.

use super::stage_import::StageImportContext;
use super::{open_records, selected_record};
use crate::edit::{EditKey, key_of_selected};
use crate::model3d;
use crate::state::{LOOSE, State};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::dti;
use ddon_client::gui_font::GuiFont;
use ddon_client::model::ModelFile;
use ddon_client::shader::Effect;
use ddon_client::sound_source_ogg::{CAPTURE_PATTERN, OggVorbis};
use ddon_client::texture::Texture;
use ddon_client::wave::Wave;
use ddon_export::collision::{self, ImportSource as CollisionImportSource, Kind as CollisionKind};
use ddon_export::font::{self, PageFiles, browser as browser_font};
use ddon_export::model::{self, ImportSource, Sidecar};
use ddon_export::sound::{self as audio, Imported};
use ddon_export::texture::{self, Coverage, Fidelity, Picture, PixelHash, Pngs};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::Arc;

/// DDS magic header (`"DDS "`).
const DDS_MAGIC: [u8; 4] = *b"DDS ";

/// Context captured from the open client so a BMFont import can preserve unchanged pages and
/// stage both the font file and any modified texture pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontImportContext {
    /// Edit key of the font entry (`.gfd` or `.bft`).
    pub key: EditKey,
    /// Font resource class (`"rGUIFont"` or `"rBrowserFont"`).
    pub class: &'static str,
    /// Client layout.
    pub layout: Layout,
    /// Original page textures keyed by texture file name (e.g. `font_00.tex`), each paired
    /// with its archive edit key and original `.tex` bytes.
    pub original_pages: BTreeMap<String, (EditKey, Vec<u8>)>,
}

/// Typed external-file import request handed to the composition root for native file picking.
#[derive(Debug, Clone, PartialEq)]
pub enum ImportRequest {
    /// Pick a `.png` or `.dds` file (or multiple layer `.png` files) and compile into the
    /// selected `rTexture`.
    Texture {
        /// Target entry key.
        key: EditKey,
        /// Client layout.
        layout: Layout,
        /// Original `.tex` bytes used as the format template.
        original: Arc<Vec<u8>>,
        /// Coverage channel convention (`Colour` or `Alpha`).
        coverage: Coverage,
    },
    /// Pick a BMFont descriptor (`.fnt` or `.xml`) beside its `.ddon.json` sidecar and PNG
    /// pages, and compile back into `rGUIFont` or `rBrowserFont`.
    Font(FontImportContext),
    /// Pick a `.gltf` or `.glb` model beside its `.ddon.json` sidecar and `.bin` buffers, and
    /// compile back into `rModel`.
    Model {
        /// Target entry key.
        key: EditKey,
        /// Client layout.
        layout: Layout,
        /// Effect file providing vertex input layouts.
        effect: Arc<Effect>,
    },
    /// Pick a `.gltf` or `.glb` collision document beside its `.bin` buffers and compile back
    /// into `rCollision` or `rObjCollision`.
    Collision {
        /// Target entry key.
        key: EditKey,
        /// Collision resource class (`"rCollision"` or `"rObjCollision"`).
        class: &'static str,
        /// Client layout.
        layout: Layout,
        /// Original `.sbc` or `.col` bytes used as template.
        original: Arc<Vec<u8>>,
    },
    /// Pick a `.wav`, `.flac`, or (for streams) `.ogg` file and compile into the selected
    /// sound resource.
    Sound {
        /// Target entry key.
        key: EditKey,
        /// Sound class (`"rSoundSourceMSADPCM"` or `"rSoundSourceOggVorbis"`).
        class: &'static str,
        /// Client layout.
        layout: Layout,
        /// Original `.xsew` or `.sngw` bytes used as template.
        original: Arc<Vec<u8>>,
    },
    /// Pick a `.gltf` or `.glb` motion document beside its `.ddon-motion.json` sidecar and
    /// `.bin` buffers, and compile back into `rMotionList`.
    Motion {
        /// Target entry key.
        key: EditKey,
        /// Client layout.
        layout: Layout,
    },
    /// Pick a `.gltf` or `.glb` camera document beside its `.ddon-camera.json` sidecar and
    /// `.bin` buffers, and compile back into `rCameraList`.
    Camera {
        /// Target entry key.
        key: EditKey,
        /// Client layout.
        layout: Layout,
    },
    /// Pick a `.gltf` or `.glb` navmesh document beside its `.ddon-navmesh.json` sidecar and
    /// `.bin` buffers, and compile back into `rNavigationMesh`.
    Navmesh {
        /// Target entry key.
        key: EditKey,
        /// Client layout.
        layout: Layout,
        /// Original `.nav` bytes used as template.
        original: Arc<Vec<u8>>,
    },
    /// Pick an edited `.gui.json` or `.gui.yaml` document and compile back into `rGUI`.
    GuiDocument {
        /// Target entry key.
        key: EditKey,
        /// Client layout.
        layout: Layout,
        /// Original `.gui` bytes used as template.
        original: Arc<Vec<u8>>,
    },
    /// Pick an exported stage `.gltf` or `.glb` beside its `stNNNN.ddon-stage.json` sidecar
    /// and import moved object layouts and modified models/collisions.
    Stage(StageImportContext),
    /// Pick a compiled shader program file to replace slot `program_index` in `rShaderPackage`.
    ShaderReplace {
        /// Target entry key.
        key: EditKey,
        /// Client layout.
        layout: Layout,
        /// Original `.spkg` bytes.
        original: Arc<Vec<u8>>,
        /// Program index across vertex, pixel, and geometry lists.
        program_index: usize,
    },
    /// Pick a folder holding `programs.json` and compiled shader programs to pack into
    /// `rShaderPackage`.
    ShaderPack {
        /// Target entry key.
        key: EditKey,
        /// Client layout.
        layout: Layout,
        /// Original `.spkg` bytes.
        original: Arc<Vec<u8>>,
    },
    /// Pick a `.csv` or `.tsv` spreadsheet to bulk-import back into the active table record.
    TableDelimited {
        /// Target entry key.
        key: EditKey,
        /// Resource class name.
        class: &'static str,
        /// Entry slashed path.
        slashed_path: String,
        /// Base JSON document for the table.
        document: serde_json::Value,
        /// Active translation table, when loaded.
        translation: Option<Arc<ddon_client::enrich::Translation>>,
    },
}

/// Compiled game resource ready to be staged into the edit buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedImport {
    /// Target entry key.
    pub key: EditKey,
    /// Resource class name.
    pub class: &'static str,
    /// Label stored in interchange metadata (must not end in `.json`/`.yaml`/`.yml`).
    pub label: String,
    /// Compiled binary resource payload.
    pub bytes: Vec<u8>,
}

/// One PNG layer (or single DDS file) and its optional `<png>.json` pixel-hash sidecar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureLayer<'a> {
    /// Encoded PNG or DDS bytes.
    pub bytes: &'a [u8],
    /// Optional `<png>.json` sidecar bytes (`{"pixels_sha256": "..."}`).
    pub sidecar: Option<&'a [u8]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PngPixelSidecar {
    pixels_sha256: PixelHash,
}

/// Builds an [`ImportRequest::Texture`] for the currently selected `rTexture` with
/// [`Coverage::Colour`].
pub fn prepare_texture_import(state: &State) -> Result<ImportRequest, String> {
    prepare_texture_import_with(state, Coverage::Colour)
}

/// Builds an [`ImportRequest::Texture`] for the currently selected `rTexture` using `coverage`.
pub fn prepare_texture_import_with(
    state: &State,
    coverage: Coverage,
) -> Result<ImportRequest, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rTexture" {
        return Err(format!(
            "texture import requires rTexture, not {}",
            selected.entry.class
        ));
    }
    let original = Arc::clone(selected.bytes.as_ref().map_err(Clone::clone)?);
    Ok(ImportRequest::Texture {
        key: key_of_selected(selected),
        layout: state.client_build().layout(),
        original,
        coverage,
    })
}

/// Compiles PNG or DDS `source_bytes` into an `rTexture` using `original` as template.
pub fn import_texture_bytes(
    key: EditKey,
    layout: Layout,
    original: &[u8],
    file_name: &str,
    source_bytes: &[u8],
) -> Result<StagedImport, String> {
    let layer = [TextureLayer {
        bytes: source_bytes,
        sidecar: None,
    }];
    import_texture_layers(key, layout, original, file_name, &layer, Coverage::Colour)
}

/// Compiles one DDS or one-or-more PNG `layers` (with optional `<png>.json` pixel-hash
/// sidecars and `coverage` convention) into an `rTexture` using `original` as template.
/// Unchanged PNGs matching their recorded `pixels_sha256` return `original` byte-for-byte.
pub fn import_texture_layers(
    key: EditKey,
    layout: Layout,
    original: &[u8],
    file_name: &str,
    layers: &[TextureLayer<'_>],
    coverage: Coverage,
) -> Result<StagedImport, String> {
    if layers.is_empty() {
        return Err("no texture input files provided".to_owned());
    }
    let like = Texture::read(original, layout).map_err(|error| error.to_string())?;
    let is_dds = layers.len() == 1
        && (layers[0].bytes.starts_with(&DDS_MAGIC)
            || file_name
                .rsplit('.')
                .next()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("dds")));
    let imported = if is_dds {
        texture::import(Picture::Dds(layers[0].bytes), &like, layout)
    } else {
        if layers
            .iter()
            .any(|layer| layer.bytes.starts_with(&DDS_MAGIC))
        {
            return Err("DDS import expects a single DDS file".to_owned());
        }
        let recorded: Vec<Option<PixelHash>> = layers
            .iter()
            .map(|layer| {
                layer
                    .sidecar
                    .map(|json| {
                        serde_json::from_slice::<PngPixelSidecar>(json)
                            .map(|sidecar| sidecar.pixels_sha256)
                            .map_err(|error| format!("invalid PNG sidecar JSON: {error}"))
                    })
                    .transpose()
            })
            .collect::<Result<Vec<_>, _>>()?;
        let files: Vec<Vec<u8>> = layers.iter().map(|layer| layer.bytes.to_vec()).collect();
        let pngs = Pngs {
            files: &files,
            recorded: &recorded,
            coverage,
        };
        texture::import(Picture::Png(pngs), &like, layout)
    }
    .map_err(|error| error.to_string())?;
    let bytes = if imported.fidelity == Fidelity::Unchanged {
        original.to_vec()
    } else {
        imported
            .texture
            .write(layout)
            .map_err(|error| error.to_string())?
    };
    Ok(StagedImport {
        key,
        class: "rTexture",
        label: format!("{file_name} -> .tex ({})", imported.fidelity),
        bytes,
    })
}

/// Derives sibling layer PNG file names (`<stem>_0.png`.. or `<stem>.0.png`..) when
/// `first_file_name` names layer `0` of a `count`-layer texture.
#[must_use]
pub fn texture_layer_names(first_file_name: &str, count: usize) -> Option<Vec<String>> {
    if count <= 1 {
        return None;
    }
    let (stem, ext) = first_file_name.rsplit_once('.')?;
    if !ext.eq_ignore_ascii_case("png") {
        return None;
    }
    let (prefix, sep) = stem
        .strip_suffix("_0")
        .map(|prefix| (prefix, '_'))
        .or_else(|| stem.strip_suffix(".0").map(|prefix| (prefix, '.')))?;
    Some(
        (0..count)
            .map(|layer| format!("{prefix}{sep}{layer}.{ext}"))
            .collect(),
    )
}

/// Parses a trailing layer index from `<stem>_<N>.png` or `<stem>.<N>.png`.
#[must_use]
pub fn texture_layer_index(file_name: &str) -> Option<usize> {
    let (stem, ext) = file_name.rsplit_once('.')?;
    if !ext.eq_ignore_ascii_case("png") {
        return None;
    }
    let (_, digits) = stem.rsplit_once(['_', '.'])?;
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

/// Builds an [`ImportRequest::Font`] for the currently selected `rGUIFont` or `rBrowserFont`.
pub fn prepare_font_import(state: &State) -> Result<ImportRequest, String> {
    let selected = selected_record(state)?;
    let class = selected.entry.class;
    if class != "rGUIFont" && class != "rBrowserFont" {
        return Err(format!(
            "BMFont import requires rGUIFont or rBrowserFont, not {class}"
        ));
    }
    let layout = state.client_build().layout();
    let mut original_pages = BTreeMap::new();
    if class == "rGUIFont" {
        let records = open_records(state)?;
        let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
        let gui_font = GuiFont::read(bytes, layout).map_err(|error| error.to_string())?;
        if let GuiFont::V10C06(found) = &gui_font
            && let Some(texture_id) = dti::type_id_of_class("rTexture")
        {
            let own = (selected.archive != LOOSE).then_some(selected.archive.as_str());
            for path in found.page_paths() {
                let text = String::from_utf8_lossy(path.as_bytes()).into_owned();
                let stem = text
                    .rsplit_once('.')
                    .map_or(text.as_str(), |(stem, _)| stem);
                let file_name = text.rsplit(['\\', '/']).next().unwrap_or(&text).to_owned();
                if let Some(holder) = records.index.resolve(stem, texture_id, own)
                    && let Ok(tex_bytes) = records.read(holder)
                {
                    let archive = records.index.archive_of(holder).to_owned();
                    let entry = format!("{}.tex", holder.info.path_text().replace('\\', "/"));
                    let page_key = EditKey::new(archive, entry, texture_id);
                    original_pages.insert(file_name, (page_key, tex_bytes));
                }
            }
        }
    }
    Ok(ImportRequest::Font(FontImportContext {
        key: key_of_selected(selected),
        class,
        layout,
        original_pages,
    }))
}

/// Compiles a BMFont descriptor, its `.ddon.json` sidecar, and PNG pages back into `.gfd`
/// (plus any modified page `.tex` files) or `.bft` staged imports.
pub fn import_font_files(
    ctx: &FontImportContext,
    descriptor: &[u8],
    sidecar: &[u8],
    png_reader: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<StagedImport>, String> {
    let font_png = |name: &str| png_reader(name).map_err(font::FontError::File);
    if ctx.class == "rBrowserFont" {
        let imported = browser_font::import(descriptor, sidecar, &font_png, ctx.layout)
            .map_err(|error| error.to_string())?;
        let target_stem = super::stem_of(&ctx.key.entry);
        let chosen = imported
            .iter()
            .find(|file| file.name.eq_ignore_ascii_case(&target_stem))
            .or_else(|| imported.first())
            .ok_or_else(|| "BMFont import produced no browser font files".to_owned())?;
        return Ok(vec![StagedImport {
            key: ctx.key.clone(),
            class: "rBrowserFont",
            label: format!("{}.bft (from BMFont)", chosen.name),
            bytes: chosen.bft.clone(),
        }]);
    }
    let texture_reader = |name: &str| -> Result<Option<Vec<u8>>, font::FontError> {
        Ok(ctx.original_pages.get(name).map(|(_, bytes)| bytes.clone()))
    };
    let files = PageFiles {
        png: &font_png,
        texture: &texture_reader,
    };
    let imported =
        font::import(descriptor, sidecar, &files, ctx.layout).map_err(|error| error.to_string())?;
    let mut staged = vec![StagedImport {
        key: ctx.key.clone(),
        class: "rGUIFont",
        label: "imported BMFont -> .gfd".to_owned(),
        bytes: imported.gfd,
    }];
    for page in imported.pages {
        if let Some((page_key, orig)) = ctx.original_pages.get(&page.file)
            && page.bytes != *orig
        {
            staged.push(StagedImport {
                key: page_key.clone(),
                class: "rTexture",
                label: format!("{} (from BMFont)", page.file),
                bytes: page.bytes,
            });
        }
    }
    Ok(staged)
}

/// Builds an [`ImportRequest::Model`] for the currently selected `rModel`.
pub fn prepare_model_import(state: &State) -> Result<ImportRequest, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rModel" {
        return Err(format!(
            "glTF import requires rModel, not {}",
            selected.entry.class
        ));
    }
    let records = open_records(state)?;
    let effect = Arc::new(model3d::effect(records)?);
    Ok(ImportRequest::Model {
        key: key_of_selected(selected),
        layout: state.client_build().layout(),
        effect,
    })
}

/// Compiles a `.gltf`/`.glb` document and its `.ddon.json` sidecar back into an `rModel`.
pub fn import_model_files(
    key: EditKey,
    layout: Layout,
    effect: &Effect,
    file_name: &str,
    document: &[u8],
    sidecar_bytes: &[u8],
    buffer_reader: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<StagedImport, String> {
    let sidecar: Sidecar = serde_json::from_slice(sidecar_bytes)
        .map_err(|error| format!("invalid model sidecar: {error}"))?;
    let buf_cb =
        |uri: &str| buffer_reader(uri).map_err(ddon_export::gltf_builder::BufferError::Missing);
    let imported = model::import(&ImportSource {
        document,
        sidecar: &sidecar,
        effect,
        buffer: &buf_cb,
    })
    .map_err(|error| error.to_string())?;
    let bytes = ModelFile::V210(imported.model)
        .write(layout)
        .map_err(|error| error.to_string())?;
    Ok(StagedImport {
        key,
        class: "rModel",
        label: format!("{file_name} -> .mod"),
        bytes,
    })
}

/// Builds an [`ImportRequest::Collision`] for the currently selected `rCollision` or
/// `rObjCollision`.
pub fn prepare_collision_import(state: &State) -> Result<ImportRequest, String> {
    let selected = selected_record(state)?;
    let class = selected.entry.class;
    if class != "rCollision" && class != "rObjCollision" {
        return Err(format!(
            "collision import requires rCollision or rObjCollision, not {class}"
        ));
    }
    let original = Arc::clone(selected.bytes.as_ref().map_err(Clone::clone)?);
    Ok(ImportRequest::Collision {
        key: key_of_selected(selected),
        class,
        layout: state.client_build().layout(),
        original,
    })
}

/// Compiles a `.gltf`/`.glb` document back into `.sbc` (`rCollision`) or `.col`
/// (`rObjCollision`) using `original` as its template.
pub fn import_collision_files(
    key: EditKey,
    class: &'static str,
    layout: Layout,
    original: &[u8],
    file_name: &str,
    document: &[u8],
    buffer_reader: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<StagedImport, String> {
    let (kind, ext) = match class {
        "rCollision" => (CollisionKind::Mesh, "sbc"),
        "rObjCollision" => (CollisionKind::Object, "col"),
        other => return Err(format!("collision import does not apply to {other}")),
    };
    let buf_cb =
        |uri: &str| buffer_reader(uri).map_err(ddon_export::gltf_builder::BufferError::Missing);
    let imported = collision::import(&CollisionImportSource {
        original,
        kind,
        layout,
        document,
        buffer: &buf_cb,
    })
    .map_err(|error| error.0)?;
    Ok(StagedImport {
        key,
        class,
        label: format!("{file_name} -> .{ext}"),
        bytes: imported.bytes,
    })
}

/// Builds an [`ImportRequest::Sound`] for the currently selected wave or stream.
pub fn prepare_sound_import(state: &State) -> Result<ImportRequest, String> {
    let selected = selected_record(state)?;
    let class = selected.entry.class;
    if class != "rSoundSourceMSADPCM" && class != "rSoundSourceOggVorbis" {
        return Err(format!(
            "sound import requires rSoundSourceMSADPCM or rSoundSourceOggVorbis, not {class}"
        ));
    }
    let original = Arc::clone(selected.bytes.as_ref().map_err(Clone::clone)?);
    Ok(ImportRequest::Sound {
        key: key_of_selected(selected),
        class,
        layout: state.client_build().layout(),
        original,
    })
}

/// Compiles WAV, FLAC, or OGG `source_bytes` back into an `.xsew` wave or `.sngw` stream
/// using `original` as its template.
pub fn import_sound_bytes(
    key: EditKey,
    class: &'static str,
    layout: Layout,
    original: &[u8],
    file_name: &str,
    source_bytes: &[u8],
) -> Result<StagedImport, String> {
    let (ext, bytes) = match class {
        "rSoundSourceOggVorbis" => {
            let stream = OggVorbis::read(original, layout).map_err(|error| error.to_string())?;
            let imported = if source_bytes.starts_with(&CAPTURE_PATTERN) {
                audio::rewrap_stream(&stream, source_bytes)
            } else {
                let pcm = audio::read_source(source_bytes).map_err(|error| error.to_string())?;
                audio::import_stream(&stream, &pcm)
            }
            .map_err(|error| error.to_string())?;
            let bytes = match imported {
                Imported::Unchanged => original.to_vec(),
                Imported::Changed(updated) => {
                    updated.write(layout).map_err(|error| error.to_string())?
                }
            };
            ("sngw", bytes)
        }
        "rSoundSourceMSADPCM" => {
            let wave = Wave::read(original, layout).map_err(|error| error.to_string())?;
            let pcm = audio::read_source(source_bytes).map_err(|error| error.to_string())?;
            let imported = audio::import_wave(&wave, &pcm).map_err(|error| error.to_string())?;
            let bytes = match imported {
                Imported::Unchanged => original.to_vec(),
                Imported::Changed(updated) => {
                    updated.write(layout).map_err(|error| error.to_string())?
                }
            };
            ("xsew", bytes)
        }
        other => {
            return Err(format!("sound import does not apply to {other}"));
        }
    };
    Ok(StagedImport {
        key,
        class,
        label: format!("{file_name} -> .{ext}"),
        bytes,
    })
}
