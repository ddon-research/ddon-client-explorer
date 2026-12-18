//! Batch tree export (raw, JSON, YAML, PNG, WAV) and Table CSV/TSV export & bulk import.

use super::import::ImportRequest;
use super::{
    ExportPayload, PngPixelSidecar, SoundFormat, encode_pcm, open_records, selected_record, stem_of,
};
use crate::content::{Records, Selected};
use crate::edit::key_of_selected;
use crate::handlers::table::{self, DelimitedFormat, TableData};
use crate::handlers::table_enrich::client_enricher;
use crate::sound;
use crate::state::{LOOSE, State};
use crate::tree::Entry;
use ddon_client::core::Resource;
use ddon_client::document::Placement;
use ddon_client::enrich::Translation;
use ddon_client::texture::Texture;
use ddon_export::document::{self, ClientEnricher, TextForm, Views};
use ddon_export::texture::{self, Coverage, PixelHash};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Target format for batch tree export across multiple selected entries or a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchExportKind {
    /// Extract raw resource bytes preserving the archive relative path.
    Raw,
    /// Export schema-supported records as enriched JSON documents.
    Json,
    /// Export schema-supported records as enriched YAML documents.
    Yaml,
    /// Export `rTexture` entries (mip 0) as PNG + pixel-hash sidecar.
    TexturePng,
    /// Export playable sound entries as 16-bit PCM WAV.
    SoundWav,
}

impl BatchExportKind {
    /// Dialog window title for picking the destination folder.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Raw => "Batch Extract Raw Files",
            Self::Json => "Batch Export JSON Documents",
            Self::Yaml => "Batch Export YAML Documents",
            Self::TexturePng => "Batch Export Texture PNGs",
            Self::SoundWav => "Batch Export Sound WAVs",
        }
    }
}

/// Exports `entries` into an [`ExportPayload::Folder`] preserving relative paths.
///
/// # Errors
///
/// Returns an explanation if no client is open, `entries` is empty, no entry matches `kind`,
/// or a matching entry fails to read or export.
pub fn export_batch(
    state: &State,
    entries: &[usize],
    kind: BatchExportKind,
) -> Result<ExportPayload, String> {
    if entries.is_empty() {
        return Err("no tree entries selected for batch export".to_owned());
    }
    let records = open_records(state)?;
    let (effect, enricher) = if matches!(kind, BatchExportKind::Json | BatchExportKind::Yaml) {
        (
            crate::model3d::effect(records).ok(),
            Some(client_enricher(
                records,
                state.translating.translation(),
                Placement::Inline,
            )),
        )
    } else {
        (None, None)
    };
    let mut files = BTreeMap::new();
    let mut matched = 0usize;
    let mut first_error: Option<String> = None;

    for &entry_idx in entries {
        let Some(entry) = state.tree.entry(entry_idx) else {
            continue;
        };
        if !entry_matches_batch_kind(entry, kind) {
            continue;
        }
        matched += 1;
        let selected = load_selected_for_batch(state, records, entry);
        let res = export_one_batch_entry(
            state,
            records,
            &selected,
            effect.as_ref(),
            enricher.as_ref(),
            kind,
            &mut files,
        );
        if let Err(err) = res {
            first_error.get_or_insert_with(|| format!("{}: {err}", entry.slashed()));
        }
    }

    if matched == 0 {
        return Err("no entries in the selection support this batch export format".to_owned());
    }
    if files.is_empty() {
        return Err(first_error.unwrap_or_else(|| "batch export produced no files".to_owned()));
    }
    if let Some(err) = first_error {
        let summary = format!("Some files failed during batch export; first error: {err}\n");
        insert_unique(&mut files, "_batch_errors.txt", summary.into_bytes());
    }
    Ok(ExportPayload::Folder {
        title: kind.title().to_owned(),
        files,
    })
}

