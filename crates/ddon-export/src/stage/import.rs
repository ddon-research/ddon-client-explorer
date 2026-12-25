//! Shared stage import helpers: extracting placed object matrices from a stage glTF scene,
//! validating added/deleted/duplicated records against the sidecar, and applying moved record
//! transforms back to `rStageLayout` bytes.

use super::place::{Changed, place_at, placement};
use super::sidecar::StageSidecar;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::stage_layout::StageLayout;
use ddon_client::stage_layout::set_info::Coord;
use glam::{Mat4, Quat, Vec3};
use serde_json::Value;
use std::collections::BTreeMap;

/// A record's place in the scene: its layout's path and its `mID`.
pub type RecordKey = (String, i32);

/// Errors returned while reading a stage scene node transform or updating a layout.
#[derive(Debug, thiserror::Error)]
pub enum StageImportError {
    /// Failed to parse the stage sidecar JSON.
    #[error("invalid stage sidecar: {0}")]
    Sidecar(#[from] serde_json::Error),
    /// Failed to read a glTF/GLB container.
    #[error("the scene does not read: {0}")]
    Scene(#[from] crate::gltf_read::GlbError),
    /// A node transform property in the scene JSON was malformed.
    #[error("{0}")]
    NodeTransform(String),
    /// The layout binary uses a version with no supported layout here.
    #[error("a layout version ({0}) with no layout here")]
    UnsupportedLayoutVersion(u32),
    /// Reading or writing the layout resource failed.
    #[error("{0}")]
    Layout(#[from] ddon_client::Error),
    /// One or more records moved inside a parts layout whose group offset is not applied.
    #[error(
        "records {0} moved under a group offset the export did not apply: a parts layout, \
         whose objects the game places at their parts group's offset, set when the stage \
         is built"
    )]
    PartsLayoutMoved(String),
    /// An unchanged layout did not serialize back to its exact original bytes.
    #[error("the layout does not write back to its own bytes")]
    LayoutRoundTripMismatch,
}

/// The objects layer's instance nodes: each record's matrix, and any refused findings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placed {
    /// Local transform matrix for each record placed in the objects layer.
    pub matrices: BTreeMap<RecordKey, Mat4>,
    /// Findings for missing metadata, duplicate placements, or added/deleted objects.
    pub refused: Vec<String>,
}

impl Placed {
    /// Refuses every record the export placed that no node places (deleted object), and every
    /// node's record the export did not place (new object).
    pub fn refuse_unplaced(&mut self, sidecar: &StageSidecar) {
        for layout in &sidecar.layouts {
            for id in &layout.placed {
                if !self.matrices.contains_key(&(layout.file.clone(), *id)) {
                    self.refused.push(format!(
                        "record {id} of {}: a deleted object: no node of the objects layer \
                         places it; a mod moves the records the export placed and deletes none",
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
                    "record {id} of {file}: a new object: the export placed no such record; a \
                     mod moves the records the export placed and adds none"
                ));
            }
        }
    }
}

/// Result of applying scene object moves to a layout's binary bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutMoveOutcome {
    /// Re-serialized layout binary bytes.
    pub bytes: Vec<u8>,
    /// Human-readable descriptions of each moved record (e.g. `10 (mPosition)`).
    pub moved: Vec<String>,
}

/// Extracts the objects layer's instance nodes under the first node matching any name in
/// `roots`, recording each node's record key and local matrix and refusing new or duplicated
/// placements.
#[must_use]
pub fn placed_nodes(scene: &Value, roots: &[&str]) -> Placed {
    let mut placed = Placed::default();
    let Some(nodes) = scene.get("nodes").and_then(Value::as_array) else {
        return placed;
    };
    let Some(layer) = nodes.iter().find(|node| {
        node.get("name")
            .and_then(Value::as_str)
            .is_some_and(|name| roots.contains(&name))
    }) else {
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
            .and_then(|id| i32::try_from(id).ok());
        let (Some(file), Some(id)) = (file, id) else {
            placed.refused.push(format!(
                "node {shown}: a new object: it names no record (extras.file and extras.id, \
                 which Blender writes with Custom Properties on); a mod moves the records the \
                 export placed and adds none"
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
                        "record {id} of {file}: placed by two nodes; a mod moves each record the \
                         export placed to one place"
                    ));
                }
            }
            Err(error) => placed.refused.push(format!("node {shown}: {error}")),
        }
    }
    placed
}

