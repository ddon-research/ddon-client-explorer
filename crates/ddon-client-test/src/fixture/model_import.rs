//! The import tests' shared steps: a model exported to glTF and imported back, a
//! document edited in its JSON and binary chunk, and the written model read back.

use crate::fixture::model::{Extra, element, extra};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::model::vertex::Format;
use ddon_client::model::{Model, ModelFile};
use ddon_client::resolve::LookupError;
use ddon_client::shader::Effect;
use ddon_export::gltf_builder::BufferError;
use ddon_export::model::{
    Container, ImportError, ImportSource, Imported, Sidecar, Source, export, import,
};
use gltf::json::accessor::{ComponentType, GenericComponentType, Type};
use gltf::json::mesh::Semantic;
use gltf::json::validation::{Checked, USize64};

/// A model's glTF document (a `.glb`) and its sidecar, through the sidecar's JSON.
pub fn exported(model: &Model, effect: &Effect) -> (Vec<u8>, Sidecar) {
    let no_texture = |path: &str| {
        ddon_export::model::TextureLookup::from(Err(LookupError::Missing(format!("no {path}.tex"))))
    };
    let source = Source {
        model,
        layout: Layout::Pc,
        effect,
        materials: None,
        texture: &no_texture,
    };
    let exported = export(&source, Container::Glb, "test").expect("the model exports");
    let json = serde_json::to_vec(&exported.sidecar).expect("the sidecar writes");
    let sidecar = serde_json::from_slice(&json).expect("the sidecar reads");
    (exported.document, sidecar)
}

/// The model imported from a glTF `document` and its `sidecar`, over `effect`'s layouts.
pub fn imported(
    document: &[u8],
    sidecar: &Sidecar,
    effect: &Effect,
) -> Result<Imported, ImportError> {
    let no_buffer = |uri: &str| Err(BufferError::Missing(format!("no {uri}")));
    import(&ImportSource {
        document,
        sidecar,
        effect,
        buffer: &no_buffer,
    })
}

/// The model written in the PC layout.
pub fn written(model: Model) -> Vec<u8> {
    ModelFile::V210(model)
        .write(Layout::Pc)
        .expect("the model writes")
}

/// A skinned vertex: four joints (U8) and four weights (U8N).
pub fn skinned() -> Extra {
    extra(
        vec![
            element("Joint", 0, Format::U8, 4, 12),
            element("Weight", 0, Format::U8N, 4, 16),
        ],
        &[0, 1, 0, 0, 128, 127, 0, 0],
    )
}

/// The glTF document with `edit` applied to its JSON and binary chunk.
pub fn rewritten(
    document: &[u8],
    edit: impl FnOnce(&mut gltf::json::Root, &mut Vec<u8>),
) -> Vec<u8> {
    let gltf = gltf::Gltf::from_slice(document).expect("the document reads");
    let mut blob = gltf.blob.clone().expect("a binary chunk");
    let mut root = gltf.document.into_json();
    edit(&mut root, &mut blob);
    root.buffers[0].byte_length = USize64::from(blob.len());
    let mut json = root.to_vec().expect("the document writes");
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let glb = gltf::binary::Glb {
        header: gltf::binary::Header {
            magic: *b"glTF",
            version: 2,
            length: u32::try_from(12 + 8 + json.len() + 8 + blob.len()).expect("a length"),
        },
        json: json.into(),
        bin: Some(blob.into()),
    };
    glb.to_vec().expect("the glb writes")
}

/// Accessor `accessor`'s bytes.
fn accessor_bytes(root: &gltf::json::Root, blob: &[u8], accessor: usize) -> Vec<u8> {
    let accessor = &root.accessors[accessor];
    let view = &root.buffer_views[accessor.buffer_view.expect("a view").value()];
    let start = usize::try_from(view.byte_offset.map_or(0, |offset| offset.0)).expect("an offset");
    let length = usize::try_from(view.byte_length.0).expect("a length");
    blob[start..start + length].to_vec()
}

