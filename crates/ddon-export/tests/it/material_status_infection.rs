//! Unit tests for `cDDMaterialCtrl` detail/status baking (`tDDMaterialAlbedoMapEx`,
//! `tDDMaterialNormalMapEx`, `CBDDMaterialParam.fDDMaterialFactor`, UV transforms, and
//! [`MaterialStatus`] presets) as well as `tThinMap` and `tAlbedoBurnMap` emissive translation.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::Resource;
use ddon_client::material::{
    MaterialInfo, Materials, State, StateBlock, StateKind, TextureData, TextureInfo, name_hash,
};
use ddon_client::model::vertex::Format;
use ddon_client::montage::color::{ColorInfo, ItemColor};
use ddon_client::montage::{Montage, OtherInfo};
use ddon_client::shader::{ConstantBuffer, Effect, Kept, Object, ObjectBody, Variable};
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::{Layout, Text};
use ddon_client_test::fixture::model::{MATERIAL, effect, element, extra, model};
use ddon_export::model::{
    BurnCommon, Colors, Container, DdMaterialParam, ExportOptions, Exported, MaterialCtrl,
    MaterialStatus, Source, StatusPreset, TextureLookup, albedo_color, detail_albedo,
    detail_normal, export, export_colored, export_with_options,
};
use gltf::material::AlphaMode;
use rstest::rstest;

const ALBEDO: &str = "obj\\test\\mat_BM";
const ALBEDO_EX: &str = "obj\\test\\mat_ex_BM";
const NORMAL: &str = "obj\\test\\mat_NM";
const DETAIL_NM: &str = "obj\\test\\mat_detail_NM";
const NORMAL_EX: &str = "obj\\test\\mat_ex_NM";
const THIN: &str = "obj\\test\\mat_THIN";
const BURN: &str = "obj\\test\\mat_BURN";
const EMISSION: &str = "obj\\test\\mat_EM";

fn kept() -> ObjectBody {
    ObjectBody::Kept(Kept {
        layout: Layout::Pc,
        at: 0,
        annotation_num: 0,
        annotations: 0,
        bytes: Vec::new(),
    })
}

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

