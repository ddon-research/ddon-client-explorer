//! How far a model lies from the glTF document it was built from: the model exported again,
//! and each primitive's positions beside the document's, vertex by vertex.
//!
//! An import writes a mesh's vertices in the document's order, so vertex `k` of a primitive of
//! the model is vertex `k` of its mesh in the document. A primitive the import kept as the
//! model stored it has no mesh in the document and is not compared; one it left out is in
//! neither.

use super::import::{absent, buffers, primitive_meshes};
use super::{Container, ImportSource, Sidecar, Source, TextureLookup};
use ddon_client::core::Resource;
use ddon_client::model::ModelFile;
use glam::Vec3;

/// A model beside the document it was built from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Distance {
    /// The primitives the document has a mesh for.
    pub primitives: usize,
    /// Their vertices.
    pub vertices: usize,
    /// The largest distance between a vertex's position in the document and in the model, in
    /// the model's unit, a centimetre.
    pub largest: f32,
}

/// Each sidecar primitive's positions in a document, `None` where it has no mesh of it.
fn positions(
    document: &[u8],
    file: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    sidecar: &Sidecar,
) -> Result<Vec<Option<Vec<[f32; 3]>>>, String> {
    let gltf = crate::gltf_read::from_slice(document)
        .map_err(|error| format!("the glTF document does not read: {error}"))?;
    let buffers = buffers(&gltf, file).map_err(|error| error.0)?;
    let meshes = primitive_meshes(&gltf.document, sidecar).map_err(|error| error.0)?;
    Ok(meshes
        .iter()
        .map(|mesh| {
            let primitive = mesh.as_ref()?.primitives().next()?;
            let reader = primitive.reader(|buffer| buffers.get(buffer.index()).map(Vec::as_slice));
            Some(reader.read_positions()?.collect())
        })
        .collect())
}

/// The model file `built` beside the document of `files`, which it was imported from.
///
/// # Errors
///
/// Why the model or the document does not read, or a primitive is missing from either.
pub fn distance(files: &ImportSource<'_>, built: &[u8]) -> Result<Distance, String> {
    let sidecar = files.sidecar;
    let model = match ModelFile::read(built, sidecar.layout).map_err(|error| error.to_string())? {
        ModelFile::V210(model) => model,
        ModelFile::Unknown { version, .. } => {
            return Err(format!("model version {version} has no layout here"));
        }
    };
    let no_texture = |path: &str| TextureLookup::from(Err(format!("no {path}.tex")));
    let source = Source {
        model: &model,
        layout: sidecar.layout,
        effect: files.effect,
        materials: None,
        texture: &no_texture,
    };
    let exported = super::export(&source, Container::Glb, "built").map_err(|error| error.0)?;
    let edited = positions(files.document, files.buffer, sidecar)?;
    let no_file = |uri: &str| Err(format!("no {uri}"));
    let again = positions(&exported.document, &no_file, &exported.sidecar)?;
    let mut distance = Distance {
        primitives: 0,
        vertices: 0,
        largest: 0.0,
    };
    let mut built_index = 0;
    for (index, (wanted, map)) in edited.iter().zip(&sidecar.primitives).enumerate() {
        let Some(wanted) = wanted else {
            if absent::stays(map) {
                built_index += 1;
            }
            continue;
        };
        let found = again
            .get(built_index)
            .and_then(Option::as_ref)
            .ok_or_else(|| format!("primitive {index} of the document is not in the model"))?;
        built_index += 1;
        if found.len() != wanted.len() {
            return Err(format!(
                "primitive {index} has {} vertices in the document and {} in the model",
                wanted.len(),
                found.len()
            ));
        }
        distance.primitives += 1;
        distance.vertices += wanted.len();
        for (wanted, found) in wanted.iter().zip(found) {
            let apart = Vec3::from(*wanted).distance(Vec3::from(*found));
            distance.largest = distance.largest.max(apart);
        }
    }
    Ok(distance)
}
