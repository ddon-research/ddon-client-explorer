//! `rCollision` (`.sbc`) glTF/GLB mesh import, BVH rebuilding, and distance measurement.

use super::import::{
    CollisionDistance, Hierarchy, ImportSource, Imported, is_identity_bits, parse_extras,
    parse_gltf, parse_json_extras, read_u16_scalar_attribute, read_u32_halves_attribute,
};
use super::{CollisionError, Kind, MaterialExtras, PrimitiveExtras};
use crate::model::buffers;
use ddon_client::Layout;
use ddon_client::collision::{
    Collision, CollisionVersion, GRID_REFUSED, MaterialInfo, Mesh, NO_LAYOUT, PartMesh, Triangle,
    Vertex,
};
use ddon_client::core::Resource;
use glam::{Mat4, Vec3};
use gltf::mesh::{Mode, Semantic};
use std::collections::BTreeMap;

/// A space-division type value for `cGridCollision`.
const GRID: u32 = 2;

/// Extracts `part_<N>` from a node or mesh name (allowing a `<stem>/` prefix or `.NNN` suffix).
fn part_index_from_name(name: &str) -> Option<usize> {
    let tail = name.rsplit('/').next().unwrap_or(name);
    let stem = tail.split('.').next().unwrap_or(tail);
    let number = stem.strip_prefix("part_")?;
    if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    number.parse().ok()
}

#[derive(Clone, Debug)]
struct ImportedTriangle {
    positions: [[f32; 3]; 3],
    material_index: u16,
    attribute: u32,
    adjust_param: [u8; 3],
    orig_tri_index: Option<usize>,
}

struct ImportedPart {
    triangles: Vec<ImportedTriangle>,
}

struct PartRanges {
    triangles: Vec<std::ops::Range<usize>>,
    vertices: Vec<std::ops::Range<usize>>,
}

fn read_collision_mesh(bytes: &[u8], layout: Layout) -> Result<(u8, Mesh), CollisionError> {
    let collision =
        Collision::read(bytes, layout).map_err(|error| CollisionError(error.to_string()))?;
    let CollisionVersion::V2011120600(mesh) = collision.version else {
        return Err(CollisionError(NO_LAYOUT.to_string()));
    };
    if mesh.space_division_type_parts == GRID || mesh.space_division_type_triangle == GRID {
        return Err(CollisionError(GRID_REFUSED.to_string()));
    }
    Ok((collision.id.0, mesh))
}

fn collect_part_nodes<'d>(
    document: &'d gltf::Document,
    hierarchy: &Hierarchy,
    original_parts: &[PartMesh],
) -> Result<Vec<(gltf::Mesh<'d>, Mat4)>, CollisionError> {
    let part_count = original_parts.len();
    let mut slots: Vec<Option<(gltf::Mesh<'d>, Mat4)>> = vec![None; part_count];
    for node in document.nodes() {
        let Some(mesh) = node.mesh() else {
            continue;
        };
        let label = node
            .name()
            .or_else(|| mesh.name())
            .unwrap_or("without a name");
        let extras_info = parse_json_extras(mesh.extras());
        let part_from_extras = extras_info
            .as_ref()
            .and_then(|value| value.get("part"))
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok());
        let part_from_name = node
            .name()
            .and_then(part_index_from_name)
            .or_else(|| mesh.name().and_then(part_index_from_name));
        if let (Some(from_extras), Some(from_name)) = (part_from_extras, part_from_name)
            && from_extras != from_name
        {
            return Err(CollisionError(format!(
                "node {label}: extras.part ({from_extras}) disagrees with name part_{from_name}"
            )));
        }
        let part_idx = part_from_extras.or(part_from_name).ok_or_else(|| {
            CollisionError(format!(
                "node {label} holds a mesh that names no part of the template"
            ))
        })?;
        let Some(slot) = slots.get_mut(part_idx) else {
            return Err(CollisionError(format!(
                "node {label} names part {part_idx}, past the template's {part_count} parts"
            )));
        };
        if slot.is_some() {
            return Err(CollisionError(format!(
                "two nodes name part {part_idx} in the glTF document"
            )));
        }
        if let Some(given_id) = extras_info
            .as_ref()
            .and_then(|value| value.get("id"))
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            && given_id != original_parts[part_idx].id
        {
            return Err(CollisionError(format!(
                "part {part_idx}: extras.id ({given_id}) does not match template id ({})",
                original_parts[part_idx].id
            )));
        }
        let world = hierarchy
            .world
            .get(node.index())
            .copied()
            .unwrap_or(Mat4::IDENTITY);
        *slot = Some((mesh, world));
    }
    slots
        .into_iter()
        .enumerate()
        .map(|(part_idx, entry)| {
            entry.ok_or_else(|| {
                CollisionError(format!("the glTF document has no mesh for part {part_idx}"))
            })
        })
        .collect()
}