fn variable(name: &str, offset: u16, size: u16) -> Variable {
    Variable {
        name: Some(Text::from(name)),
        attr: 0,
        ctype: 3,
        size,
        type_info: 0,
        sname: None,
        sindex: 0,
        offset,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

fn cbuffer(variables: Vec<Variable>, words: usize) -> ObjectBody {
    ObjectBody::ConstantBuffer(ConstantBuffer {
        id: 0,
        variables,
        initial_values: vec![0; words],
    })
}

fn state(kind: StateKind, value: u32, handle: u32) -> State {
    State {
        kind,
        group: 0,
        index: 0,
        value,
        handle,
    }
}

fn rgba_tex(pixels: &[[u8; 4]], width: u16, height: u16) -> Vec<u8> {
    let header = Header {
        attr: 0,
        prebias: 0,
        kind: 2,
        level_count: 1,
        width,
        height,
        array_count: 1,
        format: 7,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    };
    let raw: Vec<u8> = pixels.iter().flat_map(|px| *px).collect();
    Texture::V209d(Image {
        header,
        sh_factor: None,
        subresources: vec![raw],
    })
    .write(Layout::Pc)
    .expect("texture writes")
}

fn solid_tex(px: [u8; 4]) -> Vec<u8> {
    rgba_tex(&[px; 16], 4, 4)
}

fn texcoord_model() -> (ddon_client::model::Model, Effect) {
    let layout = extra(
        vec![element("TexCoord", 0, Format::F16, 2, 12)],
        &[0, 0x38, 0, 0x3c],
    );
    (model(&layout, 0), effect(&layout))
}

fn mat_info(textures: &[&str], states: Vec<State>, constants: Vec<f32>) -> Materials {
    Materials {
        shader_version: 0,
        textures: textures
            .iter()
            .map(|path| TextureInfo {
                dti: 0x241f_5deb,
                data: TextureData::Path {
                    path: Text::from(*path),
                },
            })
            .collect(),
        materials: vec![MaterialInfo {
            dti: 0x655a_905b,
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
                states,
                constants: constants.into_iter().map(f32::to_bits).collect(),
            },
            animation: None,
        }],
    }
}

fn image_pixel(exported: &Exported, uri: &str, x: u32, y: u32) -> [u8; 4] {
    let (_, png) = exported
        .images
        .iter()
        .find(|(name, _)| name == uri)
        .expect("image exists");
    image::load_from_memory(png)
        .expect("valid PNG")
        .to_rgba8()
        .get_pixel(x, y)
        .0
}

fn tex_uri(tex: &gltf::texture::Info<'_>) -> String {
    match tex.texture().source().source() {
        gltf::image::Source::Uri { uri, .. } => uri.to_owned(),
        gltf::image::Source::View { .. } => String::new(),
    }
}

#[rstest]
#[case::factor_zero_keeps_albedo(0.0, [1.0, 1.0], [0.0, 0.0], [255, 0, 0, 255], "test.mat_BM.png")]
#[case::factor_half_blends(0.5, [1.0, 1.0], [0.0, 0.0], detail_albedo([255, 0, 0, 255], [0, 0, 255, 255], 0.5), "test.mat_BM.dd_albedo.png")]
#[case::factor_one_with_uv_offset(1.0, [1.0, 1.0], [0.5, 0.0], [0, 255, 0, 255], "test.mat_BM.dd_albedo.png")]
fn detail_albedo_ex_bakes_with_factor_and_uv_transform(
    #[case] factor: f32,
    #[case] uv_scale: [f32; 2],
    #[case] uv_offset: [f32; 2],
    #[case] expected_px0: [u8; 4],
    #[case] expected_uri: &str,
) {
    let (model, mut eff) = texcoord_model();
    eff.objects.extend(
        [
            object("FAlbedo", 2, kept()),
            object("FAlbedoMap", 2, kept()),
            object("tDDMaterialAlbedoMapEx", 1, kept()),
            object(
                "CBDDMaterialParam",
                0,
                cbuffer(
                    vec![
                        variable("fDDMaterialFactor", 0, 4),
                        variable("fDDMaterialUVScale", 4, 2),
                        variable("fDDMaterialUVOffset", 6, 2),
                    ],
                    8,
                ),
            ),
        ]
        .map(Some),
    );
    let states = vec![
        state(StateKind::Function, 4, 3),
        state(StateKind::Texture, 1, 2),
        state(StateKind::Texture, 2, 5),
        state(StateKind::ConstantBuffer, 48, 6),
    ];
    let constants = vec![
        factor,
        0.0,
        0.0,
        0.0,
        uv_scale[0],
        uv_scale[1],
        uv_offset[0],
        uv_offset[1],
    ];
    let materials = mat_info(&[ALBEDO, ALBEDO_EX], states, constants);
    // 2x2 detail map: left half blue, right half green (shifted by +0.5 offset to green).
    let ex_map = rgba_tex(
        &[
            [0, 0, 255, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [0, 255, 0, 255],
        ],
        2,
        2,
    );
    let textures = |path: &str| match path {
        ALBEDO => TextureLookup::from(Ok(solid_tex([255, 0, 0, 255]))),
        ALBEDO_EX => TextureLookup::from(Ok(ex_map.clone())),
        _ => TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(format!(
            "missing {path}"
        )))),
    };
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect: &eff,
        materials: Some(&materials),
        texture: &textures,
    };
    let exported = export(&source, Container::Gltf, "test").expect("exports");
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("valid glTF");
    let mat = gltf.materials().next().expect("material 0");
    let base = mat
        .pbr_metallic_roughness()
        .base_color_texture()
        .expect("base color");
    let uri = tex_uri(&base);
    assert_eq!(uri, expected_uri);
    assert_eq!(image_pixel(&exported, &uri, 0, 0), expected_px0);
    assert_eq!(
        exported.sidecar.materials[0].not_applied,
        Vec::<String>::new()
    );
}

