//! A model's mesh edited in the scene document itself.
//!
//! `stage import` builds an edited model from the model's own document and buffer, the files
//! its export wrote in the model's folder. An editor that writes the whole scene again, as
//! Blender does, writes every mesh into a buffer of its own and leaves those files as they
//! were, so an edit made to a mesh in the scene would be lost. Each primitive node of a model
//! (`<model>/primitive_<k>`, with an editor's `.NNN` suffix) whose mesh reads from a buffer
//! that is not one of the models' own is set beside primitive `k` of the model's own document:
//! a position found in one and not the other is an edit the import does not carry, and is
//! refused by name with the route that carries it.
//!
//! A skinned primitive is compared in its model's space after applying its skin's bind pose
//! (`G_instance^-1 * sum(w_i * G_joint_i * IBM_i) * p`), so rewriting vertices in armature
//! space or moving the instance node does not trigger a false positive while any real mesh
//! edit is detected cleanly.

use super::sidecar::DrawnFile;
use crate::model::buffers;
use glam::{Mat4, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// A position's three `f32` bits, `-0.0` taken as `0.0`.
type Bits = [u32; 3];

/// The layers whose models an edit may change.
const MODEL_LAYERS: [&str; 2] = ["scenery", "objects"];

/// A model the scene draws: its folder under the export and its name.
struct Model<'a> {
    folder: &'a str,
    name: &'a str,
}

/// A foreign primitive occurrence in the scene document: its mesh index and its node index
/// (with `skinned` recording whether the node carries a skin).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct ForeignMesh {
    mesh: usize,
    node: usize,
    skinned: bool,
}

/// A model primitive's reference positions from its own document.
struct OwnPrimitive {
    exact: BTreeSet<Bits>,
    skinned: Vec<[f32; 3]>,
}

/// Each node's parent index and world transform matrix in a glTF document.
struct Hierarchy {
    parents: Vec<Option<usize>>,
    world: Vec<Mat4>,
}

