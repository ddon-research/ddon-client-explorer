//! Importing glTF 2.0 / GLB documents (+ sidecar or base `.nav`) back into `rNavigationMesh`
//! (`.nav`) files, round-tripping unedited geometry byte-for-byte and validating edited geometry
//! and topology without panics.

use super::export::{summary_of, triangulate};
use super::sidecar::{FORMAT, PrimitiveExtras};
use super::{ImportSource, Imported, NavmeshError};
use crate::model::buffers;
use ddon_client::core::Resource;
use ddon_client::navigation::{Mesh, NavigationMesh, Node, NodeInfo, Wall};
use ddon_client::tbl2::types::{Bool, List};
use glam::{Mat4, Vec3};
use gltf::mesh::Mode;
use std::collections::BTreeMap;

/// Decoded primitive geometry from the glTF document.
struct ReadPrimitive {
    pos_accessor: usize,
    positions: Vec<[f32; 3]>,
    indices: Vec<u32>,
    connect: bool,
}

/// Imports `source` back into an `rNavigationMesh` (`.nav`) binary.
pub(super) fn import(source: &ImportSource<'_>) -> Result<Imported, NavmeshError> {
    let (mut mesh, base_bytes) = resolve_template(source)?;
    let orig_tri = triangulate(&mesh)?;

    let gltf = crate::gltf_read::from_slice(source.document)
        .map_err(|error| NavmeshError(format!("the glTF document does not read: {error}")))?;
    let loaded_buffers =
        buffers(&gltf, source.buffer).map_err(|error| NavmeshError(error.to_string()))?;
    let data = |buffer: gltf::Buffer<'_>| loaded_buffers.get(buffer.index()).map(Vec::as_slice);
    let world_mats = hierarchy_world(&gltf.document)?;
    let primitives = read_mesh_primitives(&gltf.document, &world_mats, data)?;

    let mut notes = Vec::new();
    if primitives.is_empty() {
        let had_tris =
            !orig_tri.walkable_indices.is_empty() || !orig_tri.disconnected_indices.is_empty();
        if had_tris {
            return Err(NavmeshError(
                "the glTF document holds no navmesh primitives".to_owned(),
            ));
        }
    } else if !try_fast_path(&mut mesh, &primitives, &orig_tri, &mut notes) {
        rebuild_topology(&mut mesh, &primitives, &mut notes)?;
    }

    let final_tri = triangulate(&mesh)?;
    let tri_count = (final_tri.walkable_indices.len() + final_tri.disconnected_indices.len()) / 3;
    let summary = summary_of(&mesh, tri_count);
    let bytes = NavigationMesh::V33(mesh)
        .write(source.layout)
        .map_err(|error| NavmeshError(error.to_string()))?;
    let identical = base_bytes.as_deref() == Some(bytes.as_slice());

    Ok(Imported {
        bytes,
        summary,
        identical,
        notes,
    })
}

fn resolve_template(source: &ImportSource<'_>) -> Result<(Mesh, Option<Vec<u8>>), NavmeshError> {
    if let Some(base_nav) = source.base_nav {
        let parsed = NavigationMesh::read(base_nav, source.layout)
            .map_err(|error| NavmeshError(error.to_string()))?;
        let Some(mesh) = parsed.mesh() else {
            let NavigationMesh::Unknown { version, .. } = parsed else {
                return Err(NavmeshError("unsupported navigation mesh".to_owned()));
            };
            return Err(NavmeshError(format!(
                "rNavigationMesh version {version} has no layout here"
            )));
        };
        return Ok((mesh.clone(), Some(base_nav.to_vec())));
    }
    if let Some(sidecar) = source.sidecar {
        if sidecar.format != FORMAT {
            return Err(NavmeshError(format!(
                "unsupported navmesh sidecar format `{}`",
                sidecar.format
            )));
        }
        let template_bytes = NavigationMesh::V33(sidecar.mesh.clone())
            .write(source.layout)
            .ok();
        return Ok((sidecar.mesh.clone(), template_bytes));
    }
    Err(NavmeshError(
        "navmesh import requires a .ddon-navmesh.json sidecar or --like <nav> template".to_owned(),
    ))
}

fn hierarchy_world(document: &gltf::Document) -> Result<Vec<Mat4>, NavmeshError> {
    let locals: Vec<Mat4> = document
        .nodes()
        .map(|node| Mat4::from_cols_array_2d(&node.transform().matrix()))
        .collect();
    let count = locals.len();
    let mut parents = vec![None; count];
    for node in document.nodes() {
        for child in node.children() {
            if let Some(slot) = parents.get_mut(child.index()) {
                if slot.is_some() {
                    return Err(NavmeshError(
                        "the glTF node hierarchy contains a cycle or shared child".to_owned(),
                    ));
                }
                *slot = Some(node.index());
            }
        }
    }
    let mut world = Vec::with_capacity(count);
    for index in 0..count {
        let mut chain = Vec::new();
        let mut cursor = Some(index);
        while let Some(node) = cursor {
            if chain.len() >= count {
                return Err(NavmeshError(
                    "the glTF node hierarchy contains a cycle".to_owned(),
                ));
            }
            chain.push(node);
            cursor = parents.get(node).copied().flatten();
        }
        let matrix = chain
            .into_iter()
            .rev()
            .fold(Mat4::IDENTITY, |acc, node| acc * locals[node]);
        world.push(matrix);
    }
    Ok(world)
}

