//! `model export` decides a skin's inverse bind matrices, a material's alpha and which
//! primitives a scene draws from the model's own data: synthetic models exported to glTF, read
//! back through the glTF crate, and imported again with their sidecar.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod model_fixture;

use ddon_cli::model::{Container, Exported, Hidden, ImportSource, Source, export, import};
use ddon_client::Layout;
use ddon_client::core::{RelOffset, Resource, Rest};
use ddon_client::material::{MaterialInfo, Materials, name_hash};
use ddon_client::model::{Model, ModelFile};
use ddon_client::shader::{Effect, Kept, Object, ObjectBody};
use gltf::material::AlphaMode;
use model_fixture::{MATERIAL, effect, extra, model};
use rstest::rstest;

type Matrix = [f32; 16];

const IDENTITY: Matrix = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

/// `a · b`, column-major.
fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    let mut product = [0.0; 16];
    for column in 0..4 {
        for row in 0..4 {
            product[column * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[column * 4 + k]).sum();
        }
    }
    product
}

/// A translation, column-major.
fn translation(by: [f32; 3]) -> Matrix {
    let mut matrix = IDENTITY;
    matrix[12..15].copy_from_slice(&by);
    matrix
}

/// A matrix of four columns as 16 values.
fn flat(columns: [[f32; 4]; 4]) -> Matrix {
    let mut flat = [0.0; 16];
    for (to, from) in flat.iter_mut().zip(columns.into_iter().flatten()) {
        *to = from;
    }
    flat
}

/// A model of three joints in a chain, each moved from its parent, its box `bounding_box`,
/// each joint's inverse matrix stored as the model stores it: `inv(W) · T(min) · S(scale)`.
fn skinned(bounding_box: [f32; 8]) -> Model {
    let mut model = model(&extra(Vec::new(), &[]), 3);
    model.bounding_box = bounding_box;
    let quantisation = model.quantisation();
    let mut world = IDENTITY;
    for (index, joint) in model.joints.iter_mut().enumerate() {
        let step = f32::from(u8::try_from(index).expect("a joint")) + 1.0;
        joint.local = translation([step, -2.0 * step, 0.5]);
        world = multiply(&world, &joint.local);
        // inv(W) of a translation is the opposite translation.
        let inverse = translation([-world[12], -world[13], -world[14]]);
        let mut scaled = multiply(&inverse, &translation(quantisation.offset));
        for value in &mut scaled[..12] {
            *value *= quantisation.scale;
        }
        joint.inverse = scaled;
    }
    model
}

fn exported(model: &Model, effect: &Effect, materials: Option<&Materials>) -> Exported {
    let no_texture =
        |path: &str| ddon_cli::model::TextureLookup::from(Err(format!("no {path}.tex")));
    let source = Source {
        model,
        layout: Layout::Pc,
        effect,
        materials,
        texture: &no_texture,
    };
    export(&source, Container::Glb, "test").expect("the model exports")
}

/// The model imported back from its export, and written.
fn round_trip(effect: &Effect, exported: &Exported) -> Vec<u8> {
    let no_buffer = |uri: &str| Err(format!("no {uri}"));
    let imported = import(&ImportSource {
        document: &exported.document,
        sidecar: &exported.sidecar,
        effect,
        buffer: &no_buffer,
    })
    .expect("the model imports");
    ModelFile::V210(imported.model)
        .write(Layout::Pc)
        .expect("the model writes")
}

#[rstest]
#[case::unit([0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0])]
#[case::scaled([0.0, 0.0, 0.0, 0.0, 250.0, 100.0, 40.0, 0.0])]
#[case::offset([-120.5, -3.25, -60.0, 0.0, 80.0, 190.0, 15.0, 0.0])]
fn every_joint_s_world_times_its_inverse_bind_matrix_is_the_identity(
    #[case] bounding_box: [f32; 8],
) {
    let model = skinned(bounding_box);
    let layouts = effect(&extra(Vec::new(), &[]));
    let exported = exported(&model, &layouts, None);
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    let blob = gltf.blob.as_deref();
    let skin = gltf.document.skins().next().expect("a skin");
    let inverse: Vec<Matrix> = skin
        .reader(|_| blob)
        .read_inverse_bind_matrices()
        .expect("inverse bind matrices")
        .map(flat)
        .collect();
    let mut world = IDENTITY;
    for (joint, inverse) in skin.joints().zip(&inverse) {
        world = multiply(&world, &flat(joint.transform().matrix()));
        let product = multiply(&world, inverse);
        for (at, value) in product.iter().enumerate() {
            assert!((value - IDENTITY[at]).abs() < 1e-4, "{product:?}");
        }
    }
    let original = ModelFile::V210(model.clone())
        .write(Layout::Pc)
        .expect("the model writes");
    assert_eq!(round_trip(&layouts, &exported), original);
}

/// An effect file of [`effect`]'s objects and a blend state at object 3 whose
/// `nDraw::BLEND_DESC` blends the first render target or not.
fn effect_with_blend(blending: bool) -> Effect {
    let mut layouts = effect(&extra(Vec::new(), &[]));
    let mut desc = vec![0u8; 16];
    desc[0] = if blending { 0x02 } else { 0x00 };
    desc[1] = 0x02;
    layouts.objects.push(Some(Object {
        name: Some(ddon_client::Text::from("BSTest")),
        sname: None,
        kind: 4,
        attr: 0,
        sindex: 0,
        index: 3,
        hash: 0,
        body: ObjectBody::Kept(Kept {
            layout: Layout::Pc,
            at: 0,
            annotation_num: 0,
            annotations: 0,
            bytes: desc,
        }),
    }));
    layouts
}

