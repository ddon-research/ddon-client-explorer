//! Black-box CPU tests for technique classification, glTF `extras` render-state parsing,
//! `TEXCOORD_1` propagation, extended material parameters, and helper/proxy role filtering.

use crate::support::{self, Quad};
use ddon_render::plan::{ImageKind, image_kinds};
use ddon_render::{
    Alpha, BlendEquation, BlendFactor, BlendMode, BlendOp, ExtendedSurfaceKind, Material,
    MaterialRole, TechniqueFamily, TechniqueKind, Texture, Vertex,
};
use rstest::rstest;

#[rstest]
#[case::char_std("TMaterialStd", TechniqueFamily::Character, TechniqueKind::Standard)]
#[case::char_std_est("TMaterialStdEst", TechniqueFamily::Character, TechniqueKind::Standard)]
#[case::char_std_cld("TMaterialStdCld", TechniqueFamily::Character, TechniqueKind::Standard)]
#[case::char_std_dm("TMaterialStdDM", TechniqueFamily::Character, TechniqueKind::Standard)]
#[case::char_std_ph("TMaterialStdPH", TechniqueFamily::Character, TechniqueKind::Standard)]
#[case::char_std_pn("TMaterialStdPN", TechniqueFamily::Character, TechniqueKind::Standard)]
#[case::char_std_cafetes(
    "TMaterialStdCafeTes",
    TechniqueFamily::Character,
    TechniqueKind::Standard
)]
#[case::char_sss(
    "TMaterialSSS",
    TechniqueFamily::Character,
    TechniqueKind::SubsurfaceScattering
)]
#[case::char_soft_body("TSoftBody", TechniqueFamily::Character, TechniqueKind::SoftBody)]
#[case::char_tattoo("TTattoo", TechniqueFamily::Character, TechniqueKind::Tattoo)]
#[case::char_adhesion("TAdhesion", TechniqueFamily::Character, TechniqueKind::Adhesion)]
#[case::stage_obj(
    "TDDMaterialStdEstObj",
    TechniqueFamily::Stage,
    TechniqueKind::StageStandard
)]
#[case::stage_scr(
    "TDDMaterialStdEstScr",
    TechniqueFamily::Stage,
    TechniqueKind::StageStandard
)]
#[case::stage_vfx(
    "TDDMaterialStdEstVfx",
    TechniqueFamily::Stage,
    TechniqueKind::StageVfx
)]
#[case::stage_vtx_alp_bld(
    "TDDMaterialStdScrVtxAlpBld",
    TechniqueFamily::Stage,
    TechniqueKind::TerrainVertexAlphaBlend
)]
#[case::stage_scr_water(
    "TDDMaterialStdEstScrWater",
    TechniqueFamily::Stage,
    TechniqueKind::Water
)]
#[case::stage_water_depth("TDDMaterialWaterDepth", TechniqueFamily::Stage, TechniqueKind::Water)]
#[case::stage_water("TWater", TechniqueFamily::Stage, TechniqueKind::Water)]
#[case::stage_sim_water("TSimWaterSimpleTex", TechniqueFamily::Stage, TechniqueKind::Water)]
#[case::stage_grass("TGrass", TechniqueFamily::Stage, TechniqueKind::Grass)]
#[case::stage_grass_dummy("TGrassDummy", TechniqueFamily::Stage, TechniqueKind::Grass)]
#[case::stage_grass_out("TGrassOutsourceing", TechniqueFamily::Stage, TechniqueKind::Grass)]
#[case::stage_grass_shadow(
    "TGrassShadowDummy",
    TechniqueFamily::Stage,
    TechniqueKind::GrassShadowDummy
)]
#[case::stage_sky("TSky", TechniqueFamily::Stage, TechniqueKind::Sky)]
#[case::stage_mirror("TMirror", TechniqueFamily::Stage, TechniqueKind::Mirror)]
#[case::stage_mirage("TMirage", TechniqueFamily::Stage, TechniqueKind::Mirage)]
#[case::vfx_gpu_particle("TGPUParticle", TechniqueFamily::Vfx, TechniqueKind::Particle)]
#[case::vfx_inf_particle("TInfParticle", TechniqueFamily::Vfx, TechniqueKind::Particle)]
#[case::vfx_primitive("TPrimitive", TechniqueFamily::Vfx, TechniqueKind::VfxPrimitive)]
#[case::vfx_light_shaft("TLightShaft", TechniqueFamily::Vfx, TechniqueKind::LightShaft)]
#[case::vfx_tex_blend("TTextureBlend", TechniqueFamily::Vfx, TechniqueKind::TextureBlend)]
#[case::vfx_proc_tex(
    "TProceduralTexture",
    TechniqueFamily::Vfx,
    TechniqueKind::ProceduralTexture
)]
#[case::def_lighting(
    "TDeferredLighting",
    TechniqueFamily::Deferred,
    TechniqueKind::DeferredLighting
)]
#[case::def_rsm(
    "TReflectiveShadowMap",
    TechniqueFamily::Deferred,
    TechniqueKind::ShadowCast
)]
#[case::def_shadow_cast("TShadowCast", TechniqueFamily::Deferred, TechniqueKind::ShadowCast)]
#[case::def_shadow_recv(
    "TShadowReceive",
    TechniqueFamily::Deferred,
    TechniqueKind::ShadowReceive
)]
#[case::def_amb_shadow(
    "TAmbientShadow",
    TechniqueFamily::Deferred,
    TechniqueKind::AmbientShadow
)]
#[case::def_aa("TAntialiasing", TechniqueFamily::Deferred, TechniqueKind::PostFilter)]
#[case::def_bloom("TBloomFilter", TechniqueFamily::Deferred, TechniqueKind::PostFilter)]
#[case::def_filter("TFilter", TechniqueFamily::Deferred, TechniqueKind::PostFilter)]
#[case::def_gsdof("TGSDOFFilter", TechniqueFamily::Deferred, TechniqueKind::PostFilter)]
#[case::def_img_plane(
    "TImagePlaneFilter",
    TechniqueFamily::Deferred,
    TechniqueKind::PostFilter
)]
#[case::def_log_avg("TLogAverage", TechniqueFamily::Deferred, TechniqueKind::PostFilter)]
#[case::def_radial(
    "TRadialBlurFilter",
    TechniqueFamily::Deferred,
    TechniqueKind::PostFilter
)]
#[case::def_tv_noise("TTVNoiseFilter", TechniqueFamily::Deferred, TechniqueKind::PostFilter)]
#[case::def_tangent("TTangentFilter", TechniqueFamily::Deferred, TechniqueKind::PostFilter)]
#[case::def_variance(
    "TVarianceFilter",
    TechniqueFamily::Deferred,
    TechniqueKind::PostFilter
)]
#[case::def_cubemap("TCubeMapFilter", TechniqueFamily::Deferred, TechniqueKind::PostFilter)]
#[case::def_app_cubemap(
    "TAppCubeMapFilter",
    TechniqueFamily::Deferred,
    TechniqueKind::PostFilter
)]
#[case::def_dual_para(
    "TDualParaboloid",
    TechniqueFamily::Deferred,
    TechniqueKind::PostFilter
)]
#[case::def_recalc_normal("TReCalcNormal", TechniqueFamily::Deferred, TechniqueKind::PostFilter)]
#[case::def_occ_query(
    "TOcclusionQuery",
    TechniqueFamily::Deferred,
    TechniqueKind::OcclusionQuery
)]
#[case::def_model_fog("TModelFog", TechniqueFamily::Deferred, TechniqueKind::ModelFog)]
#[case::def_velocity(
    "TMaterialVelocity",
    TechniqueFamily::Deferred,
    TechniqueKind::Velocity
)]
#[case::def_velocity_trans(
    "TMaterialVelocityTransparent",
    TechniqueFamily::Deferred,
    TechniqueKind::Velocity
)]
#[case::gui_tgui("TGUI", TechniqueFamily::Gui, TechniqueKind::Gui)]
#[case::gui_font("TBrowserFont", TechniqueFamily::Gui, TechniqueKind::Font)]
#[case::gui_prim2d("TPrimitive2D", TechniqueFamily::Gui, TechniqueKind::GuiPrimitive)]
#[case::dbg_dummy("TDummy", TechniqueFamily::Debug, TechniqueKind::Dummy)]
#[case::dbg_mat_dummy("TMaterialDummy", TechniqueFamily::Debug, TechniqueKind::Dummy)]
#[case::dbg_mat_dummy_edge("TMaterialDummyEdge", TechniqueFamily::Debug, TechniqueKind::Dummy)]
#[case::dbg_mat_dummy_picker("TMaterialDummyPicker", TechniqueFamily::Debug, TechniqueKind::Dummy)]
#[case::dbg_null("TMaterialNull", TechniqueFamily::Debug, TechniqueKind::Null)]
#[case::dbg_constant("TMaterialConstant", TechniqueFamily::Debug, TechniqueKind::Constant)]
#[case::dbg_outline("TMaterialOutline", TechniqueFamily::Debug, TechniqueKind::Outline)]
#[case::dbg_debug("TMaterialDebug", TechniqueFamily::Debug, TechniqueKind::Debug)]
#[case::dbg_develop("TDevelop", TechniqueFamily::Debug, TechniqueKind::Debug)]
#[case::dbg_collision("TCollision", TechniqueFamily::Debug, TechniqueKind::Collision)]
#[case::dbg_builder("TBuilder", TechniqueFamily::Debug, TechniqueKind::Debug)]
#[case::dbg_system("TSystem", TechniqueFamily::Debug, TechniqueKind::Debug)]
#[case::unknown("TNotARealTechnique", TechniqueFamily::Unknown, TechniqueKind::Unknown)]
fn mfx_techniques_classify_into_all_six_families(
    #[case] name: &str,
    #[case] expected_family: TechniqueFamily,
    #[case] expected_kind: TechniqueKind,
) {
    assert_eq!(TechniqueFamily::classify(name), expected_family);
    assert_eq!(TechniqueKind::of(name), expected_kind);
    assert_eq!(expected_kind.family(), expected_family);
}