/// Accessor `accessor` over `bytes`, `count` values, appended to the binary chunk.
fn replace_accessor(
    root: &mut gltf::json::Root,
    blob: &mut Vec<u8>,
    accessor: usize,
    bytes: &[u8],
    count: usize,
) {
    while !blob.len().is_multiple_of(4) {
        blob.push(0);
    }
    let mut view = root.buffer_views[root.accessors[accessor]
        .buffer_view
        .expect("a view")
        .value()]
    .clone();
    view.byte_offset = Some(USize64::from(blob.len()));
    view.byte_length = USize64::from(bytes.len());
    blob.extend_from_slice(bytes);
    let view = root.push(view);
    let accessor = &mut root.accessors[accessor];
    accessor.buffer_view = Some(view);
    accessor.count = USize64::from(count);
}

/// Vertex 0 moved to `moved` and `added` copies of vertex 2 after the three, the last of them
/// at `last`; the indices the triangle and one more, of vertices 2, 1 and the last.
pub fn edited(document: &[u8], moved: [f32; 3], added: usize, last: [f32; 3]) -> Vec<u8> {
    rewritten(document, |root, blob| {
        let attributes: Vec<(Semantic, usize)> = root.meshes[0].primitives[0]
            .attributes
            .iter()
            .filter_map(|(semantic, accessor)| match semantic {
                Checked::Valid(semantic) => Some((semantic.clone(), accessor.value())),
                Checked::Invalid => None,
            })
            .collect();
        for (semantic, accessor) in attributes {
            let mut bytes = accessor_bytes(root, blob, accessor);
            let size = bytes.len() / 3;
            let copy = bytes[2 * size..3 * size].to_vec();
            for _ in 0..added {
                bytes.extend_from_slice(&copy);
            }
            if semantic == Semantic::Positions {
                let floats = |position: [f32; 3]| {
                    position
                        .into_iter()
                        .flat_map(f32::to_le_bytes)
                        .collect::<Vec<u8>>()
                };
                bytes[..12].copy_from_slice(&floats(moved));
                let end = bytes.len();
                bytes[end - 12..].copy_from_slice(&floats(last));
                root.accessors[accessor].min = None;
                root.accessors[accessor].max = None;
                let values: Vec<f32> = bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|chunk| f32::from_le_bytes(*chunk))
                    .collect();
                let bound = |pick: fn(f32, f32) -> f32| {
                    (0..3)
                        .map(|axis| {
                            values
                                .iter()
                                .skip(axis)
                                .step_by(3)
                                .copied()
                                .reduce(pick)
                                .expect("a value")
                        })
                        .collect::<Vec<f32>>()
                };
                root.accessors[accessor].min = serde_json::to_value(bound(f32::min)).ok();
                root.accessors[accessor].max = serde_json::to_value(bound(f32::max)).ok();
            }
            replace_accessor(root, blob, accessor, &bytes, 3 + added);
        }
        let indices = root.meshes[0].primitives[0]
            .indices
            .expect("indices")
            .value();
        let last = u16::try_from(2 + added).expect("a u16 index");
        let values: Vec<u8> = [0u16, 1, 2, 2, 1, last]
            .iter()
            .flat_map(|i| i.to_le_bytes())
            .collect();
        root.accessors[indices].component_type =
            Checked::Valid(GenericComponentType(ComponentType::U16));
        root.accessors[indices].type_ = Checked::Valid(Type::Scalar);
        replace_accessor(root, blob, indices, &values, 6);
    })
}

/// The model `bytes` read back.
pub fn read_back(bytes: &[u8]) -> Model {
    match ModelFile::read(bytes, Layout::Pc) {
        Ok(ModelFile::V210(model)) => Some(model),
        _ => None,
    }
    .expect("the imported model reads back")
}