fn fallback_material_index(primitive: &gltf::Primitive<'_>) -> u16 {
    if let Some(Ok(extras)) = primitive
        .extras()
        .as_ref()
        .map(|raw| serde_json::from_str::<PrimitiveExtras>(raw.get()))
    {
        return extras.material_index;
    }
    if let Some(Ok(mat_extras)) = primitive
        .material()
        .extras()
        .as_ref()
        .map(|raw| serde_json::from_str::<MaterialExtras>(raw.get()))
    {
        return mat_extras.material_index;
    }
    if let Some(name) = primitive.material().name()
        && let Some(suffix) = name.strip_prefix("collision_material_")
        && let Ok(parsed) = suffix.split('.').next().unwrap_or(suffix).parse::<u16>()
    {
        return parsed;
    }
    0
}

fn read_primitive_geometry<'s>(
    part_idx: usize,
    prim_idx: usize,
    primitive: &gltf::Primitive<'_>,
    world: Mat4,
    apply_transform: bool,
    data: impl Clone + Fn(gltf::Buffer<'_>) -> Option<&'s [u8]>,
) -> Result<(Vec<[f32; 3]>, Vec<u32>), CollisionError> {
    if primitive.mode() != Mode::Triangles {
        return Err(CollisionError(format!(
            "part {part_idx} primitive {prim_idx}: unsupported mode {:?}, expected Triangles",
            primitive.mode()
        )));
    }
    let reader = primitive.reader(data);
    let mut positions: Vec<[f32; 3]> = reader
        .read_positions()
        .ok_or_else(|| {
            CollisionError(format!(
                "part {part_idx} primitive {prim_idx}: missing POSITION accessor"
            ))
        })?
        .collect();
    for (v_idx, pos) in positions.iter_mut().enumerate() {
        if !pos.iter().all(|v| v.is_finite()) {
            return Err(CollisionError(format!(
                "part {part_idx} primitive {prim_idx}: vertex {v_idx} has non-finite position"
            )));
        }
        if apply_transform {
            *pos = world.transform_point3(Vec3::from_array(*pos)).to_array();
        }
    }
    let vertex_count = positions.len();
    let indices: Vec<u32> = if let Some(iter) = reader.read_indices() {
        iter.into_u32().collect()
    } else {
        let count_u32 = u32::try_from(vertex_count).map_err(|_| {
            CollisionError(format!(
                "part {part_idx} primitive {prim_idx}: vertex count {vertex_count} overflows u32"
            ))
        })?;
        (0..count_u32).collect()
    };
    if !indices.len().is_multiple_of(3) {
        return Err(CollisionError(format!(
            "part {part_idx} primitive {prim_idx}: triangle index count {} is not a multiple of 3",
            indices.len()
        )));
    }
    for &idx in &indices {
        if usize::try_from(idx).unwrap_or(usize::MAX) >= vertex_count {
            return Err(CollisionError(format!(
                "part {part_idx} primitive {prim_idx}: index {idx} is out of range of \
                 {vertex_count} vertices"
            )));
        }
    }
    Ok((positions, indices))
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal helper decoding one glTF primitive into collision triangles"
)]
fn read_primitive_triangles<'s>(
    part_idx: usize,
    prim_idx: usize,
    primitive: &gltf::Primitive<'_>,
    world: Mat4,
    apply_transform: bool,
    original_part: &PartMesh,
    data: impl Clone + Fn(gltf::Buffer<'_>) -> Option<&'s [u8]>,
    out: &mut Vec<ImportedTriangle>,
) -> Result<(), CollisionError> {
    let (positions, indices) = read_primitive_geometry(
        part_idx,
        prim_idx,
        primitive,
        world,
        apply_transform,
        data.clone(),
    )?;
    let vertex_count = positions.len();
    let fallback_mat = fallback_material_index(primitive);
    let prim_extras = parse_extras::<PrimitiveExtras>(primitive.extras())
        .ok()
        .flatten();
    let mat_values = primitive
        .get(&Semantic::Extras("MATERIAL".to_owned()))
        .map(|acc| {
            read_u16_scalar_attribute(
                &acc,
                vertex_count,
                &format!("part {part_idx} primitive {prim_idx} _MATERIAL"),
                data.clone(),
            )
        })
        .transpose()?;
    let attr_values = primitive
        .get(&Semantic::Extras("ATTRIBUTE".to_owned()))
        .map(|acc| {
            read_u32_halves_attribute(
                &acc,
                vertex_count,
                &format!("part {part_idx} primitive {prim_idx} _ATTRIBUTE"),
                data,
            )
        })
        .transpose()?;

    for (tri_in_prim, corners) in indices.as_chunks::<3>().0.iter().enumerate() {
        let [i0, i1, i2] = [
            corners[0] as usize,
            corners[1] as usize,
            corners[2] as usize,
        ];
        let tri_positions = [positions[i0], positions[i1], positions[i2]];
        let material_index = mat_values.as_ref().map_or(fallback_mat, |vals| vals[i0]);
        let orig_tri_index = prim_extras
            .as_ref()
            .and_then(|extras| extras.triangles.get(tri_in_prim).copied())
            .filter(|&idx| idx < original_part.triangles.len());
        let attribute = attr_values.as_ref().map_or_else(
            || {
                orig_tri_index
                    .and_then(|idx| original_part.triangles.get(idx))
                    .map_or(0, |tri| tri.attribute)
            },
            |vals| vals[i0],
        );
        let adjust_param = prim_extras
            .as_ref()
            .and_then(|extras| extras.adjust_param.get(tri_in_prim).copied())
            .or_else(|| {
                orig_tri_index
                    .and_then(|idx| original_part.triangles.get(idx))
                    .map(|tri| tri.adjust_param)
            })
            .unwrap_or([0, 0, 0]);
        out.push(ImportedTriangle {
            positions: tri_positions,
            material_index,
            attribute,
            adjust_param,
            orig_tri_index,
        });
    }
    Ok(())
}

