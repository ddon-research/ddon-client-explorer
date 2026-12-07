//! An rCollision mesh (`.sbc`) of given parts, for the collision tests.

use ddon_client::Layout;
use ddon_client::collision::{
    Bvh, Collision, CollisionVersion, Id, MaterialInfo, Mesh, Nodes, Part, Triangle, Vertex,
};
use ddon_client::core::{Resource, Word};

/// A part's vertices and its triangles: the corners relative to the part, the material index
/// and the attribute word.
pub struct PartSpec {
    /// The part's vertex count.
    pub vertices: u16,
    /// Its triangles: each one's three vertices, its material and its attribute word.
    pub triangles: &'static [([u16; 3], u16, u32)],
}

/// An `.sbc` file of `parts`, vertex `i` at (`i`, 2, −3), and two collision materials.
pub fn sbc(parts: &[PartSpec]) -> Vec<u8> {
    let tree = || Bvh {
        padding: 0,
        aabb: [0.0; 8],
        leaf_num: 0,
        flg_basic_alloced_multiple: 0,
        flg_node_outside_allocate_memory: 0,
        nodes: Nodes::Other {
            kind: 0,
            node_num: 0,
        },
    };
    let mut mesh = Mesh {
        space_division_type_parts: 0,
        space_division_type_triangle: 0,
        total_modify_num: 0,
        total_aabb: [0.0; 8],
        parts: Vec::new(),
        trees: vec![tree()],
        triangles: Vec::new(),
        vertices: Vec::new(),
        materials: vec![
            MaterialInfo {
                attribute: 7,
                attr: [1, 2, 3, 4],
                pading: [0; 3],
            };
            2
        ],
        leaves: Vec::new(),
    };
    let mut vertex = 0u16;
    for (id, spec) in (0u32..).zip(parts) {
        mesh.parts.push(Part {
            bv: [0.0; 8],
            bvh: Word(0),
            grid: Word(0),
            grid_regist_info: Word(0),
            leaf_index: None,
            leaf_num: 0,
            triangle_index: None,
            triangle_num: u16::try_from(spec.triangles.len()).expect("few triangles"),
            vertex_index: None,
            vertex_num: spec.vertices,
            id,
        });
        mesh.trees.insert(0, tree());
        for &(vert_index, material_index, attribute) in spec.triangles {
            mesh.triangles.push(Triangle {
                normal: [0.0, 1.0, 0.0],
                vert_index,
                material_index,
                attribute,
                adjust_param: [1, 2, 4],
                reserved: 0,
                physics_reserved: 0,
            });
        }
        for _ in 0..spec.vertices {
            mesh.vertices.push(Vertex {
                x: f32::from(vertex),
                y: 2.0,
                z: -3.0,
                attribute: 0,
            });
            vertex += 1;
        }
    }
    Collision {
        id: Id(0),
        version: CollisionVersion::V2011120600(mesh),
    }
    .write(Layout::Pc)
    .expect("writes")
}
