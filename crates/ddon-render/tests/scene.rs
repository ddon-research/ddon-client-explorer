//! The scene built from a glTF document: its draws in world space, its materials and what was
//! left out.

mod support;

use ddon_render::glam::Vec3;
use ddon_render::{Alpha, Bounds, Material, Sampler, SceneError, Texture, UvTransform, Wrap};
use rstest::rstest;
use support::Quad;

const BOX: Bounds = Bounds {
    min: Vec3::new(-1.0, -1.0, 0.0),
    max: Vec3::new(1.0, 1.0, 0.0),
};

fn shifted(by: Vec3) -> Bounds {
    Bounds {
        min: BOX.min + by,
        max: BOX.max + by,
    }
}

#[rstest]
#[case::a_root_node(Quad::default(), BOX)]
#[case::a_translated_node(
    Quad { node: r#","translation":[10,0,0]"#, ..Quad::default() },
    shifted(Vec3::new(10.0, 0.0, 0.0))
)]
#[case::a_scaled_node(
    Quad { node: r#","scale":[2,2,2]"#, ..Quad::default() },
    Bounds { min: Vec3::new(-2.0, -2.0, 0.0), max: Vec3::new(2.0, 2.0, 0.0) }
)]
#[case::a_child_under_its_parent(
    Quad {
        node: r#","translation":[0,5,0]"#,
        children: &[r#","translation":[1,0,0]"#],
        ..Quad::default()
    },
    Bounds { min: Vec3::new(-1.0, 4.0, 0.0), max: Vec3::new(2.0, 6.0, 0.0) }
)]
#[case::a_skinned_node_in_its_bind_pose(
    Quad { node: r#","translation":[10,0,0],"skin":0"#, ..Quad::default() },
    BOX
)]
#[case::a_binary_container(Quad { uri: None, ..Quad::default() }, BOX)]
fn each_draw_is_in_world_space(#[case] quad: Quad<'_>, #[case] bounds: Bounds) {
    let scene = support::read(&quad.document()).expect("the document reads");
    assert_eq!(scene.bounds(), Some(bounds));
    assert!(scene.notes.is_empty(), "{:?}", scene.notes);
}

#[rstest]
#[case::triangles(4, &[0, 1, 2, 0, 2, 3])]
// The indices 0 1 2 0 2 3 as a strip: every other triangle turns its first two round.
#[case::a_strip(5, &[0, 1, 2, 2, 1, 0, 2, 0, 2, 2, 0, 3])]
#[case::a_fan(6, &[0, 1, 2, 0, 2, 0, 0, 0, 2, 0, 2, 3])]
fn a_primitive_becomes_a_triangle_list(#[case] mode: u32, #[case] indices: &[u32]) {
    let quad = Quad {
        mode,
        ..Quad::default()
    };
    let scene = support::read(quad.json().as_bytes()).expect("the document reads");
    assert_eq!(scene.draws.len(), 1);
    assert_eq!(scene.draws[0].indices, indices);
}

#[rstest]
#[case::points(0)]
#[case::lines(1)]
#[case::a_line_loop(2)]
#[case::a_line_strip(3)]
fn a_primitive_with_no_triangle_is_noted(#[case] mode: u32) {
    let quad = Quad {
        mode,
        ..Quad::default()
    };
    let scene = support::read(quad.json().as_bytes()).expect("the document reads");
    assert_eq!(scene.draws, []);
    assert_eq!(scene.notes.len(), 1, "{:?}", scene.notes);
    assert!(scene.notes[0].starts_with("mesh 0 primitive 0: drawn as"));
}

#[rstest]
#[case::every_attribute(
    r#","NORMAL":1,"TEXCOORD_0":2,"COLOR_0":3"#,
    [0.0, 0.0, 1.0], [0.0, 1.0], [1.0, 0.5, 0.25, 1.0]
)]
// Without normals each vertex takes its faces': the quad faces +Z.
#[case::no_normal(r#","TEXCOORD_0":2"#, [0.0, 0.0, 1.0], [0.0, 1.0], [1.0; 4])]
#[case::no_coordinate(r#","NORMAL":1"#, [0.0, 0.0, 1.0], [0.0, 0.0], [1.0; 4])]
fn each_vertex_carries_its_attributes(
    #[case] attributes: &str,
    #[case] normal: [f32; 3],
    #[case] uv: [f32; 2],
    #[case] color: [f32; 4],
) {
    let quad = Quad {
        attributes,
        ..Quad::default()
    };
    let scene = support::read(quad.json().as_bytes()).expect("the document reads");
    let vertex = scene.draws[0].vertices[0];
    assert_eq!(vertex.position, [-1.0, -1.0, 0.0]);
    assert_eq!(vertex.normal, normal);
    assert_eq!(vertex.uv, uv);
    assert_eq!(vertex.color, color);
}

const RED: Texture = Texture {
    image: 0,
    sampler: Sampler {
        wrap_u: Wrap::Repeat,
        wrap_v: Wrap::Repeat,
        linear: true,
    },
    transform: UvTransform::IDENTITY,
};

fn material(name: &str) -> Material {
    Material {
        name: Some(name.to_owned()),
        ..Material::default()
    }
}

