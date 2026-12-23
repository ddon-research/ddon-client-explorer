//! Deterministic synthetic unit tests for fast pre-indexed `.spkg` probing across PC 2.3
//! [`DrawExtras`] dimensions, glTF material hints, and multi-pass Light Pre-Pass pairing.

use super::shader_bind::{
    COLOROUT, CONST, INPUT, OUTPUT, assemble, dcl, dst, make_variable, op, src,
};
use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::core::Word;
use ddon_client::material::{ClassName, MaterialClass, NamedMaterial};
use ddon_client::shader::{
    Attribute, Effect, FUNCTION, FunctionBody, FunctionObject, Kept, Object, ObjectBody,
    ObjectHandle, Pass, TECHNIQUE, TEXTURE, Technique, TechniquePass, object_id,
};
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, BRIDGE_LAYOUT, BruteForceLight, ColorSpace, CoverageMode,
    DeferredLight, DeferredSampling, Dissolve, DrawExtras, DrawState, Fog, FrontFaceNormal,
    Instancing, Lambert, LightMask, Lighting, MorphMode, NONSKIN_MORPH_LAYOUT, PASS_TRANSPARENT,
    Placement, States, request_words, shader_id,
};
use ddon_client::shader_package::{
    Package, PackageData, Program, Shader as PackageShader, ShaderInput, ShaderPackage,
    ShaderTable, TABLE_SIZE,
};
use ddon_export::shader::{
    SpkgPassKind, probe_spkg_binding_with_textures, resolve_gltf_material_binding,
};
use rstest::rstest;
use serde_json::json;
use std::collections::BTreeMap;

const TECH_NAME: &str = "TExtrasTest";
const DEPTH24_CRC: u32 = 0x0a;

const fn make_fn_obj(name: &'static str) -> (&'static str, u8) {
    (name, FUNCTION)
}

const fn make_tex_obj(name: &'static str) -> (&'static str, u8) {
    (name, TEXTURE)
}

fn fn_entry(name: &str, index: usize, kind: u8, depends: Vec<u16>) -> Object {
    let body = if kind == FUNCTION {
        ObjectBody::Function(Box::new(FunctionObject {
            direct_call: false,
            attribute: Attribute { kind: 0, count: 0 },
            tessellation: 0,
            body: FunctionBody {
                arguments: 0,
                ret: make_variable("ret", 0, 1, false),
                locals: Vec::new(),
                immediates: Vec::new(),
                statement: None,
            },
            objects: Vec::new(),
            depends,
            annotations: Vec::new(),
        }))
    } else {
        ObjectBody::Kept(Kept {
            layout: Layout::Pc,
            at: 0,
            annotation_num: 0,
            annotations: 0,
            bytes: Vec::new(),
        })
    };
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind,
        attr: 0,
        sindex: 0,
        index: u16::try_from(index).expect("small object index"),
        hash: object_id(name.as_bytes()),
        body,
    }
}

