//! A collision mesh's parts as triangle meshes: each part's vertices and its triangles, whose
//! corners `vert_index` names relative to the part's `VertexIndex` (`rCollision::Triangle`),
//! resolved to the mesh's whole vertex list.

use super::{Collision, CollisionVersion, Mesh, Part, Triangle};
use crate::Error;
use crate::core::starts;
use std::ops::Range;

/// The refusal of a collision file of a version with no layout here.
pub const NO_LAYOUT: Error = Error::Invalid {
    what: "a collision file",
    why: "its version has no layout here",
};

/// One part as a triangle mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct PartMesh {
    /// The part's `Id`.
    pub id: u32,
    /// The part's range of the mesh's vertices.
    pub vertices: Range<usize>,
    /// The positions of the part's vertices, in the range's order.
    pub positions: Vec<[f32; 3]>,
    /// The part's triangles, in the file's order.
    pub triangles: Vec<PartTriangle>,
}

/// A part's triangle, its corners resolved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartTriangle {
    /// The corners' indices in the mesh's whole vertex list.
    pub corners: [usize; 3],
    /// The corners' positions.
    pub positions: [[f32; 3]; 3],
    /// `material_index`: the triangle's `MaterialInfo`.
    pub material: u16,
    /// `attribute[1]`.
    pub attribute: u32,
    /// `adjustParam`, a code per edge.
    pub adjust_param: [u8; 3],
}

impl Collision {
    /// Each part as a triangle mesh; a file of a version with no layout here is refused.
    pub fn parts(&self) -> Result<Vec<PartMesh>, Error> {
        match &self.version {
            CollisionVersion::V2011120600(mesh) => mesh.parts(),
            CollisionVersion::Unknown { .. } => Err(NO_LAYOUT),
        }
    }
}

impl Mesh {
    /// Each part as a triangle mesh: its vertices and triangles from its ranges, a range left
    /// out starting where the part before it ends. A range past its list, or a corner past its
    /// part's vertices, is refused by name.
    pub fn parts(&self) -> Result<Vec<PartMesh>, Error> {
        let triangle_starts = starts(
            self.parts.iter().map(|part| part.triangle_num.into()),
            self.triangles.len(),
            "the parts' triangle",
        )?;
        let vertex_starts = starts(
            self.parts.iter().map(|part| part.vertex_num.into()),
            self.vertices.len(),
            "the parts' vertex",
        )?;
        self.parts
            .iter()
            .enumerate()
            .map(|(at, part)| {
                let computed = Starts {
                    triangles: triangle_starts.get(at).copied().unwrap_or_default(),
                    vertices: vertex_starts.get(at).copied().unwrap_or_default(),
                };
                self.part(at, part, computed)
            })
            .collect()
    }

    fn part(&self, at: usize, part: &Part, computed: Starts) -> Result<PartMesh, Error> {
        let vertices = range(
            at,
            "VertexIndex",
            part.vertex_index,
            computed.vertices,
            part.vertex_num,
            self.vertices.len(),
        )?;
        let triangles = range(
            at,
            "TriangleIndex",
            part.triangle_index,
            computed.triangles,
            part.triangle_num,
            self.triangles.len(),
        )?;
        let positions: Vec<[f32; 3]> = self
            .vertices
            .get(vertices.clone())
            .unwrap_or_default()
            .iter()
            .map(|vertex| [vertex.x, vertex.y, vertex.z])
            .collect();
        let triangles = self
            .triangles
            .get(triangles)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .map(|(index, triangle)| resolve(at, index, triangle, vertices.start, &positions))
            .collect::<Result<_, _>>()?;
        Ok(PartMesh {
            id: part.id,
            vertices,
            positions,
            triangles,
        })
    }
}

/// Where a part's ranges start when the part leaves them out.
#[derive(Clone, Copy)]
struct Starts {
    triangles: u64,
    vertices: u64,
}

/// Part `at`'s range of `num` items from `index` (or `computed` where it is left out), which
/// must lie in the `len` items of its list.
fn range(
    at: usize,
    field: &'static str,
    index: Option<u32>,
    computed: u64,
    num: u16,
    len: usize,
) -> Result<Range<usize>, Error> {
    let start = index.map_or(computed, u64::from);
    let end = start.saturating_add(num.into());
    match (usize::try_from(start), usize::try_from(end)) {
        (Ok(start), Ok(end)) if end <= len => Ok(start..end),
        _ => Err(Error::Field {
            record: format!("part {at}"),
            field,
            why: format!("{start} and {num} items run past the {len} the list holds"),
        }),
    }
}

/// Part `at`'s triangle `index` (counted in the part), its corners resolved against the
/// part's `positions`, the first of which is the mesh's vertex `first`.
fn resolve(
    at: usize,
    index: usize,
    triangle: &Triangle,
    first: usize,
    positions: &[[f32; 3]],
) -> Result<PartTriangle, Error> {
    let mut corners = [0; 3];
    let mut corner_positions = [[0.0; 3]; 3];
    for ((corner, position), &relative) in corners
        .iter_mut()
        .zip(&mut corner_positions)
        .zip(&triangle.vert_index)
    {
        let local = usize::from(relative);
        let Some(found) = positions.get(local) else {
            return Err(Error::Field {
                record: format!("part {at}'s triangle {index}"),
                field: "vert_index",
                why: format!(
                    "names vertex {local}, past the part's {} vertices",
                    positions.len()
                ),
            });
        };
        *corner = first + local;
        *position = *found;
    }
    Ok(PartTriangle {
        corners,
        positions: corner_positions,
        material: triangle.material_index,
        attribute: triangle.attribute,
        adjust_param: triangle.adjust_param,
    })
}
