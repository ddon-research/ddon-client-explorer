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
//! A skinned primitive is not compared: Blender writes its vertices again in its armature's
//! space, so its positions differ from the model's own where nothing was edited.

use super::sidecar::DrawnFile;
use crate::model::buffers;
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
    let read =
        |uri: &str| std::fs::read(folder.join(uri)).map_err(|error| format!("{uri}: {error}"));
    let scene_buffers = match buffers(&gltf, &read) {
        Ok(buffers) => buffers,
        Err(error) => return vec![format!("the scene's buffers do not read: {error}")],
    };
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
        for (primitive, meshes) in primitives {
            let edited = meshes.into_iter().any(|index| {
                gltf.document.meshes().nth(index).is_some_and(|mesh| {
                    Some(&positions(&mesh, &scene_buffers)) != own.get(&primitive)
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

/// The meshes in `document` of each model primitive not skinned whose positions read from a
/// buffer that is not one of the files the export wrote for `drawn`, by the model's name and
/// the primitive.
fn foreign_meshes<'m>(
    document: &gltf::Document,
    drawn: &[DrawnFile],
    models: &'m BTreeMap<&str, Model<'_>>,
) -> BTreeMap<&'m str, BTreeMap<usize, BTreeSet<usize>>> {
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
    let mut wanted: BTreeMap<&str, BTreeMap<usize, BTreeSet<usize>>> = BTreeMap::new();
    for node in document.nodes() {
        let (Some(mesh), Some((model, primitive)), None) =
            (node.mesh(), node.name().and_then(named), node.skin())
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
                .insert(mesh.index());
        }
    }
    wanted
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

/// The positions of each primitive of `primitives` in the model's own document, by the
/// primitive: its node `primitive_<k>`, as the export names it, or `<model>/primitive_<k>`, as
/// an editor that exported the model's objects from the scene names it.
fn own_positions(
    folder: &Path,
    model: &Model<'_>,
    primitives: impl Iterator<Item = usize>,
) -> Result<BTreeMap<usize, BTreeSet<Bits>>, String> {
    let at = folder.join(model.folder);
    let document = format!("{}.gltf", model.name);
    let bytes =
        std::fs::read(at.join(&document)).map_err(|error| format!("{document}: {error}"))?;
    let gltf =
        crate::gltf_read::from_slice(&bytes).map_err(|error| format!("{document}: {error}"))?;
    let read = |uri: &str| std::fs::read(at.join(uri)).map_err(|error| format!("{uri}: {error}"));
    let own_buffers = buffers(&gltf, &read).map_err(|error| error.to_string())?;
    primitives
        .map(|primitive| {
            let node_name = format!("primitive_{primitive}");
            let mesh = gltf
                .document
                .nodes()
                .find(|node| {
                    node.name().is_some_and(|name| {
                        name == node_name || named(name) == Some((model.name, primitive))
                    })
                })
                .and_then(|node| node.mesh())
                .ok_or_else(|| format!("{document} has no node {node_name}"))?;
            Ok((primitive, positions(&mesh, &own_buffers)))
        })
        .collect()
}