const EXTRAS_DEFS: &[(&str, u8)] = &[
    make_fn_obj("FSkinning"),
    make_fn_obj("FSkinningNone"),
    make_fn_obj("FSkinning1Weight"),
    make_fn_obj("FSkinningPF"),
    make_fn_obj("FSkinningPF1Weight"),
    make_fn_obj("FSkinning4WeightBranch"),
    make_fn_obj("FSkinningPF4WeightBranch"),
    make_fn_obj("FSkinning8WeightBranch"),
    make_fn_obj("FSkinningPF8WeightBranch"),
    make_fn_obj("FAmbientMask"),
    make_fn_obj("FAmbientMaskEnable"),
    make_fn_obj("FFog"),
    make_fn_obj("FFogVTF"),
    make_fn_obj("FBlendFog"),
    make_fn_obj("FFogUber"),
    make_fn_obj("FBlendFogUber"),
    make_fn_obj("FBRDF"),
    make_fn_obj("FBRDFHalfLambert"),
    make_fn_obj("FDeferredLightingEncodeParameter"),
    make_fn_obj("FDeferredLightingEncodeParameterHalfLambert"),
    make_fn_obj("FDeferredLightingEncodeParameterOverlap"),
    make_fn_obj("FLinearColor"),
    make_fn_obj("FLinearColorSRGB"),
    make_fn_obj("FAlphaTest"),
    make_fn_obj("FAlphaTestGreater"),
    make_fn_obj("FAlphaToCoverage"),
    make_fn_obj("FAlphaToCoverageROP"),
    make_fn_obj("FInstancing"),
    make_fn_obj("FInstancingEnable"),
    make_fn_obj("FInstancingMultiply"),
    make_fn_obj("FInstancingMultiplyEnable"),
    make_fn_obj("FDefaultTransparency"),
    make_fn_obj("FUseGlobalTransparency"),
    make_fn_obj("FDissolve"),
    make_fn_obj("FDissolveTexture"),
    make_fn_obj("FLighting"),
    make_fn_obj("FLightingDeferredLightingApproximateSpecular"),
    make_fn_obj("FLightingDeferredLightingSeparateSpecular"),
    make_fn_obj("FLightingDeferredLighting"),
    make_fn_obj("FBruteForceLighting"),
    make_fn_obj("FBruteForceApproximateLighting"),
    make_fn_obj("FDeferredLightingSamplingLight"),
    make_fn_obj("FDeferredLightingSamplingLightDiscontinuityFiltering"),
    make_fn_obj("FDeferredLightingSamplingLightDiscontinuityFilteringLayer1"),
    make_fn_obj("FDeferredLightingSamplingLightComformanceFiltering"),
    make_fn_obj("FLightMask"),
    make_fn_obj("FLightMaskEnable"),
    make_fn_obj("FLightMaskShadowMultiRT0"),
    make_fn_obj("FLightMaskShadowMultiRT1"),
    make_fn_obj("FLightMaskShadowMultiRT01"),
    make_fn_obj("FLightMaskRTTransparent0"),
    make_fn_obj("FLightMaskRTTransparent1"),
    make_fn_obj("FLightMaskRTSolid0"),
    make_fn_obj("FLightMaskRTSolid1"),
    make_fn_obj("FMorph"),
    make_fn_obj("FMorphPosition"),
    make_fn_obj("FFrontFaceNormal"),
    make_fn_obj("FFrontFaceNormalTwoSidedLH"),
    make_fn_obj("FDynamicLight0"),
    make_fn_obj("FDynamicLight1"),
    make_fn_obj("FDynamicLight2"),
    make_fn_obj("FDynamicLight3"),
    make_fn_obj("FDynamicLight4"),
    make_fn_obj("FDynamicLight5"),
    make_fn_obj("FDynamicLight6"),
    make_fn_obj("FDynamicLight7"),
    make_fn_obj("FDynamicLightDL0"),
    make_fn_obj("FDynamicLightDL1"),
    make_fn_obj("FDynamicLightDL2"),
    make_fn_obj("FDynamicLightDL3"),
    make_fn_obj("FDynamicLightDL4"),
    make_fn_obj("FDynamicLightDL5"),
    make_fn_obj("FDynamicLightDL6"),
    make_fn_obj("FDynamicLightDL7"),
    make_tex_obj("tNoise"),
    make_tex_obj("tAmbientMaskMap"),
    make_tex_obj("tLightMaskMap"),
    make_tex_obj("tLightAccumulationTexture0"),
    make_tex_obj("tLightAccumulationTexture1"),
    make_tex_obj("tDSFBuffer"),
    make_tex_obj("tDepthMap"),
];