fn read_part_mesh<'s>(
    part_idx: usize,
    mesh: &gltf::Mesh<'_>,
    world: Mat4,
    original_part: &PartMesh,
    data: impl Clone + Fn(gltf::Buffer<'_>) -> Option<&'s [u8]>,
) -> Result<ImportedPart, CollisionError> {
    let apply_transform = !is_identity_bits(world);
    let mut raw_triangles = Vec::new();
    for (prim_idx, primitive) in mesh.primitives().enumerate() {
        read_primitive_triangles(
            part_idx,
            prim_idx,
            &primitive,
            world,
            apply_transform,
            original_part,
            data.clone(),
            &mut raw_triangles,
        )?;
    }
    let ordered = order_part_triangles(raw_triangles, original_part.triangles.len());
    Ok(ImportedPart { triangles: ordered })
}

fn order_part_triangles(
    mut triangles: Vec<ImportedTriangle>,
    original_count: usize,
) -> Vec<ImportedTriangle> {
    if triangles.len() == original_count && original_count > 0 {
        let mut seen = vec![false; original_count];
        let mut bijection = true;
        for tri in &triangles {
            match tri.orig_tri_index {
                Some(idx) if idx < original_count && !seen[idx] => seen[idx] = true,
                _ => {
                    bijection = false;
                    break;
                }
            }
        }
        if bijection {
            triangles.sort_by_key(|tri| tri.orig_tri_index.unwrap_or(usize::MAX));
            return triangles;
        }
    }
    triangles
}

fn position_key(pos: [f32; 3]) -> [u32; 3] {
    pos.map(|v| if v == 0.0 { 0 } else { v.to_bits() })
}

