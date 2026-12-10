//! Pure stage glTF/GLB + `stNNNN.ddon-stage.json` sidecar importer producing staged
//! `rLayout` (`.lot`), `rModel` (`.mod`), and `rCollision`/`rObjCollision` edits.

use super::import::{ImportRequest, StagedImport, import_collision_files, import_model_files};
use super::open_records;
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
use ddon_export::stage::place::{Changed, place_at, placement};
use ddon_render::glam::{Mat4, Quat, Vec3};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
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

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ClientEntry {
    archive: String,
    entry: String,
    base_sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlacedLayout {
    file: String,
    #[serde(flatten)]
    entry: ClientEntry,
    placed: Vec<i32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawnFile {
    folder: String,
    name: String,
    layer: String,
    #[serde(flatten)]
    entry: ClientEntry,
    written: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageSidecar {
    stage: u32,
    layouts: Vec<PlacedLayout>,
    parts_layouts: Vec<String>,
    drawn: Vec<DrawnFile>,
}

type RecordKey = (String, i32);

#[derive(Default)]
struct Placed {
    matrices: BTreeMap<RecordKey, Mat4>,
    refused: Vec<String>,
}

impl Placed {
    fn refuse_unplaced(&mut self, sidecar: &StageSidecar) {
        for layout in &sidecar.layouts {
            for id in &layout.placed {
                if !self.matrices.contains_key(&(layout.file.clone(), *id)) {
                    self.refused.push(format!(
                        "record {id} of {}: deleted object (no node places it)",
                        layout.file
                    ));
                }
            }
        }
        for (file, id) in self.matrices.keys() {
            let known = sidecar
                .layouts
                .iter()
                .any(|layout| &layout.file == file && layout.placed.contains(id));
            if !known {
                self.refused.push(format!(
                    "record {id} of {file}: new object (the export placed no such record)"
                ));
            }
        }
    }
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
    let sidecar: StageSidecar = serde_json::from_slice(sidecar_bytes)
        .map_err(|error| format!("invalid stage sidecar: {error}"))?;
    let (scene_json, glb_bin) = parse_scene_json(scene_bytes)?;
    let stem = scene_name
        .rsplit_once('.')
        .map_or(scene_name, |(head, _)| head);
    let mut placed = placed_nodes(&scene_json, stem, sidecar.stage);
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
    findings.extend(check_foreign_scene_meshes(
        &scene_json,
        glb_bin.as_deref(),
        &sidecar.drawn,
        file_reader,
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

fn parse_scene_json(bytes: &[u8]) -> Result<(Value, Option<Vec<u8>>), String> {
    if bytes.starts_with(b"glTF") {
        return parse_glb_chunks(bytes);
    }
    let val = serde_json::from_slice(bytes)
        .map_err(|error| format!("stage glTF JSON does not parse: {error}"))?;
    Ok((val, None))
}

fn parse_glb_chunks(bytes: &[u8]) -> Result<(Value, Option<Vec<u8>>), String> {
    if bytes.len() < 20 {
        return Err("GLB header truncated".to_owned());
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version != 2 {
        return Err(format!("unsupported GLB version {version}"));
    }
    let mut offset = 12usize;
    let mut json_val = None;
    let mut bin_chunk = None;
    while offset + 8 <= bytes.len() {
        let len = usize::try_from(u32::from_le_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ]))
        .map_err(|_| "GLB chunk too large".to_owned())?;
        let kind = &bytes[offset + 4..offset + 8];
        let start = offset + 8;
        let end = start.checked_add(len).ok_or("GLB chunk length overflow")?;
        let slice = bytes.get(start..end).ok_or("GLB chunk past EOF")?;
        if kind == b"JSON" && json_val.is_none() {
            let parsed: Value = serde_json::from_slice(slice)
                .map_err(|error| format!("GLB JSON chunk invalid: {error}"))?;
            json_val = Some(parsed);
        } else if kind == b"BIN\0" && bin_chunk.is_none() {
            bin_chunk = Some(slice.to_vec());
        }
        offset = end;
    }
    let json = json_val.ok_or("GLB contains no JSON chunk")?;
    Ok((json, bin_chunk))
}

fn placed_nodes(scene: &Value, stem: &str, stage: u32) -> Placed {
    let mut placed = Placed::default();
    let Some(nodes) = scene.get("nodes").and_then(Value::as_array) else {
        return placed;
    };
    let primary = format!("{stem} objects");
    let canonical = format!("st{stage:04} objects");
    let Some(layer) = nodes
        .iter()
        .find(|node| node["name"] == primary || node["name"] == canonical)
    else {
        return placed;
    };
    let Some(children) = layer.get("children").and_then(Value::as_array) else {
        return placed;
    };
    for child in children {
        let Some(node) = child
            .as_u64()
            .and_then(|at| usize::try_from(at).ok())
            .and_then(|at| nodes.get(at))
        else {
            continue;
        };
        let shown = node["name"].as_str().unwrap_or_default();
        let file = node.pointer("/extras/file").and_then(Value::as_str);
        let id = node
            .pointer("/extras/id")
            .and_then(Value::as_i64)
            .and_then(|v| i32::try_from(v).ok());
        let (Some(file), Some(id)) = (file, id) else {
            placed.refused.push(format!(
                "node {shown}: new object missing extras.file and extras.id"
            ));
            continue;
        };
        match node_matrix(node) {
            Ok(matrix) => {
                if placed
                    .matrices
                    .insert((file.to_owned(), id), matrix)
                    .is_some()
                {
                    placed.refused.push(format!(
                        "record {id} of {file}: placed by two nodes in the objects layer"
                    ));
                }
            }
            Err(why) => placed.refused.push(format!("node {shown}: {why}")),
        }
    }
    placed
}

fn node_matrix(node: &Value) -> Result<Mat4, String> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a node's matrix element is an f32 written as a JSON number"
    )]
    let floats = |key: &str| -> Option<Vec<f32>> {
        node.get(key)?
            .as_array()?
            .iter()
            .map(|value| value.as_f64().map(|v| v as f32))
            .collect()
    };
    if node.get("matrix").is_some() {
        let values = floats("matrix").ok_or("its matrix is not 16 numbers")?;
        let array: [f32; 16] = values
            .try_into()
            .map_err(|_| "its matrix is not 16 numbers")?;
        return Ok(Mat4::from_cols_array(&array));
    }
    let vector = |key: &str, default: Vec3| -> Result<Vec3, String> {
        match floats(key) {
            None if node.get(key).is_none() => Ok(default),
            Some(values) => <[f32; 3]>::try_from(values)
                .map(Vec3::from_array)
                .map_err(|_| format!("its {key} is not 3 numbers")),
            None => Err(format!("its {key} is not 3 numbers")),
        }
    };
    let rotation = match floats("rotation") {
        None if node.get("rotation").is_none() => Quat::IDENTITY,
        Some(values) => <[f32; 4]>::try_from(values)
            .map(Quat::from_array)
            .map_err(|_| "its rotation is not 4 numbers")?,
        None => return Err("its rotation is not 4 numbers".to_owned()),
    };
    Ok(Mat4::from_scale_rotation_translation(
        vector("scale", Vec3::ONE)?,
        rotation,
        vector("translation", Vec3::ZERO)?,
    ))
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
    let StageLayout::V117(mut set_infos) =
        StageLayout::read(&base, ctx.layout).map_err(|error| error.to_string())?
    else {
        return Err("unsupported rLayout version".to_owned());
    };
    let mut moved = Vec::new();
    for record in &mut set_infos.records {
        let Some(matrix) = matrices.get(&(layout.file.clone(), record.id)) else {
            continue;
        };
        let Some(om) = record.info.om_mut() else {
            continue;
        };
        if *matrix == placement(&om.coord) {
            continue;
        }
        let changed = place_at(&mut om.coord, matrix);
        if changed.any() {
            moved.push(format!("{} ({})", record.id, changed_words(changed)));
        }
    }
    let bytes = StageLayout::V117(set_infos)
        .write(ctx.layout)
        .map_err(|error| error.to_string())?;
    if !moved.is_empty() && parts_layouts.contains(&layout.file) {
        return Err(format!(
            "records {} moved in a parts layout whose group offset the export did not apply",
            moved.join(", ")
        ));
    }
    if moved.is_empty() {
        return if bytes == base {
            Ok(None)
        } else {
            Err("the layout does not write back to its own bytes".to_owned())
        };
    }
    let lot_type = type_id_of_class(StageLayout::CLASS).unwrap_or(type_id);
    let key = EditKey::new(entry.archive.clone(), entry.entry.clone(), lot_type);
    let summary = format!("layout {}: moved {}", entry.entry, moved.join(", "));
    Ok(Some((
        StagedImport {
            key,
            class: "rLayout",
            label: format!("stage import -> {} ({} moved)", entry.entry, moved.len()),
            bytes,
        },
        summary,
    )))
}

fn changed_words(changed: Changed) -> String {
    let words: Vec<&str> = [
        (changed.position, "mPosition"),
        (changed.angle, "mAngle"),
        (changed.scale, "mScale"),
    ]
    .into_iter()
    .filter_map(|(yes, word)| yes.then_some(word))
    .collect();
    words.join(" ")
}

fn is_model_layer(layer: &str) -> bool {
    matches!(layer, "scenery" | "objects" | "shadow proxy")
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

fn check_foreign_scene_meshes(
    scene: &Value,
    glb_bin: Option<&[u8]>,
    drawn: &[DrawnFile],
    file_reader: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Vec<String> {
    let owned: BTreeSet<String> = drawn
        .iter()
        .flat_map(|file| {
            file.written
                .keys()
                .map(move |name| format!("{}/{name}", file.folder))
        })
        .collect();
    let buffers = scene["buffers"].as_array().map_or(&[][..], Vec::as_slice);
    let views = scene["bufferViews"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let accessors = scene["accessors"].as_array().map_or(&[][..], Vec::as_slice);
    let meshes = scene["meshes"].as_array().map_or(&[][..], Vec::as_slice);
    let foreign: BTreeSet<usize> = buffers
        .iter()
        .enumerate()
        .filter(|(_, buf)| match buf.get("uri").and_then(Value::as_str) {
            Some(uri) => !owned.contains(uri),
            None => true,
        })
        .map(|(idx, _)| idx)
        .collect();
    if foreign.is_empty() {
        return Vec::new();
    }
    let models: BTreeMap<&str, &str> = drawn
        .iter()
        .filter(|file| matches!(file.layer.as_str(), "scenery" | "objects"))
        .map(|file| (file.name.as_str(), file.folder.as_str()))
        .collect();
    let candidates = collect_foreign_candidates(scene, &models, meshes, accessors, views, &foreign);
    if candidates.is_empty() {
        return Vec::new();
    }
    let scene_buffers = read_json_buffers(buffers, glb_bin, file_reader);
    let mut refused = Vec::new();
    for (folder, model, primitive, mesh_idx) in candidates {
        let scene_pts = read_mesh_positions(&meshes[mesh_idx], accessors, views, &scene_buffers);
        let own_pts = read_own_primitive_positions(folder, model, primitive, file_reader);
        let differs = match (scene_pts, own_pts) {
            (Some(a), Ok(b)) => a != b,
            _ => true,
        };
        if differs {
            refused.push(format!(
                "{folder}/{model}: primitive {primitive}'s mesh is edited in the scene document; \
                 export edits over {folder}/{model}.gltf instead"
            ));
        }
    }
    refused
}

fn collect_foreign_candidates<'a>(
    scene: &Value,
    models: &BTreeMap<&'a str, &'a str>,
    meshes: &[Value],
    accessors: &[Value],
    views: &[Value],
    foreign: &BTreeSet<usize>,
) -> Vec<(&'a str, &'a str, usize, usize)> {
    let mut candidates = Vec::new();
    for node in scene["nodes"].as_array().map_or(&[][..], Vec::as_slice) {
        let Some(name) = node.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some(mesh_idx) = node_usize(node, "mesh") else {
            continue;
        };
        let Some((model, primitive)) = parse_primitive_node_name(name) else {
            continue;
        };
        let Some((&model_key, &folder)) = models.get_key_value(model) else {
            continue;
        };
        let Some(mesh) = meshes.get(mesh_idx) else {
            continue;
        };
        let reads_foreign = mesh["primitives"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|part| {
                part.pointer("/attributes/POSITION")
                    .and_then(Value::as_u64)
                    .and_then(|acc| usize::try_from(acc).ok())
                    .and_then(|acc| accessors.get(acc))
                    .and_then(|acc| node_usize(acc, "bufferView"))
                    .and_then(|bv| views.get(bv))
                    .and_then(|bv| node_usize(bv, "buffer"))
                    .is_some_and(|buf| foreign.contains(&buf))
            });
        if reads_foreign {
            candidates.push((folder, model_key, primitive, mesh_idx));
        }
    }
    candidates
}

fn node_usize(obj: &Value, key: &str) -> Option<usize> {
    obj.get(key)
        .and_then(Value::as_u64)
        .and_then(|v| usize::try_from(v).ok())
}

fn read_json_buffers(
    buffers: &[Value],
    glb_bin: Option<&[u8]>,
    file_reader: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Vec<Option<Vec<u8>>> {
    buffers
        .iter()
        .map(|buf| match buf.get("uri").and_then(Value::as_str) {
            Some(uri) => file_reader(uri).ok(),
            None => glb_bin.map(<[u8]>::to_vec),
        })
        .collect()
}

fn read_own_primitive_positions(
    folder: &str,
    model: &str,
    primitive: usize,
    file_reader: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<BTreeSet<[u32; 3]>, String> {
    let bytes = file_reader(&format!("{folder}/{model}.gltf"))?;
    let json: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let buffers = json["buffers"].as_array().map_or(&[][..], Vec::as_slice);
    let views = json["bufferViews"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let accessors = json["accessors"].as_array().map_or(&[][..], Vec::as_slice);
    let meshes = json["meshes"].as_array().map_or(&[][..], Vec::as_slice);
    let loaded = read_json_buffers(buffers, None, &|uri| {
        file_reader(&format!("{folder}/{uri}"))
    });
    let node_name = format!("primitive_{primitive}");
    let mesh_idx = json["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|node| {
            node.get("name").and_then(Value::as_str).is_some_and(|n| {
                n == node_name || parse_primitive_node_name(n) == Some((model, primitive))
            })
        })
        .and_then(|node| node_usize(node, "mesh"))
        .ok_or_else(|| format!("missing {node_name}"))?;
    let mesh = meshes.get(mesh_idx).ok_or("missing mesh")?;
    read_mesh_positions(mesh, accessors, views, &loaded)
        .ok_or_else(|| "missing positions".to_owned())
}

fn read_mesh_positions(
    mesh: &Value,
    accessors: &[Value],
    views: &[Value],
    buffers: &[Option<Vec<u8>>],
) -> Option<BTreeSet<[u32; 3]>> {
    let mut out = BTreeSet::new();
    for part in mesh.get("primitives")?.as_array()? {
        let acc_idx = usize::try_from(part.pointer("/attributes/POSITION")?.as_u64()?).ok()?;
        let acc = accessors.get(acc_idx)?;
        if acc.get("componentType").and_then(Value::as_u64) != Some(5126)
            || acc.get("type").and_then(Value::as_str) != Some("VEC3")
        {
            return None;
        }
        let count = node_usize(acc, "count")?;
        let bv_idx = node_usize(acc, "bufferView")?;
        let bv = views.get(bv_idx)?;
        let buf_idx = node_usize(bv, "buffer")?;
        let buf = buffers.get(buf_idx)?.as_ref()?;
        let bv_offset = node_usize(bv, "byteOffset").unwrap_or(0);
        let acc_offset = node_usize(acc, "byteOffset").unwrap_or(0);
        let stride = node_usize(bv, "byteStride").unwrap_or(12);
        let start = bv_offset.checked_add(acc_offset)?;
        for i in 0..count {
            let at = start.checked_add(i.checked_mul(stride)?)?;
            let slice = buf.get(at..at + 12)?;
            let x = f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]);
            let y = f32::from_le_bytes([slice[4], slice[5], slice[6], slice[7]]);
            let z = f32::from_le_bytes([slice[8], slice[9], slice[10], slice[11]]);
            out.insert([
                (x + 0.0).to_bits(),
                (y + 0.0).to_bits(),
                (z + 0.0).to_bits(),
            ]);
        }
    }
    Some(out)
}

fn parse_primitive_node_name(name: &str) -> Option<(&str, usize)> {
    let (model, primitive) = name.rsplit_once("/primitive_")?;
    let number = primitive.split_once('.').map_or(primitive, |(num, _)| num);
    Some((model, number.parse().ok()?))
}
