//! Export and import pipelines for editable `rGUI` screen documents (`.gui.json`,
//! `.gui.yaml`) and cut sprite textures (`sprites/`).

use super::import::{ImportRequest, StagedImport};
use super::{ExportPayload, open_records, selected_record, stem_of};
use crate::content::key_of;
use crate::edit::{EditKey, key_of_selected};
use crate::state::{LOOSE, State};
use ddon_client::Layout;
use ddon_export::document::TextForm;
use ddon_export::gui::{
    self, GuiDocument, ImportKind, cut_sprites, export_document, import_document, resolved_paths,
};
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
    let doc = export_document(bytes, layout, Some(&resolved)).map_err(|e| e.to_string())?;
    let doc_bytes = serialize_gui_doc(&doc, form)?;
    let stem = stem_of(&selected.entry.path);
    let ext = form.extension();
    let doc_name = format!("{stem}.gui.{ext}");
    if !include_sprites {
        let (title, filter_name) = match form {
            TextForm::Json => ("Export GUI JSON Document", "GUI JSON (*.gui.json, *.json)"),
            TextForm::Yaml => ("Export GUI YAML Document", "GUI YAML (*.gui.yaml, *.yaml)"),
        };
        return Ok(ExportPayload::SingleFile {
            title: title.to_owned(),
            default_name: doc_name,
            filter_name: filter_name.to_owned(),
            extensions: vec![ext.to_owned()],
            bytes: doc_bytes,
            sidecars: BTreeMap::new(),
        });
    }
    let images = gui_raster::textures(&resolver, &key).images;
    let report = cut_sprites(&doc, &images).map_err(|error| error.to_string())?;
    let mut files = BTreeMap::new();
    files.insert(doc_name, doc_bytes);
    for sprite in &report.sprites {
        files.insert(format!("sprites/{}", sprite.file), sprite.png.clone());
    }
    let sidecar = serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?;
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
    let doc = deserialize_gui_doc(doc_bytes, form, file_name)?;
    let outcome = import_document(original, &doc, doc.layout)
        .map_err(|error| format!("{file_name}: {error}"))?;
    let kind_label = match outcome.kind {
        ImportKind::Identical => "identical",
        ImportKind::ValuesEdited => "values-edited",
        ImportKind::Rebuilt => "rebuilt",
    };
    let object_count = gui_object_count(&doc);
    Ok(StagedImport {
        key,
        class: "rGUI",
        label: format!("{file_name} -> .gui ({kind_label}, {object_count} objects)"),
        bytes: outcome.bytes,
    })
}

fn serialize_gui_doc(doc: &GuiDocument, form: TextForm) -> Result<Vec<u8>, String> {
    match form {
        TextForm::Json => {
            let mut bytes = serde_json::to_vec_pretty(doc).map_err(|e| e.to_string())?;
            bytes.push(b'\n');
            Ok(bytes)
        }
        TextForm::Yaml => serde_saphyr::to_string(doc)
            .map(String::into_bytes)
            .map_err(|error| error.to_string()),
    }
}

fn deserialize_gui_doc(bytes: &[u8], form: TextForm, name: &str) -> Result<GuiDocument, String> {
    match form {
        TextForm::Json => serde_json::from_slice(bytes).map_err(|error| format!("{name}: {error}")),
        TextForm::Yaml => {
            serde_saphyr::from_slice(bytes).map_err(|error| format!("{name}: {error}"))
        }
    }
}

fn gui_object_count(doc: &GuiDocument) -> usize {
    fn count(nodes: &[gui::ObjectDoc]) -> usize {
        nodes.iter().map(|node| 1 + count(&node.children)).sum()
    }
    doc.animations
        .iter()
        .map(|anim| count(&anim.objects) + anim.unlinked_objects.len())
        .sum()
}
