//! Exporting `rNavigationMesh` (`.nav`) files to glTF 2.0 / GLB documents and
//! `.ddon-navmesh.json` sidecars.

use super::sidecar::{AreaExtras, FORMAT, PolygonRef, PrimitiveExtras, RootExtras, Sidecar};
use super::{ExportSource, Exported, NavmeshError, Summary};
use crate::gltf_builder::{self, Builder, Stored, Use};
use ddon_client::core::Resource;
use ddon_client::navigation::{Area, Mesh, NavigationMesh, Node as NavNode};
use glam::Vec3;
use gltf::json::accessor::{ComponentType, Type};
use gltf::json::material::{PbrBaseColorFactor, PbrMetallicRoughness, StrengthFactor};
use gltf::json::mesh::{Mode, Primitive, Semantic};
use gltf::json::validation::Checked;
use gltf::json::{Accessor, Index, Material, Mesh as GltfMesh, Node, Scene};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Triangulated indices and polygon metadata split by `mConnect`.
pub(super) struct Triangulated {
    pub(super) walkable_indices: Vec<u32>,
    pub(super) walkable_polygons: Vec<PolygonRef>,
    pub(super) disconnected_indices: Vec<u32>,
    pub(super) disconnected_polygons: Vec<PolygonRef>,
    pub(super) vertex_normals: Vec<[f32; 3]>,
}

/// Validates and triangulates all polygon nodes of `mesh` into walkable and disconnected
/// index lists and smooth per-vertex normals.
pub(super) fn triangulate(mesh: &Mesh) -> Result<Triangulated, NavmeshError> {
    let positions = &mesh.vertices.positions;
    let mut normal_accum = vec![Vec3::ZERO; positions.len()];
    let mut walkable_indices = Vec::new();
    let mut walkable_polygons = Vec::new();
    let mut disconnected_indices = Vec::new();
    let mut disconnected_polygons = Vec::new();

    for (node_idx, node) in mesh.nodes.iter().enumerate() {
        let poly_indices = validated_polygon(node_idx, node, positions.len())?;
        if poly_indices.len() < 3 {
            continue;
        }
        let tri_count = poly_indices.len() - 2;
        let (target_indices, target_polys) = if node.connect.0 {
            (&mut walkable_indices, &mut walkable_polygons)
        } else {
            (&mut disconnected_indices, &mut disconnected_polygons)
        };
        target_polys.push(PolygonRef {
            node: node_idx,
            triangles: tri_count,
        });
        push_polygon_fan(positions, &poly_indices, target_indices, &mut normal_accum);
    }

    let vertex_normals = normal_accum
        .into_iter()
        .map(|accum| {
            let unit = accum.normalize_or_zero();
            if unit == Vec3::ZERO {
                [0.0, 1.0, 0.0]
            } else {
                unit.to_array()
            }
        })
        .collect();

    Ok(Triangulated {
        walkable_indices,
        walkable_polygons,
        disconnected_indices,
        disconnected_polygons,
        vertex_normals,
    })
}

fn validated_polygon(
    node_idx: usize,
    node: &NavNode,
    vertex_count: usize,
) -> Result<Vec<u32>, NavmeshError> {
    let mut out = Vec::with_capacity(node.polygon.0.len());
    for &raw_idx in &node.polygon.0 {
        let usize_idx = usize::try_from(raw_idx).map_err(|_| {
            NavmeshError(format!(
                "node {node_idx} has negative vertex index {raw_idx}"
            ))
        })?;
        if usize_idx >= vertex_count {
            return Err(NavmeshError(format!(
                "node {node_idx} references vertex {usize_idx}, past the mesh's {vertex_count} vertices"
            )));
        }
        let u32_idx = u32::try_from(usize_idx).map_err(|_| {
            NavmeshError(format!(
                "node {node_idx} vertex index {usize_idx} overflows u32"
            ))
        })?;
        out.push(u32_idx);
    }
    Ok(out)
}

