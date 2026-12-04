//! `model import` through its public API: synthetic models exported to glTF and imported back,
//! byte for byte unedited, through the reader's invariants edited, and refused by name.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod model_fixture;
mod model_two_primitives;

use ddon_cli::model::{
    Container, ImportError, ImportSource, Imported, Sidecar, Source, export, import,
};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::model::vertex::Format;
use ddon_client::model::{Boundary, Model, ModelFile, Part, Rcn};
use ddon_client::shader::Effect;
use gltf::json::accessor::{ComponentType, GenericComponentType, Type};
use gltf::json::mesh::Semantic;
use gltf::json::validation::{Checked, USize64};
use model_fixture::{Extra, effect, element, extra, model};
use model_two_primitives::two_primitives;
use rstest::rstest;

/// A model's glTF document (a `.glb`) and its sidecar, through the sidecar's JSON.
fn exported(model: &Model, effect: &Effect) -> (Vec<u8>, Sidecar) {
    let no_texture =
        |path: &str| ddon_cli::model::TextureLookup::from(Err(format!("no {path}.tex")));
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

fn imported(document: &[u8], sidecar: &Sidecar, effect: &Effect) -> Result<Imported, ImportError> {
    let no_buffer = |uri: &str| Err(format!("no {uri}"));
    import(&ImportSource {
        document,
        sidecar,
        effect,
        buffer: &no_buffer,
    })
}

fn written(model: Model) -> Vec<u8> {
    ModelFile::V210(model)
        .write(Layout::Pc)
        .expect("the model writes")
}

/// A skinned vertex: four joints (U8) and four weights (U8N).
fn skinned() -> Extra {
    extra(
        vec![
            element("Joint", 0, Format::U8, 4, 12),
            element("Weight", 0, Format::U8N, 4, 16),
        ],
        &[0, 1, 0, 0, 128, 127, 0, 0],
    )
}

/// A vertex weighted to four joints.
fn four_joints() -> Extra {
    extra(
        vec![
            element("Joint", 0, Format::U8, 4, 12),
            element("Weight", 0, Format::U8N, 4, 16),
        ],
        &[0, 1, 2, 3, 64, 64, 64, 63],
    )
}

#[rstest]
#[case::position_only(extra(vec![], &[]), 0)]
#[case::normal_packed(extra(vec![element("Normal", 0, Format::Scmp3N, 1, 12)], &[0xff, 0xfd, 0xf7, 0xff]), 0)]
#[case::normal_shorter_than_unit(extra(vec![element("Normal", 0, Format::S8N, 3, 12)], &[127, 187, 227, 0]), 0)]
#[case::normal_of_no_length(extra(vec![element("Normal", 0, Format::S8N, 3, 12)], &[127, 127, 127, 0]), 0)]
#[case::tangent_and_sign(extra(vec![element("Tangent", 0, Format::S8N, 4, 12)], &[254, 127, 127, 0]), 0)]
#[case::tangent_fourth_zero(extra(vec![element("Tangent", 0, Format::S8N, 4, 12)], &[127, 254, 254, 127]), 0)]
#[case::texcoord_f16(extra(vec![element("TexCoord", 0, Format::F16, 2, 12)], &[0, 0x38, 0, 0x3c]), 0)]
#[case::texcoord_and_alias(
    extra(
        vec![element("TexCoord", 0, Format::F16, 2, 12), element("UV_Primary", 0, Format::F16, 2, 12)],
        &[0, 0x38, 0, 0x3c],
    ),
    0
)]
#[case::colour_u8nl_and_alpha(
    extra(
        vec![element("VertexColor", 0, Format::U8NL, 3, 12), element("VertexAlpha", 0, Format::U8N, 1, 15)],
        &[10, 20, 30, 255],
    ),
    0
)]
#[case::colour_color4n(extra(vec![element("VertexColor", 0, Format::Color4N, 1, 12)], &[1, 2, 3, 4]), 0)]
#[case::colour_f32(extra(vec![element("Color", 0, Format::F32, 1, 12)], &[0, 0, 0x80, 0x3f]), 0)]
#[case::occlusion_u8n(extra(vec![element("Occlusion", 0, Format::U8N, 1, 12)], &[128, 0, 0, 0]), 0)]
#[case::skinned(skinned(), 2)]
#[case::four_joints(four_joints(), 4)]
fn an_unedited_model_imports_byte_for_byte(#[case] extra: Extra, #[case] joints: u8) {
    let original = model(&extra, joints);
    let effect = effect(&extra);
    let (document, sidecar) = exported(&original, &effect);
    let imported = imported(&document, &sidecar, &effect).expect("the model imports");
    assert_eq!(imported.notes, Vec::<String>::new());
    assert_eq!(written(imported.model), written(original));
}