/// Reads a glTF node's local matrix from its `matrix` array or its `translation`, `rotation`,
/// and `scale` properties.
///
/// # Errors
///
/// Returns [`StageImportError::NodeTransform`] if any present transform array has the wrong
/// length or non-numeric entries.
pub fn node_matrix(node: &Value) -> Result<Mat4, StageImportError> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a node's matrix element is an f32 written as a JSON number"
    )]
    let floats = |key: &str| -> Option<Vec<f32>> {
        node.get(key)?
            .as_array()?
            .iter()
            .map(|value| value.as_f64().map(|value| value as f32))
            .collect()
    };
    if node.get("matrix").is_some() {
        let values = floats("matrix").ok_or_else(|| {
            StageImportError::NodeTransform("its matrix is not 16 numbers".into())
        })?;
        let array: [f32; 16] = values
            .try_into()
            .map_err(|_| StageImportError::NodeTransform("its matrix is not 16 numbers".into()))?;
        return Ok(Mat4::from_cols_array(&array));
    }
    let vector = |key: &str, default: Vec3| -> Result<Vec3, StageImportError> {
        match floats(key) {
            None if node.get(key).is_none() => Ok(default),
            Some(values) => <[f32; 3]>::try_from(values)
                .map(Vec3::from_array)
                .map_err(|_| {
                    StageImportError::NodeTransform(format!("its {key} is not 3 numbers"))
                }),
            None => Err(StageImportError::NodeTransform(format!(
                "its {key} is not 3 numbers"
            ))),
        }
    };
    let rotation = match floats("rotation") {
        None if node.get("rotation").is_none() => Quat::IDENTITY,
        Some(values) => <[f32; 4]>::try_from(values)
            .map(Quat::from_array)
            .map_err(|_| StageImportError::NodeTransform("its rotation is not 4 numbers".into()))?,
        None => {
            return Err(StageImportError::NodeTransform(
                "its rotation is not 4 numbers".into(),
            ));
        }
    };
    Ok(Mat4::from_scale_rotation_translation(
        vector("scale", Vec3::ONE)?,
        rotation,
        vector("translation", Vec3::ZERO)?,
    ))
}

/// Applies the scene's object transforms in `matrices` to `base` (`rStageLayout` bytes for
/// `file`), refusing moved records inside `parts_layouts` and verifying byte-for-byte round-trip
/// when no record moved.
///
/// # Errors
///
/// Returns [`StageImportError`] if the layout cannot be read or written, has an unsupported
/// version, moves records in a parts layout, or fails to round-trip unchanged.
pub fn apply_layout_moves(
    base: &[u8],
    layout: Layout,
    file: &str,
    matrices: &BTreeMap<RecordKey, Mat4>,
    parts_layouts: &[String],
) -> Result<LayoutMoveOutcome, StageImportError> {
    let mut moved = Vec::new();
    let bytes = match StageLayout::read(base, layout)? {
        StageLayout::V117(mut set_infos) => {
            for record in &mut set_infos.records {
                if let Some(om) = record.info.om_mut() {
                    move_coord(&mut om.coord, file, record.id, matrices, &mut moved);
                }
            }
            StageLayout::V117(set_infos).write(layout)?
        }
        StageLayout::V82(mut set_infos) => {
            for record in &mut set_infos.records {
                if let Some(om) = record.info.om_mut() {
                    move_coord(&mut om.coord, file, record.id, matrices, &mut moved);
                }
            }
            StageLayout::V82(set_infos).write(layout)?
        }
        StageLayout::Unknown { version, .. } => {
            return Err(StageImportError::UnsupportedLayoutVersion(version));
        }
    };
    if !moved.is_empty() && parts_layouts.iter().any(|entry| entry == file) {
        return Err(StageImportError::PartsLayoutMoved(moved.join(", ")));
    }
    if moved.is_empty() && bytes != base {
        return Err(StageImportError::LayoutRoundTripMismatch);
    }
    Ok(LayoutMoveOutcome { bytes, moved })
}

fn move_coord(
    coord: &mut Coord,
    file: &str,
    id: i32,
    matrices: &BTreeMap<RecordKey, Mat4>,
    moved: &mut Vec<String>,
) {
    let Some(matrix) = matrices.get(&(file.to_owned(), id)) else {
        return;
    };
    if *matrix == placement(coord) {
        return;
    }
    let changed = place_at(coord, matrix);
    if changed.any() {
        moved.push(format!("{id} ({})", changed_words(changed)));
    }
}

/// Describes which transform components a move changed, space-separated.
#[must_use]
pub fn changed_words(changed: Changed) -> String {
    let words: Vec<&str> = [
        (changed.position, "mPosition"),
        (changed.angle, "mAngle"),
        (changed.scale, "mScale"),
    ]
    .into_iter()
    .filter_map(|(changed, word)| changed.then_some(word))
    .collect();
    words.join(" ")
}

/// Whether `layer` holds model resources (`scenery`, `objects`, or `shadow proxy`).
#[must_use]
pub fn is_model_layer(layer: &str) -> bool {
    matches!(layer, "scenery" | "objects" | "shadow proxy")
}

/// Whether `layer` holds collision resources (`scroll collision`, `effect collision`, or
/// `object collision`).
#[must_use]
pub fn is_collision_layer(layer: &str) -> bool {
    matches!(
        layer,
        "scroll collision" | "effect collision" | "object collision"
    )
}
