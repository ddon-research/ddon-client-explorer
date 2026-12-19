//! Pure-CPU tests for engine constant-buffer slot extraction, special sampler roles, and
//! output-encode mode decoding.

use super::shader_bind::{
    COLOROUT, CONST, CtabEntry, INPUT, OUTPUT, assemble, build_test_effect, compute_id,
    ctab_comment, dcl, dcl_sampler, dst, forward_draw_state, make_variable, named_material, op,
    package_with_shader, src,
};
use ddon_client::Text;
use ddon_client::shader::{CBUFFER, ConstantBuffer, Effect, Object, ObjectBody, Variable};
use ddon_export::shader::{
    SpkgOutputEncode, SpkgSamplerRole, TechniqueSelector, resolve_spkg_binding,
};

fn push_test_cb(fx: &mut Effect, name: &str, vars: Vec<Variable>, init: Vec<u32>) {
    let idx = u16::try_from(fx.objects.len()).expect("small");
    fx.objects.push(Some(Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: CBUFFER,
        attr: 0,
        sindex: 0,
        index: idx,
        hash: idx.into(),
        body: ObjectBody::ConstantBuffer(ConstantBuffer {
            id: u32::from(idx) + 10,
            variables: vars,
            initial_values: init,
        }),
    }));
}

fn engine_uniform_test_effect() -> Effect {
    let mut effect = build_test_effect("TMaterialStd");
    push_test_cb(
        &mut effect,
        "CBFog",
        vec![
            make_variable("fFogColor", 0, 3, true),
            make_variable("fFogDensity", 3, 1, true),
        ],
        vec![1.0_f32.to_bits(); 4],
    );
    push_test_cb(
        &mut effect,
        "CBSkinning",
        vec![
            make_variable("fMatrixMapScale", 0, 1, true),
            make_variable("fMatrixMapOffset", 1, 2, true),
        ],
        vec![0; 4],
    );
    push_test_cb(
        &mut effect,
        "CBViewProjection",
        vec![
            make_variable("fCameraPos", 16, 3, true),
            make_variable("fViewI", 44, 16, false),
        ],
        vec![0; 60],
    );
    push_test_cb(
        &mut effect,
        "CBScreen",
        vec![
            make_variable("fScreenSize", 4, 2, true),
            make_variable("fScreenInverseSize", 6, 2, true),
        ],
        vec![0; 8],
    );
    push_test_cb(
        &mut effect,
        "CBHDRFactor",
        vec![
            make_variable("fHDRCompressEncode", 0, 1, true),
            make_variable("fHDRCompressDecode", 1, 1, true),
        ],
        vec![0; 4],
    );
    effect
}

fn engine_uniform_test_vs() -> Vec<u8> {
    let vs_ctab = ctab_comment(
        0xfffe_0300,
        "vs_3_0",
        &[
            CtabEntry {
                name: "CBSkinning__packed0",
                register_set: 2,
                index: 10,
                count: 1,
                default: None,
            },
            CtabEntry {
                name: "__tMatrixMap__invsize",
                register_set: 2,
                index: 11,
                count: 1,
                default: None,
            },
            CtabEntry {
                name: "CBViewProjection__packed4",
                register_set: 2,
                index: 12,
                count: 1,
                default: None,
            },
            CtabEntry {
                name: "SSPoint__tMatrixMap",
                register_set: 3,
                index: 0,
                count: 1,
                default: None,
            },
        ],
    );
    assemble(
        0xfffe_0300,
        Some(vs_ctab),
        &[
            dcl(0, 0, INPUT, 0),
            dcl(0, 0, OUTPUT, 0),
            dcl_sampler(2, 0),
            op(1, 0, &[dst(OUTPUT, 0, 0xf), src(INPUT, 0)]),
        ],
    )
}

fn engine_uniform_test_ps() -> Vec<u8> {
    let ps_ctab = ctab_comment(
        0xffff_0300,
        "ps_3_0",
        &[
            CtabEntry {
                name: "CBFog__packed0",
                register_set: 2,
                index: 20,
                count: 1,
                default: None,
            },
            CtabEntry {
                name: "CBScreen__packed1",
                register_set: 2,
                index: 21,
                count: 1,
                default: None,
            },
            CtabEntry {
                name: "CBHDRFactor__packed0",
                register_set: 2,
                index: 22,
                count: 1,
                default: None,
            },
            CtabEntry {
                name: "fViewI",
                register_set: 2,
                index: 23,
                count: 4,
                default: None,
            },
            CtabEntry {
                name: "CBViewProjection__packed4",
                register_set: 2,
                index: 27,
                count: 1,
                default: None,
            },
            CtabEntry {
                name: "sLightParam0",
                register_set: 2,
                index: 28,
                count: 3,
                default: None,
            },
            CtabEntry {
                name: "SSPoint__tLightAccumulationTexture0",
                register_set: 3,
                index: 1,
                count: 1,
                default: None,
            },
            CtabEntry {
                name: "SSPoint__tLightMaskMap",
                register_set: 3,
                index: 2,
                count: 1,
                default: None,
            },
        ],
    );
    assemble(
        0xffff_0300,
        Some(ps_ctab),
        &[
            dcl_sampler(2, 1),
            dcl_sampler(2, 2),
            op(1, 0, &[dst(COLOROUT, 0, 0xf), src(CONST, 0)]),
        ],
    )
}