fn is_part_unedited(imported: &ImportedPart, original: &PartMesh) -> bool {
    if imported.triangles.len() != original.triangles.len() {
        return false;
    }
    imported
        .triangles
        .iter()
        .zip(&original.triangles)
        .all(|(imp, orig)| {
            imp.positions.map(|p| p.map(f32::to_bits))
                == orig.positions.map(|p| p.map(f32::to_bits))
                && imp.material_index == orig.material
                && imp.attribute == orig.attribute
                && imp.adjust_param == orig.adjust_param
        })
}

fn triangle_normal(positions: [[f32; 3]; 3]) -> [f32; 3] {
    let p0 = Vec3::from_array(positions[0]);
    let p1 = Vec3::from_array(positions[1]);
    let p2 = Vec3::from_array(positions[2]);
    let cross = (p1 - p0).cross(p2 - p0);
    if cross.length_squared() > 0.0 {
        cross.normalize().to_array()
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn update_materials(
    document: &gltf::Document,
    materials: &mut Vec<MaterialInfo>,
) -> Result<bool, CollisionError> {
    let mut changed = false;
    for material in document.materials() {
        let Some(extras) = parse_extras::<MaterialExtras>(material.extras())
            .map_err(|error| CollisionError(format!("material extras: {error}")))?
        else {
            continue;
        };
        let idx = usize::from(extras.material_index);
        if idx < materials.len() {
            if let Some(attribute) = extras.attribute
                && materials[idx].attribute != attribute
            {
                materials[idx].attribute = attribute;
                changed = true;
            }
            if let Some(attr) = extras.attr
                && materials[idx].attr != attr
            {
                materials[idx].attr = attr;
                changed = true;
            }
        } else if extras.attribute.is_some() || extras.attr.is_some() {
            while materials.len() <= idx {
                materials.push(MaterialInfo {
                    attribute: 0,
                    attr: [0; 4],
                    pading: [0; 3],
                });
            }
            if let Some(attribute) = extras.attribute {
                materials[idx].attribute = attribute;
            }
            if let Some(attr) = extras.attr {
                materials[idx].attr = attr;
            }
            changed = true;
        }
    }
    Ok(changed)
}

fn part_ranges(mesh: &Mesh) -> Result<PartRanges, CollisionError> {
    let tri_starts = ddon_client::core::starts(
        mesh.parts.iter().map(|part| part.triangle_num.into()),
        mesh.triangles.len(),
        "the parts' triangle",
    )
    .map_err(|error| CollisionError(error.to_string()))?;
    let vert_starts = ddon_client::core::starts(
        mesh.parts.iter().map(|part| part.vertex_num.into()),
        mesh.vertices.len(),
        "the parts' vertex",
    )
    .map_err(|error| CollisionError(error.to_string()))?;
    let mut triangles = Vec::with_capacity(mesh.parts.len());
    let mut vertices = Vec::with_capacity(mesh.parts.len());
    for (at, part) in mesh.parts.iter().enumerate() {
        let t_start = part.triangle_index.map_or(tri_starts[at], u64::from);
        let t_end = t_start + u64::from(part.triangle_num);
        let v_start = part.vertex_index.map_or(vert_starts[at], u64::from);
        let v_end = v_start + u64::from(part.vertex_num);
        let to_usize = |val: u64, what: &str| {
            usize::try_from(val).map_err(|_| CollisionError(format!("{what} range overflow")))
        };
        triangles.push(to_usize(t_start, "triangle")?..to_usize(t_end, "triangle")?);
        vertices.push(to_usize(v_start, "vertex")?..to_usize(v_end, "vertex")?);
    }
    Ok(PartRanges {
        triangles,
        vertices,
    })
}

fn build_edited_part(
    part_idx: usize,
    imported: &ImportedPart,
    original_part: &PartMesh,
    orig_tris: &[Triangle],
    orig_verts: &[Vertex],
    out_verts: &mut Vec<Vertex>,
    out_tris: &mut Vec<Triangle>,
) -> Result<(u16, u16), CollisionError> {
    let mut orig_vert_attrs = BTreeMap::<[u32; 3], u32>::new();
    for vert in orig_verts {
        orig_vert_attrs
            .entry(position_key([vert.x, vert.y, vert.z]))
            .or_insert(vert.attribute);
    }
    let mut part_verts = Vec::<Vertex>::new();
    let mut welded = BTreeMap::<[u32; 3], u16>::new();

    for tri in &imported.triangles {
        let mut vert_index = [0u16; 3];
        for (slot, &pos) in vert_index.iter_mut().zip(&tri.positions) {
            let key = position_key(pos);
            *slot = if let Some(&existing) = welded.get(&key) {
                existing
            } else {
                let local = u16::try_from(part_verts.len()).map_err(|_| {
                    CollisionError(format!("part {part_idx}: vertex count exceeds 65535"))
                })?;
                let attribute = orig_vert_attrs.get(&key).copied().unwrap_or(0);
                part_verts.push(Vertex {
                    x: pos[0],
                    y: pos[1],
                    z: pos[2],
                    attribute,
                });
                welded.insert(key, local);
                local
            };
        }
        let orig_tri = tri
            .orig_tri_index
            .and_then(|idx| original_part.triangles.get(idx).zip(orig_tris.get(idx)));
        let (normal, reserved, physics_reserved) = match orig_tri {
            Some((orig_resolved, orig_raw))
                if orig_resolved.positions.map(|p| p.map(f32::to_bits))
                    == tri.positions.map(|p| p.map(f32::to_bits)) =>
            {
                (
                    orig_raw.normal,
                    orig_raw.reserved,
                    orig_raw.physics_reserved,
                )
            }
            Some((_, orig_raw)) => (
                triangle_normal(tri.positions),
                orig_raw.reserved,
                orig_raw.physics_reserved,
            ),
            None => (triangle_normal(tri.positions), 0, 0),
        };
        out_tris.push(Triangle {
            normal,
            vert_index,
            material_index: tri.material_index,
            attribute: tri.attribute,
            adjust_param: tri.adjust_param,
            reserved,
            physics_reserved,
        });
    }

    let vertex_num = u16::try_from(part_verts.len())
        .map_err(|_| CollisionError(format!("part {part_idx}: vertex count exceeds 65535")))?;
    let triangle_num = u16::try_from(imported.triangles.len())
        .map_err(|_| CollisionError(format!("part {part_idx}: triangle count exceeds 65535")))?;
    out_verts.extend(part_verts);
    Ok((vertex_num, triangle_num))
}

fn rebuild_mesh_parts(
    mesh: &mut Mesh,
    original_parts: &[PartMesh],
    ranges: &PartRanges,
    imported_parts: &[ImportedPart],
) -> Result<(), CollisionError> {
    let mut new_vertices = Vec::new();
    let mut new_triangles = Vec::new();
    let mut new_parts = Vec::with_capacity(mesh.parts.len());

    for (part_idx, (part, imported)) in mesh.parts.iter().zip(imported_parts).enumerate() {
        let vert_start_u32 = u32::try_from(new_vertices.len()).map_err(|_| {
            CollisionError(format!(
                "part {part_idx}: total vertex offset overflows u32"
            ))
        })?;
        let tri_start_u32 = u32::try_from(new_triangles.len()).map_err(|_| {
            CollisionError(format!(
                "part {part_idx}: total triangle offset overflows u32"
            ))
        })?;
        let orig_tris = &mesh.triangles[ranges.triangles[part_idx].clone()];
        let orig_verts = &mesh.vertices[ranges.vertices[part_idx].clone()];
        let mut updated_part = *part;

        if is_part_unedited(imported, &original_parts[part_idx]) {
            new_vertices.extend_from_slice(orig_verts);
            new_triangles.extend_from_slice(orig_tris);
        } else {
            let (vertex_num, triangle_num) = build_edited_part(
                part_idx,
                imported,
                &original_parts[part_idx],
                orig_tris,
                orig_verts,
                &mut new_vertices,
                &mut new_triangles,
            )?;
            updated_part.vertex_num = vertex_num;
            updated_part.triangle_num = triangle_num;
        }
        if updated_part.vertex_index.is_some() {
            updated_part.vertex_index = Some(vert_start_u32);
        }
        if updated_part.triangle_index.is_some() {
            updated_part.triangle_index = Some(tri_start_u32);
        }
        new_parts.push(updated_part);
    }

    mesh.parts = new_parts;
    mesh.vertices = new_vertices;
    mesh.triangles = new_triangles;
    Ok(())
}

pub(super) fn import_mesh(source: &ImportSource<'_>) -> Result<Imported, CollisionError> {
    let (id, mut mesh) = read_collision_mesh(source.original, source.layout)?;
    let original_parts = mesh
        .parts()
        .map_err(|error| CollisionError(error.to_string()))?;
    let ranges = part_ranges(&mesh)?;
    let gltf = parse_gltf(source.document)?;
    let buffers =
        buffers(&gltf, source.buffer).map_err(|error| CollisionError(error.to_string()))?;
    let data = |buffer: gltf::Buffer<'_>| buffers.get(buffer.index()).map(Vec::as_slice);
    let hierarchy = Hierarchy::of(&gltf.document)?;
    let part_nodes = collect_part_nodes(&gltf.document, &hierarchy, &original_parts)?;
    let materials_changed = update_materials(&gltf.document, &mut mesh.materials)?;

    let mut imported_parts = Vec::with_capacity(part_nodes.len());
    let mut edited_parts = 0usize;
    for (part_idx, (gltf_mesh, world)) in part_nodes.iter().enumerate() {
        let imported =
            read_part_mesh(part_idx, gltf_mesh, *world, &original_parts[part_idx], data)?;
        if !is_part_unedited(&imported, &original_parts[part_idx]) {
            edited_parts += 1;
        }
        imported_parts.push(imported);
    }

    let mut notes = Vec::new();
    if edited_parts > 0 || materials_changed {
        rebuild_mesh_parts(&mut mesh, &original_parts, &ranges, &imported_parts)?;
        if edited_parts > 0 {
            mesh.rebuild_bvh()
                .map_err(|error| CollisionError(error.to_string()))?;
            notes.push(format!(
                "{edited_parts} of {} parts updated, BVH rebuilt",
                mesh.parts.len()
            ));
        }
        if materials_changed {
            notes.push("collision materials updated".to_owned());
        }
    }

    let summary = super::Summary {
        parts: mesh.parts.len(),
        triangles: mesh.triangles.len(),
        vertices: mesh.vertices.len(),
        materials: mesh.materials.len(),
        shapes: 0,
        layer: None,
    };
    let collision = Collision {
        id: ddon_client::collision::Id(id),
        version: CollisionVersion::V2011120600(mesh),
    };
    let bytes = collision
        .write(source.layout)
        .map_err(|error| CollisionError(error.to_string()))?;
    Ok(Imported {
        bytes,
        summary,
        notes,
    })
}

pub(super) fn distance_mesh(
    source: &ImportSource<'_>,
    built: &[u8],
) -> Result<CollisionDistance, CollisionError> {
    let (_, built_mesh) = read_collision_mesh(built, source.layout)?;
    let built_parts = built_mesh
        .parts()
        .map_err(|error| CollisionError(error.to_string()))?;
    let gltf = parse_gltf(source.document)?;
    let buffers =
        buffers(&gltf, source.buffer).map_err(|error| CollisionError(error.to_string()))?;
    let data = |buffer: gltf::Buffer<'_>| buffers.get(buffer.index()).map(Vec::as_slice);
    let hierarchy = Hierarchy::of(&gltf.document)?;
    let part_nodes = collect_part_nodes(&gltf.document, &hierarchy, &built_parts)?;

    let mut largest = 0.0_f32;
    let mut points = 0usize;
    for (part_idx, ((gltf_mesh, world), built_part)) in
        part_nodes.iter().zip(&built_parts).enumerate()
    {
        let imported = read_part_mesh(part_idx, gltf_mesh, *world, built_part, data)?;
        if imported.triangles.len() != built_part.triangles.len() {
            return Err(CollisionError(format!(
                "part {part_idx}: glTF has {} triangles, built .sbc has {}",
                imported.triangles.len(),
                built_part.triangles.len()
            )));
        }
        for (imp_tri, built_tri) in imported.triangles.iter().zip(&built_part.triangles) {
            for (imp_pos, built_pos) in imp_tri.positions.iter().zip(&built_tri.positions) {
                let d = Vec3::from_array(*imp_pos).distance(Vec3::from_array(*built_pos));
                largest = largest.max(d);
                points += 1;
            }
        }
    }
    Ok(CollisionDistance {
        kind: Kind::Mesh,
        items: built_parts.len(),
        points,
        largest,
    })
}