#[rstest]
#[case::factor_zero_keeps_normal([0.0, 0.0, 0.0, 0.0], false, [127, 127, 255, 255], "test.mat_NM.png")]
#[case::factor_x_blends_ex_normal([0.3, 0.0, 0.0, 0.0], false, detail_normal([127, 127, 255, 255], [255, 127, 255, 255], 0.3), "test.mat_NM.dd_normal.png")]
#[case::factor_y_overrides_x([0.1, 1.0, 0.0, 0.0], false, detail_normal([127, 127, 255, 255], [255, 127, 255, 255], 1.0), "test.mat_NM.dd_normal.png")]
#[case::combined_with_detail_normal([0.5, 0.5, 0.0, 0.0], true, detail_normal(detail_normal([127, 127, 255, 255], [127, 255, 255, 255], 0.5), [255, 127, 255, 255], 0.5), "test.mat_NM.detail.dd_normal.png")]
fn detail_normal_ex_blends_with_factor_and_standard_detail(
    #[case] factor: [f32; 4],
    #[case] with_standard_detail: bool,
    #[case] expected_px: [u8; 4],
    #[case] expected_uri: &str,
) {
    let (model, mut eff) = texcoord_model();
    eff.objects.extend(
        [
            object("FBump", 2, kept()),
            object("FBumpDetailNormalMap", 2, kept()),
            object("tNormalMap", 1, kept()),
            object("tDetailNormalMap", 1, kept()),
            object("tDDMaterialNormalMapEx", 1, kept()),
            object(
                "$Globals",
                0,
                cbuffer(vec![variable("fDetailNormalPower", 0, 1)], 1),
            ),
            object(
                "CBDDMaterialParam",
                0,
                cbuffer(vec![variable("fDDMaterialFactor", 0, 4)], 4),
            ),
        ]
        .map(Some),
    );
    let mut states = vec![
        state(StateKind::Texture, 1, 5),
        state(StateKind::Texture, 3, 7),
    ];
    let mut constants = vec![factor[0], factor[1], factor[2], factor[3]];
    if with_standard_detail {
        states.push(state(StateKind::Function, 4, 3));
        states.push(state(StateKind::Texture, 2, 6));
        let base = u32::try_from(((states.len() + 2) * 12).next_multiple_of(16)).expect("offset");
        states.push(state(StateKind::ConstantBuffer, base, 9));
        states.push(state(StateKind::ConstantBuffer, base + 16, 8));
        constants.push(0.5);
    } else {
        let base = u32::try_from(((states.len() + 1) * 12).next_multiple_of(16)).expect("offset");
        states.push(state(StateKind::ConstantBuffer, base, 9));
    }
    let materials = mat_info(&[NORMAL, DETAIL_NM, NORMAL_EX], states, constants);
    let textures = |path: &str| match path {
        NORMAL => TextureLookup::from(Ok(solid_tex([127, 127, 255, 255]))),
        DETAIL_NM => TextureLookup::from(Ok(solid_tex([127, 255, 255, 255]))),
        NORMAL_EX => TextureLookup::from(Ok(solid_tex([255, 127, 255, 255]))),
        _ => TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(format!(
            "missing {path}"
        )))),
    };
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect: &eff,
        materials: Some(&materials),
        texture: &textures,
    };
    let exported = export(&source, Container::Gltf, "test").expect("exports");
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("valid glTF");
    let mat = gltf.materials().next().expect("material 0");
    let normal = mat.normal_texture().expect("normal texture");
    let uri = match normal.texture().source().source() {
        gltf::image::Source::Uri { uri, .. } => uri.to_owned(),
        gltf::image::Source::View { .. } => String::new(),
    };
    assert_eq!(uri, expected_uri);
    assert_eq!(image_pixel(&exported, &uri, 0, 0), expected_px);
}

