//! `model export` through its public API: synthetic models, effect files, material files and
//! textures written with the schema, exported to glTF and read back through the glTF crate,
//! whose validation each document passes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::fixture::model as model_fixture;

use ddon_client::core::Resource;
use ddon_client::material::{
    MaterialInfo, Materials, State, StateBlock, StateKind, TextureData, TextureInfo, name_hash,
};
use ddon_client::model::vertex::Format;
use ddon_client::model::{Model, Primitive};
use ddon_client::shader::Effect;
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::{Layout, Text};
use ddon_export::model::{Container, Exported, Sidecar, Source, export};
use gltf::Semantic;
use gltf::accessor::{DataType, Dimensions};
use model_fixture::{Extra, MATERIAL, effect, element, extra, model};
use rstest::rstest;

/// The texture state's object in [`effect`].
const ALBEDO_OBJECT: u32 = 2;
/// A texture path the material names.
const ALBEDO: &str = "obj\\test\\body_BM";

/// A material file whose one material, named [`MATERIAL`], samples [`ALBEDO`] as its
/// `tAlbedoMap`.
fn materials() -> Materials {
    let mut fill = vec![0xcd; 64 - ALBEDO.len() - 1];
    fill.truncate(64 - ALBEDO.len() - 1);
    Materials {
        shader_version: 0,
        textures: vec![TextureInfo {
            dti: 0x241f_5deb,
            data: TextureData::Path {
                path: Text::from(ALBEDO),
                fill,
            },
        }],
        materials: vec![MaterialInfo {
            dti: 0x7a11_6358,
            name: name_hash(MATERIAL.as_bytes()),
            bsstate: 0,
            dsstate: 0,
            rsstate: 0,
            reserved1: false,
            id: 0,
            fog: false,
            tangent: false,
            half_lambert: false,
            stencil_ref: 0,
            alphatest_ref: 0,
            polygon_offset: 0,
            alphatest: false,
            alphatest_func: 0,
            draw_pass: 0,
            layer_id: 0,
            deferred_lighting: false,
            blend_factor: [1.0; 4],
            states: StateBlock {
                states: vec![State {
                    kind: StateKind::Texture,
                    group: 0,
                    index: 0,
                    value: 1,
                    handle: ALBEDO_OBJECT,
                }],
                constants: vec![],
            },
            animation: None,
        }],
    }
}

/// A 4×4 BC1 texture of one colour.
fn texture() -> Vec<u8> {
    let header = Header {
        attr: 0,
        prebias: 0,
        kind: 2,
        level_count: 1,
        width: 4,
        height: 4,
        array_count: 1,
        format: 19,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    };
    let image = Image {
        header,
        sh_factor: None,
        subresources: vec![vec![0x00, 0xf8, 0x00, 0xf8, 0, 0, 0, 0]],
    };
    Texture::V209d(image)
        .write(Layout::Pc)
        .expect("the texture writes")
}

/// The model exported, with `materials` and a texture store that holds [`ALBEDO`] when
/// `textures` says so.
fn exported(
    model: &Model,
    effect: &Effect,
    materials: Option<&Materials>,
    textures: bool,
) -> Exported {
    let texture = move |path: &str| {
        if textures && path == ALBEDO {
            ddon_export::model::TextureLookup::from(Ok(texture()))
        } else {
            ddon_export::model::TextureLookup::from(Err(format!("no {path}.tex")))
        }
    };
    let source = Source {
        model,
        layout: Layout::Pc,
        effect,
        materials,
        texture: &texture,
    };
    export(&source, Container::Glb, "test").expect("the model exports")
}

/// The document of `exported`, through the glTF crate's validation.
fn document(exported: &Exported) -> gltf::Gltf {
    gltf::Gltf::from_slice(&exported.document).expect("the document validates")
}

/// Each attribute of the first primitive: its semantic, type, width and normalisation.
fn attributes(gltf: &gltf::Gltf) -> Vec<(Semantic, DataType, Dimensions, bool)> {
    let mesh = gltf.meshes().next().expect("a mesh");
    let primitive = mesh.primitives().next().expect("a primitive");
    primitive
        .attributes()
        .map(|(semantic, accessor)| {
            (
                semantic,
                accessor.data_type(),
                accessor.dimensions(),
                accessor.normalized(),
            )
        })
        .collect()
}

