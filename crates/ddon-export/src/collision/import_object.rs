//! `rObjCollision` (`.col`) glTF/GLB shape import and distance measurement.

use super::import::{
    CollisionDistance, Hierarchy, ImportSource, Imported, is_identity_bits, parse_extras,
    parse_gltf, parse_json_extras,
};
use super::{CollisionError, Kind, ShapeExtras};
use ddon_client::core::Resource;
use ddon_client::obj_collision::{CollNode, CollNodes, ObjCollision};
use ddon_client::tbl2::CollGeom;
use ddon_client::tbl2::types::F32;
use glam::{Mat4, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// Maximum `mShape` kind accepted on object collision geometry records.
const MAX_SHAPE_KIND: u8 = 5;

/// Extracts `node_<N>_geometry_<M>` from a node name (allowing a `<stem>/` prefix or `.NNN`
/// suffix).
fn shape_indices_from_name(name: &str) -> Option<(usize, usize)> {
    let tail = name.rsplit('/').next().unwrap_or(name);
    let stem = tail.split('.').next().unwrap_or(tail);
    let rest = stem.strip_prefix("node_")?;
    let (node_str, geom_str) = rest.split_once("_geometry_")?;
    if node_str.is_empty()
        || geom_str.is_empty()
        || !node_str.bytes().all(|byte| byte.is_ascii_digit())
        || !geom_str.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    Some((node_str.parse().ok()?, geom_str.parse().ok()?))
}

fn is_root_container_node(node: &gltf::Node<'_>) -> bool {
    if node.mesh().is_some() {
        return false;
    }
    let Some(value) = parse_json_extras(node.extras()) else {
        return false;
    };
    value.get("shapes").is_some() && value.get("shape").is_none()
}

struct ParsedShape {
    extras: ShapeExtras,
    world: Mat4,
}

fn read_shape_nodes(
    document: &gltf::Document,
    hierarchy: &Hierarchy,
) -> Result<Vec<ParsedShape>, CollisionError> {
    let mut parsed = Vec::new();
    for node in document.nodes() {
        if node.mesh().is_some() {
            return Err(CollisionError(format!(
                "node {} holds a mesh: an object collision holds empty shape nodes only",
                node.name().unwrap_or("without a name")
            )));
        }
        if is_root_container_node(&node) {
            continue;
        }
        let label = node.name().unwrap_or("without a name");
        let name_indices = node.name().and_then(shape_indices_from_name);
        let extras = parse_extras::<ShapeExtras>(node.extras())
            .map_err(|error| {
                CollisionError(format!("shape node {label}: invalid extras: {error}"))
            })?
            .ok_or_else(|| CollisionError(format!("shape node {label}: missing shape extras")))?;
        if let Some((n, g)) = name_indices
            && (n != extras.node || g != extras.geometry)
        {
            return Err(CollisionError(format!(
                "shape node {label}: extras ({}, {}) disagree with node name ({n}, {g})",
                extras.node, extras.geometry
            )));
        }
        validate_shape(&extras, label)?;
        let world = hierarchy
            .world
            .get(node.index())
            .copied()
            .unwrap_or(Mat4::IDENTITY);
        parsed.push(ParsedShape { extras, world });
    }
    Ok(parsed)
}

fn validate_shape(extras: &ShapeExtras, label: &str) -> Result<(), CollisionError> {
    if extras.shape > MAX_SHAPE_KIND {
        return Err(CollisionError(format!(
            "shape node {label}: invalid shape kind {} (expected 0..={MAX_SHAPE_KIND})",
            extras.shape
        )));
    }
    if !extras.radius.is_finite() || extras.radius < 0.0 {
        return Err(CollisionError(format!(
            "shape node {label}: invalid radius {}",
            extras.radius
        )));
    }
    if !extras.offset0.iter().all(|v| v.is_finite())
        || !extras.offset1.iter().all(|v| v.is_finite())
    {
        return Err(CollisionError(format!(
            "shape node {label}: non-finite shape offset"
        )));
    }
    if !extras.extent.iter().all(|v| v.is_finite() && *v >= 0.0) {
        return Err(CollisionError(format!(
            "shape node {label}: invalid extent {:?}",
            extras.extent
        )));
    }
    Ok(())
}

fn transformed_shape_values(parsed: &ParsedShape) -> ([f32; 3], [f32; 3], [f32; 3], f32) {
    if is_identity_bits(parsed.world) {
        return (
            parsed.extras.offset0,
            parsed.extras.offset1,
            parsed.extras.extent,
            parsed.extras.radius,
        );
    }
    let offset0 = parsed
        .world
        .transform_point3(Vec3::from_array(parsed.extras.offset0))
        .to_array();
    let offset1 = parsed
        .world
        .transform_point3(Vec3::from_array(parsed.extras.offset1))
        .to_array();
    let (scale, _, _) = parsed.world.to_scale_rotation_translation();
    let abs_scale = scale.abs();
    let extent = [
        parsed.extras.extent[0] * abs_scale.x,
        parsed.extras.extent[1] * abs_scale.y,
        parsed.extras.extent[2] * abs_scale.z,
    ];
    let radius = parsed.extras.radius * abs_scale.max_element();
    (offset0, offset1, extent, radius)
}

fn apply_shape_records(
    nodes: &mut [CollNode],
    parsed_shapes: &[ParsedShape],
    expected: &BTreeSet<(usize, usize)>,
) -> Result<usize, CollisionError> {
    let mut matched = BTreeSet::new();
    let mut changed = 0usize;
    for parsed in parsed_shapes {
        let key = (parsed.extras.node, parsed.extras.geometry);
        let Some(node) = nodes.get_mut(key.0) else {
            return Err(CollisionError(format!(
                "shape names node {}, past the template's {} nodes",
                key.0,
                nodes.len()
            )));
        };
        if parsed.extras.node_id != node.node_id {
            return Err(CollisionError(format!(
                "node {} geometry {}: extras.node_id ({}) does not match template node_id ({})",
                key.0, key.1, parsed.extras.node_id, node.node_id
            )));
        }
        let (CollGeom::V110(ref mut geom) | CollGeom::V105(ref mut geom)) = node.geometry else {
            return Err(CollisionError(
                ddon_client::obj_collision::NO_LAYOUT.to_string(),
            ));
        };
        let Some(record) = geom.records.get_mut(key.1) else {
            return Err(CollisionError(format!(
                "node {} names geometry {}, past the node's {} records",
                key.0,
                key.1,
                geom.records.len()
            )));
        };
        if !matched.insert(key) {
            return Err(CollisionError(format!(
                "duplicate shape node for node {} geometry {}",
                key.0, key.1
            )));
        }

        let (offset0, offset1, extent, radius) = transformed_shape_values(parsed);
        let before = record.clone();
        record.shape = parsed.extras.shape;
        record.radius = F32(radius);
        record.offset0.0 = offset0.map(F32);
        record.offset1.0 = offset1.map(F32);
        record.extent.0 = extent.map(F32);
        record.jnt0 = parsed.extras.joints[0];
        record.jnt1 = parsed.extras.joints[1];
        if *record != before {
            changed += 1;
        }
    }

    if matched.len() != expected.len() {
        let missing: Vec<String> = expected
            .difference(&matched)
            .take(5)
            .map(|(n, g)| format!("node_{n}_geometry_{g}"))
            .collect();
        return Err(CollisionError(format!(
            "the glTF document is missing {} shape(s) from the template: {}",
            expected.len() - matched.len(),
            missing.join(", ")
        )));
    }
    Ok(changed)
}

pub(super) fn import_object(source: &ImportSource<'_>) -> Result<Imported, CollisionError> {
    let mut original = ObjCollision::read(source.original, source.layout)
        .map_err(|error| CollisionError(error.to_string()))?;
    let (ObjCollision::V110(tables) | ObjCollision::V105(tables)) = &mut original else {
        return Err(CollisionError(
            ddon_client::obj_collision::NO_LAYOUT.to_string(),
        ));
    };
    let (CollNodes::V110(ref mut nodes) | CollNodes::V105(ref mut nodes)) = tables.nodes else {
        return Err(CollisionError(
            ddon_client::obj_collision::NO_LAYOUT.to_string(),
        ));
    };

    let mut expected = BTreeSet::new();
    for (node_idx, node) in nodes.records.iter().enumerate() {
        let (CollGeom::V110(geom) | CollGeom::V105(geom)) = &node.geometry else {
            return Err(CollisionError(
                ddon_client::obj_collision::NO_LAYOUT.to_string(),
            ));
        };
        for geom_idx in 0..geom.records.len() {
            expected.insert((node_idx, geom_idx));
        }
    }

    let gltf = parse_gltf(source.document)?;
    let hierarchy = Hierarchy::of(&gltf.document)?;
    let parsed_shapes = read_shape_nodes(&gltf.document, &hierarchy)?;
    let changed = apply_shape_records(&mut nodes.records, &parsed_shapes, &expected)?;

    let total_shapes = expected.len();
    let bytes = original
        .write(source.layout)
        .map_err(|error| CollisionError(error.to_string()))?;
    let mut notes = Vec::new();
    if changed > 0 {
        notes.push(format!("{changed} of {total_shapes} shapes updated"));
    }
    Ok(Imported {
        bytes,
        summary: super::Summary {
            parts: 0,
            triangles: 0,
            vertices: 0,
            materials: 0,
            shapes: total_shapes,
            layer: None,
        },
        notes,
    })
}

pub(super) fn distance_object(
    source: &ImportSource<'_>,
    built: &[u8],
) -> Result<CollisionDistance, CollisionError> {
    let built_col = ObjCollision::read(built, source.layout)
        .map_err(|error| CollisionError(error.to_string()))?;
    let built_shapes = built_col
        .shapes()
        .map_err(|error| CollisionError(error.to_string()))?;
    let gltf = parse_gltf(source.document)?;
    let hierarchy = Hierarchy::of(&gltf.document)?;
    let parsed_shapes = read_shape_nodes(&gltf.document, &hierarchy)?;
    if parsed_shapes.len() != built_shapes.len() {
        return Err(CollisionError(format!(
            "glTF has {} shapes, built .col has {}",
            parsed_shapes.len(),
            built_shapes.len()
        )));
    }
    let mut by_key = BTreeMap::new();
    for shape in &built_shapes {
        by_key.insert((shape.node, shape.geometry), shape);
    }
    let mut largest = 0.0_f32;
    for parsed in &parsed_shapes {
        let Some(built_shape) = by_key.get(&(parsed.extras.node, parsed.extras.geometry)) else {
            return Err(CollisionError(format!(
                "node {} geometry {} absent in built .col",
                parsed.extras.node, parsed.extras.geometry
            )));
        };
        let (offset0, offset1, extent, radius) = transformed_shape_values(parsed);
        let d0 = Vec3::from_array(offset0).distance(Vec3::from_array(built_shape.offsets[0]));
        let d1 = Vec3::from_array(offset1).distance(Vec3::from_array(built_shape.offsets[1]));
        let de = Vec3::from_array(extent).distance(Vec3::from_array(built_shape.extent));
        let dr = (radius - built_shape.radius).abs();
        largest = largest.max(d0).max(d1).max(de).max(dr);
    }
    Ok(CollisionDistance {
        kind: Kind::Object,
        items: built_shapes.len(),
        points: built_shapes.len(),
        largest,
    })
}