/// The glTF document with `edit` applied to its JSON and binary chunk.
fn rewritten(document: &[u8], edit: impl FnOnce(&mut gltf::json::Root, &mut Vec<u8>)) -> Vec<u8> {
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
fn edited(document: &[u8], moved: [f32; 3], added: usize, last: [f32; 3]) -> Vec<u8> {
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

#[test]
fn a_moved_vertex_and_an_added_triangle_import_through_the_readers_invariants() {
    let extra = skinned();
    let original = model(&extra, 2);
    let effect = effect(&extra);
    let (document, sidecar) = exported(&original, &effect);
    let document = edited(&document, [-3.0, 4.0, 0.5], 1, [2.5, 2.0, -0.5]);
    let imported = imported(&document, &sidecar, &effect).expect("the edited model imports");
    assert_eq!(
        imported.notes,
        [
            "the bounding box is computed again from the positions",
            "the bounding sphere's radius is computed again from the positions",
            "joint radii grow to cover the moved positions: joint 0 from 1 to 2.795085, \
             joint 1 from 1 to 2.795085",
            "the buffers are laid out again",
        ]
    );
    let bytes = written(imported.model);
    let read = match ModelFile::read(&bytes, Layout::Pc) {
        Ok(ModelFile::V210(model)) => Some(model),
        _ => None,
    }
    .expect("the imported model reads back");
    assert_eq!((read.vertex_num, read.polygon_num), (Some(4), Some(2)));
    let primitive = &read.primitives[0];
    assert_eq!((primitive.vertex_num, primitive.index_num), (4, 6));
    let vertices = read
        .vertices(0, &effect, Layout::Pc)
        .expect("the vertices decode");
    let [min_x, min_y, min_z, _, max_x, max_y, max_z, _] = read.bounding_box;
    let [x, y, z, radius] = read.bounding_sphere;
    for vertex in 0..vertices.count {
        let position = vertices
            .semantic("Position", 0, vertex)
            .expect("a position");
        assert!(
            (min_x..=max_x).contains(&position[0]),
            "{position:?} in the box"
        );
        assert!(
            (min_y..=max_y).contains(&position[1]),
            "{position:?} in the box"
        );
        assert!(
            (min_z..=max_z).contains(&position[2]),
            "{position:?} in the box"
        );
        let distance =
            ((position[0] - x).powi(2) + (position[1] - y).powi(2) + (position[2] - z).powi(2))
                .sqrt();
        assert!(distance <= radius, "{position:?} in the sphere");
    }
    assert_eq!(
        vertices.semantic("Position", 0, 0),
        Some(vec![-3.0, 4.0, 0.5])
    );
    let indices: Vec<u16> = read
        .indices
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    assert!(
        indices.iter().all(|index| *index < primitive.vertex_num),
        "{indices:?}"
    );
    assert_eq!((primitive.min_index, primitive.max_index), (0, 3));
}

/// The fixture's positions' box, `[min, max]`: (0, 1, 0.5), (1, 0, 0.5) and (2, -1, 0.5).
const FIXTURE_BOX: [f32; 8] = [0.0, -1.0, 0.5, 0.0, 2.0, 1.0, 0.5, 0.0];

/// An oriented box no rule computes, so that a kept one shows.
const ROTATED: [f32; 20] = [
    0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.5, 1.0, 1.0, 1.0, 0.0,
    0.0,
];

/// The fixture with a boundary of `joint` and a part, both holding its positions.
fn bounded(extra: &Extra, joints: u8, joint: u32) -> Model {
    let mut model = model(extra, joints);
    let sphere = [1.0, 0.0, 0.5, 2.0_f32.sqrt()];
    model.primitives[0].boundaries = vec![Boundary {
        joint,
        reserved: [0; 3],
        sphere,
        aabb: FIXTURE_BOX,
        obb: ROTATED,
    }];
    model.parts = vec![Part {
        no: 0,
        reserved: [0; 3],
        boundary: [1.0, 0.0, 0.5, 1.5],
    }];
    model.bounding_box = [-1.0, -2.0, 0.0, 0.0, 3.0, 2.0, 1.0, 0.0];
    model.bounding_sphere = [1.0, 0.0, 0.5, 3.0];
    model
}

/// Whether `position` lies in the box `[min, max]`.
fn inside(bounds: &[f32; 8], position: &[f32]) -> bool {
    (0..3).all(|axis| (bounds[axis]..=bounds[axis + 4]).contains(&position[axis]))
}

/// Whether `position` lies in the sphere `[centre, radius]`.
fn within(sphere: &[f32; 4], position: &[f32]) -> bool {
    let distance = (0..3)
        .map(|axis| (position[axis] - sphere[axis]).powi(2))
        .sum::<f32>()
        .sqrt();
    distance <= sphere[3]
}

#[rstest]
#[case::moved_inside_the_bounds(extra(vec![], &[]), 0, 255, [0.5, 0.5, 0.5], false)]
#[case::moved_past_the_bounds(extra(vec![], &[]), 0, 255, [-3.0, 4.0, 0.5], true)]
#[case::skinned_moved_inside_a_joints_boundary(skinned(), 2, 1, [0.5, 0.5, 0.5], false)]
fn a_moved_vertex_computes_again_the_bounds_it_passes(
    #[case] extra: Extra,
    #[case] joints: u8,
    #[case] joint: u32,
    #[case] moved: [f32; 3],
    #[case] boundary_again: bool,
) {
    let original = bounded(&extra, joints, joint);
    let effect = effect(&extra);
    let (document, sidecar) = exported(&original, &effect);
    let document = edited(&document, moved, 0, [2.0, -1.0, 0.5]);
    let imported = imported(&document, &sidecar, &effect).expect("the edited model imports");
    let read = read_back(&written(imported.model));
    let vertices = read
        .vertices(0, &effect, Layout::Pc)
        .expect("the vertices decode");
    let positions: Vec<Vec<f32>> = (0..vertices.count)
        .map(|vertex| {
            vertices
                .semantic("Position", 0, vertex)
                .expect("a position")
        })
        .collect();
    let boundary = read.primitives[0].boundaries[0];
    let passed = !inside(&FIXTURE_BOX, &moved);
    for position in &positions {
        assert!(
            inside(&read.bounding_box, position),
            "{position:?} in the box"
        );
        assert!(
            within(&read.bounding_sphere, position),
            "{position:?} in the sphere"
        );
        if passed {
            assert!(
                within(&read.parts[0].boundary, position),
                "{position:?} in the part"
            );
        }
        if boundary_again {
            assert!(
                inside(&boundary.aabb, position),
                "{position:?} in the boundary"
            );
            assert!(
                within(&boundary.sphere, position),
                "{position:?} in its sphere"
            );
        }
    }
    if passed {
        assert_ne!(read.bounding_box, original.bounding_box);
    } else {
        assert_eq!(read.bounding_box, original.bounding_box);
        assert_eq!(read.parts, original.parts);
    }
    if boundary_again {
        assert_eq!(boundary.aabb, [-3.0, -1.0, 0.5, 0.0, 2.0, 4.0, 0.5, 0.0]);
        assert_eq!(&boundary.obb[..16], &IDENTITY_AT_MIDDLE);
    } else {
        assert_eq!(boundary, original.primitives[0].boundaries[0]);
    }
}

/// An unrotated box's matrix at (-0.5, 1.5, 0.5).
const IDENTITY_AT_MIDDLE: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -0.5, 1.5, 0.5, 1.0,
];

/// A position of the skinned fixture in its joints' space: the stored identity inverse
/// matrices take positions scaled to the box of [`bounded`], least corner (-1, -2, 0) and
/// largest side 5.
fn in_joint_space(position: [f32; 3]) -> [f32; 3] {
    [-1.0, -2.0, 0.0_f32]
        .iter()
        .zip(position)
        .map(|(least, value)| (value - least) / 5.0)
        .collect::<Vec<f32>>()
        .try_into()
        .expect("three values")
}

fn length(position: [f32; 3]) -> f32 {
    position
        .iter()
        .map(|value| value * value)
        .sum::<f32>()
        .sqrt()
}

/// What an import of the skinned fixture keeps of joint 1's boundary and the joints' radii.
#[derive(Debug)]
enum Skinned {
    /// The whole model as stored.
    Unedited,
    /// The boundary and radii as stored.
    Kept,
    /// The boundary and radii covering the moved vertex in the joints' space.
    Grown,
}

#[rstest]
#[case::unedited(None, Skinned::Unedited)]
#[case::moved_inside_the_stored_extent(Some([0.5, 0.5, 0.5]), Skinned::Kept)]
#[case::moved_past_a_joints_boundary(Some([-3.0, 4.0, 0.5]), Skinned::Grown)]
fn a_moved_skinned_vertex_grows_its_joints_boundaries_and_radii(
    #[case] moved: Option<[f32; 3]>,
    #[case] expected: Skinned,
) {
    let extra = skinned();
    let original = bounded(&extra, 2, 1);
    let effect = effect(&extra);
    let (document, sidecar) = exported(&original, &effect);
    let document = match moved {
        Some(moved) => edited(&document, moved, 0, [2.0, -1.0, 0.5]),
        None => document,
    };
    let imported = imported(&document, &sidecar, &effect).expect("the model imports");
    let bytes = written(imported.model);
    let read = read_back(&bytes);
    let boundary = read.primitives[0].boundaries[0];
    let radii: Vec<f32> = read.joints.iter().map(|joint| joint.radius).collect();
    match expected {
        Skinned::Unedited => assert_eq!(bytes, written(original)),
        Skinned::Kept => {
            assert_eq!(boundary, original.primitives[0].boundaries[0]);
            assert_eq!(radii, [1.0, 1.0]);
        }
        Skinned::Grown => {
            let local = [[-3.0, 4.0, 0.5], [1.0, 0.0, 0.5], [2.0, -1.0, 0.5]].map(in_joint_space);
            let near = |found: &[f32], wanted: &[f32]| {
                found
                    .iter()
                    .zip(wanted)
                    .all(|(found, wanted)| (found - wanted).abs() <= 1e-5)
            };
            let [min_x, min_y, min_z, _, max_x, max_y, max_z, _] = boundary.aabb;
            assert!(
                near(
                    &[min_x, min_y, min_z, max_x, max_y, max_z],
                    &[-0.4, 0.2, 0.1, 0.6, 1.2, 0.1]
                ),
                "{:?}",
                boundary.aabb
            );
            for position in local {
                assert!(
                    within(&boundary.sphere, &position),
                    "{position:?} in its sphere"
                );
            }
            assert!(
                near(&boundary.obb[..16], &IDENTITY_AT_0_1_0_7_0_1),
                "{:?}",
                boundary.obb
            );
            let reach = length(local[0]);
            assert!(near(&radii, &[reach, reach]), "{radii:?} for {reach}");
        }
    }
}

/// An unrotated box's matrix at (0.1, 0.7, 0.1).
const IDENTITY_AT_0_1_0_7_0_1: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.1, 0.7, 0.1, 1.0,
];

