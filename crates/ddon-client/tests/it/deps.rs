//! The resources a file names, read from synthetic files of each class.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::{Resource, Rest};
use ddon_client::deps::{
    EFFECT_FILE, Edge, Named, Need, Reading, Reference, ResourceKey, names_references, references,
};
use ddon_client::dti::ResPathId;
use ddon_client::material::{
    Material, MaterialInfo, Materials, State, StateBlock, StateKind, TextureData, TextureInfo,
    name_hash,
};
use ddon_client::model::ModelFile;
use ddon_client::shader::{CBUFFER, ConstantBuffer, Effect, Object, ObjectBody};
use ddon_client::{Layout, Text};
use rstest::rstest;

const MODEL: u32 = 0x58a1_5856;
const MATERIAL: u32 = 0x2749_c8a8;
const MONTAGE: u32 = 0x2de1_9f3e;
const TEXTURE: u32 = 0x241f_5deb;

/// A material file of `textures` (each a class and a path) whose one material's one state
/// samples the first through the effect file's object 2.
fn material_file(textures: &[(u32, &str)]) -> Vec<u8> {
    let materials = Materials {
        shader_version: 0,
        textures: textures
            .iter()
            .map(|&(dti, path)| TextureInfo {
                dti,
                data: TextureData::Path {
                    path: Text::from(path),
                    fill: vec![0; 64 - path.len() - 1],
                },
            })
            .collect(),
        materials: vec![MaterialInfo {
            dti: 0x7a11_6358,
            name: name_hash(b"body"),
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
                    handle: 2,
                }],
                constants: vec![],
            },
            animation: None,
        }],
    };
    Material::V34(materials)
        .write(Layout::Pc)
        .expect("the material file writes")
}

/// An effect file whose object 2 is named `tAlbedoMap`.
fn effect() -> Effect {
    Effect {
        shader_version: 0,
        objects: vec![
            None,
            None,
            Some(Object {
                name: Some(Text::from("tAlbedoMap")),
                sname: None,
                kind: CBUFFER,
                attr: 0,
                sindex: 0,
                index: 1,
                hash: 0,
                body: ObjectBody::ConstantBuffer(ConstantBuffer {
                    id: 0,
                    variables: Vec::new(),
                    initial_values: Vec::new(),
                }),
            }),
        ],
        string_pool: Vec::new(),
        fill: 0,
    }
}

fn texture(slot: &str, path: &str) -> Reference {
    Reference {
        edge: Edge::Texture {
            slot: slot.to_owned(),
        },
        key: ResourceKey::Path {
            type_id: TEXTURE,
            path: path.to_owned(),
        },
        need: Need::Required,
    }
}

#[rstest]
#[case::a_material_without_the_effect(MATERIAL, material_file(&[(TEXTURE, "a_BM"), (TEXTURE, "b_NM")]), false, vec![texture("object 2", "a_BM"), texture("table 2", "b_NM")])]
#[case::a_material_with_the_effect(MATERIAL, material_file(&[(TEXTURE, "a_BM"), (TEXTURE, "b_NM")]), true, vec![texture("tAlbedoMap", "a_BM"), texture("table 2", "b_NM")])]
#[case::a_material_of_no_texture(MATERIAL, material_file(&[]), true, vec![])]
#[case::a_texture_names_nothing(TEXTURE, b"any bytes".to_vec(), true, vec![])]
fn each_class_names_its_references(
    #[case] type_id: u32,
    #[case] bytes: Vec<u8>,
    #[case] with_effect: bool,
    #[case] expected: Vec<Reference>,
) {
    let effect = effect();
    let named = Named {
        type_id,
        path: "obj\\m01",
        bytes: &bytes,
    };
    let reading = Reading {
        layout: Layout::Pc,
        effect: with_effect.then_some(&effect),
        objects: None,
    };
    assert_eq!(
        references(&named, &reading).expect("the file reads"),
        expected
    );
}

#[rstest]
#[case::a_material_that_does_not_read(MATERIAL, b"not a material".to_vec(), "")]
#[case::a_model_that_does_not_read(MODEL, b"not a model".to_vec(), "")]
#[case::a_model_of_another_version(
    MODEL,
    ModelFile::Unknown { version: 0x99, bytes: Rest(vec![0; 64]) }.write(Layout::Pc).expect("it writes"),
    "rModel version 153 has no layout here"
)]
fn a_file_that_does_not_read_says_why(
    #[case] type_id: u32,
    #[case] bytes: Vec<u8>,
    #[case] why: &str,
) {
    let named = Named {
        type_id,
        path: "obj\\m01",
        bytes: &bytes,
    };
    let reading = Reading {
        layout: Layout::Pc,
        effect: None,
        objects: None,
    };
    let error = references(&named, &reading).expect_err("the file does not read");
    assert!(error.to_string().contains(why), "{error}");
}

#[rstest]
#[case::a_model(MODEL, true)]
#[case::a_material(MATERIAL, true)]
#[case::a_montage(MONTAGE, false)]
#[case::a_texture(TEXTURE, false)]
fn a_class_names_references_or_not(#[case] type_id: u32, #[case] names: bool) {
    assert_eq!(names_references(type_id), names);
}

#[rstest]
#[case::a_path(ResourceKey::Path { type_id: MATERIAL, path: "obj\\m01".to_owned() }, "obj\\m01.mrl")]
#[case::an_id(
    ResourceKey::Id(ResPathId(0x58a1_5856_b302_2ec9)),
    "rModel 0x58a15856b3022ec9"
)]
#[case::a_native_file(ResourceKey::File(EFFECT_FILE.to_owned()), "usershader/DDOShaderPackage.mfx")]
fn a_key_shows_its_path_and_class(#[case] key: ResourceKey, #[case] shown: &str) {
    assert_eq!(key.to_string(), shown);
}