/// `nDraw::COMPARISON_FUNC`'s `EQUAL`, `GREATER`, `GREATER_EQUAL` and `ALWAYS`.
const EQUAL: u8 = 2;
const GREATER: u8 = 4;
const GREATER_EQUAL: u8 = 6;
const ALWAYS: u8 = 7;

/// A material's alpha test: its function and reference.
#[derive(Clone, Copy)]
struct AlphaTest {
    func: u8,
    reference: u8,
}

/// A material file of one material named [`MATERIAL`] with no states, its alpha test and
/// blend state as given.
fn materials(alphatest: Option<AlphaTest>, bsstate: u32) -> Materials {
    Materials {
        shader_version: 0,
        textures: Vec::new(),
        materials: vec![MaterialInfo {
            dti: 0x7a11_6358,
            name: name_hash(MATERIAL.as_bytes()),
            state_bufsize: 0,
            bsstate,
            dsstate: 0,
            rsstate: 0,
            state_num: 0,
            reserved1: false,
            id: 0,
            fog: false,
            tangent: false,
            half_lambert: false,
            stencil_ref: 0,
            alphatest_ref: alphatest.map_or(0, |test| test.reference),
            polygon_offset: 0,
            alphatest: alphatest.is_some(),
            alphatest_func: alphatest.map_or(0, |test| test.func),
            draw_pass: 0,
            layer_id: 0,
            deferred_lighting: false,
            blend_factor: [1.0; 4],
            animation_bufsize: 0,
            states: RelOffset(None),
            animation_list: RelOffset(None),
        }],
        data: Rest(Vec::new()),
    }
}

#[rstest]
#[case::none(None, false, AlphaMode::Opaque, None, None)]
#[case::blend(None, true, AlphaMode::Blend, None, None)]
#[case::ref_0_with_blending(
    Some(AlphaTest { func: GREATER, reference: 0 }), true, AlphaMode::Blend, None, None
)]
#[case::ref_0_without_blending(
    Some(AlphaTest { func: GREATER, reference: 0 }), false, AlphaMode::Mask, Some(1.0 / 255.0), None
)]
#[case::ref_120_greater(
    Some(AlphaTest { func: GREATER, reference: 120 }), false, AlphaMode::Mask, Some(121.0 / 255.0), None
)]
#[case::ref_255_greater(
    Some(AlphaTest { func: GREATER, reference: 255 }), false, AlphaMode::Mask, Some(256.0 / 255.0), None
)]
#[case::ref_120_greater_equal(
    Some(AlphaTest { func: GREATER_EQUAL, reference: 120 }), false, AlphaMode::Mask, Some(120.0 / 255.0), None
)]
#[case::always(Some(AlphaTest { func: ALWAYS, reference: 120 }), false, AlphaMode::Opaque, None, None)]
#[case::a_function_with_no_gltf_mode(
    Some(AlphaTest { func: EQUAL, reference: 120 }),
    false,
    AlphaMode::Opaque,
    None,
    Some("alphatest_func 2 (alphatest_ref 120) has no glTF alpha mode: drawn opaque")
)]
fn a_material_s_alpha_follows_its_blend_state_then_its_alpha_test(
    #[case] alphatest: Option<AlphaTest>,
    #[case] blending: bool,
    #[case] mode: AlphaMode,
    #[case] cutoff: Option<f32>,
    #[case] warning: Option<&str>,
) {
    let model = model(&extra(Vec::new(), &[]), 0);
    let layouts = effect_with_blend(blending);
    let materials = materials(alphatest, 3);
    let exported = exported(&model, &layouts, Some(&materials));
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    let material = gltf.document.materials().next().expect("a material");
    assert_eq!(material.alpha_mode(), mode);
    assert_eq!(material.alpha_cutoff(), cutoff);
    assert_eq!(material.pbr_metallic_roughness().metallic_factor(), 0.0);
    assert_eq!(
        exported.sidecar.materials[0].alpha_warning.as_deref(),
        warning
    );
    let extras = material.extras().as_ref().expect("the material's extras");
    let kept: serde_json::Value = serde_json::from_str(extras.get()).expect("JSON extras");
    let expected = alphatest.map(
        |test| serde_json::json!({"alphatest_func": test.func, "alphatest_ref": test.reference}),
    );
    assert_eq!(kept.get("alphatest").cloned(), expected);
}

#[rstest]
#[case::drawn(1, 0xff, None)]
#[case::shadow_caster(0xe6c8, 0xff, Some(Hidden::NotInDefaultPass))]
#[case::no_pass(0, 0xff, Some(Hidden::NotInDefaultPass))]
#[case::lower_lod(1, 0x0e, Some(Hidden::LowerLod))]
fn a_primitive_the_normal_view_does_not_draw_has_no_node_and_imports_back(
    #[case] draw_mode: u16,
    #[case] lod: u8,
    #[case] hidden: Option<Hidden>,
) {
    let mut model = model(&extra(Vec::new(), &[]), 0);
    model.primitives[0].draw_mode = draw_mode;
    model.primitives[0].lod = lod;
    let layouts = effect(&extra(Vec::new(), &[]));
    let exported = exported(&model, &layouts, None);
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    let drawn = gltf.document.nodes().any(|node| node.mesh().is_some());
    assert_eq!(drawn, hidden.is_none());
    assert_eq!(gltf.document.meshes().count(), 1);
    assert_eq!(exported.sidecar.primitives[0].hidden, hidden);
    let original = ModelFile::V210(model.clone())
        .write(Layout::Pc)
        .expect("the model writes");
    assert_eq!(round_trip(&layouts, &exported), original);
}
