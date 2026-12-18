//! `model export` decides a skin's inverse bind matrices, a material's alpha and which
//! primitives a scene draws from the model's own data: synthetic models exported to glTF, read
//! back through the glTF crate, and imported again with their sidecar.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::fixture::model as model_fixture;

use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::material::{MaterialInfo, Materials, State, StateBlock, StateKind, name_hash};
use ddon_client::model::{Model, ModelFile};
use ddon_client::shader::{
    self, BlendDesc, ConstantBuffer, DepthStencilDesc, Effect, HANDLE_ID_SHIFT, Object, ObjectBody,
    Variable, object_id,
};
use ddon_export::model::{Container, Exported, Hidden, ImportSource, Source, export, import};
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
    let no_texture = |path: &str| {
        ddon_export::model::TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(
            format!("no {path}.tex"),
        )))
    };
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
    let no_buffer = |uri: &str| {
        Err(ddon_export::gltf_builder::BufferError::Missing(format!(
            "no {uri}"
        )))
    };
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

/// `BSBlendAlpha`'s `nDraw::BLEND_DESC`: source alpha over the destination.
const OVER: [u8; 16] = [2, 8, 10, 0, 1, 0, 0, 0, 15, 15, 15, 15, 15, 15, 15, 15];
/// `BSSolid`'s: no blend.
const SOLID: [u8; 16] = [0, 2, 0, 0, 1, 0, 0, 0, 15, 15, 15, 15, 15, 15, 15, 15];
/// `BSAddAlpha`'s: source alpha added to the destination.
const ADD: [u8; 16] = [2, 8, 2, 0, 1, 0, 0, 0, 15, 15, 15, 15, 15, 15, 15, 15];
/// `BSSolidEx`'s: a blend that writes the source as it is.
const SOURCE: [u8; 16] = [2, 2, 0, 0, 0, 0, 0, 0, 15, 15, 15, 15, 15, 15, 15, 15];
/// `DSZTest`'s `nDraw::DEPTHSTENCIL_DESC`: the depth test `LESS_EQUAL`, no depth write.
const Z_TEST: [u8; 8] = [0x8d, 0xff, 0x7f, 0, 0x70, 0, 0x70, 0];

/// The blend state's name and object index in [`effect_with_states`].
const BLEND: (&str, u32) = ("BSTest", 3);
/// The depth state's.
const DEPTH: (&str, u32) = ("DSZTest", 4);
/// The material constant buffer's.
const CB_MATERIAL: (&str, u32) = ("CBMaterial", 5);

/// The handle of the object `name` at `index`.
fn handle((name, index): (&str, u32)) -> u32 {
    object_id(name.as_bytes()) << HANDLE_ID_SHIFT | index
}

/// An effect file of [`effect`]'s objects, then the blend state `desc` ([`BLEND`]), `DSZTest`
/// ([`DEPTH`]) and `CBMaterial` with `fTransparency` ([`CB_MATERIAL`]).
fn effect_with_states(desc: [u8; 16]) -> Effect {
    let mut layouts = effect(&extra(Vec::new(), &[]));
    let object = |name: &str, kind, body| {
        Some(Object {
            name: Some(ddon_client::Text::from(name)),
            sname: None,
            kind,
            attr: 0,
            sindex: 0,
            index: 0,
            hash: 0,
            body,
        })
    };
    let blend = BlendDesc::read(&desc, Layout::Pc).expect("the blend desc reads");
    let depth = DepthStencilDesc::read(&Z_TEST).expect("the depth desc reads");
    let transparency = Variable {
        name: Some(ddon_client::Text::from("fTransparency")),
        attr: 0,
        ctype: 2,
        size: 1,
        type_info: 0,
        sname: None,
        sindex: 0,
        offset: 0,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    };
    layouts.objects.extend([
        object(BLEND.0, shader::BLEND, ObjectBody::Blend(blend)),
        object(
            DEPTH.0,
            shader::DEPTHSTENCIL,
            ObjectBody::DepthStencil(depth),
        ),
        object(
            CB_MATERIAL.0,
            shader::CBUFFER,
            ObjectBody::ConstantBuffer(ConstantBuffer {
                id: 0,
                variables: vec![transparency],
                initial_values: vec![0],
            }),
        ),
    ]);
    layouts
}

