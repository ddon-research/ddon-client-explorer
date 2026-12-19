//! The scene built from a glTF document: its draws in world space, its materials and what was
//! left out.

use crate::support;

use ddon_render::glam::Vec3;
use ddon_render::{
    Alpha, BlendMode, Bounds, Image, Material, Sampler, SceneError, Texture, UvTransform, Wrap,
};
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
    Material { alpha: Alpha::Mask(0.5), blend_mode: BlendMode::Mask, ..material("m") }
)]
#[case::a_mask_at_a_cutoff(
    Some(r#"{"name":"m","alphaMode":"MASK","alphaCutoff":0.25}"#),
    Material { alpha: Alpha::Mask(0.25), blend_mode: BlendMode::Mask, ..material("m") }
)]
#[case::blended(
    Some(r#"{"name":"m","alphaMode":"BLEND"}"#),
    Material { alpha: Alpha::Blend, blend_mode: BlendMode::AlphaBlend, ..material("m") }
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
    assert!(std::error::Error::source(&refused).is_some(), "{refused:?}");
    assert!(refused.to_string().starts_with(message), "{refused}");
}

#[rstest]
#[case::identity(UvTransform::IDENTITY, [0.25, 0.75], [0.25, 0.75])]
#[case::an_offset(UvTransform::new([0.5, -0.25], 0.0, [1.0, 1.0]), [0.25, 0.75], [0.75, 0.5])]
#[case::a_scale(UvTransform::new([0.0, 0.0], 0.0, [2.0, 4.0]), [0.25, 0.75], [0.5, 3.0])]
#[case::positive_quarter_turn_rotates_uv_ccw_in_y_down_space(
    UvTransform::new([0.0, 1.0], std::f32::consts::FRAC_PI_2, [1.0, 1.0]),
    [0.25, 0.25],
    [0.25, 0.75]
)]
#[case::negative_quarter_turn_rotates_uv_cw_in_y_down_space(
    UvTransform::new([1.0, 0.0], -std::f32::consts::FRAC_PI_2, [1.0, 1.0]),
    [0.25, 0.25],
    [0.75, 0.25]
)]
#[case::scale_then_rotate_then_offset(
    UvTransform::new([0.1, 0.5], std::f32::consts::FRAC_PI_2, [2.0, 4.0]),
    [0.25, 0.125],
    [0.6, 0.0]
)]
fn a_texture_transform_moves_a_coordinate(
    #[case] transform: UvTransform,
    #[case] uv: [f32; 2],
    #[case] expected: [f32; 2],
) {
    let actual = transform.apply(uv);
    assert!(
        (actual[0] - expected[0]).abs() < 1.0e-5 && (actual[1] - expected[1]).abs() < 1.0e-5,
        "{actual:?} vs {expected:?}"
    );
}

fn reference_half(image: &Image) -> Image {
    let width = (image.width / 2).max(1);
    let height = (image.height / 2).max(1);
    let mut pixels = Vec::with_capacity(usize::try_from(width * height * 4).unwrap_or(0));
    for y in 0..height {
        for x in 0..width {
            let corners = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
                image
                    .pixel(
                        (x * 2 + dx).min(image.width - 1),
                        (y * 2 + dy).min(image.height - 1),
                    )
                    .unwrap_or_default()
            });
            for channel in 0..4 {
                let sum: u32 = corners.iter().map(|pixel| u32::from(pixel[channel])).sum();
                pixels.push(u8::try_from((sum + 2) / 4).unwrap_or(u8::MAX));
            }
        }
    }
    Image {
        width,
        height,
        pixels,
    }
}

fn synthetic_image(width: u32, height: u32) -> Image {
    let mut pixels = Vec::with_capacity(usize::try_from(width * height * 4).unwrap_or(0));
    for y in 0..height {
        for x in 0..width {
            for channel in 0..4u32 {
                let value = (x * 37 + y * 53 + channel * 97 + 11) % 256;
                pixels.push(u8::try_from(value).unwrap_or(u8::MAX));
            }
        }
    }
    Image {
        width,
        height,
        pixels,
    }
}