#[test]
fn an_added_triangle_on_a_model_with_recalculated_normals_is_refused_by_name() {
    let extra = extra(vec![], &[]);
    let mut original = model(&extra, 0);
    original.rcn = Some(Rcn {
        triangle_num: 1,
        width: 0,
        height: 0,
        map_vertex_base: vec![0],
        triangles: Vec::new(),
        vertex_to_index: Vec::new(),
    });
    let effect = effect(&extra);
    let (document, sidecar) = exported(&original, &effect);
    let document = edited(&document, [0.0, 1.0, 0.5], 1, [2.5, 2.0, -0.5]);
    let refusal = imported(&document, &sidecar, &effect).expect_err("the edit is refused");
    assert!(
        refusal.0.contains("recalculated-normal data"),
        "{}",
        refusal.0
    );
}

/// A direction whose unit vector three other stored values give as well: (90, -20, 90).
#[rstest]
#[case::normal_s8n(extra(vec![element("Normal", 0, Format::S8N, 3, 12)], &[217, 107, 217, 0]))]
#[case::normal_scmp3n(extra(vec![element("Normal", 0, Format::Scmp3N, 1, 12)], &[217, 107, 217, 0xff]))]
#[case::tangent_s8n(extra(vec![element("Tangent", 0, Format::S8N, 4, 12)], &[217, 107, 217, 254]))]
fn the_encoder_gives_a_direction_back_as_stored(#[case] extra: Extra) {
    let original = model(&extra, 0);
    let effect = effect(&extra);
    let (document, sidecar) = exported(&original, &effect);
    assert!(
        sidecar.primitives[0].kept.is_empty(),
        "no vertex keeps its bytes"
    );
    let imported = imported(&document, &sidecar, &effect).expect("the model imports");
    assert_eq!(written(imported.model), written(original));
}