#[rstest]
#[case::opaque(
    r#"{"name":"opaque"}"#,
    BlendMode::Opaque,
    Alpha::Opaque,
    true,
    true,
    None
)]
#[case::mask(
    r#"{"name":"mask","alphaMode":"MASK","alphaCutoff":0.376}"#,
    BlendMode::Mask,
    Alpha::Mask(0.376),
    true,
    true,
    None
)]
#[case::alpha_blend(
    r#"{"name":"over","alphaMode":"BLEND","extras":{"draw":{"draw_pass":15,"blend":{"state":"BSBlendAlpha","color":{"src":"SrcAlpha","dest":"OneMinusSrcAlpha","op":"Add"},"alpha":{"src":"One","dest":"Zero","op":"Add"}},"depth":{"state":"DSZTest","test":"LessEqual","write":false}}}}"#,
    BlendMode::AlphaBlend,
    Alpha::Blend,
    true,
    false,
    Some(15)
)]
#[case::additive(
    r#"{"name":"add","extras":{"draw":{"draw_pass":19,"blend":{"state":"BSAddAlpha","color":{"src":"SrcAlpha","dest":"One","op":"Add"}},"depth":{"state":"DSZTest","test":"LessEqual","write":false}}}}"#,
    BlendMode::Additive,
    Alpha::Opaque,
    true,
    false,
    Some(19)
)]
#[case::premultiplied(
    r#"{"name":"premul","extras":{"draw":{"draw_pass":17,"blend":{"state":"BSPremul","color":{"src":"One","dest":"OneMinusSrcAlpha","op":"Add"}},"depth":{"state":"DSNoZ","test":null,"write":false}}}}"#,
    BlendMode::PremultipliedAlpha,
    Alpha::Opaque,
    false,
    false,
    Some(17)
)]
#[case::subtract(
    r#"{"name":"sub","extras":{"draw":{"draw_pass":19,"blend":{"state":"BSSub","color":{"src":"SrcAlpha","dest":"One","op":"Subtract"}}}}}"#,
    BlendMode::Subtract,
    Alpha::Opaque,
    true,
    true,
    Some(19)
)]
fn gltf_extras_populate_blend_depth_and_draw_pass(
    #[case] material_json: &str,
    #[case] expected_blend: BlendMode,
    #[case] expected_alpha: Alpha,
    #[case] expected_depth_test: bool,
    #[case] expected_depth_write: bool,
    #[case] expected_pass: Option<u8>,
) {
    let quad = Quad {
        material: Some(material_json),
        ..Quad::default()
    };
    let scene = support::read(quad.json().as_bytes()).expect("reads");
    let mat = &scene.materials[0];
    assert_eq!(mat.blend_mode, expected_blend);
    assert_eq!(mat.alpha, expected_alpha);
    assert_eq!(mat.depth.test, expected_depth_test);
    assert_eq!(mat.depth.write, expected_depth_write);
    assert_eq!(mat.draw_pass, expected_pass);
    if expected_blend == BlendMode::Additive {
        assert_eq!(
            mat.blend_equation,
            Some(BlendEquation {
                src: BlendFactor::SrcAlpha,
                dest: BlendFactor::One,
                op: BlendOp::Add,
            })
        );
    }
}