#[rstest]
#[case::position_f32(extra(vec![], &[]), Semantic::Positions, DataType::F32, Dimensions::Vec3, false)]
#[case::normal_packed(
    extra(vec![element("Normal", 0, Format::Scmp3N, 1, 12)], &[0xff, 0xfd, 0xf7, 0xff]),
    Semantic::Normals, DataType::F32, Dimensions::Vec3, false
)]
#[case::normal_s8n(
    extra(vec![element("Normal", 0, Format::S8N, 3, 12)], &[127, 127, 254, 0]),
    Semantic::Normals, DataType::F32, Dimensions::Vec3, false
)]
#[case::tangent_s8n(
    extra(vec![element("Tangent", 0, Format::S8N, 4, 12)], &[254, 127, 127, 0]),
    Semantic::Tangents, DataType::F32, Dimensions::Vec4, false
)]
#[case::texcoord_f16(
    extra(vec![element("TexCoord", 0, Format::F16, 2, 12)], &[0, 0x38, 0, 0x3c]),
    Semantic::TexCoords(0), DataType::F32, Dimensions::Vec2, false
)]
#[case::a_lone_second_set_is_the_first(
    extra(vec![element("TexCoord", 1, Format::F16, 2, 12)], &[0, 0x38, 0, 0x3c]),
    Semantic::TexCoords(0), DataType::F32, Dimensions::Vec2, false
)]
#[case::colour_u8nl_and_alpha(
    extra(
        vec![element("VertexColor", 0, Format::U8NL, 3, 12), element("VertexAlpha", 0, Format::U8N, 1, 15)],
        &[10, 20, 30, 255],
    ),
    Semantic::Colors(0), DataType::U8, Dimensions::Vec4, true
)]
#[case::colour_color4n(
    extra(vec![element("VertexColor", 0, Format::Color4N, 1, 12)], &[1, 2, 3, 4]),
    Semantic::Colors(0), DataType::U8, Dimensions::Vec4, true
)]
#[case::colour_f32(
    extra(vec![element("Color", 0, Format::F32, 1, 12)], &[0, 0, 0x80, 0x3f]),
    Semantic::Colors(0), DataType::F32, Dimensions::Vec4, false
)]
#[case::occlusion_u8n(
    extra(vec![element("Occlusion", 0, Format::U8N, 1, 12)], &[128, 0, 0, 0]),
    Semantic::Extras("OCCLUSION".to_owned()), DataType::F32, Dimensions::Scalar, false
)]
fn each_format_family_goes_to_its_accessor_type(
    #[case] extra: Extra,
    #[case] semantic: Semantic,
    #[case] data_type: DataType,
    #[case] dimensions: Dimensions,
    #[case] normalised: bool,
) {
    let gltf = document(&exported(&model(&extra, 0), &effect(&extra), None, false));
    let found = attributes(&gltf);
    assert!(
        found.contains(&(semantic.clone(), data_type, dimensions, normalised)),
        "{semantic:?} in {found:?}"
    );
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

#[rstest]
#[case::skinned(skinned(), 2, Some(2))]
#[case::unskinned(extra(vec![], &[]), 0, None)]
fn a_skinned_model_has_a_skin_of_its_joints(
    #[case] extra: Extra,
    #[case] joints: u8,
    #[case] skin: Option<usize>,
) {
    let gltf = document(&exported(
        &model(&extra, joints),
        &effect(&extra),
        None,
        false,
    ));
    let found = gltf.skins().next().map(|skin| skin.joints().count());
    assert_eq!(found, skin);
    let primitive_node = gltf
        .nodes()
        .find(|node| node.mesh().is_some())
        .expect("a mesh node");
    assert_eq!(primitive_node.skin().is_some(), skin.is_some());
    let has_joints = attributes(&gltf).iter().any(|(semantic, data_type, ..)| {
        *semantic == Semantic::Joints(0) && *data_type == DataType::U8
    });
    assert_eq!(has_joints, skin.is_some());
}

#[rstest]
#[case::no_material_file(None, false, None, None)]
#[case::a_texture(Some(materials()), true, Some("test.body_BM.png"), None)]
#[case::a_missing_texture(Some(materials()), false, None, Some("no obj\\test\\body_BM.tex"))]
fn a_material_gives_its_textures_or_says_why_not(
    #[case] materials: Option<Materials>,
    #[case] textures: bool,
    #[case] file: Option<&str>,
    #[case] missing: Option<&str>,
) {
    let extra = extra(
        vec![element("TexCoord", 0, Format::F16, 2, 12)],
        &[0, 0x38, 0, 0x3c],
    );
    let exported = exported(
        &model(&extra, 0),
        &effect(&extra),
        materials.as_ref(),
        textures,
    );
    let gltf = document(&exported);
    let material = &exported.sidecar.materials[0];
    assert_eq!(material.name, MATERIAL);
    assert_eq!(material.material, materials.as_ref().map(|_| 0));
    let texture = material.textures.first();
    assert_eq!(texture.and_then(|texture| texture.file.as_deref()), file);
    assert_eq!(
        texture.and_then(|texture| texture.missing.as_deref()),
        missing
    );
    if materials.is_some() {
        assert_eq!(
            texture.map(|texture| texture.slot.as_str()),
            Some("tAlbedoMap")
        );
    }
    let base_colour = gltf
        .materials()
        .next()
        .and_then(|material| material.pbr_metallic_roughness().base_color_texture())
        .and_then(|info| match info.texture().source().source() {
            gltf::image::Source::Uri { uri, .. } => Some(uri.to_owned()),
            gltf::image::Source::View { .. } => None,
        });
    assert_eq!(base_colour.as_deref(), file);
    let images: Vec<&str> = exported
        .images
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(images, file.into_iter().collect::<Vec<_>>());
}

#[rstest]
#[case::unskinned(extra(vec![], &[]), 0, None)]
#[case::skinned_with_a_material_file(skinned(), 2, Some(materials()))]
fn the_sidecar_round_trips_through_serde(
    #[case] extra: Extra,
    #[case] joints: u8,
    #[case] materials: Option<Materials>,
) {
    let model = model(&extra, joints);
    let exported = exported(&model, &effect(&extra), materials.as_ref(), false);
    let json = serde_json::to_string(&exported.sidecar).expect("the sidecar writes");
    let back: Sidecar = serde_json::from_str(&json).expect("the sidecar reads");
    assert_eq!(back, exported.sidecar);
    assert_eq!(back.model.joints, model.joints);
    assert_eq!(back.model.primitives, model.primitives);
    assert!(back.model.vertices.is_empty() && back.model.indices.is_empty());
    let attributes: Vec<Option<&str>> = back.primitives[0]
        .elements
        .iter()
        .map(|element| element.attribute.as_deref())
        .collect();
    let expected = if joints == 0 {
        vec![Some("POSITION")]
    } else {
        vec![Some("POSITION"), Some("_JOINT"), Some("_WEIGHT")]
    };
    assert_eq!(attributes, expected);
}

#[test]
fn an_element_sharing_another_elements_bytes_gives_no_attribute() {
    let extra = extra(
        vec![
            element("TexCoord", 0, Format::F16, 2, 12),
            element("UV_Primary", 0, Format::F16, 2, 12),
        ],
        &[0, 0x38, 0, 0x3c],
    );
    let exported = exported(&model(&extra, 0), &effect(&extra), None, false);
    let attributes: Vec<Option<&str>> = exported.sidecar.primitives[0]
        .elements
        .iter()
        .map(|element| element.attribute.as_deref())
        .collect();
    assert_eq!(attributes, [Some("POSITION"), Some("TEXCOORD_0"), None]);
}

#[rstest]
#[case::an_unknown_topology(|primitive: &mut Primitive| primitive.topology = 9, "topology 9 has no glTF mode")]
#[case::an_index_past_the_vertices(|primitive: &mut Primitive| primitive.vertex_num = 2, "index 2 names no vertex of the primitive's 2")]
fn a_primitive_that_cannot_be_exported_says_why(
    #[case] change: fn(&mut Primitive),
    #[case] why: &str,
) {
    let extra = extra(vec![], &[]);
    let mut model = model(&extra, 0);
    change(&mut model.primitives[0]);
    let exported = exported(&model, &effect(&extra), None, false);
    document(&exported);
    assert_eq!(exported.sidecar.primitives[0].refused.as_deref(), Some(why));
}

#[rstest]
#[case::an_infinite_texture_coordinate(
    extra(vec![element("TexCoord", 0, Format::F16, 2, 12)], &[0, 0xfc, 0, 0x3c]),
    "TEXCOORD_0",
    vec![0xff80_0000, 0x3f80_0000],
)]
#[case::a_normal_of_no_length(
    extra(vec![element("Normal", 0, Format::S8N, 3, 12)], &[127, 127, 127, 0]),
    "NORMAL",
    vec![0, 0, 0],
)]
fn a_value_gltf_cannot_hold_is_kept_in_the_sidecar(
    #[case] extra: Extra,
    #[case] attribute: &str,
    #[case] bits: Vec<u32>,
) {
    let exported = exported(&model(&extra, 0), &effect(&extra), None, false);
    document(&exported);
    let replaced = &exported.sidecar.primitives[0].replaced[attribute];
    assert_eq!(replaced.len(), 3);
    assert_eq!(replaced[0].bits, bits);
}

#[test]
fn a_joint_named_twice_is_one_influence_with_both_weights() {
    let extra = extra(
        vec![
            element("Joint", 0, Format::U8, 4, 12),
            element("Weight", 0, Format::U8N, 4, 16),
        ],
        &[1, 1, 0, 0, 51, 51, 0, 0],
    );
    let model = model(&extra, 2);
    let exported = exported(&model, &effect(&extra), None, false);
    let gltf = document(&exported);
    let blob = gltf.blob.as_deref().expect("a buffer");
    let primitive = gltf
        .meshes()
        .next()
        .expect("a mesh")
        .primitives()
        .next()
        .expect("a primitive");
    let reader = primitive.reader(|_| Some(blob));
    let joints: Vec<[u16; 4]> = reader.read_joints(0).expect("joints").into_u16().collect();
    let weights: Vec<[f32; 4]> = reader
        .read_weights(0)
        .expect("weights")
        .into_f32()
        .collect();
    assert_eq!(joints[0], [1, 0, 0, 0]);
    assert_eq!(weights[0], [1.0, 0.0, 0.0, 0.0]);
}
