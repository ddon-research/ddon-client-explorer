//! Pure stage glTF/GLB + `stNNNN.ddon-stage.json` sidecar importer producing staged
//! `rLayout` (`.lot`), `rModel` (`.mod`), and `rCollision`/`rObjCollision` edits.

use super::import::{ImportRequest, StagedImport, import_collision_files, import_model_files};
use super::{buffer_adapter, open_records, parse_sidecar};
use crate::content::Records;
use crate::edit::EditKey;
use crate::model3d;
use crate::state::State;
use crate::tree::Tree;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::dti::type_id_of_class;
use ddon_client::shader::Effect;
use ddon_client::stage_layout::StageLayout;
use ddon_export::modding::validate::sha256_hex;
use ddon_export::stage::import::{RecordKey, apply_layout_moves, is_model_layer, placed_nodes};
use ddon_export::stage::scene_meshes;
use ddon_export::stage::sidecar::{DrawnFile, PlacedLayout, StageSidecar};
use ddon_render::glam::Mat4;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

/// Client entry lookup captured when a stage import starts, comparing identity by `Arc`
/// pointer equality so [`ImportRequest`] stays `Clone + PartialEq`.
#[derive(Clone)]
pub struct StageImportClient {
    records: Records,
    tree: Arc<Tree>,
}

impl fmt::Debug for StageImportClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StageImportClient")
            .field("entries", &self.tree.entries.len())
            .finish_non_exhaustive()
    }
}

impl PartialEq for StageImportClient {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.records.index, &other.records.index)
            && Arc::ptr_eq(&self.tree, &other.tree)
    }
}

impl StageImportClient {
    /// Reads `entry` in `archive` from the open client and verifies its `base_sha256`.
    pub(crate) fn resolve_entry(
        &self,
        archive: &str,
        entry: &str,
        base_sha256: &str,
    ) -> Result<(u32, Vec<u8>), String> {
        let want_arc = archive.replace('\\', "/");
        let want_entry = entry.replace('\\', "/");
        let found = self
            .tree
            .entries
            .iter()
            .find(|item| {
                let item_arc = item
                    .archive
                    .and_then(|idx| self.tree.archives.get(idx))
                    .map_or_default(String::as_str)
                    .replace('\\', "/");
                item_arc.eq_ignore_ascii_case(&want_arc)
                    && item.slashed().eq_ignore_ascii_case(&want_entry)
            })
            .ok_or_else(|| format!("{want_entry} in {want_arc}: entry not found in open client"))?;
        let bytes = self.records.read_held(&found.held)?;
        let sha = sha256_hex(&bytes);
        if !sha.eq_ignore_ascii_case(base_sha256) {
            return Err(format!(
                "{want_entry} in {want_arc}: client entry does not match stage sidecar \
                 (SHA-256 {sha}, expected {base_sha256})"
            ));
        }
        Ok((found.type_id, bytes))
    }
}

/// Context captured from the open client to validate and compile an edited stage export.
#[derive(Debug, Clone, PartialEq)]
pub struct StageImportContext {
    /// Target binary layout.
    pub layout: Layout,
    /// Client shader effect file for recompiling modified models.
    pub effect: Option<Arc<Effect>>,
    /// Client entry reader and SHA-256 verifier.
    pub client: StageImportClient,
}

/// Result of importing an edited stage glTF/GLB and its `stNNNN.ddon-stage.json` sidecar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageImportOutcome {
    /// Stage number from the sidecar.
    pub stage: u32,
    /// Scene file name.
    pub scene_name: String,
    /// Compiled edits ready to stage into the edit buffer.
    pub staged: Vec<StagedImport>,
    /// Human-readable summary line per changed layout or drawn file.
    pub summary_lines: Vec<String>,
    /// Number of layouts and drawn files that matched the base export unchanged.
    pub unchanged_count: usize,
}

/// Builds an [`ImportRequest::Stage`] from the open client state.
pub fn prepare_stage_import(state: &State) -> Result<ImportRequest, String> {
    let records = open_records(state)?;
    let effect = model3d::effect(records).ok().map(Arc::new);
    Ok(ImportRequest::Stage(StageImportContext {
        layout: state.client_build().layout(),
        effect,
        client: StageImportClient {
            records: records.clone(),
            tree: Arc::clone(&state.tree),
        },
    }))
}