#[rstest]
#[case::preset_stone(MaterialStatus::Preset { preset: StatusPreset::Stone, intensity: 1.0 }, [0, 255, 0, 255])]
#[case::detail_factor_half(MaterialStatus::DetailFactor { factor: [0.5, 0.0, 0.0, 0.0], uv_scale: [1.0, 1.0], uv_offset: [0.0, 0.0] }, detail_albedo([255, 255, 255, 255], [0, 255, 0, 255], 0.5))]
#[case::custom_burn_and_factor(MaterialStatus::Custom(MaterialCtrl {
    dd_material: Some(DdMaterialParam { factor: [0.25, 0.0, 0.0, 0.0], uv_scale: [1.0, 1.0], uv_offset: [0.0, 0.0] }),
    burn_common: Some(BurnCommon { blend_map_color: Some([0.5, 0.5, 0.5]), ..BurnCommon::default() }),
}), detail_albedo(albedo_color([255, 255, 255, 255], [1.0; 3]), [0, 255, 0, 255], 0.25))]
fn material_status_options_override_burn_material_without_not_baked_error(
    #[case] status: MaterialStatus,
    #[case] expected_px: [u8; 4],
) {
    let (model, mut eff) = texcoord_model();
    eff.objects.extend(
        [
            object("FAlbedo", 2, kept()),
            object("FBurnSimpleAlbedoMapAddBurnMap", 2, kept()),
            object("tAlbedoBurnMap", 1, kept()),
            object("tDDMaterialAlbedoMapEx", 1, kept()),
            object(
                "CBDDMaterialParam",
                0,
                cbuffer(vec![variable("fDDMaterialFactor", 0, 4)], 4),
            ),
            object(
                "CBBurnCommon",
                0,
                cbuffer(
                    vec![
                        variable("fBBlendMapColor", 0, 3),
                        variable("fBAlphaClipThreshold", 3, 1),
                        variable("fBBlendAlphaThreshold", 4, 1),
                        variable("fBBlendAlphaBand", 5, 1),
                        variable("fBAlbedoBlendRate", 6, 1),
                    ],
                    7,
                ),
            ),
        ]
        .map(Some),
    );
    let states = vec![
        state(StateKind::Function, 4, 3),
        state(StateKind::Texture, 1, 2),
        state(StateKind::Texture, 2, 5),
        state(StateKind::Texture, 3, 6),
        state(StateKind::ConstantBuffer, 80, 7),
        state(StateKind::ConstantBuffer, 96, 8),
    ];
    let constants = vec![
        0.0, 0.0, 0.0, 0.0, // fDDMaterialFactor at rest
        1.0, 1.0, 1.0, // blend_color
        0.0, // clip
        0.0, // threshold
        0.0, // band
        0.0, // rate
    ];
    let materials = mat_info(&[ALBEDO, BURN, ALBEDO_EX], states, constants);
    let textures = |path: &str| match path {
        ALBEDO | BURN => TextureLookup::from(Ok(solid_tex([255, 255, 255, 255]))),
        ALBEDO_EX => TextureLookup::from(Ok(solid_tex([0, 255, 0, 255]))),
        _ => TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(format!(
            "missing {path}"
        )))),
    };
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect: &eff,
        materials: Some(&materials),
        texture: &textures,
    };
    let options = ExportOptions {
        status,
        ..ExportOptions::default()
    };
    let exported =
        export_with_options(&source, &options, Container::Gltf, "test").expect("exports");
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("valid glTF");
    let mat = gltf.materials().next().expect("material 0");
    let base = mat
        .pbr_metallic_roughness()
        .base_color_texture()
        .expect("base");
    let uri = tex_uri(&base);
    assert_eq!(image_pixel(&exported, &uri, 0, 0), expected_px);
    assert!(
        exported.sidecar.materials[0].not_applied.is_empty(),
        "{:?}",
        exported.sidecar.materials[0].not_applied
    );
    let extras: serde_json::Value =
        serde_json::from_str(mat.extras().as_ref().expect("extras").get()).expect("JSON");
    assert!(extras["ddon"]["material_ctrl"]["dd_material"].is_object());
    assert!(extras["ddon"]["material_ctrl"]["burn_common"].is_object());
}