fn build_extras_effect(pass_count: usize) -> Effect {
    let mut objects = Vec::new();
    let idx_of = |name: &str| -> u16 {
        let pos = EXTRAS_DEFS
            .iter()
            .position(|(n, _)| *n == name)
            .expect("defined object");
        u16::try_from(pos).expect("small index")
    };
    for (i, &(name, kind)) in EXTRAS_DEFS.iter().enumerate() {
        objects.push(Some(fn_entry(name, i, kind, Vec::new())));
    }
    let handle = |name: &str| ObjectHandle::from_id(object_id(name.as_bytes())).raw();
    let pass_names = ["Default", "GBufferPass", "GBufferPassMRT"];
    let mut passes = Vec::new();
    for p in 0..pass_count {
        let root_deps = match p {
            0 => vec![
                idx_of("FSkinning"),
                idx_of("FMorph"),
                idx_of("FFrontFaceNormal"),
                idx_of("FLighting"),
                idx_of("FLightMask"),
                idx_of("FDeferredLightingSamplingLight"),
                idx_of("FAlphaTest"),
                idx_of("tLightMaskMap"),
                idx_of("tDepthMap"),
                idx_of("tLightAccumulationTexture0"),
            ],
            1 => vec![
                idx_of("FSkinning"),
                idx_of("FLightMask"),
                idx_of("tLightMaskMap"),
            ],
            _ => vec![
                idx_of("FSkinning"),
                idx_of("FBRDF"),
                idx_of("FLightMask"),
                idx_of("tLightMaskMap"),
            ],
        };
        let stage_name = format!("StageRootP{p}");
        let stage_idx = objects.len();
        objects.push(Some(fn_entry(&stage_name, stage_idx, FUNCTION, root_deps)));
        let pass = Pass {
            vs_handle: handle(&stage_name),
            ..Pass::default()
        };
        passes.push(TechniquePass {
            pass,
            name: Some(Text::from(pass_names.get(p).copied().unwrap_or("Extra"))),
            annotations: Vec::new(),
        });
    }
    let tech_idx = objects.len();
    objects.push(Some(Object {
        name: Some(Text::from(TECH_NAME)),
        sname: None,
        kind: TECHNIQUE,
        attr: 0,
        sindex: 0,
        index: u16::try_from(tech_idx).expect("small index"),
        hash: object_id(TECH_NAME.as_bytes()),
        body: ObjectBody::Technique(Technique {
            segmentation: false,
            reserved: 0,
            passes,
            annotations: Vec::new(),
        }),
    }));
    Effect {
        shader_version: 33,
        objects,
        string_pool: Vec::new(),
        fill: 0,
    }
}

fn minimal_vs() -> Vec<u8> {
    assemble(
        0xfffe_0300,
        None,
        &[
            dcl(0, 0, INPUT, 0),
            dcl(0, 0, OUTPUT, 0),
            op(1, 0, &[dst(OUTPUT, 0, 0xf), src(INPUT, 0)]),
        ],
    )
}

fn minimal_ps(write_mrt: bool) -> Vec<u8> {
    let mut body = vec![op(1, 0, &[dst(COLOROUT, 0, 0xf), src(CONST, 0)])];
    if write_mrt {
        body.push(op(1, 0, &[dst(COLOROUT, 1, 0xf), src(CONST, 0)]));
    }
    assemble(0xffff_0300, None, &body)
}

fn spkg_with_entries(layout: u32, entries: &[(u64, usize)]) -> ShaderPackage {
    let mut buckets = vec![0u64; TABLE_SIZE];
    let mut tables = Vec::with_capacity(entries.len());
    let mut occupied = vec![false; TABLE_SIZE];
    for (ti, &(id, ps_idx)) in entries.iter().enumerate() {
        let bucket = usize::try_from(id & 0xfff).expect("bucket");
        let prev = if occupied[bucket] { buckets[bucket] } else { 0 };
        occupied[bucket] = true;
        buckets[bucket] = ti as u64;
        tables.push(ShaderTable {
            id,
            next: u32::try_from(prev).expect("table next"),
            index: u32::try_from(ti).expect("shader index"),
            conflict: prev != 0,
        });
        let _ = ps_idx;
    }
    let shaders = entries
        .iter()
        .enumerate()
        .map(|(i, &(_, ps_idx))| PackageShader {
            desc: u32::try_from(i + 1).expect("desc"),
            desc_padding: 0,
            params: Word(0),
            param_info: [0, 0],
            stage_param_info: [0; 4],
            pvs: Word(0),
            pps: Word(u64::try_from(ps_idx).expect("ps idx")),
            stage_programs: [Word(0); 4],
            playout: Word(0),
            resources: Word(0),
            resource_num: 0,
            padding: 0,
        })
        .collect();
    let pkg = Package {
        buckets,
        shaders,
        params: Vec::new(),
        resources: Vec::new(),
        inputs: vec![ShaderInput {
            layouts: [layout, 0, 0, 0],
            crc: 0,
        }],
        vertex: vec![Program {
            reserved: false,
            compiled: true,
            regcount: 1,
            crc: 0,
            code: minimal_vs(),
        }],
        pixel: vec![
            Program {
                reserved: false,
                compiled: true,
                regcount: 1,
                crc: 0,
                code: minimal_ps(false),
            },
            Program {
                reserved: false,
                compiled: true,
                regcount: 1,
                crc: 0,
                code: minimal_ps(true),
            },
        ],
        geometry: Vec::new(),
        tables,
    };
    ShaderPackage {
        shader_version: 33,
        data: PackageData::V36(pkg),
    }
}

