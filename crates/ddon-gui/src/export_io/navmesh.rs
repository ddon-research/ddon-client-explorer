//! Export and import pipelines for `rNavigationMesh` (`.nav`) to/from glTF 2.0 / GLB
//! with `.ddon-navmesh.json` sidecars.

use super::import::{ImportRequest, StagedImport};
use super::scene::ModelContainer;
use super::{ExportPayload, selected_record, stem_of};
use crate::edit::{EditKey, key_of_selected};
use crate::state::State;
use ddon_client::Layout;
use ddon_export::navmesh::{self, ExportSource, ImportSource, Sidecar};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Exports the selected `rNavigationMesh` (`.nav`) as glTF or GLB with its
/// `.ddon-navmesh.json` sidecar.
///
/// # Errors
///
/// Returns an error when no `rNavigationMesh` record is selected or export fails.
pub fn export_navmesh(state: &State, container: ModelContainer) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rNavigationMesh" {
        return Err(format!(
            "navmesh export requires rNavigationMesh, not {}",
            selected.entry.class
        ));
    }
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let stem = stem_of(&selected.entry.path);
    let source_path = selected.entry.slashed();
    let exported = navmesh::export(&ExportSource {
        bytes,
        layout,
        stem: &stem,
        source_path: &source_path,
        container: container.into(),
        name: &stem,
    })
    .map_err(|error| error.0)?;
    let sidecar_bytes = serde_json::to_vec_pretty(&exported.sidecar)
        .map_err(|error| format!("navmesh sidecar failed to serialize: {error}"))?;
    let mut files = BTreeMap::new();
    let ext = match container {
        ModelContainer::Gltf => "gltf",
        ModelContainer::Glb => "glb",
    };
    files.insert(format!("{stem}.{ext}"), exported.document);
    if let Some(buffer) = exported.buffer {
        files.insert(format!("{stem}.bin"), buffer);
    }
    files.insert(format!("{stem}.ddon-navmesh.json"), sidecar_bytes);
    let title = match container {
        ModelContainer::Gltf => "Export Navmesh glTF + Sidecar",
        ModelContainer::Glb => "Export Navmesh GLB + Sidecar",
    };
    Ok(ExportPayload::Folder {
        title: title.to_owned(),
        files,
    })
}

/// Builds an [`ImportRequest::Navmesh`] for the currently selected `rNavigationMesh`.
///
/// # Errors
///
/// Returns an error when no `rNavigationMesh` record is selected.
pub fn prepare_navmesh_import(state: &State) -> Result<ImportRequest, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rNavigationMesh" {
        return Err(format!(
            "navmesh import requires rNavigationMesh, not {}",
            selected.entry.class
        ));
    }
    let original = Arc::clone(selected.bytes.as_ref().map_err(Clone::clone)?);
    Ok(ImportRequest::Navmesh {
        key: key_of_selected(selected),
        layout: state.client_build().layout(),
        original,
    })
}

/// Compiles a glTF/GLB document and optional `.ddon-navmesh.json` sidecar back into
/// `rNavigationMesh` (`.nav`) bytes using `original` as the base template.
///
/// # Errors
///
/// Returns an error if the sidecar fails to parse or navmesh import fails.
pub fn import_navmesh_files(
    key: EditKey,
    layout: Layout,
    original: &[u8],
    file_name: &str,
    document: &[u8],
    sidecar: Option<&[u8]>,
    buffer_reader: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<StagedImport, String> {
    let parsed_sidecar: Option<Sidecar> = sidecar
        .map(|bytes| {
            serde_json::from_slice(bytes)
                .map_err(|error| format!("invalid .ddon-navmesh.json sidecar: {error}"))
        })
        .transpose()?;
    let buf_cb =
        |uri: &str| buffer_reader(uri).map_err(ddon_export::gltf_builder::BufferError::Missing);
    let imported = navmesh::import(&ImportSource {
        document,
        buffer: &buf_cb,
        sidecar: parsed_sidecar.as_ref(),
        base_nav: Some(original),
        layout,
    })
    .map_err(|error| error.0)?;
    let status = if imported.identical {
        "identical"
    } else {
        "updated"
    };
    Ok(StagedImport {
        key,
        class: "rNavigationMesh",
        label: format!(
            "{file_name} -> .nav ({status}, {} nodes, {} tris)",
            imported.summary.nodes, imported.summary.triangles
        ),
        bytes: imported.bytes,
    })
}