#[test]
fn extracts_engine_uniform_slots_sampler_roles_and_output_encode() {
    let effect = engine_uniform_test_effect();
    let (vs, ps) = (engine_uniform_test_vs(), engine_uniform_test_ps());
    let mut draw = forward_draw_state();
    draw.encode_targets = 0x6;
    let id = compute_id(&effect, &draw);
    let package = package_with_shader(id, vs, ps);
    let resolved = resolve_spkg_binding(
        &effect,
        &package,
        TechniqueSelector::Name("TMaterialStd"),
        &named_material("TMaterialStd"),
        &draw,
    )
    .expect("resolves");

    assert_eq!(resolved.output_encode, SpkgOutputEncode::SrgbRcRgb0x6);
    let slots = &resolved.engine_slots;
    assert_eq!(
        slots.matrix_map_scale.vs.map(|s| (s.reg, s.component)),
        Some((10, 0))
    );
    assert_eq!(
        slots.matrix_map_offset.vs.map(|s| (s.reg, s.component)),
        Some((10, 1))
    );
    assert_eq!(slots.matrix_map_inv_size.vs.map(|s| s.reg), Some(11));
    assert_eq!(slots.camera_pos.vs.map(|s| s.reg), Some(12));
    assert_eq!(slots.camera_pos.ps.map(|s| s.reg), Some(27));
    assert_eq!(
        slots.fog_density.ps.map(|s| (s.reg, s.component)),
        Some((20, 3))
    );
    assert_eq!(
        slots.screen_size.ps.map(|s| (s.reg, s.component)),
        Some((21, 0))
    );
    assert_eq!(
        slots.screen_inv_size.ps.map(|s| (s.reg, s.component)),
        Some((21, 2))
    );
    assert_eq!(
        slots.hdr_compress_encode.ps.map(|s| (s.reg, s.component)),
        Some((22, 0))
    );
    assert_eq!(
        slots.hdr_compress_decode.ps.map(|s| (s.reg, s.component)),
        Some((22, 1))
    );
    assert_eq!(slots.view_inv.ps.map(|s| (s.reg, s.count)), Some((23, 4)));
    assert_eq!(
        slots.light_param0.ps.map(|s| (s.reg, s.count)),
        Some((28, 3))
    );

    let role_of = |idx: u8| {
        resolved
            .samplers
            .iter()
            .find(|s| s.sampler_index == idx)
            .map(|s| s.role)
    };
    assert_eq!(role_of(0), Some(SpkgSamplerRole::MatrixMap));
    assert_eq!(role_of(1), Some(SpkgSamplerRole::LightAccumulation0));
    assert_eq!(role_of(2), Some(SpkgSamplerRole::LightMaskWhite));

    assert_eq!(
        SpkgOutputEncode::from_encode_targets(0x5),
        SpkgOutputEncode::Srgb0x5
    );
    assert_eq!(
        SpkgOutputEncode::from_encode_targets(0x7),
        SpkgOutputEncode::SrgbRrRgbI0x7
    );
}

#[test]
fn vs_and_ps_float_constants_do_not_clobber_each_other_and_depth_map_classifies() {
    let effect = build_test_effect("TMaterialStd");
    let vs_ctab = ctab_comment(
        0xfffe_0300,
        "vs_3_0",
        &[CtabEntry {
            name: "fVsOnlySharedReg",
            register_set: 2,
            index: 5,
            count: 1,
            default: Some([1.0_f32, 2.0_f32, 3.0_f32, 4.0_f32]),
        }],
    );
    let ps_ctab = ctab_comment(
        0xffff_0300,
        "ps_3_0",
        &[
            CtabEntry {
                name: "fPsOnlySharedReg",
                register_set: 2,
                index: 5,
                count: 1,
                default: Some([9.0_f32, 8.0_f32, 7.0_f32, 6.0_f32]),
            },
            CtabEntry {
                name: "SSPoint__tDepthMap",
                register_set: 3,
                index: 3,
                count: 1,
                default: None,
            },
        ],
    );
    let vs = assemble(
        0xfffe_0300,
        Some(vs_ctab),
        &[
            dcl(0, 0, INPUT, 0),
            dcl(0, 0, OUTPUT, 0),
            op(1, 0, &[dst(OUTPUT, 0, 0xf), src(INPUT, 0)]),
        ],
    );
    let ps = assemble(
        0xffff_0300,
        Some(ps_ctab),
        &[
            dcl_sampler(2, 3),
            op(1, 0, &[dst(COLOROUT, 0, 0xf), src(CONST, 5)]),
        ],
    );
    let draw = forward_draw_state();
    let id = compute_id(&effect, &draw);
    let package = package_with_shader(id, vs, ps);
    let resolved = resolve_spkg_binding(
        &effect,
        &package,
        TechniqueSelector::Name("TMaterialStd"),
        &named_material("TMaterialStd"),
        &draw,
    )
    .expect("resolves");

    assert_eq!(
        resolved
            .vs_float_constants
            .iter()
            .find(|(reg, _)| *reg == 5)
            .map(|(_, val)| *val),
        Some([1.0, 2.0, 3.0, 4.0])
    );
    assert_eq!(
        resolved
            .float_constants
            .iter()
            .find(|(reg, _)| *reg == 5)
            .map(|(_, val)| *val),
        Some([9.0, 8.0, 7.0, 6.0])
    );
    assert_eq!(
        resolved
            .samplers
            .iter()
            .find(|s| s.sampler_index == 3)
            .map(|s| s.role),
        Some(SpkgSamplerRole::DepthMap)
    );
}