#[rstest]
#[case::opaque_membrane(false, AlphaMode::Blend, [255, 255, 255, 255], [255, 255, 255, 128])]
#[case::masked_wing_keeps_mask(true, AlphaMode::Mask, [255, 255, 255, 255], [255, 255, 255, 128])]
#[case::thick_region_stays_opaque(false, AlphaMode::Blend, [0, 0, 0, 255], [255, 255, 255, 255])]
fn thin_map_translates_opacity_and_alpha_mode_preserving_extras(
    #[case] alphatest: bool,
    #[case] expected_alpha_mode: AlphaMode,
    #[case] thin_px: [u8; 4],
    #[case] expected_px: [u8; 4],
) {
    let (model, mut eff) = texcoord_model();
    eff.objects.push(Some(object("tThinMap", 1, kept())));
    let states = vec![
        state(StateKind::Texture, 1, 2),
        state(StateKind::Texture, 2, 3),
    ];
    let mut materials = mat_info(&[ALBEDO, THIN], states, Vec::new());
    materials.materials[0].alphatest = alphatest;
    materials.materials[0].alphatest_func = 4;
    materials.materials[0].alphatest_ref = 100;
    let textures = |path: &str| match path {
        ALBEDO => TextureLookup::from(Ok(solid_tex([255, 255, 255, 255]))),
        THIN => TextureLookup::from(Ok(solid_tex(thin_px))),
        _ => TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(format!(
            "missing {path}"
        )))),
    };
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect: &eff,
        materials: Some(&materials),
        texture: &textures,
    };
    let exported = export(&source, Container::Gltf, "test").expect("exports");
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("valid glTF");
    let mat = gltf.materials().next().expect("material 0");
    assert_eq!(mat.alpha_mode(), expected_alpha_mode);
    let base = mat
        .pbr_metallic_roughness()
        .base_color_texture()
        .expect("base");
    let uri = tex_uri(&base);
    assert_eq!(image_pixel(&exported, &uri, 0, 0), expected_px);
    let extras: serde_json::Value =
        serde_json::from_str(mat.extras().as_ref().expect("extras").get()).expect("JSON");
    assert_eq!(
        extras["ddon"]["states"]["textures"]["tThinMap"]["path"],
        THIN
    );
}