fn push_polygon_fan(
    positions: &[[f32; 3]],
    poly: &[u32],
    out_indices: &mut Vec<u32>,
    normal_accum: &mut [Vec3],
) {
    let Some(&i0) = poly.first() else {
        return;
    };
    let p0 = Vec3::from_array(positions[i0 as usize]);
    for pair in poly[1..].windows(2) {
        let (i1, i2) = (pair[0], pair[1]);
        let p1 = Vec3::from_array(positions[i1 as usize]);
        let p2 = Vec3::from_array(positions[i2 as usize]);
        let area_normal = (p1 - p0).cross(p2 - p0);
        if area_normal.is_finite() {
            normal_accum[i0 as usize] += area_normal;
            normal_accum[i1 as usize] += area_normal;
            normal_accum[i2 as usize] += area_normal;
        }
        out_indices.extend_from_slice(&[i0, i1, i2]);
    }
}

/// Builds `Summary` from a `Mesh` and its triangulated index count.
pub(super) fn summary_of(mesh: &Mesh, triangles: usize) -> Summary {
    let links = mesh.nodes.iter().map(|node| node.links.0.len()).sum();
    Summary {
        name: String::from_utf8_lossy(mesh.name.as_bytes()).into_owned(),
        kind: mesh.kind,
        vertices: mesh.vertices.positions.len(),
        nodes: mesh.nodes.len(),
        triangles,
        areas: mesh.path_base.areas.len(),
        links,
        walled: mesh.vertices.walls.is_some(),
    }
}

/// Exports `source` as a glTF/GLB document and its [`Sidecar`].
pub(super) fn export(source: &ExportSource<'_>) -> Result<Exported, NavmeshError> {
    let parsed = NavigationMesh::read(source.bytes, source.layout)
        .map_err(|error| NavmeshError(error.to_string()))?;
    let Some(mesh) = parsed.mesh() else {
        let NavigationMesh::Unknown { version, .. } = parsed else {
            return Err(NavmeshError("unsupported navigation mesh".to_owned()));
        };
        return Err(NavmeshError(format!(
            "rNavigationMesh version {version} has no layout here"
        )));
    };

    let tri = triangulate(mesh)?;
    let total_tris = (tri.walkable_indices.len() + tri.disconnected_indices.len()) / 3;
    let summary = summary_of(mesh, total_tris);

    let mut builder = Builder::new();
    let gltf_mesh = build_gltf_mesh(&mut builder, mesh, &tri);
    let area_nodes = build_area_nodes(&mut builder, &mesh.path_base.areas);
    let root_extras = RootExtras {
        name: summary.name.clone(),
        kind: summary.kind,
        vertices: summary.vertices,
        nodes: summary.nodes,
        triangles: summary.triangles,
        areas: summary.areas,
        links: summary.links,
        walled: summary.walled,
    };
    let root = builder.root.push(Node {
        name: Some(source.stem.to_owned()),
        mesh: gltf_mesh,
        children: (!area_nodes.is_empty()).then_some(area_nodes),
        extras: gltf_builder::extras(&root_extras),
        ..Node::default()
    });
    let scene = builder.root.push(Scene {
        extensions: None,
        extras: None,
        name: Some(source.stem.to_owned()),
        nodes: vec![root],
    });
    builder.root.scene = Some(scene);

    let written = builder
        .write(source.container, source.name)
        .map_err(|why| NavmeshError(format!("the glTF document does not write: {why}")))?;
    let sidecar = Sidecar {
        format: FORMAT.to_owned(),
        layout: source.layout,
        source_path: source.source_path.to_owned(),
        sha256: base16ct::lower::encode_string(&Sha256::digest(source.bytes)),
        mesh: mesh.clone(),
    };

    Ok(Exported {
        document: written.document,
        buffer: written.buffer,
        sidecar,
        summary,
    })
}