#[rstest]
#[case::standard_obj("TDDMaterialStdEstObj", Some(12), MaterialRole::Standard, false)]
#[case::null_material("TMaterialNull", Some(0), MaterialRole::Helper, true)]
#[case::dummy_picker("TMaterialDummyPicker", Some(0), MaterialRole::Helper, true)]
#[case::occlusion_query("TOcclusionQuery", Some(12), MaterialRole::OcclusionProxy, true)]
#[case::shadow_cast("TShadowCast", Some(3), MaterialRole::ShadowProxy, true)]
#[case::grass_shadow_dummy("TGrassShadowDummy", Some(12), MaterialRole::ShadowProxy, true)]
#[case::collision("TCollision", Some(12), MaterialRole::Collision, true)]
#[case::deferred_lighting("TDeferredLighting", Some(7), MaterialRole::DeferredPass, true)]
#[case::z_prepass_by_pass("TDDMaterialStdEstScr", Some(3), MaterialRole::ShadowProxy, true)]
#[case::filter_by_pass("TDDMaterialStdEstScr", Some(22), MaterialRole::DeferredPass, true)]
fn role_and_helper_filtering_covers_proxies_and_deferred_passes(
    #[case] technique: &str,
    #[case] draw_pass: Option<u8>,
    #[case] expected_role: MaterialRole,
    #[case] expected_helper: bool,
) {
    let pass_json =
        draw_pass.map_or_else(String::new, |p| format!(r#","draw":{{"draw_pass":{p}}}"#));
    let material_json = format!(
        r#"{{"name":"m","extras":{{"ddon":{{"states":{{"class":{{"named":{{"class":"nDraw::Test","technique":"{technique}"}}}}}}}}{pass_json}}}}}"#
    );
    let quad = Quad {
        material: Some(&material_json),
        ..Quad::default()
    };
    let scene = support::read(quad.json().as_bytes()).expect("reads");
    let mat = &scene.materials[0];
    assert_eq!(mat.technique.as_deref(), Some(technique));
    assert_eq!(mat.role, expected_role);
    assert_eq!(mat.is_helper, expected_helper);
}

#[test]
fn extended_params_and_slot_textures_parse_cleanly() {
    let json = r#"{
        "name":"terrain_sss",
        "extras":{
            "draw":{"draw_pass":12,"blend":{"state":"BSDefault","alpha_to_coverage":true}},
            "ddon":{
                "states":{
                    "class":{"named":{"class":"nDraw::DDMrlStdScrVtxAlpBld","technique":"TDDMaterialStdScrVtxAlpBld"}},
                    "constants":{
                        "$Globals.fSSSFactor":[0.45],
                        "$Globals.fSSSColor":[0.9,0.35,0.2],
                        "$Globals.fAlbedoColor":[0.8,0.85,0.9,1.0]
                    }
                },
                "material_ctrl":{
                    "dd_material":{"factor":[0.6,0.4,0.0,0.0],"uv_scale":[2.0,3.0],"uv_offset":[0.25,0.5]}
                },
                "slot_textures":{
                    "tAlbedoMap2":{"index":0,"tex_coord":1},
                    "tNormalMap2":{"index":3,"tex_coord":1},
                    "tLightMap":{"index":0,"tex_coord":1}
                }
            }
        }
    }"#;
    let quad = Quad {
        material: Some(json),
        ..Quad::default()
    };
    let scene = support::read(quad.json().as_bytes()).expect("reads");
    let mat = &scene.materials[0];
    assert_eq!(mat.technique_family, TechniqueFamily::Stage);
    assert_eq!(mat.technique_kind, TechniqueKind::TerrainVertexAlphaBlend);
    assert_eq!(
        mat.extended.surface_kind,
        ExtendedSurfaceKind::VertexAlphaBlend
    );
    assert!(mat.extended.alpha_to_coverage);
    assert!((mat.extended.sss_factor - 0.45).abs() < 1.0e-6);
    assert_eq!(mat.extended.sss_color, [0.9, 0.35, 0.2]);
    assert_eq!(mat.extended.tint_color, [0.8, 0.85, 0.9, 1.0]);
    assert_eq!(mat.extended.dd_material_factor, [0.6, 0.4, 0.0, 0.0]);
    assert_eq!(mat.extended.dd_material_uv_scale, [2.0, 3.0]);
    assert_eq!(mat.extended.dd_material_uv_offset, [0.25, 0.5]);
    assert_eq!(mat.extended.albedo_ex_texture.map(|t| t.image), Some(0));
    assert_eq!(mat.extended.normal_ex_texture.map(|t| t.image), Some(0));
    assert_eq!(mat.extended.lightmap_texture.map(|t| t.image), Some(0));
}

#[test]
fn texcoord_1_reads_into_vertex_uv1_and_defaults_to_zero_when_absent() {
    let absent = support::read(Quad::default().json().as_bytes()).expect("reads");
    assert_eq!(absent.draws[0].vertices[0].uv1, [0.0, 0.0]);
    assert_eq!(Vertex::default().uv1, [0.0, 0.0]);

    let mut bin = support::buffer();
    let uv1_ofs = bin.len();
    let uv1s = [[0.25f32, 0.75], [0.5, 0.5], [0.75, 0.25], [0.1, 0.9]];
    for pair in uv1s {
        for v in pair {
            bin.extend(v.to_le_bytes());
        }
    }
    let json = Quad {
        attributes: r#","NORMAL":1,"TEXCOORD_0":2,"TEXCOORD_1":5,"COLOR_0":3"#,
        ..Quad::default()
    }
    .json()
    .replace(
        r#""byteLength":204"#,
        &format!(r#""byteLength":{}"#, bin.len()),
    )
    .replace(
        r#"{"buffer":0,"byteOffset":192,"byteLength":12}]"#,
        &format!(
            r#"{{"buffer":0,"byteOffset":192,"byteLength":12}},{{"buffer":0,"byteOffset":{uv1_ofs},"byteLength":32}}]"#
        ),
    )
    .replace(
        r#"{"bufferView":4,"componentType":5123,"count":6,"type":"SCALAR"}]"#,
        r#"{"bufferView":4,"componentType":5123,"count":6,"type":"SCALAR"},{"bufferView":5,"componentType":5126,"count":4,"type":"VEC2"}]"#,
    );
    let scene = ddon_render::Scene::read(&ddon_render::Input {
        document: json.as_bytes(),
        file: &|uri| match uri {
            "mesh.bin" => Ok(bin.clone()),
            other => support::file(other),
        },
        decode: &support::decode,
    })
    .expect("reads");
    assert_eq!(scene.draws[0].vertices[0].uv, [0.0, 1.0]);
    assert_eq!(scene.draws[0].vertices[0].uv1, [0.25, 0.75]);
    assert_eq!(scene.draws[0].vertices[3].uv1, [0.1, 0.9]);
}

#[test]
fn image_kinds_classifies_extended_color_and_normal_slots() {
    let tex = |image: usize| -> Texture {
        Texture {
            image,
            sampler: ddon_render::Sampler {
                wrap_u: ddon_render::Wrap::Repeat,
                wrap_v: ddon_render::Wrap::Repeat,
                linear: true,
            },
            transform: ddon_render::UvTransform::IDENTITY,
        }
    };
    let mut mat = Material::default();
    mat.extended.albedo_ex_texture = Some(tex(0));
    mat.extended.normal_ex_texture = Some(tex(1));
    mat.extended.lightmap_texture = Some(tex(2));
    assert_eq!(
        image_kinds(&[mat], 3),
        [
            ImageKind::ColorSrgb,
            ImageKind::DataLinear,
            ImageKind::ColorSrgb,
        ]
    );
}

#[test]
fn shading_and_shading_tier_round_trip_as_snake_case() {
    use ddon_render::{ParseShadingError, ParseShadingTierError, Shading, ShadingTier};

    for (shading, expected) in [
        (Shading::Unlit, "unlit"),
        (Shading::Lit, "lit"),
        (Shading::Shaded, "shaded"),
        (Shading::Normals, "normals"),
    ] {
        assert_eq!(shading.as_str(), expected);
        assert_eq!(expected.parse::<Shading>(), Ok(shading));
    }
    assert_eq!(
        "invalid".parse::<Shading>(),
        Err(ParseShadingError("invalid".to_owned()))
    );

    for (tier, expected) in [
        (ShadingTier::Standard, "standard"),
        (ShadingTier::TechniqueMapped, "technique_mapped"),
        (ShadingTier::NativeSpkg, "native_spkg"),
    ] {
        assert_eq!(tier.as_str(), expected);
        assert_eq!(expected.parse::<ShadingTier>(), Ok(tier));
    }
    assert_eq!(
        "invalid".parse::<ShadingTier>(),
        Err(ParseShadingTierError("invalid".to_owned()))
    );
}