/// `nDraw::COMPARISON_FUNC`'s `EQUAL`, `GREATER`, `GREATER_EQUAL` and `ALWAYS`.
const EQUAL: u8 = 2;
const GREATER: u8 = 4;
const GREATER_EQUAL: u8 = 6;
const ALWAYS: u8 = 7;
/// `nDraw::PASS_TYPE`'s `PASS_OVERLAP`.
const PASS_OVERLAP: u8 = 15;

/// A material's alpha test: its function and reference.
#[derive(Clone, Copy)]
struct AlphaTest {
    func: u8,
    reference: u8,
}

/// A material file of one material named [`MATERIAL`] drawn in `PASS_OVERLAP` with `DSZTest`,
/// its alpha test and blend state as given, and one state: `CBMaterial` with `fTransparency`
/// `transparency`.
fn materials(alphatest: Option<AlphaTest>, bsstate: u32, transparency: f32) -> Materials {
    let states = StateBlock {
        states: vec![State {
            kind: StateKind::ConstantBuffer,
            group: 0,
            index: 0,
            value: 16,
            handle: handle(CB_MATERIAL),
        }],
        constants: vec![transparency.to_bits()],
    };
    Materials {
        shader_version: 0,
        textures: Vec::new(),
        materials: vec![MaterialInfo {
            dti: 0x7a11_6358,
            name: name_hash(MATERIAL.as_bytes()),
            bsstate,
            dsstate: handle(DEPTH),
            rsstate: 0,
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
            draw_pass: PASS_OVERLAP,
            layer_id: 0,
            deferred_lighting: false,
            blend_factor: [1.0; 4],
            states,
            animation: None,
        }],
    }
}

/// The blend state a material's `bsstate` names in the effect file.
#[derive(Clone, Copy)]
enum Bsstate {
    /// The effect file's blend state, of these bytes.
    Named([u8; 16]),
    /// A handle whose id no object has.
    Unresolved,
}

/// The sidecar's not-applied entry of `BSAddAlpha`.
const ADDITIVE: &str = "blend state BSTest: SrcAlpha · source Add One · destination has no glTF \
                        alpha mode, so the alpha test decides the alpha mode";
/// The warning of a handle no object has.
fn unresolved() -> String {
    format!(
        "bsstate {:#010x}: a state handle: no object of the effect file has its id: \
         its blend is not applied",
        handle(("BSNone", 3))
    )
}