fn pass_of(effect: &Effect, pass_idx: usize) -> ddon_client::shader::Pass {
    let tech = effect
        .objects
        .iter()
        .flatten()
        .find(|o| o.kind == TECHNIQUE)
        .expect("technique");
    tech.passes().expect("passes")[pass_idx]
}

fn id_for(
    effect: &Effect,
    pass_idx: usize,
    ds: &DrawState,
    extras: DrawExtras,
    depth_crc: Option<u32>,
) -> u64 {
    let mut states = States::defaults(effect);
    ds.apply_with_extras(effect, &mut states, extras)
        .expect("apply_with_extras");
    if let Some(crc) = depth_crc {
        let h = ObjectHandle::from_id(object_id(b"tDepthMap")).raw();
        let at = effect.object_index_by_handle(h).expect("tDepthMap");
        states
            .set(at, (h & ObjectHandle::ID_BITS) | crc)
            .expect("set tDepthMap");
    }
    let words = request_words(effect, &pass_of(effect, pass_idx), &states, &ds.head())
        .expect("request_words");
    shader_id(&words)
}

fn base_ds(scene_pass: u32, inputlayout: u32) -> DrawState {
    DrawState {
        weights: 0,
        inputlayout,
        placement: Placement::World,
        scene_pass,
        lambert: Lambert::Full,
        color: ColorSpace::Srgb,
        lighting: Lighting::Forward,
        alpha_test: AlphaTest::Off,
        fog: Fog::Default,
        ambient_mask: AmbientMask::Off,
        instancing: Instancing::Off,
        dissolve: Dissolve::Texture,
        encode_targets: 0x6,
    }
}

fn empty_named() -> NamedMaterial {
    NamedMaterial {
        class: MaterialClass::Named(ClassName {
            class: "nDraw::ExtrasTest".to_owned(),
            technique: TECH_NAME.to_owned(),
        }),
        functions: BTreeMap::new(),
        textures: BTreeMap::new(),
        samplers: BTreeMap::new(),
        constants: BTreeMap::new(),
        unnamed: Vec::new(),
        raw: Vec::new(),
    }
}

#[rstest]
#[case::bridge_layout(BRIDGE_LAYOUT)]
#[case::nonskin_morph_layout(NONSKIN_MORPH_LAYOUT)]
fn morph_mode_from_layout_resolves_for_morph_input_layouts(#[case] layout: u32) {
    let effect = build_extras_effect(1);
    let ds = base_ds(0, layout);
    let extras = DrawExtras {
        morph_mode: MorphMode::FromLayout,
        ..DrawExtras::default()
    };
    let target = id_for(&effect, 0, &ds, extras, None);
    let pkg = spkg_with_entries(layout, &[(target, 0)]);
    let mut probe_ds = ds;
    let res = probe_spkg_binding_with_textures(
        &effect,
        &pkg,
        TECH_NAME,
        &empty_named(),
        &mut probe_ds,
        &BTreeMap::new(),
    )
    .expect("morph layout resolves");
    assert_eq!(res.shader_id, target);
}

