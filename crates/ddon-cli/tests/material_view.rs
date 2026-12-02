//! An rMaterial's document exported with an effect file: each material's states named beside
//! its values, a view the import ignores, so the file comes back byte for byte.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::document::{self, TextForm};
use ddon_client::catalog;
use ddon_client::core::{RelOffset, Resource, Rest};
use ddon_client::material::{
    Material, MaterialInfo, Materials, TextureData, TextureInfo, name_hash,
};
use ddon_client::shader::{ConstantBuffer, Effect, Kept, Object, ObjectBody, Variable};
use ddon_client::{Layout, Text};
use rstest::rstest;

fn object(name: &str, kind: u8, body: ObjectBody) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body,
    }
}

fn kept() -> ObjectBody {
    ObjectBody::Kept(Kept {
        layout: Layout::Pc,
        at: 0,
        annotation_num: 0,
        annotations: 0,
        bytes: vec![],
    })
}

/// 0 `$Globals` with `fShininess` at its first word, 1 `FAlbedo`, 2 `FAlbedoMap`,
/// 3 `tAlbedoMap`, 4 `TDDMaterialStdEstObj`.
fn effect() -> Effect {
    let shininess = Variable {
        name: Some(Text::from("fShininess")),
        attr: 0,
        ctype: 2,
        size: 1,
        type_info: 0,
        sname: None,
        sindex: 0,
        offset: 0,
        svalue: 0,
        annotations: vec![],
        initial_values: None,
    };
    let globals = ObjectBody::ConstantBuffer(ConstantBuffer {
        id: 0,
        variables: vec![shininess],
        initial_values: vec![0; 2],
    });
    Effect {
        shader_version: 0,
        objects: vec![
            object("$Globals", 0, globals),
            object("FAlbedo", 2, kept()),
            object("FAlbedoMap", 2, kept()),
            object("tAlbedoMap", 1, kept()),
            object("TDDMaterialStdEstObj", 7, kept()),
        ]
        .into_iter()
        .map(Some)
        .collect(),
        string_pool: vec![],
        fill: 0,
    }
}

/// A material file of one material whose states choose `FAlbedoMap`, set `tAlbedoMap` and
/// `$Globals` (`fShininess` 30) in a block of `bufsize` bytes.
fn file(bufsize: u32) -> Vec<u8> {
    let states: [[u32; 3]; 3] = [
        [0x0010_0010, 2, 1],
        [0x0010_0013, 1, 3],
        [0x0010_0011, 36, 0],
    ];
    let mut data: Vec<u8> = states
        .iter()
        .flatten()
        .flat_map(|word| word.to_le_bytes())
        .collect();
    data.extend([30.0f32, 1.0].iter().flat_map(|value| value.to_le_bytes()));
    let info = MaterialInfo {
        dti: 0x655a_905b,
        name: name_hash(b"body"),
        state_bufsize: bufsize,
        bsstate: 0,
        dsstate: 0,
        rsstate: 0,
        state_num: 3,
        reserved1: false,
        id: 0,
        fog: false,
        tangent: false,
        half_lambert: false,
        stencil_ref: 0,
        alphatest_ref: 120,
        polygon_offset: 0,
        alphatest: true,
        alphatest_func: 4,
        draw_pass: 0,
        layer_id: 0,
        deferred_lighting: false,
        blend_factor: [0.0; 4],
        animation_bufsize: 0,
        states: RelOffset(Some(0)),
        animation_list: RelOffset(None),
    };
    let materials = Materials {
        shader_version: 0,
        textures: vec![TextureInfo {
            dti: 0x241f_5deb,
            data: TextureData::Path {
                path: Text::from("obj\\a_NUKI"),
                fill: vec![0; 53],
            },
        }],
        materials: vec![info],
        data: Rest(data),
    };
    Material::V34(materials)
        .write(Layout::Pc)
        .expect("the file writes")
}

/// The document of `bytes` exported with `effect`, as JSON, checked against its schema, and
/// the file imported back from it in `form`.
fn exported(bytes: &[u8], effect: Option<&Effect>, form: TextForm) -> (serde_json::Value, Vec<u8>) {
    let format = catalog::by_class(Material::CLASS).expect("rMaterial is known");
    let json = document::export_named(
        format,
        bytes,
        Layout::Pc,
        TextForm::Json,
        "t.pixels",
        effect,
    )
    .expect("the file exports");
    let value: serde_json::Value = serde_json::from_slice(&json.document).expect("JSON");
    let schema = document::json_schemas()
        .remove(Material::CLASS)
        .expect("rMaterial's schema");
    let schema = jsonschema::validator_for(&schema).expect("the schema compiles");
    assert!(schema.is_valid(&value), "{value:#}");
    let text = document::export_named(format, bytes, Layout::Pc, form, "t.pixels", effect)
        .expect("the file exports");
    let back = document::import(&text.document, form, None, |_| Ok(vec![])).expect("it imports");
    (value, back.bytes)
}

#[rstest]
#[case::json(TextForm::Json)]
#[case::yaml(TextForm::Yaml)]
fn a_material_document_names_its_states_and_imports_back(#[case] form: TextForm) {
    let bytes = file(44);
    let (value, back) = exported(&bytes, Some(&effect()), form);
    let named = &value["named"][0]["named"];
    assert_eq!(named["functions"]["FAlbedo"], "FAlbedoMap");
    assert_eq!(named["textures"]["tAlbedoMap"]["path"], "obj\\a_NUKI");
    assert_eq!(named["constants"]["$Globals.fShininess"][0], 30.0);
    assert_eq!(named["class"]["named"]["class"], "nDraw::DDMrlStdEstObj");
    assert_eq!(back, bytes);
}

#[rstest]
#[case::without_an_effect_file(44, false, None)]
#[case::a_buffer_past_its_block(43, true, Some("a material's constant buffer"))]
fn a_material_document_without_a_named_view_or_refused_still_imports_back(
    #[case] bufsize: u32,
    #[case] with_effect: bool,
    #[case] refused: Option<&str>,
) {
    let bytes = file(bufsize);
    let effect = effect();
    let (value, back) = exported(&bytes, with_effect.then_some(&effect), TextForm::Json);
    match refused {
        None => assert!(value.get("named").is_none(), "{value:#}"),
        Some(what) => {
            let why = value["named"][0]["refused"].as_str().expect("a refusal");
            assert!(why.contains(what), "{why}");
        }
    }
    assert_eq!(back, bytes);
}