/// The document with `semantic`'s attribute dropped.
fn without(document: &[u8], semantic: &Semantic) -> Vec<u8> {
    rewritten(document, |root, _| {
        root.meshes[0].primitives[0]
            .attributes
            .remove(&Checked::Valid(semantic.clone()));
    })
}

/// The document whose skin weights each vertex to its joints twice, through a second set.
fn twice_weighted(document: &[u8]) -> Vec<u8> {
    rewritten(document, |root, _| {
        let primitive = &mut root.meshes[0].primitives[0];
        for (from, to) in [
            (Semantic::Joints(0), Semantic::Joints(1)),
            (Semantic::Weights(0), Semantic::Weights(1)),
        ] {
            let accessor = primitive.attributes[&Checked::Valid(from)];
            primitive.attributes.insert(Checked::Valid(to), accessor);
        }
    })
}

/// How a document or sidecar is spoiled for a refusal.
enum Spoiled {
    /// One primitive of this many vertices.
    Vertices(usize),
    /// Each vertex weighted to its joints twice.
    TwiceWeighted,
    /// The normals dropped.
    NoNormal,
    /// The sidecar of another model.
    OtherSidecar,
}

#[rstest]
#[case::past_65535_vertices(Spoiled::Vertices(65_536), "has 65536 vertices, past the 65535")]
#[case::past_the_layouts_joint_influences(
    Spoiled::TwiceWeighted,
    "8 weighted joints, past the input layout's 4"
)]
#[case::an_attribute_the_layout_needs_missing(
    Spoiled::NoNormal,
    "no NORMAL attribute, which the input layout needs"
)]
#[case::a_sidecar_from_another_model(Spoiled::OtherSidecar, "the sidecar is another model's")]
fn an_import_the_sidecar_cannot_follow_is_refused_by_name(
    #[case] spoiled: Spoiled,
    #[case] why: &str,
) {
    let normal = extra(
        vec![
            element("Joint", 0, Format::U8, 4, 12),
            element("Weight", 0, Format::U8N, 4, 16),
            element("Normal", 0, Format::S8N, 3, 20),
        ],
        &[0, 1, 2, 3, 64, 64, 64, 63, 0, 0, 127, 0],
    );
    let original = model(&normal, 4);
    let layouts = effect(&normal);
    let (document, mut sidecar) = exported(&original, &layouts);
    let document = match spoiled {
        Spoiled::Vertices(count) => edited(&document, [0.0; 3], count - 3, [0.0; 3]),
        Spoiled::TwiceWeighted => twice_weighted(&document),
        Spoiled::NoNormal => without(&document, &Semantic::Normals),
        Spoiled::OtherSidecar => {
            let (_, other) = exported(&model(&skinned(), 2), &effect(&skinned()));
            sidecar = other;
            document
        }
    };
    let error = imported(&document, &sidecar, &layouts).expect_err("the import is refused");
    assert!(error.0.contains(why), "{error}");
}