#[rstest]
#[case::one_by_one(1, 1)]
#[case::power_of_two(8, 8)]
#[case::odd_square(5, 5)]
#[case::odd_npot(5, 7)]
#[case::even_npot(6, 4)]
#[case::one_pixel_wide(1, 5)]
#[case::one_pixel_tall(7, 1)]
#[case::mixed_npot(13, 8)]
fn downsample_matches_reference_across_dimensions(#[case] width: u32, #[case] height: u32) {
    let mut current = synthetic_image(width, height);
    loop {
        let actual = current.downsample().expect("valid image downsamples");
        let expected = reference_half(&current);
        assert_eq!(
            (actual.width, actual.height),
            (expected.width, expected.height),
            "size mismatch downsampling {}x{}",
            current.width,
            current.height
        );
        assert_eq!(actual.pixels.len(), expected.pixels.len());
        // Separable two-pass u8 box convolution rounds the horizontal pass before the
        // vertical pass, so channels whose two row pairs both have odd sums differ by +1.
        for (idx, (&act, &exp)) in actual.pixels.iter().zip(&expected.pixels).enumerate() {
            assert!(
                act.abs_diff(exp) <= 1,
                "mismatch at byte {idx} downsampling {}x{}: actual={act}, expected={exp}",
                current.width,
                current.height
            );
        }
        if current.width == 1 && current.height == 1 {
            break;
        }
        current = actual;
    }
}

#[rstest]
#[case::zero_width(Image { width: 0, height: 4, pixels: Vec::new() })]
#[case::zero_height(Image { width: 4, height: 0, pixels: Vec::new() })]
#[case::truncated_pixels(Image { width: 2, height: 2, pixels: vec![0; 12] })]
fn downsample_refuses_invalid_images(#[case] image: Image) {
    assert_eq!(image.downsample(), None);
}

#[rstest]
#[case::normal_opaque(r#"{"name":"m"}"#, false)]
#[case::alpha_half(
    r#"{"name":"m","alphaMode":"BLEND","pbrMetallicRoughness":{"baseColorFactor":[1,1,1,0.5]}}"#,
    false
)]
#[case::near_zero_alpha(
    r#"{"name":"m","pbrMetallicRoughness":{"baseColorFactor":[1,1,1,0.0005]}}"#,
    true
)]
#[case::material_null(
    r#"{"name":"m","extras":{"ddon":{"states":{"class":{"named":{"class":"nDraw::MaterialNull","technique":"TMaterialNull"}}}}}}"#,
    true
)]
#[case::non_rgb_wmask(
    r#"{"name":"m","extras":{"draw":{"blend":{"state":"BSNoWrite","color_write":false}}}}"#,
    true
)]
fn helper_material_classification(#[case] json: &str, #[case] expected: bool) {
    let quad = Quad {
        material: Some(json),
        ..Quad::default()
    };
    let scene = support::read(quad.json().as_bytes()).expect("reads");
    assert_eq!(scene.materials[0].is_helper, expected);
}

#[test]
fn material_reads_normal_specular_roughness_and_emissive() {
    let json = r#"{
        "name":"pbr",
        "pbrMetallicRoughness":{"baseColorTexture":{"index":0},"roughnessFactor":0.35},
        "normalTexture":{"index":0,"scale":0.75},
        "emissiveTexture":{"index":0},
        "emissiveFactor":[0.5,0.25,0.1],
        "extensions":{"KHR_materials_specular":{"specularColorFactor":[0.8,0.6,0.4],"specularTexture":{"index":0}}}
    }"#;
    let quad = Quad {
        material: Some(json),
        ..Quad::default()
    };
    let scene = support::read(quad.json().as_bytes()).expect("reads");
    let mat = &scene.materials[0];
    assert_eq!(mat.normal_texture, Some(RED));
    assert!((mat.normal_scale - 0.75).abs() < 1e-6);
    assert_eq!(mat.specular_texture, Some(RED));
    assert_eq!(mat.specular_color, [0.8, 0.6, 0.4]);
    assert!((mat.roughness - 0.35).abs() < 1e-6);
    assert_eq!(mat.emissive_texture, Some(RED));
    assert_eq!(mat.emissive_factor, [0.5, 0.25, 0.1]);
}

#[test]
fn tangents_are_read_and_mirrored_determinant_flips_handedness() {
    let mut bin = support::buffer();
    let tangent_offset = bin.len();
    for _ in 0..4 {
        for v in [0.0f32, 1.0, 0.0, 1.0] {
            bin.extend(v.to_le_bytes());
        }
    }
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],
"nodes":[{{"mesh":0,"scale":[-1,1,1]}}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1,"TANGENT":5}},"indices":4,"mode":4}}]}}],
"buffers":[{{"byteLength":{},"uri":"mesh.bin"}}],
"bufferViews":[
 {{"buffer":0,"byteOffset":0,"byteLength":48}},
 {{"buffer":0,"byteOffset":48,"byteLength":48}},
 {{"buffer":0,"byteOffset":96,"byteLength":32}},
 {{"buffer":0,"byteOffset":128,"byteLength":64}},
 {{"buffer":0,"byteOffset":192,"byteLength":12}},
 {{"buffer":0,"byteOffset":{tangent_offset},"byteLength":64}}],
