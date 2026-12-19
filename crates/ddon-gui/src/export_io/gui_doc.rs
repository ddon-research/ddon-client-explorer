//! Export and import pipelines for editable `rGUI` screen documents (`.gui.json`,
//! `.gui.yaml`) and cut sprite textures (`sprites/`).

use super::import::{ImportRequest, StagedImport};
use super::{ExportPayload, open_records, selected_record, stem_of};
use crate::content::key_of;
use crate::edit::{EditKey, key_of_selected};
use crate::state::{LOOSE, State};
use ddon_client::Layout;
use ddon_export::document::TextForm;
use ddon_export::gui::{GuiDocument, ImportKind, export_bundle, import_document, resolved_paths};
use ddon_export::gui_raster;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Exports the selected `rGUI` screen as an editable `.gui.json` or `.gui.yaml` document,
/// optionally cutting referenced atlas rectangles into `sprites/*.png` and
/// `sprites/sprites.json`.
pub fn export_gui_document(
    state: &State,
    form: TextForm,
    include_sprites: bool,
) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rGUI" {
        return Err(format!(
            "GUI document export requires rGUI, not {}",
            selected.entry.class
        ));
    }
    let records = open_records(state)?;
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let mut resolver = records.resolver();
    if let Some(archives) = &mut resolver.archives {
        archives.own = (selected.archive != LOOSE).then_some(selected.archive.as_str());
    }
    let key = key_of(&selected.entry);
    let resolved = resolved_paths(&resolver, &key);
    let images = include_sprites.then(|| gui_raster::textures(&resolver, &key).images);
    let bundle = export_bundle(bytes, layout, form, Some(&resolved), images.as_ref())
        .map_err(|error| error.to_string())?;
    let stem = stem_of(&selected.entry.path);
    let ext = form.extension();
    let doc_name = format!("{stem}.gui.{ext}");
    let Some((report, sidecar)) = bundle.sprites else {
        let (title, filter_name) = match form {
            TextForm::Json => ("Export GUI JSON Document", "GUI JSON (*.gui.json, *.json)"),
            TextForm::Yaml => ("Export GUI YAML Document", "GUI YAML (*.gui.yaml, *.yaml)"),
        };
        return Ok(ExportPayload::SingleFile {
            title: title.to_owned(),
            default_name: doc_name,
            filter_name: filter_name.to_owned(),
            extensions: vec![ext.to_owned()],
            bytes: bundle.document_bytes,
            sidecars: BTreeMap::new(),
        });
    };
    let mut files = BTreeMap::new();
    files.insert(doc_name, bundle.document_bytes);
    for sprite in &report.sprites {
        files.insert(format!("sprites/{}", sprite.file), sprite.png.clone());
    }
    files.insert("sprites/sprites.json".to_owned(), sidecar);
    Ok(ExportPayload::Folder {
        title: "Export GUI Document + Sprites".to_owned(),
        files,
    })
}

/// Builds an [`ImportRequest::GuiDocument`] for the currently selected `rGUI` screen.
pub fn prepare_gui_import(state: &State) -> Result<ImportRequest, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rGUI" {
        return Err(format!(
            "GUI document import requires rGUI, not {}",
            selected.entry.class
        ));
    }
    let original = Arc::clone(selected.bytes.as_ref().map_err(Clone::clone)?);
    Ok(ImportRequest::GuiDocument {
        key: key_of_selected(selected),
        layout: state.client_build().layout(),
        original,
    })
}

/// Compiles an edited `.gui.json` or `.gui.yaml` document back into a binary `rGUI` staged
/// import using `original` as its template.
pub fn import_gui_document_bytes(
    key: EditKey,
    _layout: Layout,
    original: &[u8],
    file_name: &str,
    doc_bytes: &[u8],
) -> Result<StagedImport, String> {
    let ext = file_name.rsplit('.').next().unwrap_or_default();
    let form = TextForm::of_extension(ext).ok_or_else(|| {
        format!("{file_name}: expected a .gui.json, .gui.yaml, or .gui.yml document")
    })?;
    let doc = GuiDocument::from_bytes(doc_bytes, form)
        .map_err(|error| format!("{file_name}: {error}"))?;
    let outcome = import_document(original, &doc, doc.layout)
        .map_err(|error| format!("{file_name}: {error}"))?;
    let kind_label = match outcome.kind {
        ImportKind::Identical => "identical",
        ImportKind::ValuesEdited => "values-edited",
        ImportKind::Rebuilt => "rebuilt",
    };
    let object_count = doc.object_count();
    Ok(StagedImport {
        key,
        class: "rGUI",
        label: format!("{file_name} -> .gui ({kind_label}, {object_count} objects)"),
        bytes: outcome.bytes,
    })
}
