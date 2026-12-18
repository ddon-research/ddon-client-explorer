//! `model import` through its public API: synthetic models exported to glTF and imported back,
//! byte for byte unedited, through the reader's invariants edited, and refused by name.

use crate::model_two_primitives;
use ddon_client_test::fixture::model as model_fixture;
use ddon_client_test::fixture::model_import as model_import_fixture;

use ddon_client::model::vertex::Format;
use ddon_client::model::{Model, Rcn};
use gltf::json::mesh::Semantic;
use gltf::json::validation::Checked;
use model_fixture::{Extra, effect, element, extra, model};
use model_import_fixture::{edited, exported, imported, read_back, rewritten, skinned, written};
use model_two_primitives::two_primitives;
use rstest::rstest;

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
        refusal.to_string().contains("recalculated-normal data"),
        "{refusal}"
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
    assert!(error.to_string().contains(why), "{error}");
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
            let msg = error.to_string();
            assert!(
                msg.contains("primitive 1 (a lower level of detail")
                    && msg.contains("the sidecar holds no bytes of it"),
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
        assert!(error.to_string().contains(why), "{error}");
    } else {
        let imported = result.expect("the model imports");
        let read = read_back(&written(imported.model));
        assert_eq!(read.primitives[0].vertex_num, 3);
    }
}

/// Two primitives where the second uses a nonzero `index_base` (and optional `vertex_ofs`) to
/// select its vertices after the first primitive's three vertices.
fn two_primitives_with_index_base(vertex_ofs: u16, index_base: u16) -> Model {
    let extra = extra(Vec::new(), &[]);
    let mut model = model(&extra, 0);
    let second_positions = [
        [10.0f32, 20.0, 30.0],
        [11.0, 20.0, 30.0],
        [10.0, 21.0, 30.0],
    ];
    let prefix = usize::from(vertex_ofs) + usize::from(index_base);
    model.vertices.resize(prefix * 12, 0);
    for pos in second_positions {
        for value in pos {
            model.vertices.extend(value.to_le_bytes());
        }
    }
    let mut second = model.primitives[0].clone();
    second.vertex_ofs = u32::from(vertex_ofs);
    second.index_base = u32::from(index_base);
    second.index_ofs = 3;
    second.min_index = vertex_ofs;
    second.max_index = vertex_ofs + 2;
    model.primitives.push(second);
    model.indices.extend(
        [vertex_ofs, vertex_ofs + 1, vertex_ofs + 2]
            .iter()
            .flat_map(|idx| idx.to_le_bytes()),
    );
    model
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IndexBaseEdit {
    Unedited,
    Edited,
}

#[rstest]
#[case::unedited_nonzero_index_base(0, 3, IndexBaseEdit::Unedited)]
#[case::edited_nonzero_index_base_clears_on_relayout(0, 3, IndexBaseEdit::Edited)]
#[case::edited_combined_vertex_ofs_and_index_base(1, 3, IndexBaseEdit::Edited)]
fn a_model_with_nonzero_index_base_exports_and_reimports(
    #[case] vertex_ofs: u16,
    #[case] index_base: u16,
    #[case] edit: IndexBaseEdit,
) {
    let extra = extra(Vec::new(), &[]);
    let original = two_primitives_with_index_base(vertex_ofs, index_base);
    let effect = effect(&extra);
    let (mut document, sidecar) = exported(&original, &effect);

    // Exported glTF mesh 1 must hold the second primitive's own positions, not primitive 0's.
    let gltf = gltf::Gltf::from_slice(&document).expect("the exported glb reads");
    let blob = gltf.blob.as_deref().expect("binary chunk");
    let mesh1 = gltf.document.meshes().nth(1).expect("second mesh");
    let positions1: Vec<[f32; 3]> = mesh1
        .primitives()
        .next()
        .expect("primitive")
        .reader(|_| Some(blob))
        .read_positions()
        .expect("positions")
        .collect();
    assert_eq!(
        positions1,
        vec![[10.0, 20.0, 30.0], [11.0, 20.0, 30.0], [10.0, 21.0, 30.0]]
    );

    if edit == IndexBaseEdit::Edited {
        document = edited(&document, [0.5, 0.5, 0.5], 1, [1.0, 0.5, 0.5]);
    }
    let imported = imported(&document, &sidecar, &effect).expect("the model imports");
    match edit {
        IndexBaseEdit::Unedited => {
            assert_eq!(imported.notes, Vec::<String>::new());
            assert_eq!(written(imported.model), written(original));
        }
        IndexBaseEdit::Edited => {
            assert_eq!(imported.model.primitives[1].index_base, 0);
            assert_eq!(imported.model.primitives[1].vertex_ofs, 0);
            let read = read_back(&written(imported.model));
            assert_eq!(read.primitives[1].index_base, 0);
            let decoded = read
                .vertices(1, &effect, ddon_client::Layout::Pc)
                .expect("primitive 1 vertices decode");
            assert_eq!(
                decoded.semantic("Position", 0, 0),
                Some(vec![10.0, 20.0, 30.0])
            );
            assert_eq!(
                decoded.semantic("Position", 0, 1),
                Some(vec![11.0, 20.0, 30.0])
            );
            assert_eq!(
                decoded.semantic("Position", 0, 2),
                Some(vec![10.0, 21.0, 30.0])
            );
        }
    }
}