#[test]
fn placement_fixed_resolves_when_unweighted() {
    let effect = build_extras_effect(1);
    let mut ds = base_ds(0, 0x1111_0000);
    ds.placement = Placement::Fixed;
    let target = id_for(&effect, 0, &ds, DrawExtras::default(), None);
    let pkg = spkg_with_entries(ds.inputlayout, &[(target, 0)]);
    let mut probe_ds = base_ds(0, ds.inputlayout);
    let res = probe_spkg_binding_with_textures(
        &effect,
        &pkg,
        TECH_NAME,
        &empty_named(),
        &mut probe_ds,
        &BTreeMap::new(),
    )
    .expect("Placement::Fixed resolves");
    assert_eq!(res.shader_id, target);
    assert_eq!(probe_ds.placement, Placement::Fixed);
}

#[test]
fn two_sided_front_face_normal_resolves_via_probe_and_gltf_hint() {
    let effect = build_extras_effect(1);
    let ds = base_ds(0, 0x2222_0000);
    let extras = DrawExtras {
        front_face: FrontFaceNormal::TwoSidedLh,
        ..DrawExtras::default()
    };
    let target = id_for(&effect, 0, &ds, extras, None);
    let plain = id_for(&effect, 0, &ds, DrawExtras::default(), None);
    let pkg = spkg_with_entries(ds.inputlayout, &[(plain, 0), (target, 0)]);

    let mut probe_ds = ds;
    let direct = probe_spkg_binding_with_textures(
        &effect,
        &pkg,
        TECH_NAME,
        &empty_named(),
        &mut probe_ds,
        &BTreeMap::new(),
    )
    .expect("direct probe resolves");
    assert_eq!(direct.shader_id, plain);

    let named_json = serde_json::to_value(empty_named()).expect("named json");
    let gltf_mat = json!({
        "doubleSided": true,
        "extras": {
            "draw": { "draw_pass": 0 },
            "ddon": { "states": named_json }
        }
    });
    let gltf_res = resolve_gltf_material_binding(
        &effect,
        &pkg,
        &gltf_mat,
        Some(TECH_NAME),
        ds.inputlayout,
        0,
        |_| None,
    )
    .expect("gltf metadata present")
    .expect("gltf doubleSided resolves");
    assert_eq!(gltf_res.shader_id, target);
}

#[rstest]
#[case::solid_rt0(12, LightMask::RtSolid0)]
#[case::transparent_shadow_rt01(PASS_TRANSPARENT, LightMask::ShadowMultiRt01)]
fn light_mask_with_depth24_resolves(#[case] scene_pass: u32, #[case] light_mask: LightMask) {
    let effect = build_extras_effect(2);
    let pass_idx = usize::from(scene_pass == PASS_TRANSPARENT);
    let ds = base_ds(scene_pass, 0x3333_0000);
    let extras = DrawExtras {
        light_mask,
        ..DrawExtras::default()
    };
    let target = id_for(&effect, pass_idx, &ds, extras, Some(DEPTH24_CRC));
    let pkg = spkg_with_entries(ds.inputlayout, &[(target, 0)]);
    let mut probe_ds = ds;
    let res = probe_spkg_binding_with_textures(
        &effect,
        &pkg,
        TECH_NAME,
        &empty_named(),
        &mut probe_ds,
        &BTreeMap::new(),
    )
    .expect("light mask + depth24 resolves");
    assert_eq!(res.shader_id, target);
}

#[test]
fn deferred_sampling_resolves_on_pass_17() {
    let effect = build_extras_effect(2);
    let mut ds = base_ds(PASS_TRANSPARENT, 0x4444_0000);
    ds.lighting = Lighting::Deferred(DeferredLight::ApproximateSpecular);
    let extras = DrawExtras {
        deferred_sampling: DeferredSampling::DiscontinuityFiltering,
        ..DrawExtras::default()
    };
    let target = id_for(&effect, 1, &ds, extras, None);
    let pkg = spkg_with_entries(ds.inputlayout, &[(target, 0)]);
    let mut probe_ds = base_ds(PASS_TRANSPARENT, ds.inputlayout);
    let res = probe_spkg_binding_with_textures(
        &effect,
        &pkg,
        TECH_NAME,
        &empty_named(),
        &mut probe_ds,
        &BTreeMap::new(),
    )
    .expect("deferred sampling on pass 17 resolves");
    assert_eq!(res.shader_id, target);
}