"accessors":[
 {{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[-1,-1,0],"max":[1,1,0]}},
 {{"bufferView":1,"componentType":5126,"count":4,"type":"VEC3"}},
 {{"bufferView":2,"componentType":5126,"count":4,"type":"VEC2"}},
 {{"bufferView":3,"componentType":5126,"count":4,"type":"VEC4"}},
 {{"bufferView":4,"componentType":5123,"count":6,"type":"SCALAR"}},
 {{"bufferView":5,"componentType":5126,"count":4,"type":"VEC4"}}]}}"#,
        bin.len()
    );
    let scene = ddon_render::Scene::read(&ddon_render::Input {
        document: json.as_bytes(),
        file: &|uri| match uri {
            "mesh.bin" => Ok(bin.clone()),
            other => Err(SceneError::Resource {
                uri: other.to_owned(),
                reason: "no such file".to_owned(),
            }),
        },
        decode: &support::decode,
    })
    .expect("reads");
    let t = scene.draws[0].vertices[0].tangent;
    assert_eq!(t, [0.0, 1.0, 0.0, -1.0]);
}

#[test]
fn texture_transform_rotation_is_read_with_gltf_ccw_sign() {
    let json = r#"{
        "name":"rotated",
        "pbrMetallicRoughness":{"baseColorTexture":{"index":0,
            "extensions":{"KHR_texture_transform":{"offset":[0.0,1.0],"rotation":1.5707963,"scale":[1.0,1.0]}}}}
    }"#;
    let quad = Quad {
        material: Some(json),
        ..Quad::default()
    };
    let scene = support::read(quad.json().as_bytes()).expect("reads");
    let transform = scene.materials[0].texture.expect("texture").transform;
    let mapped = transform.apply([0.25, 0.25]);
    assert!(
        (mapped[0] - 0.25).abs() < 1.0e-5 && (mapped[1] - 0.75).abs() < 1.0e-5,
        "{mapped:?}"
    );
}

#[test]
fn khr_materials_variants_reads_and_switches_materials() {
    let mut json = Quad {
        material: Some(
            r#"{"name":"default","pbrMetallicRoughness":{"baseColorFactor":[1,0,0,1]}}"#,
        ),
        ..Quad::default()
    }
    .json();
    let end = json.rfind('}').expect("closing brace");
    json.truncate(end);
    json.push_str(
        r#","extensionsUsed":["KHR_materials_variants"],
"extensions":{"KHR_materials_variants":{"variants":[{"name":"color 0"},{"name":"color 1"}]}}}"#,
    );
    json = json
        .replace(
            r#""materials":[{"name":"default","pbrMetallicRoughness":{"baseColorFactor":[1,0,0,1]}}]"#,
            r#""materials":[
                {"name":"default","pbrMetallicRoughness":{"baseColorFactor":[1,0,0,1]}},
                {"name":"alt_green","pbrMetallicRoughness":{"baseColorFactor":[0,1,0,1]}},
                {"name":"alt_blue","pbrMetallicRoughness":{"baseColorFactor":[0,0,1,1]}}
            ]"#,
        )
        .replace(
            r#""material":0}]"#,
            r#""material":0,"extensions":{"KHR_materials_variants":{"mappings":[{"material":1,"variants":[0]},{"material":2,"variants":[1]}]}}}]"#,
        );
    let scene = support::read(json.as_bytes()).expect("reads");
    assert_eq!(scene.variants(), ["color 0", "color 1"]);
    assert_eq!(scene.draws[0].material, 0);
    assert_eq!(scene.draw_variant_material(0, None), Some(0));
    assert_eq!(scene.draw_variant_material(0, Some(0)), Some(1));
    assert_eq!(scene.draw_variant_material(0, Some(1)), Some(2));

    let v0 = scene.with_variant(Some(0));
    assert_eq!(v0.draws[0].material, 1);
    assert_eq!(
        v0.materials[v0.draws[0].material].base_color,
        [0.0, 1.0, 0.0, 1.0]
    );

    let retained = scene.retain_draws(|_| true);
    assert_eq!(retained.draw_variant_material(0, Some(1)), Some(2));
}

