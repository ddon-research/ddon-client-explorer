//! What an exported document draws, read back through the `gltf` crate: each skin's joints
//! times their inverse bind matrices against the identity, the bind pose skinned on the CPU
//! against the model's box, and each corner's normal against its triangle's.

use ddon_client::model::Model;
use gltf::mesh::Mode;
use std::collections::BTreeMap;

/// How far `W · IBM` may lie from the identity: in its rotation and scale, absolutely; in its
/// translation, relative to the model's box.
const IDENTITY_TOLERANCE: f32 = 1e-4;
/// How far past the model's box a skinned bind-pose position may lie, relative to the box.
const BOX_TOLERANCE: f32 = 1e-3;
/// How far a normal's length may lie from 1.
const UNIT_TOLERANCE: f32 = 1e-3;
/// A corner whose normal's cosine to its triangle's lies under this is more than 60 degrees
/// off it (either side: a strip's winding alternates and cards are drawn from both sides).
const OFF_COSINE: f32 = 0.5;

/// What the documents drew.
#[derive(Default)]
pub(super) struct Scene {
    pub(super) joints: usize,
    /// The joints whose `W · IBM` lies farther than the tolerance from the identity.
    pub(super) joints_off: usize,
    /// The models with such a joint, the first few by name.
    pub(super) models_off: (usize, Vec<String>),
    pub(super) vertices: usize,
    /// The bind-pose positions outside the model's box.
    pub(super) outside: usize,
    pub(super) models_outside: (usize, Vec<String>),
    pub(super) normals: usize,
    /// The normals not of unit length.
    pub(super) not_unit: usize,
    pub(super) corners: usize,
    /// The corners whose normal lies more than 60 degrees off their triangle's.
    pub(super) corners_off: usize,
    /// The corners and those off, by the normal's stored format.
    pub(super) by_format: BTreeMap<String, (usize, usize)>,
}

impl Scene {
    pub(super) fn add(mut self, other: Self) -> Self {
        self.joints += other.joints;
        self.joints_off += other.joints_off;
        merge(&mut self.models_off, other.models_off);
        self.vertices += other.vertices;
        self.outside += other.outside;
        merge(&mut self.models_outside, other.models_outside);
        self.normals += other.normals;
        self.not_unit += other.not_unit;
        self.corners += other.corners;
        self.corners_off += other.corners_off;
        for (format, (corners, off)) in other.by_format {
            let entry = self.by_format.entry(format).or_default();
            entry.0 += corners;
            entry.1 += off;
        }
        self
    }
}

fn merge(into: &mut (usize, Vec<String>), from: (usize, Vec<String>)) {
    into.0 += from.0;
    for shown in from.1 {
        if into.1.len() < 3 {
            into.1.push(shown);
        }
    }
}

type Matrix = [f32; 16];

/// A matrix of four columns as 16 values, column-major.
fn flat(columns: [[f32; 4]; 4]) -> Matrix {
    let mut flat = [0.0; 16];
    for (to, from) in flat.iter_mut().zip(columns.into_iter().flatten()) {
        *to = from;
    }
    flat
}

/// `a · b`, column-major.
fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    let mut product = [0.0; 16];
    for column in 0..4 {
        for row in 0..4 {
            product[column * 4 + row] = (0..4)
                .map(|k| a[k * 4 + row] * b[column * 4 + k])
                .sum();
        }
    }
    product
}

/// `matrix · (point, 1)`.
fn transform(matrix: &Matrix, point: [f32; 3]) -> [f32; 3] {
    let mut out = [0.0; 3];
    for (row, value) in out.iter_mut().enumerate() {
        *value = matrix[12 + row] + (0..3).map(|k| matrix[k * 4 + row] * point[k]).sum::<f32>();
    }
    out
}

/// Each node's matrix in the scene's space.
fn worlds(document: &gltf::Document) -> Vec<Matrix> {
    let nodes: Vec<gltf::Node<'_>> = document.nodes().collect();
    let mut parent = vec![None; nodes.len()];
    for node in &nodes {
        for child in node.children() {
            parent[child.index()] = Some(node.index());
        }
    }
    let local = |index: usize| flat(nodes[index].transform().matrix());
    (0..nodes.len())
        .map(|index| {
            let mut world = local(index);
            let mut at = parent[index];
            while let Some(up) = at {
                world = multiply(&local(up), &world);
                at = parent[up];
            }
            world
        })
        .collect()
}