/// The document without the mesh of its last primitive and with no node that names it, as an
/// editor writes a document it holds no mesh of that primitive for.
fn without_last_mesh(document: &[u8]) -> Vec<u8> {
    rewritten(document, |root, _| {
        let last = root.meshes.len() - 1;
        for node in &mut root.nodes {
            if node.mesh.is_some_and(|mesh| mesh.value() == last) {
                node.mesh = None;
                node.skin = None;
            }
        }
        root.meshes.pop();
    })
}

/// What becomes of the second primitive, whose mesh the document lacks.
enum Lacking {
    /// Kept as stored, with a note of this reason.
    Kept(&'static str),
    /// Refused: the sidecar holds no bytes of it.
    Refused,
    /// Left out of the model, with a note.
    LeftOut,
}

/// Whether the first primitive's mesh is edited: a vertex moved and a triangle added.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FirstMesh {
    Unedited,
    Edited,
}

/// The model `bytes` read back.
fn read_back(bytes: &[u8]) -> Model {
    match ModelFile::read(bytes, Layout::Pc) {
        Ok(ModelFile::V210(model)) => Some(model),
        _ => None,
    }
    .expect("the imported model reads back")
}

#[rstest]
#[case::a_lower_level_of_detail(
    (1, 0x0e),
    FirstMesh::Unedited,
    Lacking::Kept("a lower level of detail")
)]
#[case::in_no_default_pass(
    (0xe6c8, 0xff),
    FirstMesh::Unedited,
    Lacking::Kept("drawn in no default pass")
)]
#[case::not_drawn_beside_an_edited_mesh(
    (1, 0x0e),
    FirstMesh::Edited,
    Lacking::Kept("a lower level of detail")
)]
#[case::not_drawn_and_no_bytes_in_the_sidecar((1, 0x0e), FirstMesh::Unedited, Lacking::Refused)]
#[case::drawn((1, 0xff), FirstMesh::Unedited, Lacking::LeftOut)]
fn a_primitive_the_document_has_no_mesh_for_is_kept_refused_or_named(
    #[case] (draw_mode, lod): (u16, u8),
    #[case] first: FirstMesh,
    #[case] lacking: Lacking,
) {
    let extra = skinned();
    let original = two_primitives(model(&extra, 2), draw_mode, lod);
    let effect = effect(&extra);
    let (document, mut sidecar) = exported(&original, &effect);
    let mut document = without_last_mesh(&document);
    if first == FirstMesh::Edited {
        document = edited(&document, [0.5, 0.5, 0.5], 1, [1.0, 0.5, 0.5]);
    }
    if matches!(lacking, Lacking::Refused) {
        sidecar.primitives[1].stored = None;
    }
    let result = imported(&document, &sidecar, &effect);
    let laid_out = "the buffers are laid out again".to_owned();
    match lacking {
        Lacking::Refused => {
            let error = result.expect_err("the import is refused");
            assert!(
                error.0.contains("primitive 1 (a lower level of detail")
                    && error.0.contains("the sidecar holds no bytes of it"),
                "{error}"
            );
        }
        Lacking::LeftOut => {
            let imported = result.expect("the model imports");
            let left_out =
                "primitive 1 has no mesh in the document: left out of the model".to_owned();
            assert_eq!(imported.notes, [left_out, laid_out]);
            assert_eq!(read_back(&written(imported.model)).primitives.len(), 1);
        }
        Lacking::Kept(why) => {
            let imported = result.expect("the model imports");
            let kept = format!(
                "primitive 1 ({why}, which the normal view does not draw) has no mesh in the \
                 document: kept as the model stores it"
            );
            if first == FirstMesh::Unedited {
                assert_eq!(imported.notes, [kept]);
                assert_eq!(written(imported.model), written(original));
                return;
            }
            assert_eq!(imported.notes, [kept, laid_out]);
            let read = read_back(&written(imported.model));
            let counts: Vec<(u16, u32)> = read
                .primitives
                .iter()
                .map(|primitive| (primitive.vertex_num, primitive.index_num))
                .collect();
            assert_eq!(counts, [(4, 6), (3, 3)]);
            let range = |model: &Model| model.primitives[1].vertex_range().expect("a range");
            assert_eq!(
                read.vertices[range(&read)],
                original.vertices[range(&original)]
            );
            let start = usize::try_from(read.primitives[1].index_ofs).expect("an index") * 2;
            let first_vertex = u16::try_from(read.primitives[1].vertex_ofs).expect("a u16");
            let local: Vec<u16> = read.indices[start..start + 6]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair) - first_vertex)
                .collect();
            assert_eq!(local, [0, 1, 2]);
        }
    }
}