fn skinned_doc() -> (Vec<u8>, Vec<u8>) {
    let mut bin = support::buffer();
    let joints_ofs = bin.len();
    // 4 vertices: v0,v3 bound 100% to joint 0; v1 bound 100% to joint 1; v2 bound 50/50 to joints 0,1.
    let joints: [[u16; 4]; 4] = [[0, 0, 0, 0], [1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 0, 0]];
    for j in joints.iter().flatten() {
        bin.extend(j.to_le_bytes());
    }
    let weights_ofs = bin.len();
    let weights: [[f32; 4]; 4] = [
        [1.0, 0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0, 0.0],
        [0.5, 0.5, 0.0, 0.0],
        [1.0, 0.0, 0.0, 0.0],
    ];
    for w in weights.iter().flatten() {
        bin.extend(w.to_le_bytes());
    }
    let ibm_ofs = bin.len();
    let ibm0 = ddon_render::glam::Mat4::IDENTITY;
    let ibm1 = ddon_render::glam::Mat4::from_translation(Vec3::new(-1.0, 0.0, 0.0));
    for m in [ibm0, ibm1] {
        for f in m.to_cols_array() {
            bin.extend(f.to_le_bytes());
        }
    }
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0,1]}}],
"nodes":[
 {{"children":[2],"name":"root"}},
 {{"mesh":0,"skin":0}},
 {{"translation":[1,0,0],"name":"tip"}}
],
"skins":[{{"joints":[0,2],"inverseBindMatrices":7}}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1,"JOINTS_0":5,"WEIGHTS_0":6}},"indices":4,"mode":4}}]}}],
"buffers":[{{"byteLength":{},"uri":"mesh.bin"}}],
"bufferViews":[
 {{"buffer":0,"byteOffset":0,"byteLength":48}},
 {{"buffer":0,"byteOffset":48,"byteLength":48}},
 {{"buffer":0,"byteOffset":96,"byteLength":32}},
 {{"buffer":0,"byteOffset":128,"byteLength":64}},
 {{"buffer":0,"byteOffset":192,"byteLength":12}},
 {{"buffer":0,"byteOffset":{joints_ofs},"byteLength":32}},
 {{"buffer":0,"byteOffset":{weights_ofs},"byteLength":64}},
 {{"buffer":0,"byteOffset":{ibm_ofs},"byteLength":128}}
],
"accessors":[
 {{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[-1,-1,0],"max":[1,1,0]}},
 {{"bufferView":1,"componentType":5126,"count":4,"type":"VEC3"}},
 {{"bufferView":2,"componentType":5126,"count":4,"type":"VEC2"}},
 {{"bufferView":3,"componentType":5126,"count":4,"type":"VEC4"}},
 {{"bufferView":4,"componentType":5123,"count":6,"type":"SCALAR"}},
 {{"bufferView":5,"componentType":5123,"count":4,"type":"VEC4"}},
 {{"bufferView":6,"componentType":5126,"count":4,"type":"VEC4"}},
 {{"bufferView":7,"componentType":5126,"count":2,"type":"MAT4"}}
]}}"#,
        bin.len()
    );
    (json.into_bytes(), bin)
}

#[test]
fn skinning_reads_joints_and_ibm_and_deforms_by_lbs() {
    use ddon_render::glam::Mat4;
    let (json, bin) = skinned_doc();
    let scene = ddon_render::Scene::read(&ddon_render::Input {
        document: &json,
        file: &|uri| match uri {
            "mesh.bin" => Ok(bin.clone()),
            other => Err(SceneError::Resource {
                uri: other.to_owned(),
                reason: "no such file".to_owned(),
            }),
        },
        decode: &support::decode,
    })
    .expect("reads");
    assert!(scene.has_skin());
    assert_eq!(scene.skins().len(), 1);
    assert_eq!(scene.skins()[0].joints, [0, 2]);
    assert_eq!(
        scene.skins()[0].bind_worlds[1],
        Mat4::from_translation(Vec3::new(1.0, 0.0, 0.0))
    );

    // Bind pose leaves vertices untouched.
    let bind_posed = scene.posed(&scene.skins()[0].bind_worlds);
    assert_eq!(bind_posed.draws[0].vertices, scene.draws[0].vertices);

    // Move joint 1 from (1,0,0) to (1,2,0) and rotate +90° around Z around (1,0,0).
    let j0 = Mat4::IDENTITY;
    let j1 = Mat4::from_translation(Vec3::new(1.0, 2.0, 0.0));
    let posed = scene.posed(&[j0, j1]);
    // v0 (100% joint 0) stays at (-1, -1, 0)
    assert_eq!(posed.draws[0].vertices[0].position, [-1.0, -1.0, 0.0]);
    // v1 (100% joint 1) moves by (0, +2, 0): (1, -1, 0) -> (1, 1, 0)
    assert_eq!(posed.draws[0].vertices[1].position, [1.0, 1.0, 0.0]);
    // v2 (50% j0, 50% j1) moves by (0, +1, 0): (1, 1, 0) -> (1, 2, 0)
    assert_eq!(posed.draws[0].vertices[2].position, [1.0, 2.0, 0.0]);
}