/// The model's box: its least and greatest corner and the length of its largest side.
fn bounds(model: &Model) -> ([f32; 3], [f32; 3], f32) {
    let [x0, y0, z0, _, x1, y1, z1, _] = model.bounding_box;
    let side = (x1 - x0).max(y1 - y0).max(z1 - z0).max(1.0);
    ([x0, y0, z0], [x1, y1, z1], side)
}

/// What `document` (a `.glb` of `model`) draws, `shown` naming the model.
/// `formats` names each mesh's normal format, by the mesh's index.
pub(super) fn check(
    document: &[u8],
    model: &Model,
    formats: &BTreeMap<usize, String>,
    shown: &str,
) -> Scene {
    let mut scene = Scene::default();
    let Ok(gltf) = gltf::Gltf::from_slice(document) else {
        return scene;
    };
    let blob = gltf.blob.as_deref();
    let data = |buffer: gltf::Buffer<'_>| match buffer.source() {
        gltf::buffer::Source::Bin => blob,
        gltf::buffer::Source::Uri(_) => None,
    };
    let worlds = worlds(&gltf.document);
    let (min, max, side) = bounds(model);
    let mut skins: Vec<Vec<Matrix>> = Vec::new();
    for skin in gltf.document.skins() {
        let inverse: Vec<Matrix> = skin
            .reader(data)
            .read_inverse_bind_matrices()
            .map_or_else(Vec::new, |matrices| matrices.map(flat).collect());
        let mut joints = Vec::new();
        let mut off = 0;
        for (joint, inverse) in skin.joints().zip(&inverse) {
            let product = multiply(&worlds[joint.index()], inverse);
            let far = (0..16).any(|at| {
                let identity = if at % 5 == 0 { 1.0 } else { 0.0 };
                let tolerance = if at >= 12 {
                    IDENTITY_TOLERANCE * side
                } else {
                    IDENTITY_TOLERANCE
                };
                (product[at] - identity).abs() > tolerance
            });
            off += usize::from(far);
            joints.push(product);
        }
        scene.joints += joints.len();
        scene.joints_off += off;
        if off > 0 {
            merge(&mut scene.models_off, (1, vec![shown.to_owned()]));
        }
        skins.push(joints);
    }
    let mut outside = 0;
    for node in gltf.document.nodes() {
        let Some(mesh) = node.mesh() else {
            continue;
        };
        let skin = node.skin().and_then(|skin| skins.get(skin.index()));
        for primitive in mesh.primitives() {
            let reader = primitive.reader(data);
            let Some(positions) = reader.read_positions() else {
                continue;
            };
            let positions: Vec<[f32; 3]> = positions.collect();
            let posed = pose(&reader, &positions, skin);
            scene.vertices += posed.len();
            for point in &posed {
                let inside = (0..3).all(|axis| {
                    point[axis] >= min[axis] - BOX_TOLERANCE * side
                        && point[axis] <= max[axis] + BOX_TOLERANCE * side
                });
                outside += usize::from(!inside);
            }
            if let Some(normals) = reader.read_normals() {
                let normals: Vec<[f32; 3]> = normals.collect();
                let format = formats.get(&mesh.index()).map_or("", String::as_str);
                let (corners, off) = faces(&mut scene, &primitive, &reader, &positions, &normals);
                let entry = scene.by_format.entry(format.to_owned()).or_default();
                entry.0 += corners;
                entry.1 += off;
            }
        }
    }
    scene.outside += outside;
    if outside > 0 {
        merge(&mut scene.models_outside, (1, vec![shown.to_owned()]));
    }
    scene
}

/// The bind pose: each position skinned by its weighted joints' `W · IBM`, or as it is.
fn pose<'a, 's, F>(
    reader: &gltf::mesh::Reader<'a, 's, F>,
    positions: &[[f32; 3]],
    skin: Option<&Vec<Matrix>>,
) -> Vec<[f32; 3]>
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'s [u8]>,
{
    let Some(skin) = skin else {
        return positions.to_vec();
    };
    let mut weighted: Vec<Vec<(usize, f32)>> = vec![Vec::new(); positions.len()];
    for set in 0..2 {
        let (Some(joints), Some(weights)) = (reader.read_joints(set), reader.read_weights(set))
        else {
            continue;
        };
        for ((vertex, joints), weights) in weighted
            .iter_mut()
            .zip(joints.into_u16())
            .zip(weights.into_f32())
        {
            for (joint, weight) in joints.into_iter().zip(weights) {
                if weight != 0.0 {
                    vertex.push((usize::from(joint), weight));
                }
            }
        }
    }
    positions
        .iter()
        .zip(&weighted)
        .map(|(point, weighted)| {
            if weighted.is_empty() {
                return *point;
            }
            let mut sum = [0.0; 3];
            for (joint, weight) in weighted {
                let Some(matrix) = skin.get(*joint) else {
                    continue;
                };
                let moved = transform(matrix, *point);
                for axis in 0..3 {
                    sum[axis] += weight * moved[axis];
                }
            }
            sum
        })
        .collect()
}