#[test]
fn coverage_mode_rop_resolves_from_alpha_test_compare() {
    let effect = build_extras_effect(1);
    let mut ds = base_ds(0, 0x5555_0000);
    ds.alpha_test = AlphaTest::Coverage;
    let extras = DrawExtras {
        coverage_mode: CoverageMode::Rop,
        ..DrawExtras::default()
    };
    let target = id_for(&effect, 0, &ds, extras, None);
    let pkg = spkg_with_entries(ds.inputlayout, &[(target, 0)]);
    let mut probe_ds = base_ds(0, ds.inputlayout);
    probe_ds.alpha_test = AlphaTest::Compare(4);
    let res = probe_spkg_binding_with_textures(
        &effect,
        &pkg,
        TECH_NAME,
        &empty_named(),
        &mut probe_ds,
        &BTreeMap::new(),
    )
    .expect("coverage ROP resolves");
    assert_eq!(res.shader_id, target);
}

#[rstest]
#[case::full(BruteForceLight::Full)]
#[case::approximate(BruteForceLight::Approximate)]
fn brute_force_lighting_resolves_on_forward_draw(#[case] brute_force: BruteForceLight) {
    let effect = build_extras_effect(1);
    let ds = base_ds(0, 0x6666_0000);
    let extras = DrawExtras {
        brute_force,
        ..DrawExtras::default()
    };
    let target = id_for(&effect, 0, &ds, extras, None);
    let pkg = spkg_with_entries(ds.inputlayout, &[(target, 0)]);
    let mut probe_ds = ds;
    let res = probe_spkg_binding_with_textures(
        &effect,
        &pkg,
        TECH_NAME,
        &empty_named(),
        &mut probe_ds,
        &BTreeMap::new(),
    )
    .expect("brute force lighting resolves");
    assert_eq!(res.shader_id, target);
}

#[rstest]
#[case::pass_1_single_rt(1, false)]
#[case::pass_2_mrt(2, true)]
fn multipass_lpp_pairs_correct_gbuffer_pass_index(
    #[case] gb_pass: usize,
    #[case] expect_mrt: bool,
) {
    let effect = build_extras_effect(3);
    let mut shade_ds = base_ds(12, 0x7777_0000);
    shade_ds.lighting = Lighting::Deferred(DeferredLight::ApproximateSpecular);
    let shade_id = id_for(&effect, 0, &shade_ds, DrawExtras::default(), None);

    let mut gb_ds = shade_ds;
    gb_ds.encode_targets = 0x0;
    let gb_id = id_for(&effect, gb_pass, &gb_ds, DrawExtras::default(), None);
    assert_ne!(shade_id, gb_id);

    let pkg = spkg_with_entries(
        shade_ds.inputlayout,
        &[(shade_id, 0), (gb_id, usize::from(expect_mrt))],
    );
    let mut probe_ds = base_ds(12, shade_ds.inputlayout);
    let res = probe_spkg_binding_with_textures(
        &effect,
        &pkg,
        TECH_NAME,
        &empty_named(),
        &mut probe_ds,
        &BTreeMap::new(),
    )
    .expect("multipass LPP resolves");
    assert_eq!(res.shader_id, shade_id);
    assert_eq!(
        res.pass_kind,
        SpkgPassKind::LightPrePass {
            gbuffer_pass: u8::try_from(gb_pass).expect("gb_pass u8"),
            mrt: expect_mrt,
        }
    );
    let gb = res.gbuffer_pass.expect("gbuffer pass attached");
    assert_eq!(gb.shader_id, gb_id);
}