impl Hierarchy {
    fn of(document: &gltf::Document) -> Self {
        let locals: Vec<Mat4> = document
            .nodes()
            .map(|node| Mat4::from_cols_array_2d(&node.transform().matrix()))
            .collect();
        let count = locals.len();
        let mut parents = vec![None; count];
        for node in document.nodes() {
            for child in node.children() {
                if let Some(slot) = parents.get_mut(child.index()) {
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
                    break;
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
        Self { parents, world }
    }
}

/// Each model of `drawn` whose mesh the scene document `scene` (in `folder`) changes, refused
/// by name; or why the scene's meshes do not read.
pub(super) fn edited_in_scene(scene: &[u8], folder: &Path, drawn: &[DrawnFile]) -> Vec<String> {
    let models: BTreeMap<&str, Model<'_>> = drawn
        .iter()
        .filter(|file| MODEL_LAYERS.contains(&file.layer.as_str()))
        .map(|file| {
            let model = Model {
                folder: &file.folder,
                name: &file.name,
            };
            (file.name.as_str(), model)
        })
        .collect();
    let gltf = match crate::gltf_read::from_slice(scene) {
        Ok(gltf) => gltf,
        Err(error) => return vec![format!("the scene does not read: {error}")],
    };
    let wanted = foreign_meshes(&gltf.document, drawn, &models);
    if wanted.is_empty() {
        return Vec::new();
    }
    let read = |uri: &str| {
        std::fs::read(folder.join(uri)).map_err(|error| {
            ddon_export::gltf_builder::BufferError::Missing(format!("{uri}: {error}"))
        })
    };
    let scene_buffers = match buffers(&gltf, &read) {
        Ok(buffers) => buffers,
        Err(error) => return vec![format!("the scene's buffers do not read: {error}")],
    };
    let has_skinned = wanted
        .values()
        .flat_map(BTreeMap::values)
        .flatten()
        .any(|entry| entry.skinned);
    let scene_hierarchy = has_skinned.then(|| Hierarchy::of(&gltf.document));
    let mut refused = Vec::new();
    for (name, primitives) in wanted {
        let Some(model) = models.get(name) else {
            continue;
        };
        let own = match own_positions(folder, model, primitives.keys().copied()) {
            Ok(own) => own,
            Err(why) => {
                refused.push(format!("{}/{}: {why}", model.folder, model.name));
                continue;
            }
        };
        for (primitive, entries) in primitives {
            let edited = entries.into_iter().any(|entry| {
                own.get(&primitive).is_none_or(|reference| {
                    entry_differs(
                        &gltf.document,
                        &scene_buffers,
                        scene_hierarchy.as_ref(),
                        entry,
                        reference,
                    )
                })
            });
            if !edited {
                continue;
            }
            refused.push(format!(
                "{}/{}: primitive {primitive}'s mesh is edited in the scene document, which the \
                 import reads no mesh from: export the model's objects alone over its own \
                 document, {}/{}.gltf (in Blender: Selected Objects, with Attributes, Tangents \
                 and Include All Bone Influences)",
                model.folder, model.name, model.folder, model.name
            ));
        }
    }
    refused
}

/// Whether `entry` in `document` differs from its model's own `reference` positions.
fn entry_differs(
    document: &gltf::Document,
    scene_buffers: &[Vec<u8>],
    scene_hierarchy: Option<&Hierarchy>,
    entry: ForeignMesh,
    reference: &OwnPrimitive,
) -> bool {
    if !entry.skinned {
        return document
            .meshes()
            .nth(entry.mesh)
            .is_some_and(|mesh| positions(&mesh, scene_buffers) != reference.exact);
    }
    let (Some(hierarchy), Some(node)) = (scene_hierarchy, document.nodes().nth(entry.node)) else {
        return true;
    };
    let Some(mesh) = node.mesh() else {
        return true;
    };
    let frame = node
        .skin()
        .and_then(|skin| skin.joints().next())
        .map_or(node.index(), |joint| joint.index());
    let instance = instance_matrix(document, hierarchy, frame);
    let pts = skinned_positions(
        &mesh,
        node.skin().as_ref(),
        scene_buffers,
        hierarchy,
        instance,
    );
    !same_skinned_positions(&pts, &reference.skinned)
}

/// The meshes in `document` of each model primitive whose positions read from a buffer that is
/// not one of the files the export wrote for `drawn`, by the model's name and the primitive.
fn foreign_meshes<'m>(
    document: &gltf::Document,
    drawn: &[DrawnFile],
    models: &'m BTreeMap<&str, Model<'_>>,
) -> BTreeMap<&'m str, BTreeMap<usize, BTreeSet<ForeignMesh>>> {
    let owned: BTreeSet<String> = drawn
        .iter()
        .flat_map(|file| {
            file.written
                .keys()
                .map(move |name| format!("{}/{name}", file.folder))
        })
        .collect();
    let foreign: BTreeSet<usize> = document
        .buffers()
        .filter(|buffer| match buffer.source() {
            gltf::buffer::Source::Uri(uri) => !owned.contains(uri),
            gltf::buffer::Source::Bin => true,
        })
        .map(|buffer| buffer.index())
        .collect();
    let mut wanted: BTreeMap<&str, BTreeMap<usize, BTreeSet<ForeignMesh>>> = BTreeMap::new();
    for node in document.nodes() {
        let (Some(mesh), Some((model, primitive))) = (node.mesh(), node.name().and_then(named))
        else {
            continue;
        };
        let reads_foreign = mesh.primitives().any(|part| {
            part.get(&gltf::Semantic::Positions)
                .and_then(|accessor| accessor.view())
                .is_some_and(|view| foreign.contains(&view.buffer().index()))
        });
        if let Some((name, _)) = models.get_key_value(model)
            && reads_foreign
        {
            wanted
                .entry(name)
                .or_default()
                .entry(primitive)
                .or_default()
                .insert(ForeignMesh {
                    mesh: mesh.index(),
                    node: node.index(),
                    skinned: node.skin().is_some(),
                });
        }
    }
    wanted
}

/// Whether `name` is a model layer's root node (`<stage> scenery` or `<stage> objects`).
fn is_model_layer_root(name: &str) -> bool {
    MODEL_LAYERS.iter().any(|layer| {
        name == *layer
            || name
                .strip_suffix(layer)
                .is_some_and(|prefix| prefix.ends_with(' '))
    })
}

/// The world transform of the instance node owning `start` (the direct child of a model layer
/// root node), or identity when none is an ancestor.
fn instance_matrix(document: &gltf::Document, hierarchy: &Hierarchy, start: usize) -> Mat4 {
    let mut current = start;
    for _ in 0..hierarchy.parents.len() {
        let Some(parent) = hierarchy.parents.get(current).copied().flatten() else {
            break;
        };
        if document
            .nodes()
            .nth(parent)
            .and_then(|node| node.name())
            .is_some_and(is_model_layer_root)
        {
            return hierarchy
                .world
                .get(current)
                .copied()
                .unwrap_or(Mat4::IDENTITY);
        }
        current = parent;
    }
    Mat4::IDENTITY
}

/// A primitive node's model and primitive: `<model>/primitive_<k>`, with an editor's `.NNN`
/// suffix.
fn named(name: &str) -> Option<(&str, usize)> {
    let (model, primitive) = name.rsplit_once("/primitive_")?;
    let number = primitive
        .split_once('.')
        .map_or(primitive, |(number, _)| number);
    Some((model, number.parse().ok()?))
}

/// Each position of `mesh`'s primitives.
fn positions(mesh: &gltf::Mesh<'_>, buffers: &[Vec<u8>]) -> BTreeSet<Bits> {
    mesh.primitives()
        .flat_map(|part| {
            part.reader(|buffer| buffers.get(buffer.index()).map(Vec::as_slice))
                .read_positions()
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
        })
        .map(|position| position.map(|value| (value + 0.0).to_bits()))
        .collect()
}

/// Each vertex position of `mesh` evaluated in model space through `skin` (relative to
/// `instance`), or raw vertex positions when `skin` is absent.
fn skinned_positions(
    mesh: &gltf::Mesh<'_>,
    skin: Option<&gltf::Skin<'_>>,
    buffers: &[Vec<u8>],
    hierarchy: &Hierarchy,
    instance: Mat4,
) -> Vec<[f32; 3]> {
    let inv_instance = if instance.determinant().abs() > 1e-12 {
        instance.inverse()
    } else {
        Mat4::IDENTITY
    };
    let skin_matrices: Vec<Mat4> = skin.map_or_default(|skin| {
        let joints: Vec<Mat4> = skin
            .joints()
            .map(|joint| {
                hierarchy
                    .world
                    .get(joint.index())
                    .copied()
                    .unwrap_or(Mat4::IDENTITY)
            })
            .collect();
        let ibms: Vec<Mat4> = skin
            .reader(|buffer| buffers.get(buffer.index()).map(Vec::as_slice))
            .read_inverse_bind_matrices()
            .map_or_default(|iter| {
                iter.map(|matrix| Mat4::from_cols_array_2d(&matrix))
                    .collect()
            });
        joints
            .into_iter()
            .enumerate()
            .map(|(at, world)| {
                let ibm = ibms.get(at).copied().unwrap_or(Mat4::IDENTITY);
                inv_instance * world * ibm
            })
            .collect()
    });
    let mut out = Vec::new();
    for part in mesh.primitives() {
        let reader = part.reader(|buffer| buffers.get(buffer.index()).map(Vec::as_slice));
        let Some(raw_positions) = reader.read_positions() else {
            continue;
        };
        let raw_positions: Vec<[f32; 3]> = raw_positions.collect();
        if skin_matrices.is_empty() {
            out.extend(raw_positions);
            continue;
        }
        let mut joint_sets: Vec<Vec<[u16; 4]>> = Vec::new();
        let mut weight_sets: Vec<Vec<[f32; 4]>> = Vec::new();
        let mut set = 0u32;
        while let (Some(joints), Some(weights)) =
            (reader.read_joints(set), reader.read_weights(set))
        {
            joint_sets.push(joints.into_u16().collect());
            weight_sets.push(weights.into_f32().collect());
            set += 1;
        }
        for (vertex, pos) in raw_positions.into_iter().enumerate() {
            let p = Vec3::from_array(pos);
            let mut blended = Vec3::ZERO;
            let mut weight_sum = 0.0_f32;
            for (joints, weights) in joint_sets.iter().zip(&weight_sets) {
                let (Some(j), Some(w)) = (joints.get(vertex), weights.get(vertex)) else {
                    continue;
                };
                for (&joint, &weight) in j.iter().zip(w.iter()) {
                    if weight == 0.0 {
                        continue;
                    }
                    if let Some(matrix) = skin_matrices.get(usize::from(joint)) {
                        blended += matrix.transform_point3(p) * weight;
                        weight_sum += weight;
                    }
                }
            }
            let evaluated = if weight_sum > 1e-6 {
                (blended / weight_sum).to_array()
            } else {
                pos
            };
            out.push(evaluated);
        }
    }
    out
}

/// Tolerance for comparing a skinned vertex position after armature-space matrix round-trip.
fn skin_tolerance(point: [f32; 3]) -> f32 {
    let scale = point[0].abs().max(point[1].abs()).max(point[2].abs());
    (1e-3_f32).max(1e-4 * scale)
}

/// Whether `a` and `b` hold the same positions within [`skin_tolerance`] (independent of
/// vertex ordering or seam duplication).
fn same_skinned_positions(a: &[[f32; 3]], b: &[[f32; 3]]) -> bool {
    if a.is_empty() && b.is_empty() {
        return true;
    }
    if a.is_empty() || b.is_empty() {
        return false;
    }
    covered(a, b) && covered(b, a)
}

/// Whether every point of `query` lies within [`skin_tolerance`] of some point of `target`.
fn covered(query: &[[f32; 3]], target: &[[f32; 3]]) -> bool {
    let mut sorted = target.to_vec();
    sorted.sort_by(|a, b| a[0].total_cmp(&b[0]));
    query.iter().all(|&point| {
        let tol = skin_tolerance(point);
        let lo = sorted.partition_point(|other| other[0] < point[0] - tol);
        sorted[lo..]
            .iter()
            .take_while(|other| other[0] <= point[0] + tol)
            .any(|other| {
                (other[0] - point[0]).abs() <= tol
                    && (other[1] - point[1]).abs() <= tol
                    && (other[2] - point[2]).abs() <= tol
            })
    })
}

/// The positions of each primitive of `primitives` in the model's own document, by the
/// primitive: its node `primitive_<k>`, as the export names it, or `<model>/primitive_<k>`, as
/// an editor that exported the model's objects from the scene names it.
fn own_positions(
    folder: &Path,
    model: &Model<'_>,
    primitives: impl Iterator<Item = usize>,
) -> Result<BTreeMap<usize, OwnPrimitive>, String> {
    let at = folder.join(model.folder);
    let document = format!("{}.gltf", model.name);
    let bytes =
        std::fs::read(at.join(&document)).map_err(|error| format!("{document}: {error}"))?;
    let gltf =
        crate::gltf_read::from_slice(&bytes).map_err(|error| format!("{document}: {error}"))?;
    let read = |uri: &str| {
        std::fs::read(at.join(uri)).map_err(|error| {
            ddon_export::gltf_builder::BufferError::Missing(format!("{uri}: {error}"))
        })
    };
    let own_buffers = buffers(&gltf, &read).map_err(|error| error.to_string())?;
    let hierarchy = Hierarchy::of(&gltf.document);
    primitives
        .map(|primitive| {
            let node_name = format!("primitive_{primitive}");
            let node = gltf
                .document
                .nodes()
                .find(|node| {
                    node.name().is_some_and(|name| {
                        name == node_name || named(name) == Some((model.name, primitive))
                    })
                })
                .ok_or_else(|| format!("{document} has no node {node_name}"))?;
            let mesh = node
                .mesh()
                .ok_or_else(|| format!("{document} node {node_name} has no mesh"))?;
            let exact = positions(&mesh, &own_buffers);
            let skinned = skinned_positions(
                &mesh,
                node.skin().as_ref(),
                &own_buffers,
                &hierarchy,
                Mat4::IDENTITY,
            );
            Ok((primitive, OwnPrimitive { exact, skinned }))
        })
        .collect()
}