#[rstest]
#[case::solid(None, Bsstate::Named(SOLID), AlphaMode::Opaque, None, None, None)]
#[case::over(None, Bsstate::Named(OVER), AlphaMode::Blend, None, None, None)]
#[case::writing_the_source(None, Bsstate::Named(SOURCE), AlphaMode::Opaque, None, None, None)]
#[case::ref_0_over(
    Some(AlphaTest { func: GREATER, reference: 0 }), Bsstate::Named(OVER), AlphaMode::Blend, None, None, None
)]
#[case::ref_0_solid(
    Some(AlphaTest { func: GREATER, reference: 0 }), Bsstate::Named(SOLID), AlphaMode::Mask, Some(1.0 / 255.0), None, None
)]
#[case::ref_0_additive(
    Some(AlphaTest { func: GREATER, reference: 0 }), Bsstate::Named(ADD), AlphaMode::Mask, Some(1.0 / 255.0), None, Some(ADDITIVE)
)]
#[case::additive_without_a_test(
    None,
    Bsstate::Named(ADD),
    AlphaMode::Opaque,
    None,
    None,
    Some(ADDITIVE)
)]
#[case::ref_0_unresolved(
    Some(AlphaTest { func: GREATER, reference: 0 }), Bsstate::Unresolved, AlphaMode::Mask, Some(1.0 / 255.0), Some(unresolved()), None
)]
#[case::ref_120_greater(
    Some(AlphaTest { func: GREATER, reference: 120 }), Bsstate::Named(SOLID), AlphaMode::Mask, Some(121.0 / 255.0), None, None
)]
#[case::ref_255_greater(
    Some(AlphaTest { func: GREATER, reference: 255 }), Bsstate::Named(SOLID), AlphaMode::Mask, Some(256.0 / 255.0), None, None
)]
#[case::ref_120_greater_equal(
    Some(AlphaTest { func: GREATER_EQUAL, reference: 120 }), Bsstate::Named(SOLID), AlphaMode::Mask, Some(120.0 / 255.0), None, None
)]
#[case::always(
    Some(AlphaTest { func: ALWAYS, reference: 120 }), Bsstate::Named(SOLID), AlphaMode::Opaque, None, None, None
)]
#[case::a_function_with_no_gltf_mode(
    Some(AlphaTest { func: EQUAL, reference: 120 }),
    Bsstate::Named(SOLID),
    AlphaMode::Opaque,
    None,
    Some("alphatest_func 2 (alphatest_ref 120) has no glTF alpha mode: drawn opaque".to_owned()),
    None
)]
#[case::unresolved_and_a_function_with_no_gltf_mode(
    Some(AlphaTest { func: EQUAL, reference: 120 }),
    Bsstate::Unresolved,
    AlphaMode::Opaque,
    None,
    Some(format!(
        "{}; alphatest_func 2 (alphatest_ref 120) has no glTF alpha mode: drawn opaque",
        unresolved()
    )),
    None
)]
fn a_material_s_alpha_follows_its_blend_state_then_its_alpha_test(
    #[case] alphatest: Option<AlphaTest>,
    #[case] bsstate: Bsstate,
    #[case] mode: AlphaMode,
    #[case] cutoff: Option<f32>,
    #[case] warning: Option<String>,
    #[case] not_applied: Option<&str>,
) {
    let model = model(&extra(Vec::new(), &[]), 0);
    let (desc, bsstate) = match bsstate {
        Bsstate::Named(desc) => (desc, handle(BLEND)),
        Bsstate::Unresolved => (SOLID, handle(("BSNone", 3))),
    };
    let layouts = effect_with_states(desc);
    let materials = materials(alphatest, bsstate, 1.0);
    let exported = exported(&model, &layouts, Some(&materials));
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    let material = gltf.document.materials().next().expect("a material");
    assert_eq!(material.alpha_mode(), mode);
    assert_eq!(material.alpha_cutoff(), cutoff);
    assert_eq!(material.pbr_metallic_roughness().metallic_factor(), 0.0);
    let sidecar = &exported.sidecar.materials[0];
    assert_eq!(sidecar.alpha_warning, warning);
    let expected: Vec<String> = not_applied.into_iter().map(str::to_owned).collect();
    assert_eq!(sidecar.not_applied, expected);
    let extras = material.extras().as_ref().expect("the material's extras");
    let kept: serde_json::Value = serde_json::from_str(extras.get()).expect("JSON extras");
    let expected = alphatest.map(
        |test| serde_json::json!({"alphatest_func": test.func, "alphatest_ref": test.reference}),
    );
    assert_eq!(kept.get("alphatest").cloned(), expected);
    assert_eq!(
        kept["ddon"]["not_applied"].as_array().map_or(0, Vec::len),
        sidecar.not_applied.len()
    );
}

#[rstest]
#[case::over(
    OVER,
    serde_json::json!({
        "state": "BSTest",
        "color": {"src": "SrcAlpha", "dest": "OneMinusSrcAlpha", "op": "Add"},
        "alpha": {"src": "SrcAlpha", "dest": "OneMinusSrcAlpha", "op": "Add"},
    })
)]
#[case::solid(SOLID, serde_json::json!({"state": "BSTest"}))]
fn a_material_s_draw_pass_and_states_are_in_its_extras(
    #[case] desc: [u8; 16],
    #[case] blend: serde_json::Value,
) {
    let model = model(&extra(Vec::new(), &[]), 0);
    let layouts = effect_with_states(desc);
    let materials = materials(None, handle(BLEND), 1.0);
    let exported = exported(&model, &layouts, Some(&materials));
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    let material = gltf.document.materials().next().expect("a material");
    let extras = material.extras().as_ref().expect("the material's extras");
    let kept: serde_json::Value = serde_json::from_str(extras.get()).expect("JSON extras");
    assert_eq!(
        kept["draw"],
        serde_json::json!({
            "draw_pass": 15,
            "pass": "PASS_OVERLAP",
            "blend": blend,
            "depth": {"state": "DSZTest", "test": "LessEqual", "write": false},
        })
    );
}