#[rstest]
#[case::burn_growth_emissive(false, 0.2, 0.6, AlphaMode::Mask, [0.8, 0.2, 0.1], 255)]
#[case::explicit_emission_map_with_color(true, 0.0, 0.0, AlphaMode::Opaque, [0.4, 0.8, 0.2], 255)]
fn burn_and_emissive_growth_materials_translate_emissive_and_mask(
    #[case] has_emission_map: bool,
    #[case] clip: f32,
    #[case] threshold: f32,
    #[case] expected_alpha_mode: AlphaMode,
    #[case] expected_factor: [f32; 3],
    #[case] expected_emissive_px: u8,
) {
    let (model, mut eff) = texcoord_model();
    eff.objects.extend(
        [
            object("FAlbedo", 2, kept()),
            object("FBurnSimpleAlbedoMapAddBurnMap", 2, kept()),
            object("tAlbedoBurnMap", 1, kept()),
            object("tEmissionMap", 1, kept()),
            object(
                "CBBurnCommon",
                0,
                cbuffer(
                    vec![
                        variable("fBBlendMapColor", 0, 3),
                        variable("fBAlphaClipThreshold", 3, 1),
                        variable("fBBlendAlphaThreshold", 4, 1),
                        variable("fBBlendAlphaBand", 5, 1),
                        variable("fBAlbedoBlendRate", 6, 1),
                    ],
                    7,
                ),
            ),
            object(
                "$Globals",
                0,
                cbuffer(vec![variable("fEmissionColor", 0, 3)], 3),
            ),
        ]
        .map(Some),
    );
    let mut states = vec![
        state(StateKind::Function, 4, 3),
        state(StateKind::Texture, 1, 2),
        state(StateKind::Texture, 2, 5),
    ];
    let mut constants = vec![0.8, 0.2, 0.1, clip, threshold, 0.0, 0.0];
    if has_emission_map {
        states.push(state(StateKind::Texture, 3, 6));
        let base = u32::try_from(((states.len() + 2) * 12).next_multiple_of(16)).expect("offset");
        states.push(state(StateKind::ConstantBuffer, base, 7));
        states.push(state(StateKind::ConstantBuffer, base + 28, 8));
        constants.extend([0.4, 0.8, 0.2]);
    } else {
        let base = u32::try_from(((states.len() + 1) * 12).next_multiple_of(16)).expect("offset");
        states.push(state(StateKind::ConstantBuffer, base, 7));
    }
    let materials = mat_info(&[ALBEDO, BURN, EMISSION], states, constants);
    let textures = |path: &str| match path {
        ALBEDO => TextureLookup::from(Ok(solid_tex([200, 200, 200, 255]))),
        BURN => TextureLookup::from(Ok(solid_tex([0, 64, 0, 255]))), // m = 64/255 ≈ 0.25 (> clip 0.2, < threshold 0.6)
        EMISSION => TextureLookup::from(Ok(solid_tex([255, 255, 255, 255]))),
        _ => TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(format!(
            "missing {path}"
        )))),
    };
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect: &eff,
        materials: Some(&materials),
        texture: &textures,
    };
    let exported = export(&source, Container::Gltf, "test").expect("exports");
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("valid glTF");
    let mat = gltf.materials().next().expect("material 0");
    assert_eq!(mat.alpha_mode(), expected_alpha_mode);
    assert_eq!(mat.emissive_factor(), expected_factor);
    let emissive = mat.emissive_texture().expect("emissive texture");
    let uri = tex_uri(&emissive);
    assert_eq!(image_pixel(&exported, &uri, 0, 0)[0], expected_emissive_px);
    let extras: serde_json::Value =
        serde_json::from_str(mat.extras().as_ref().expect("extras").get()).expect("JSON");
    assert!(extras["ddon"]["states"]["constants"]["CBBurnCommon.fBBlendMapColor"].is_array());
}

#[rstest]
#[case::disabled_emission_ignores_grey_constant(false, [0.5, 0.5, 0.5], 0.0, 0.2)]
#[case::inactive_burn_with_band_stays_non_emissive(true, [0.5, 0.5, 0.5], 0.0, 0.2)]
fn disabled_emission_and_inactive_burn_leave_emissive_zero_and_specular_disabled(
    #[case] with_burn: bool,
    #[case] emission_color: [f32; 3],
    #[case] threshold: f32,
    #[case] band: f32,
) {
    let (model, mut eff) = texcoord_model();
    // eff starts with [None, IATest(1), tAlbedoMap(2)].
    eff.objects.extend(
        [
            object("FEmission", 2, kept()),        // 3
            object("FSpecular", 2, kept()),        // 4
            object("FSpecularDisable", 2, kept()), // 5
            object("tAlbedoBurnMap", 1, kept()),   // 6
            object(
                "$Globals", // 7
                0,
                cbuffer(
                    vec![
                        variable("fEmissionColor", 0, 3),
                        variable("fSpecularColor", 3, 3),
                        variable("fShininess", 6, 1),
                    ],
                    7,
                ),
            ),
            object(
                "CBBurnCommon", // 8
                0,
                cbuffer(
                    vec![
                        variable("fBBlendMapColor", 0, 3),
                        variable("fBBlendAlphaThreshold", 3, 1),
                        variable("fBBlendAlphaBand", 4, 1),
                    ],
                    5,
                ),
            ),
        ]
        .map(Some),
    );
    let mut states = vec![
        state(StateKind::Function, 3, 3),
        state(StateKind::Function, 5, 4),
        state(StateKind::Texture, 1, 2),
    ];
    let mut constants = vec![
        emission_color[0],
        emission_color[1],
        emission_color[2],
        1.0,
        1.0,
        1.0,
        32.0,
    ];
    if with_burn {
        states.push(state(StateKind::Texture, 2, 6));
        let base = u32::try_from(((states.len() + 2) * 12).next_multiple_of(16)).expect("offset");
        states.push(state(StateKind::ConstantBuffer, base, 7));
        states.push(state(StateKind::ConstantBuffer, base + 28, 8));
        constants.extend([1.0, 0.5, 0.2, threshold, band]);
    } else {
        let base = u32::try_from(((states.len() + 1) * 12).next_multiple_of(16)).expect("offset");
        states.push(state(StateKind::ConstantBuffer, base, 7));
    }
    let materials = mat_info(&[ALBEDO, BURN], states, constants);
    let textures = |path: &str| match path {
        ALBEDO => TextureLookup::from(Ok(solid_tex([200, 200, 200, 255]))),
        BURN => TextureLookup::from(Ok(solid_tex([0, 64, 0, 255]))),
        _ => TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(format!(
            "missing {path}"
        )))),
    };
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect: &eff,
        materials: Some(&materials),
        texture: &textures,
    };
    let exported = export(&source, Container::Gltf, "test").expect("exports");
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("valid glTF");
    let mat = gltf.materials().next().expect("material 0");
    assert_eq!(mat.emissive_factor(), [0.0, 0.0, 0.0]);
    assert!(mat.emissive_texture().is_none());
    assert!(mat.specular().is_none());
    assert_eq!(mat.pbr_metallic_roughness().roughness_factor(), 1.0);
}