fn entry_matches_batch_kind(entry: &Entry, kind: BatchExportKind) -> bool {
    match kind {
        BatchExportKind::Raw => true,
        BatchExportKind::Json | BatchExportKind::Yaml => {
            ddon_client::catalog::by_class(entry.class).is_some()
        }
        BatchExportKind::TexturePng => entry.class == "rTexture",
        BatchExportKind::SoundWav => sound::plays(entry.class),
    }
}

fn load_selected_for_batch(state: &State, records: &Records, entry: &Entry) -> Selected {
    let archive = entry.archive.map_or_else(
        || LOOSE.to_owned(),
        |idx| state.tree.archives.get(idx).cloned().unwrap_or_default(),
    );
    let overlay = state
        .edits
        .stack
        .overlay_bytes(&archive, &entry.slashed(), entry.type_id);
    let bytes = match overlay {
        Some(bytes) => Ok(bytes),
        None => records.read_held(&entry.held).map(Arc::new),
    };
    Selected {
        entry: entry.clone(),
        archive,
        bytes,
    }
}

fn export_one_batch_entry(
    state: &State,
    records: &Records,
    selected: &Selected,
    effect: Option<&ddon_client::shader::Effect>,
    enricher: Option<&ClientEnricher>,
    kind: BatchExportKind,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    let slashed = selected.entry.slashed();
    match kind {
        BatchExportKind::Raw => {
            let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
            insert_unique(files, &slashed, bytes.as_ref().clone());
        }
        BatchExportKind::Json | BatchExportKind::Yaml => {
            let form = if kind == BatchExportKind::Json {
                TextForm::Json
            } else {
                TextForm::Yaml
            };
            let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
            let class = selected
                .class()
                .ok_or_else(|| format!("no schema class for {}", selected.entry.class))?;
            let views = Views {
                effect,
                enricher,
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
            .map_err(|e| e.to_string())?;
            let ext = form.extension();
            insert_unique(files, &format!("{slashed}.{ext}"), exported.document);
            if let Some(pixels) = exported.pixels {
                let dir_prefix = slashed.rsplit_once('/').map_or("", |(dir, _)| dir);
                let px_rel = if dir_prefix.is_empty() {
                    pixels_file
                } else {
                    format!("{dir_prefix}/{pixels_file}")
                };
                insert_unique(files, &px_rel, pixels);
            }
        }
        BatchExportKind::TexturePng => export_batch_texture_png(state, selected, files)?,
        BatchExportKind::SoundWav => export_batch_sound_wav(records, selected, files)?,
    }
    Ok(())
}

fn export_batch_texture_png(
    state: &State,
    selected: &Selected,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let tex = Texture::read(bytes, layout).map_err(|e| e.to_string())?;
    let image = texture::image_of(&tex).map_err(|e| e.to_string())?;
    let (_, images) = texture::Pixels::decode_mip(image, layout, 0, Coverage::Colour)
        .map_err(|e| e.to_string())?;
    let slashed = selected.entry.slashed();
    let base_stem = slashed
        .rsplit_once('.')
        .map_or(slashed.as_str(), |(s, _)| s);
    let multi = images.len() > 1;
    for (layer, rgba) in images.into_iter().enumerate() {
        let png_rel = if multi {
            format!("{base_stem}_{layer}.png")
        } else {
            format!("{base_stem}.png")
        };
        let png_bytes = texture::encode_png(&rgba).map_err(|e| e.to_string())?;
        let sidecar = serde_json::to_vec(&PngPixelSidecar {
            pixels_sha256: PixelHash::of(&rgba),
        })
        .map_err(|e| e.to_string())?;
        insert_unique(files, &format!("{png_rel}.json"), sidecar);
        insert_unique(files, &png_rel, png_bytes);
    }
    Ok(())
}

fn export_batch_sound_wav(
    records: &Records,
    selected: &Selected,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    let clips = sound::of(selected, records)
        .ok_or_else(|| format!("{} is not a sound resource", selected.entry.class))??;
    let slashed = selected.entry.slashed();
    let base_stem = slashed
        .rsplit_once('.')
        .map_or(slashed.as_str(), |(s, _)| s);
    let multi = clips.len() > 1;
    let mut wrote = false;
    let mut first_err: Option<String> = None;
    for (idx, clip) in clips.iter().enumerate() {
        match &clip.sound {
            Ok(snd) => match encode_pcm(&snd.pcm, SoundFormat::Wav) {
                Ok(wav) => {
                    let rel = if multi {
                        format!("{base_stem}_{idx:03}.wav")
                    } else {
                        format!("{base_stem}.wav")
                    };
                    insert_unique(files, &rel, wav);
                    wrote = true;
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
    if wrote {
        Ok(())
    } else {
        Err(first_err.unwrap_or_else(|| "sound produced no WAV clips".to_owned()))
    }
}

fn insert_unique(files: &mut BTreeMap<String, Vec<u8>>, rel: &str, bytes: Vec<u8>) {
    if !files.contains_key(rel) {
        files.insert(rel.to_owned(), bytes);
        return;
    }
    let (stem, ext) = rel.rsplit_once('.').unwrap_or((rel, ""));
    let mut suffix = 1usize;
    loop {
        let candidate = if ext.is_empty() {
            format!("{stem}_{suffix}")
        } else {
            format!("{stem}_{suffix}.{ext}")
        };
        if let std::collections::btree_map::Entry::Vacant(entry) = files.entry(candidate) {
            entry.insert(bytes);
            return;
        }
        suffix += 1;
    }
}

/// Exports the visible rows of `table` as a raw CSV or TSV file ready for bulk re-import.
#[must_use]
pub fn export_table_delimited(
    selected: &Selected,
    table: &TableData,
    visible: &[usize],
    format: DelimitedFormat,
) -> ExportPayload {
    let stem = stem_of(&selected.entry.path);
    let ext = format.extension();
    let text = table.to_delimited_raw(visible, format);
    ExportPayload::SingleFile {
        title: format!("Export Table {}", format.label()),
        default_name: format!("{stem}.{ext}"),
        filter_name: format!("{} Table (*.{ext})", format.label()),
        extensions: vec![ext.to_owned()],
        bytes: text.into_bytes(),
        sidecars: BTreeMap::new(),
    }
}

/// Builds an [`ImportRequest::TableDelimited`] from the currently selected record and table.
///
/// # Errors
///
/// Returns an explanation if no record is selected.
pub fn prepare_table_import(state: &State, table: &TableData) -> Result<ImportRequest, String> {
    let selected = selected_record(state)?;
    Ok(ImportRequest::TableDelimited {
        key: key_of_selected(selected),
        class: selected.entry.class,
        slashed_path: selected.entry.slashed(),
        document: table.document.clone(),
        translation: state.translating.translation().cloned().map(Arc::new),
    })
}

/// Parses CSV/TSV `bytes`, applies changed cells onto `document`, and returns
/// `(document_label_for_json_staging, updated_json_text)`.
///
/// # Errors
///
/// Returns an explanation if CSV/TSV parsing fails, no cell values changed, or a cell fails
/// type parsing.
pub fn import_table_delimited_bytes(
    class: &'static str,
    slashed_path: &str,
    document: &Value,
    translation: Option<&Translation>,
    file_name: &str,
    bytes: &[u8],
) -> Result<(String, String), String> {
    let table = TableData::from_json(class, slashed_path, document.clone(), translation);
    let outcome = table::apply_delimited_import(&table, file_name, bytes)?;
    if outcome.updated_cells == 0 {
        return Err(format!(
            "no edited cells in `{file_name}` differed from the current table"
        ));
    }
    let label = format!("{file_name}.json");
    Ok((label, outcome.updated_json))
}