fn build_gltf_mesh(
    builder: &mut Builder,
    mesh: &Mesh,
    tri: &Triangulated,
) -> Option<Index<GltfMesh>> {
    if mesh.vertices.positions.is_empty()
        || (tri.walkable_indices.is_empty() && tri.disconnected_indices.is_empty())
    {
        return None;
    }
    let flat_positions: Vec<f32> = mesh.vertices.positions.iter().copied().flatten().collect();
    let flat_normals: Vec<f32> = tri.vertex_normals.iter().copied().flatten().collect();
    let pos_accessor = builder.accessor(
        &Stored {
            bounds: Some((&flat_positions, 3)),
            ..Stored::floats(&flat_positions, 3)
        },
        Use::Vertices,
    );
    let norm_accessor = builder.accessor(&Stored::floats(&flat_normals, 3), Use::Vertices);

    let mut primitives = Vec::new();
    if !tri.walkable_indices.is_empty() {
        let material = push_nav_material(builder, "nav_walkable", [0.22, 0.72, 0.52, 1.0]);
        primitives.push(build_primitive(
            builder,
            pos_accessor,
            norm_accessor,
            &tri.walkable_indices,
            material,
            true,
            &tri.walkable_polygons,
        ));
    }
    if !tri.disconnected_indices.is_empty() {
        let material = push_nav_material(builder, "nav_disconnected", [0.78, 0.42, 0.24, 1.0]);
        primitives.push(build_primitive(
            builder,
            pos_accessor,
            norm_accessor,
            &tri.disconnected_indices,
            material,
            false,
            &tri.disconnected_polygons,
        ));
    }

    Some(builder.root.push(GltfMesh {
        extensions: None,
        extras: None,
        name: Some("navmesh".to_owned()),
        primitives,
        weights: None,
    }))
}

fn push_nav_material(builder: &mut Builder, name: &str, color: [f32; 4]) -> Index<Material> {
    builder.root.push(Material {
        name: Some(name.to_owned()),
        pbr_metallic_roughness: PbrMetallicRoughness {
            base_color_factor: PbrBaseColorFactor(color),
            metallic_factor: StrengthFactor(0.0),
            roughness_factor: StrengthFactor(1.0),
            ..PbrMetallicRoughness::default()
        },
        double_sided: true,
        ..Material::default()
    })
}

fn build_primitive(
    builder: &mut Builder,
    pos_accessor: Index<Accessor>,
    norm_accessor: Index<Accessor>,
    indices: &[u32],
    material: Index<Material>,
    connect: bool,
    polygons: &[PolygonRef],
) -> Primitive {
    let index_bytes: Vec<u8> = indices.iter().flat_map(|i| i.to_le_bytes()).collect();
    let idx_accessor = builder.accessor(
        &Stored {
            bytes: index_bytes,
            count: indices.len(),
            component: ComponentType::U32,
            kind: Type::Scalar,
            normalised: false,
            bounds: None,
        },
        Use::Indices,
    );
    let mut attributes = BTreeMap::new();
    attributes.insert(Checked::Valid(Semantic::Positions), pos_accessor);
    attributes.insert(Checked::Valid(Semantic::Normals), norm_accessor);
    Primitive {
        attributes,
        extensions: None,
        extras: gltf_builder::extras(&PrimitiveExtras {
            connect,
            polygons: polygons.to_vec(),
        }),
        indices: Some(idx_accessor),
        material: Some(material),
        mode: Checked::Valid(Mode::Triangles),
        targets: None,
    }
}

fn build_area_nodes(builder: &mut Builder, areas: &[Area]) -> Vec<Index<Node>> {
    areas
        .iter()
        .map(|area| {
            let area_name = String::from_utf8_lossy(area.name.as_bytes()).into_owned();
            let node_name = if area_name.is_empty() {
                format!("area_{}", area.id)
            } else {
                format!("area_{}_{area_name}", area.id)
            };
            builder.root.push(Node {
                name: Some(node_name),
                extras: gltf_builder::extras(&AreaExtras {
                    id: area.id,
                    name: area_name,
                    attribute: area.attribute,
                    first_index: area.first_index,
                    last_index: area.last_index,
                    parent_id: area.parent_id,
                    children: area.children.iter().map(|entry| entry.0).collect(),
                    links: area.links.iter().map(|entry| entry.0).collect(),
                    geometries: area.geometries.len(),
                }),
                ..Node::default()
            })
        })
        .collect()
}