#[rstest]
#[case::no_material(None, Material::default())]
#[case::a_base_colour(
    Some(r#"{"name":"m","pbrMetallicRoughness":{"baseColorFactor":[0.5,0.25,1,0.75]}}"#),
    Material { base_color: [0.5, 0.25, 1.0, 0.75], ..material("m") }
)]
#[case::a_texture(
    Some(r#"{"name":"m","pbrMetallicRoughness":{"baseColorTexture":{"index":0}}}"#),
    Material { texture: Some(RED), ..material("m") }
)]
#[case::a_nearest_clamped_mirrored_sampler(
    Some(r#"{"name":"m","pbrMetallicRoughness":{"baseColorTexture":{"index":3}}}"#),
    Material {
        texture: Some(Texture {
            sampler: Sampler { wrap_u: Wrap::ClampToEdge, wrap_v: Wrap::MirroredRepeat, linear: false },
            ..RED
        }),
        ..material("m")
    }
)]
#[case::a_texture_transform(
    Some(r#"{"name":"m","pbrMetallicRoughness":{"baseColorTexture":{"index":0,
        "extensions":{"KHR_texture_transform":{"offset":[0.5,0.25],"scale":[2,3]}}}}}"#),
    Material {
        texture: Some(Texture {
            transform: UvTransform { rows: [[2.0, 0.0, 0.5], [0.0, 3.0, 0.25]] },
            ..RED
        }),
        ..material("m")
    }
)]
#[case::a_mask_at_its_default_cutoff(
    Some(r#"{"name":"m","alphaMode":"MASK"}"#),
    Material { alpha: Alpha::Mask(0.5), ..material("m") }
)]
#[case::a_mask_at_a_cutoff(
    Some(r#"{"name":"m","alphaMode":"MASK","alphaCutoff":0.25}"#),
    Material { alpha: Alpha::Mask(0.25), ..material("m") }
)]
#[case::blended(
    Some(r#"{"name":"m","alphaMode":"BLEND"}"#),
    Material { alpha: Alpha::Blend, ..material("m") }
)]
#[case::double_sided(
    Some(r#"{"name":"m","doubleSided":true}"#),
    Material { double_sided: true, ..material("m") }
)]
fn a_material_maps_to_what_is_drawn(#[case] json: Option<&str>, #[case] expected: Material) {
    let quad = Quad {
        material: json,
        ..Quad::default()
    };
    let scene = support::read(quad.json().as_bytes()).expect("the document reads");
    assert_eq!(scene.materials, [expected]);
    assert_eq!(scene.draws[0].material, 0);
    assert!(scene.notes.is_empty(), "{:?}", scene.notes);
}

#[rstest]
#[case::an_image_that_does_not_decode(1, "image 1: not an image")]
#[case::an_image_with_no_file(2, "image 2: absent.png: no such file")]
fn a_texture_whose_image_is_missing_is_drawn_without_it(#[case] index: u32, #[case] note: &str) {
    let json = format!(
        r#"{{"name":"m","pbrMetallicRoughness":{{"baseColorTexture":{{"index":{index}}}}}}}"#
    );
    let quad = Quad {
        material: Some(&json),
        ..Quad::default()
    };
    let scene = support::read(quad.json().as_bytes()).expect("the document reads");
    assert_eq!(scene.materials, [material("m")]);
    assert_eq!(
        scene.notes,
        [
            note.to_owned(),
            "material m: its base colour texture is drawn without its image".to_owned()
        ]
    );
}

#[test]
fn an_index_past_the_vertices_is_noted() {
    // Two positions where the indices name four vertices: index 2 is past them.
    let json = Quad::default().json().replace(
        r#""count":4,"type":"VEC3","min":[-1,-1,0],"max":[1,1,0]"#,
        r#""count":2,"type":"VEC3","min":[-1,-1,0],"max":[1,1,0]"#,
    );
    let scene = support::read(json.as_bytes()).expect("the document reads");
    assert_eq!(scene.draws, []);
    assert_eq!(
        scene.notes,
        ["mesh 0 primitive 0: index 2 past its 2 vertices"]
    );
}

#[rstest]
#[case::not_a_document(b"not json".to_vec(), "not a glTF document")]
#[case::a_buffer_with_no_file(
    Quad { uri: Some("absent.bin"), ..Quad::default() }.json().into_bytes(),
    "buffer 0: absent.bin: no such file"
)]
#[case::a_container_with_no_binary_chunk(
    Quad { uri: None, ..Quad::default() }.json().into_bytes(),
    "buffer 0: the document has no binary chunk"
)]
fn a_document_that_does_not_read_is_refused(#[case] document: Vec<u8>, #[case] message: &str) {
    let refused = support::read(&document).expect_err("the document is refused");
    assert!(
        matches!(refused, SceneError::Document(_) | SceneError::Buffer { .. }),
        "{refused:?}"
    );
    assert!(refused.to_string().starts_with(message), "{refused}");
}

#[rstest]
#[case::identity(UvTransform::IDENTITY, [0.25, 0.75], [0.25, 0.75])]
#[case::an_offset(UvTransform::new([0.5, -0.25], 0.0, [1.0, 1.0]), [0.25, 0.75], [0.75, 0.5])]
#[case::a_scale(UvTransform::new([0.0, 0.0], 0.0, [2.0, 4.0]), [0.25, 0.75], [0.5, 3.0])]
fn a_texture_transform_moves_a_coordinate(
    #[case] transform: UvTransform,
    #[case] uv: [f32; 2],
    #[case] expected: [f32; 2],
) {
    assert_eq!(transform.apply(uv), expected);
}