#[test]
fn color_variants_inherit_surface_map_emissive_factor_before_cloning() {
    let (model, mut eff) = texcoord_model();
    // eff starts with [None, IATest(1), tAlbedoMap(2)].
    eff.objects.extend(
        [
            object("FAlbedo", 2, kept()),                // 3
            object("FAlbedoMapAddColorMask", 2, kept()), // 4
            object("FEmission", 2, kept()),              // 5
            object("FEmissionMap", 2, kept()),           // 6
            object("tColorMaskMap", 1, kept()),          // 7
            object("tEmissionMap", 1, kept()),           // 8
            object(
                "$Globals", // 9
                0,
                cbuffer(vec![variable("fEmissionColor", 0, 3)], 3),
            ),
        ]
        .map(Some),
    );
    let states = vec![
        state(StateKind::Function, 4, 3),
        state(StateKind::Function, 6, 5),
        state(StateKind::Texture, 1, 2),
        state(StateKind::Texture, 2, 7),
        state(StateKind::Texture, 3, 8),
        state(StateKind::ConstantBuffer, 80, 9),
    ];
    let materials = mat_info(&[ALBEDO, BURN, EMISSION], states, vec![0.0, 0.0, 0.0]);
    let textures = |path: &str| match path {
        ALBEDO | BURN | EMISSION => TextureLookup::from(Ok(solid_tex([255, 255, 255, 255]))),
        _ => TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(format!(
            "missing {path}"
        )))),
    };
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect: &eff,
        materials: Some(&materials),
        texture: &textures,
    };
    let color_record = |r: f32| ColorInfo {
        index: 0,
        reflective: [0.0; 3],
        specular: [0.5, 0.5, 0.5],
        colormask1: [r, 0.5, 0.5, 1.0],
        colormask2: [1.0; 4],
        colormask3: [1.0; 4],
    };
    let montage = Montage {
        model_type: 0,
        color_num: 2,
        material_num: 1,
        other: OtherInfo {
            swing: false,
            dummy: 0,
        },
        parts: Vec::new(),
        mindex: Vec::new(),
        montages: Vec::new(),
        color: vec![color_record(0.2), color_record(0.8)],
        hide: Vec::new(),
        se: Vec::new(),
        body: Vec::new(),
        expression: Vec::new(),
    };
    let colors = Colors {
        montage: &montage,
        item: ItemColor {
            model_parts: 0,
            color_no: 0,
        },
    };
    let exported = export_colored(&source, &colors, Container::Gltf, "test").expect("exports");
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("valid glTF");
    let mats: Vec<_> = gltf.materials().collect();
    assert_eq!(mats.len(), 2);
    for mat in mats {
        assert_eq!(mat.emissive_factor(), [0.0, 0.0, 0.0]);
    }
}