/// Imports an edited stage `.gltf`/`.glb` and its `stNNNN.ddon-stage.json` sidecar, returning
/// staged `.lot` and modified model/collision edits with a summary.
pub fn import_stage_files(
    ctx: &StageImportContext,
    scene_name: &str,
    scene_bytes: &[u8],
    sidecar_bytes: &[u8],
    file_reader: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<StageImportOutcome, String> {
    let sidecar: StageSidecar = parse_sidecar("stage", sidecar_bytes)?;
    let (scene_json, _) =
        ddon_export::gltf_read::extract_gltf_json(scene_bytes).map_err(|e| e.to_string())?;
    let stem = scene_name
        .rsplit_once('.')
        .map_or(scene_name, |(head, _)| head);
    let primary = format!("{stem} objects");
    let canonical = format!("st{:04} objects", sidecar.stage);
    let mut placed = placed_nodes(&scene_json, &[&primary, &canonical]);
    placed.refuse_unplaced(&sidecar);
    let mut findings = placed.refused;
    let mut staged = Vec::new();
    let mut summary_lines = Vec::new();
    let mut unchanged_count = 0usize;

    for layout in &sidecar.layouts {
        match import_layout(ctx, layout, &placed.matrices, &sidecar.parts_layouts) {
            Ok(Some((item, line))) => {
                staged.push(item);
                summary_lines.push(line);
            }
            Ok(None) => unchanged_count += 1,
            Err(why) => findings.push(format!("{}: {why}", layout.file)),
        }
    }
    for drawn in &sidecar.drawn {
        match import_drawn(ctx, drawn, file_reader) {
            Ok(Some((item, line))) => {
                staged.push(item);
                summary_lines.push(line);
            }
            Ok(None) => unchanged_count += 1,
            Err(why) => findings.push(format!("{}/{}: {why}", drawn.folder, drawn.name)),
        }
    }
    let read_mesh_file = buffer_adapter(file_reader);
    findings.extend(scene_meshes::edited_in_scene(
        scene_bytes,
        &sidecar.drawn,
        &read_mesh_file,
    ));
    if !findings.is_empty() {
        return Err(findings.join("\n"));
    }
    Ok(StageImportOutcome {
        stage: sidecar.stage,
        scene_name: scene_name.to_owned(),
        staged,
        summary_lines,
        unchanged_count,
    })
}

fn import_layout(
    ctx: &StageImportContext,
    layout: &PlacedLayout,
    matrices: &BTreeMap<RecordKey, Mat4>,
    parts_layouts: &[String],
) -> Result<Option<(StagedImport, String)>, String> {
    let entry = &layout.entry;
    let (type_id, base) =
        ctx.client
            .resolve_entry(&entry.archive, &entry.entry, &entry.base_sha256)?;
    let outcome = apply_layout_moves(&base, ctx.layout, &layout.file, matrices, parts_layouts)
        .map_err(|error| error.to_string())?;
    if outcome.moved.is_empty() {
        return Ok(None);
    }
    let lot_type = type_id_of_class(StageLayout::CLASS).unwrap_or(type_id);
    let key = EditKey::new(entry.archive.clone(), entry.entry.clone(), lot_type);
    let summary = format!("layout {}: moved {}", entry.entry, outcome.moved.join(", "));
    Ok(Some((
        StagedImport {
            key,
            class: "rLayout",
            label: format!(
                "stage import -> {} ({} moved)",
                entry.entry,
                outcome.moved.len()
            ),
            bytes: outcome.bytes,
        },
        summary,
    )))
}

fn import_drawn(
    ctx: &StageImportContext,
    drawn: &DrawnFile,
    file_reader: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Option<(StagedImport, String)>, String> {
    let mut edited = false;
    for (file, hash) in &drawn.written {
        let bytes = file_reader(&format!("{}/{file}", drawn.folder))?;
        if !sha256_hex(&bytes).eq_ignore_ascii_case(hash) {
            edited = true;
            break;
        }
    }
    if !edited {
        return Ok(None);
    }
    let entry = &drawn.entry;
    let (type_id, original) =
        ctx.client
            .resolve_entry(&entry.archive, &entry.entry, &entry.base_sha256)?;
    let doc_rel = format!("{}/{}.gltf", drawn.folder, drawn.name);
    let doc_bytes = file_reader(&doc_rel)?;
    let part_reader = |uri: &str| file_reader(&format!("{}/{uri}", drawn.folder));
    if is_model_layer(&drawn.layer) {
        let effect = ctx
            .effect
            .as_deref()
            .ok_or_else(|| "stage model import requires DDOShaderPackage.mfx".to_owned())?;
        let sidecar_bytes = file_reader(&format!("{}/{}.ddon.json", drawn.folder, drawn.name))?;
        let key = EditKey::new(entry.archive.clone(), entry.entry.clone(), type_id);
        let staged = import_model_files(
            key,
            ctx.layout,
            effect,
            &format!("{}.gltf", drawn.name),
            &doc_bytes,
            &sidecar_bytes,
            &part_reader,
        )?;
        let line = format!("model {}: edited", entry.entry);
        return Ok(Some((staged, line)));
    }
    let class = match drawn.layer.as_str() {
        "object collision" => "rObjCollision",
        "scroll collision" | "effect collision" => "rCollision",
        other => return Err(format!("edited {other} files are not supported")),
    };
    let key = EditKey::new(entry.archive.clone(), entry.entry.clone(), type_id);
    let staged = import_collision_files(
        key,
        class,
        ctx.layout,
        &original,
        &format!("{}.gltf", drawn.name),
        &doc_bytes,
        &part_reader,
    )?;
    let line = format!("collision {}: edited", entry.entry);
    Ok(Some((staged, line)))
}