fn is_identity_bits(matrix: Mat4) -> bool {
    matrix.to_cols_array().map(f32::to_bits) == Mat4::IDENTITY.to_cols_array().map(f32::to_bits)
}

fn read_mesh_primitives<'s>(
    document: &gltf::Document,
    world_mats: &[Mat4],
    data: impl Clone + Fn(gltf::Buffer<'_>) -> Option<&'s [u8]>,
) -> Result<Vec<ReadPrimitive>, NavmeshError> {
    let mut out = Vec::new();
    for node in document.nodes() {
        let Some(mesh) = node.mesh() else {
            continue;
        };
        let world = world_mats
            .get(node.index())
            .copied()
            .unwrap_or(Mat4::IDENTITY);
        let apply_transform = !is_identity_bits(world);
        for (prim_idx, primitive) in mesh.primitives().enumerate() {
            out.push(read_one_primitive(
                node.index(),
                prim_idx,
                &primitive,
                world,
                apply_transform,
                data.clone(),
            )?);
        }
    }
    Ok(out)
}

fn read_one_primitive<'s>(
    node_idx: usize,
    prim_idx: usize,
    primitive: &gltf::Primitive<'_>,
    world: Mat4,
    apply_transform: bool,
    data: impl Clone + Fn(gltf::Buffer<'_>) -> Option<&'s [u8]>,
) -> Result<ReadPrimitive, NavmeshError> {
    if primitive.mode() != Mode::Triangles {
        return Err(NavmeshError(format!(
            "node {node_idx} primitive {prim_idx}: unsupported mode {:?}, expected Triangles",
            primitive.mode()
        )));
    }
    let pos_accessor = primitive
        .get(&gltf::mesh::Semantic::Positions)
        .ok_or_else(|| {
            NavmeshError(format!(
                "node {node_idx} primitive {prim_idx}: missing POSITION accessor"
            ))
        })?
        .index();
    let reader = primitive.reader(data);
    let mut positions: Vec<[f32; 3]> = reader
        .read_positions()
        .ok_or_else(|| {
            NavmeshError(format!(
                "node {node_idx} primitive {prim_idx}: unreadable POSITION buffer"
            ))
        })?
        .collect();
    for (v_idx, pos) in positions.iter_mut().enumerate() {
        if !pos.iter().all(|v| v.is_finite()) {
            return Err(NavmeshError(format!(
                "node {node_idx} primitive {prim_idx}: vertex {v_idx} has non-finite position"
            )));
        }
        if apply_transform {
            *pos = world.transform_point3(Vec3::from_array(*pos)).to_array();
            if !pos.iter().all(|v| v.is_finite()) {
                return Err(NavmeshError(format!(
                    "node {node_idx} primitive {prim_idx}: transformed vertex {v_idx} is non-finite"
                )));
            }
        }
    }
    let indices = read_validated_indices(node_idx, prim_idx, positions.len(), &reader)?;
    let connect = primitive_connect(primitive);
    Ok(ReadPrimitive {
        pos_accessor,
        positions,
        indices,
        connect,
    })
}

fn read_validated_indices<'a, 's>(
    node_idx: usize,
    prim_idx: usize,
    vertex_count: usize,
    reader: &gltf::mesh::Reader<'a, 's, impl Clone + Fn(gltf::Buffer<'a>) -> Option<&'s [u8]>>,
) -> Result<Vec<u32>, NavmeshError> {
    let indices: Vec<u32> = if let Some(iter) = reader.read_indices() {
        iter.into_u32().collect()
    } else {
        let count_u32 = u32::try_from(vertex_count).map_err(|_| {
            NavmeshError(format!(
                "node {node_idx} primitive {prim_idx}: vertex count {vertex_count} overflows u32"
            ))
        })?;
        (0..count_u32).collect()
    };
    if !indices.len().is_multiple_of(3) {
        return Err(NavmeshError(format!(
            "node {node_idx} primitive {prim_idx}: triangle index count {} is not a multiple of 3",
            indices.len()
        )));
    }
    for &idx in &indices {
        if usize::try_from(idx).unwrap_or(usize::MAX) >= vertex_count {
            return Err(NavmeshError(format!(
                "node {node_idx} primitive {prim_idx}: index {idx} is out of range of \
                 {vertex_count} vertices"
            )));
        }
    }
    Ok(indices)
}

fn primitive_connect(primitive: &gltf::Primitive<'_>) -> bool {
    if let Some(raw) = primitive.extras().as_ref()
        && let Ok(extras) = serde_json::from_str::<PrimitiveExtras>(raw.get())
    {
        return extras.connect;
    }
    primitive
        .material()
        .name()
        .is_none_or(|name| !name.to_ascii_lowercase().contains("disconnected"))
}

fn positions_bits_equal(a: &[[f32; 3]], b: &[[f32; 3]]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(p, q)| p.map(f32::to_bits) == q.map(f32::to_bits))
}