/// A vertex weighted to eight joints, with a normal, a tangent and an occlusion value.
fn eight_joints() -> Extra {
    extra(
        vec![
            element("Joint", 0, Format::U8, 8, 12),
            element("Weight", 0, Format::U8N, 8, 20),
            element("Normal", 0, Format::S8N, 3, 28),
            element("Tangent", 0, Format::S8N, 4, 32),
            element("Occlusion", 0, Format::U8N, 1, 36),
        ],
        &[
            0, 1, 2, 3, 4, 5, 6, 7, 32, 32, 32, 32, 32, 32, 32, 31, 0, 0, 127, 0, 127, 0, 0, 127,
            128, 0, 0, 0,
        ],
    )
}

/// The attribute `_<name>`.
fn custom(name: &str) -> Semantic {
    Semantic::Extras(name.to_owned())
}

#[rstest]
#[case::a_custom_attribute(
    vec![custom("OCCLUSION")],
    Some("no _OCCLUSION attribute, which the input layout needs: Blender's glTF export writes it with export_attributes (Attributes)")
)]
#[case::the_tangents(
    vec![Semantic::Tangents],
    Some("no TANGENT attribute, which the input layout needs: Blender's glTF export writes it with export_tangents (Tangents)")
)]
#[case::the_joints_past_four(
    vec![Semantic::Joints(1), Semantic::Weights(1)],
    Some("vertex 0 weights 8 joints as stored and the document has no JOINTS_1 attribute: Blender's glTF export writes every joint with export_all_influences (Include All Bone Influences)")
)]
#[case::the_joints_past_four_and_the_stored_joints(
    vec![Semantic::Joints(1), Semantic::Weights(1), custom("JOINT"), custom("JOINT_1")],
    None
)]
fn a_document_without_what_an_editor_leaves_out_is_refused_with_the_option_that_writes_it(
    #[case] left_out: Vec<Semantic>,
    #[case] refusal: Option<&str>,
) {
    let extra = eight_joints();
    let original = model(&extra, 8);
    let layouts = effect(&extra);
    let (mut document, sidecar) = exported(&original, &layouts);
    for semantic in &left_out {
        document = without(&document, semantic);
    }
    let result = imported(&document, &sidecar, &layouts);
    if let Some(why) = refusal {
        let error = result.expect_err("the import is refused");
        assert!(error.0.contains(why), "{error}");
    } else {
        let imported = result.expect("the model imports");
        let read = read_back(&written(imported.model));
        assert_eq!(read.primitives[0].vertex_num, 3);
    }
}