/// Each normal's length, and each triangle corner's normal against the triangle's: the
/// primitive's corners and those off.
fn faces<'a, 's, F>(
    scene: &mut Scene,
    primitive: &gltf::Primitive<'_>,
    reader: &gltf::mesh::Reader<'a, 's, F>,
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
) -> (usize, usize)
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'s [u8]>,
{
    let (mut corners, mut off) = (0, 0);
    for normal in normals {
        let length = normal.iter().map(|v| v * v).sum::<f32>().sqrt();
        scene.normals += 1;
        scene.not_unit += usize::from((length - 1.0).abs() > UNIT_TOLERANCE);
    }
    let indices: Vec<usize> = match reader.read_indices() {
        Some(indices) => indices
            .into_u32()
            .filter_map(|index| usize::try_from(index).ok())
            .collect(),
        None => (0..positions.len()).collect(),
    };
    let triangles: Vec<[usize; 3]> = match primitive.mode() {
        Mode::Triangles => indices.as_chunks::<3>().0.to_vec(),
        Mode::TriangleStrip => indices
            .windows(3)
            .map(|window| [window[0], window[1], window[2]])
            .collect(),
        _ => Vec::new(),
    };
    for [a, b, c] in triangles {
        let (Some(pa), Some(pb), Some(pc)) = (positions.get(a), positions.get(b), positions.get(c))
        else {
            continue;
        };
        let u = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
        let v = [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]];
        let face = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let area = face.iter().map(|x| x * x).sum::<f32>().sqrt();
        if area <= f32::EPSILON || a == b || b == c || a == c {
            continue;
        }
        for corner in [a, b, c] {
            let Some(normal) = normals.get(corner) else {
                continue;
            };
            let cosine = (0..3).map(|axis| normal[axis] * face[axis]).sum::<f32>() / area;
            corners += 1;
            off += usize::from(cosine.abs() < OFF_COSINE);
        }
    }
    scene.corners += corners;
    scene.corners_off += off;
    (corners, off)
}

/// A count as a share of a whole, in percent.
pub(super) fn percent(part: usize, whole: usize) -> f64 {
    let ratio = |count: usize| u32::try_from(count).map_or(f64::MAX, f64::from);
    if whole == 0 {
        0.0
    } else {
        100.0 * ratio(part) / ratio(whole)
    }
}

/// The census of what an export decides from the model's data.
#[derive(Default)]
pub(super) struct Census {
    /// Primitives by whether their `draw_mode` has `MODE_DEFAULT`, their `draw_mode` and their
    /// `lod` mask.
    pub(super) not_default: BTreeMap<(u16, u8), usize>,
    pub(super) default_lods: BTreeMap<u8, usize>,
    /// The hidden primitives, by reason.
    pub(super) hidden: BTreeMap<String, usize>,
    pub(super) materials: usize,
    /// Materials with `alphatest` set, by `alphatest_func` and `alphatest_ref`.
    pub(super) alphatest: BTreeMap<(u8, u8), usize>,
    /// Materials whose blend state blends, and whose blend state does not, without alphatest.
    pub(super) blending: usize,
    /// The alpha modes the documents give, by name.
    pub(super) alpha_modes: BTreeMap<String, usize>,
    /// Materials whose alpha test has no glTF alpha mode, by `alphatest_func`.
    pub(super) alpha_warnings: BTreeMap<u8, usize>,
    /// Materials whose `tEmissionMap` names a texture.
    pub(super) emission: usize,
    /// The normal and tangent elements' formats, by semantic.
    pub(super) direction_formats: BTreeMap<(String, String), usize>,
}

impl Census {
    pub(super) fn add(mut self, other: Self) -> Self {
        fn into<K: Ord>(to: &mut BTreeMap<K, usize>, from: BTreeMap<K, usize>) {
            for (key, count) in from {
                *to.entry(key).or_default() += count;
            }
        }
        into(&mut self.not_default, other.not_default);
        into(&mut self.default_lods, other.default_lods);
        into(&mut self.hidden, other.hidden);
        into(&mut self.alphatest, other.alphatest);
        into(&mut self.alpha_modes, other.alpha_modes);
        into(&mut self.alpha_warnings, other.alpha_warnings);
        into(&mut self.direction_formats, other.direction_formats);
        self.materials += other.materials;
        self.blending += other.blending;
        self.emission += other.emission;
        self
    }
}