fn try_fast_path(
    mesh: &mut Mesh,
    primitives: &[ReadPrimitive],
    orig_tri: &super::export::Triangulated,
    notes: &mut Vec<String>,
) -> bool {
    let first_positions = &primitives[0].positions;
    if first_positions.len() != mesh.vertices.positions.len() {
        return false;
    }
    let same_positions = primitives
        .iter()
        .skip(1)
        .all(|prim| positions_bits_equal(&prim.positions, first_positions));
    if !same_positions {
        return false;
    }
    let mut walkable = Vec::new();
    let mut disconnected = Vec::new();
    for prim in primitives {
        if prim.connect {
            walkable.extend_from_slice(&prim.indices);
        } else {
            disconnected.extend_from_slice(&prim.indices);
        }
    }
    if walkable != orig_tri.walkable_indices || disconnected != orig_tri.disconnected_indices {
        return false;
    }
    if !positions_bits_equal(first_positions, &mesh.vertices.positions) {
        mesh.vertices.positions.clone_from(first_positions);
        refresh_spatial_bounds(mesh);
        notes.push("vertex positions updated".to_owned());
    }
    true
}

struct RebuiltGeometry {
    positions: Vec<[f32; 3]>,
    triangles: Vec<([u32; 3], bool)>,
}

fn rebuild_topology(
    mesh: &mut Mesh,
    primitives: &[ReadPrimitive],
    notes: &mut Vec<String>,
) -> Result<(), NavmeshError> {
    let shared_accessor = primitives
        .iter()
        .all(|prim| prim.pos_accessor == primitives[0].pos_accessor)
        && primitives
            .iter()
            .skip(1)
            .all(|prim| positions_bits_equal(&prim.positions, &primitives[0].positions));

    let RebuiltGeometry {
        positions,
        triangles,
    } = if shared_accessor {
        collect_shared_triangles(primitives)
    } else {
        weld_primitive_triangles(primitives)
    };

    if i32::try_from(positions.len()).is_err() {
        return Err(NavmeshError(format!(
            "vertex count {} overflows i32",
            positions.len()
        )));
    }
    if u16::try_from(triangles.len()).is_err() {
        return Err(NavmeshError(format!(
            "polygon count {} overflows u16",
            triangles.len()
        )));
    }

    let template_attrs = mesh
        .nodes
        .first()
        .map_or_else(|| vec![64], |node| node.attributes.0.clone());
    let template_c_attrs = mesh
        .nodes
        .first()
        .map(|node| node.c_attributes.clone())
        .unwrap_or_default();

    mesh.vertices.positions = positions;
    if let Some(walls) = &mut mesh.vertices.walls {
        walls.resize(mesh.vertices.positions.len(), Wall::default());
    }
    mesh.nodes = triangles
        .into_iter()
        .enumerate()
        .map(|(idx, ([i0, i1, i2], connect))| {
            let p0 = Vec3::from_array(mesh.vertices.positions[i0 as usize]);
            let p1 = Vec3::from_array(mesh.vertices.positions[i1 as usize]);
            let p2 = Vec3::from_array(mesh.vertices.positions[i2 as usize]);
            let dir = (p1 - p0).cross(p2 - p0).normalize_or_zero();
            let dir_arr = if dir == Vec3::ZERO {
                [0.0, 1.0, 0.0]
            } else {
                dir.to_array()
            };
            let node_index = i32::try_from(idx)
                .map_err(|_| NavmeshError(format!("polygon node index {idx} overflows i32")))?;
            let v0 = i32::try_from(i0)
                .map_err(|_| NavmeshError(format!("vertex index {i0} overflows i32")))?;
            let v1 = i32::try_from(i1)
                .map_err(|_| NavmeshError(format!("vertex index {i1} overflows i32")))?;
            let v2 = i32::try_from(i2)
                .map_err(|_| NavmeshError(format!("vertex index {i2} overflows i32")))?;
            Ok(Node {
                index: node_index,
                attributes: List(template_attrs.clone()),
                connect: Bool(connect),
                dir: dir_arr,
                length: 0.0,
                c_attributes: template_c_attrs.clone(),
                polygon: List(vec![v0, v1, v2]),
                links: List(Vec::new()),
            })
        })
        .collect::<Result<Vec<_>, NavmeshError>>()?;

    rebuild_auxiliary_tables(mesh);
    notes.push(format!(
        "rebuilt topology: {} vertices, {} polygon nodes",
        mesh.vertices.positions.len(),
        mesh.nodes.len()
    ));
    Ok(())
}

