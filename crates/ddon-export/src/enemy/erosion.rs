//! Active erosion scaling for enemy glTF scenes (`--erosion active`).
//!
//! Resolves `mScaleActiveRate` from the enemy's `.eroSmall_info` (`rErosionSmallInfoRes`) table
//! when present (checking `.eroSuper_info` if resolved), falling back to
//! [`DEFAULT_EROSION_ACTIVE_SCALE`] (`1.14`) when no table overrides it, and wraps the scene's
//! root nodes under a scaled root node.

use super::{EnemyError, Found};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::tbl2::{ErosionSmallInfoRes, ErosionSuperInfoRes};
use serde_json::{Map, Value, json};

/// Fallback root scale applied when `--erosion active` is set and no `.eroSmall_info` overrides
/// `mScaleActiveRate`.
pub const DEFAULT_EROSION_ACTIVE_SCALE: f32 = 1.14;

/// Erosion state applied to an exported enemy scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ErosionState {
    /// Normal idle state (no erosion root scaling).
    #[default]
    Idle,
    /// Active erosion state: applies `mScaleActiveRate` (or [`DEFAULT_EROSION_ACTIVE_SCALE`]) to
    /// the glTF root node scale.
    Active,
}

/// Resolves the root scale to apply for `erosion`, returning `None` for [`ErosionState::Idle`].
pub(super) fn resolve_scale(
    name: &str,
    erosion: ErosionState,
    erosion_small: Option<&Found>,
    erosion_super: Option<&Found>,
    layout: Layout,
    report: &mut Vec<String>,
) -> Result<Option<f32>, EnemyError> {
    if erosion == ErosionState::Idle {
        return Ok(None);
    }

    if let Some(found) = erosion_super {
        match ErosionSuperInfoRes::read(&found.bytes, layout) {
            Ok(ErosionSuperInfoRes::V4(_) | ErosionSuperInfoRes::Unknown { .. }) => {}
            Err(error) => return Err(EnemyError(format!("{name}: {}: {error}", found.shown))),
        }
    }

    if let Some(found) = erosion_small {
        match ErosionSmallInfoRes::read(&found.bytes, layout) {
            Ok(ErosionSmallInfoRes::V4(body)) => {
                if let Some(rate) = body
                    .records
                    .iter()
                    .map(|record| record.scale_active_rate.0)
                    .find(|rate| rate.is_finite() && *rate > 0.0)
                {
                    report.push(format!(
                        "erosion\t{name}\tactive root scale {rate} (from {})",
                        found.shown
                    ));
                    return Ok(Some(rate));
                }
            }
            Ok(ErosionSmallInfoRes::Unknown { version, .. }) => {
                report.push(format!(
                    "note\t{name}\t{}: erosion table version {version} has no layout here; using \
                     default scale {DEFAULT_EROSION_ACTIVE_SCALE}",
                    found.shown
                ));
                return Ok(Some(DEFAULT_EROSION_ACTIVE_SCALE));
            }
            Err(error) => return Err(EnemyError(format!("{name}: {}: {error}", found.shown))),
        }
    }

    let suffix = match (erosion_small, erosion_super) {
        (Some(small), _) => format!(
            "default; {} holds no positive mScaleActiveRate",
            small.shown
        ),
        (None, Some(super_info)) => {
            format!("default; {} holds no mScaleActiveRate", super_info.shown)
        }
        (None, None) => "default".to_owned(),
    };
    report.push(format!(
        "erosion\t{name}\tactive root scale {DEFAULT_EROSION_ACTIVE_SCALE} ({suffix})"
    ));
    Ok(Some(DEFAULT_EROSION_ACTIVE_SCALE))
}

/// Wraps the default scene's root nodes under a root node scaled uniformly by `scale`.
pub(super) fn apply_root_scale(
    scene_bytes: Vec<u8>,
    scene_name: &str,
    scale: f32,
) -> Result<Vec<u8>, EnemyError> {
    let mut root: Map<String, Value> = serde_json::from_slice(&scene_bytes)
        .map_err(|error| EnemyError(format!("{scene_name}: the scene does not read: {error}")))?;
    let scene_index = root
        .get("scene")
        .and_then(Value::as_u64)
        .and_then(|index| usize::try_from(index).ok())
        .unwrap_or(0);
    let existing_roots = root
        .get("scenes")
        .and_then(Value::as_array)
        .and_then(|scenes| scenes.get(scene_index))
        .and_then(|scene| scene.get("nodes"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if existing_roots.is_empty() {
        return Ok(scene_bytes);
    }
    let nodes = if let Some(nodes) = root.get_mut("nodes").and_then(Value::as_array_mut) {
        nodes
    } else {
        root.insert("nodes".to_owned(), Value::Array(Vec::new()));
        root.get_mut("nodes")
            .and_then(Value::as_array_mut)
            .ok_or_else(|| EnemyError(format!("{scene_name}: nodes array unavailable")))?
    };
    let root_node_index = nodes.len();
    nodes.push(json!({
        "name": scene_name,
        "scale": [scale, scale, scale],
        "children": existing_roots,
    }));
    if let Some(scene) = root
        .get_mut("scenes")
        .and_then(Value::as_array_mut)
        .and_then(|scenes| scenes.get_mut(scene_index))
        .and_then(Value::as_object_mut)
    {
        scene.insert("nodes".to_owned(), json!([root_node_index]));
    }
    serde_json::to_vec_pretty(&Value::Object(root))
        .map_err(|error| EnemyError(format!("{scene_name}: the scene does not write: {error}")))
}