#[rstest]
#[case::opaque(1.0)]
#[case::half(0.5)]
#[case::clear(0.0)]
fn a_material_s_transparency_is_its_base_colour_s_alpha(#[case] transparency: f32) {
    let model = model(&extra(Vec::new(), &[]), 0);
    let layouts = effect_with_states(OVER);
    let materials = materials(None, handle(BLEND), transparency);
    let exported = exported(&model, &layouts, Some(&materials));
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    let material = gltf.document.materials().next().expect("a material");
    let factor = material.pbr_metallic_roughness().base_color_factor();
    assert_eq!(factor, [1.0, 1.0, 1.0, transparency]);
}

#[rstest]
#[case::drawn(1, 0xff, true, None)]
#[case::shadow_caster(0xe6c8, 0xff, true, Some(Hidden::NotInDefaultPass))]
#[case::no_pass(0, 0xff, true, Some(Hidden::NotInDefaultPass))]
#[case::lower_lod(1, 0x0e, true, Some(Hidden::LowerLod))]
#[case::not_displayed(1, 0xff, false, Some(Hidden::NotDisplayed))]
fn a_primitive_the_normal_view_does_not_draw_has_no_node_and_imports_back(
    #[case] draw_mode: u16,
    #[case] lod: u8,
    #[case] disp: bool,
    #[case] hidden: Option<Hidden>,
) {
    let mut model = model(&extra(Vec::new(), &[]), 0);
    model.primitives[0].draw_mode = draw_mode;
    model.primitives[0].lod = lod;
    model.primitives[0].disp = disp;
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

#[rstest]
#[case::no_rgb_write([0, 2, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], Some(false))]
#[case::alpha_only_write([0, 2, 0, 0, 1, 0, 0, 0, 8, 8, 8, 8, 8, 8, 8, 8], Some(false))]
#[case::rgb_write(SOLID, None)]
fn blend_state_extras_records_non_rgb_write_mask(
    #[case] desc: [u8; 16],
    #[case] expected_color_write: Option<bool>,
) {
    let model = model(&extra(Vec::new(), &[]), 0);
    let layouts = effect_with_states(desc);
    let materials = materials(None, handle(BLEND), 1.0);
    let exported = exported(&model, &layouts, Some(&materials));
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    let material = gltf.document.materials().next().expect("a material");
    let extras = material.extras().as_ref().expect("extras");
    let kept: serde_json::Value = serde_json::from_str(extras.get()).expect("JSON extras");
    assert_eq!(
        kept["draw"]["blend"]["color_write"].as_bool(),
        expected_color_write
    );
}

#[rstest]
#[case::cull_none(0, true)]
#[case::cull_back(2, false)]
fn material_double_sided_follows_rasterizer_cull_mode(
    #[case] cull_mode: u8,
    #[case] expected: bool,
) {
    use ddon_client::shader::{Rasterizer, RasterizerSwitches};

    let model = model(&extra(Vec::new(), &[]), 0);
    let mut layouts = effect_with_states(SOLID);
    let rs_index = layouts.objects.len();
    let rs_name = "RSMeshTest";
    layouts.objects.push(Some(Object {
        name: Some(ddon_client::Text::from(rs_name)),
        sname: None,
        kind: shader::RASTERIZER,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Rasterizer(Rasterizer {
            fill_mode: 1,
            cull_mode,
            switches: RasterizerSwitches::default(),
            reserved: 0,
            dbias: 0,
            dbias_clamp: 0.0,
            dbias_slope: 0.0,
            annotations: Vec::new(),
        }),
    }));
    let mut mats = materials(None, handle(BLEND), 1.0);
    mats.materials[0].rsstate = handle((rs_name, u32::try_from(rs_index).expect("small index")));
    let exported = exported(&model, &layouts, Some(&mats));
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    let material = gltf.document.materials().next().expect("a material");
    assert_eq!(material.double_sided(), expected);
}