fn collect_shared_triangles(primitives: &[ReadPrimitive]) -> RebuiltGeometry {
    let positions = primitives[0].positions.clone();
    let mut triangles = Vec::new();
    for prim in primitives {
        for &[i0, i1, i2] in prim.indices.as_chunks::<3>().0 {
            triangles.push(([i0, i1, i2], prim.connect));
        }
    }
    RebuiltGeometry {
        positions,
        triangles,
    }
}

fn weld_primitive_triangles(primitives: &[ReadPrimitive]) -> RebuiltGeometry {
    let mut positions = Vec::new();
    let mut welded = BTreeMap::<[u32; 3], u32>::new();
    let mut triangles = Vec::new();
    for prim in primitives {
        for &tri in prim.indices.as_chunks::<3>().0 {
            let mut out_tri = [0u32; 3];
            for (slot, src_idx) in out_tri.iter_mut().zip(tri) {
                let pos = prim.positions[src_idx as usize];
                let key = pos.map(f32::to_bits);
                *slot = *welded.entry(key).or_insert_with(|| {
                    let next = u32::try_from(positions.len()).unwrap_or(u32::MAX);
                    positions.push(pos);
                    next
                });
            }
            triangles.push((out_tri, prim.connect));
        }
    }
    RebuiltGeometry {
        positions,
        triangles,
    }
}

fn refresh_spatial_bounds(mesh: &mut Mesh) {
    if mesh.node_infos.len() == mesh.nodes.len() {
        for (node, info) in mesh.nodes.iter().zip(&mut mesh.node_infos) {
            if let Some([min, max]) = polygon_bounds(&mesh.vertices.positions, &node.polygon.0) {
                info.aabb = [
                    min[0],
                    min[1],
                    min[2],
                    info.aabb[3],
                    max[0],
                    max[1],
                    max[2],
                    info.aabb[7],
                ];
            }
        }
    }
    update_quad_region(mesh);
}

fn rebuild_auxiliary_tables(mesh: &mut Mesh) {
    if !mesh.node_infos.is_empty() {
        mesh.node_infos = mesh
            .nodes
            .iter()
            .enumerate()
            .map(|(idx, node)| {
                let [min, max] = polygon_bounds(&mesh.vertices.positions, &node.polygon.0)
                    .unwrap_or([[0.0; 3]; 2]);
                NodeInfo {
                    node_offset: u32::try_from(idx).unwrap_or(u32::MAX),
                    aabb: [min[0], min[1], min[2], 0.0, max[0], max[1], max[2], 0.0],
                }
            })
            .collect();
    }
    let node_limit_u16 = u16::try_from(mesh.nodes.len()).unwrap_or(u16::MAX);
    for area in &mut mesh.path_base.areas {
        area.first_index = area.first_index.min(node_limit_u16);
        area.last_index = area.last_index.min(node_limit_u16);
    }
    let node_limit_u32 = u32::try_from(mesh.nodes.len()).unwrap_or(u32::MAX);
    for quad in &mut mesh.quad_tree.nodes {
        quad.objects.0.retain(|obj| obj.node < node_limit_u32);
    }
    update_quad_region(mesh);
}

fn update_quad_region(mesh: &mut Mesh) {
    if let Some([min, max]) = positions_bounds(&mesh.vertices.positions) {
        mesh.quad_tree.region = [
            min[0],
            min[1],
            min[2],
            mesh.quad_tree.region[3],
            max[0],
            max[1],
            max[2],
            mesh.quad_tree.region[7],
        ];
    }
}

fn polygon_bounds(positions: &[[f32; 3]], indices: &[i32]) -> Option<[[f32; 3]; 2]> {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    let mut any = false;
    for &idx in indices {
        let Some(pos) = usize::try_from(idx).ok().and_then(|i| positions.get(i)) else {
            continue;
        };
        any = true;
        for axis in 0..3 {
            min[axis] = min[axis].min(pos[axis]);
            max[axis] = max[axis].max(pos[axis]);
        }
    }
    any.then_some([min, max])
}

fn positions_bounds(positions: &[[f32; 3]]) -> Option<[[f32; 3]; 2]> {
    if positions.is_empty() {
        return None;
    }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for pos in positions {
        for axis in 0..3 {
            min[axis] = min[axis].min(pos[axis]);
            max[axis] = max[axis].max(pos[axis]);
        }
    }
    Some([min, max])
}
