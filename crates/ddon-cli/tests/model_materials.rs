//! `model export` writes the game's materials: the colour mask baked into the base colour per
//! colour set of the montage, each set a `KHR_materials_variants` variant, and the specular and
//! roughness of the material's states.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod model_fixture;

use ddon_cli::model::{
    Colors, Container, Exported, MaskConstants, Source, color_mask, export, export_colored,
    roughness,
};
use ddon_client::core::{RelOffset, Resource, Rest};
use ddon_client::material::{MaterialInfo, Materials, TextureData, TextureInfo, name_hash};
use ddon_client::model::vertex::Format;
use ddon_client::montage::color::ItemColor;
use ddon_client::montage::{Montage, OtherInfo};
use ddon_client::shader::{ConstantBuffer, Effect, Kept, Object, ObjectBody, Variable};
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::{Layout, Text};
use model_fixture::{MATERIAL, effect, element, extra, model};
use rstest::rstest;

/// The constants of the colour mask rows: rate 1, thresholds 1, the three colours each a
/// quarter in one channel.
const BASE: MaskConstants = MaskConstants {
    albedo: [1.0; 3],
    rate: [1.0; 3],
    threshold: [1.0; 3],
    colors: [[0.25, 1.0, 1.0], [1.0, 0.25, 1.0], [1.0, 1.0, 0.25]],
};

const fn with_threshold(threshold: [f32; 3]) -> MaskConstants {
    MaskConstants { threshold, ..BASE }
}

#[rstest]
#[case::no_mask([255, 255, 255], BASE, [255, 255, 255])]
#[case::the_first_region([0, 255, 255], BASE, [128, 255, 255])]
#[case::the_second_region([255, 0, 255], BASE, [255, 128, 255])]
#[case::the_third_region([255, 255, 0], BASE, [255, 255, 128])]
#[case::two_regions_at_threshold_x([0, 0, 255], BASE, [128, 128, 255])]
#[case::the_second_past_threshold_x([0, 0, 255], with_threshold([0.5, 1.0, 1.0]), [128, 255, 255])]
#[case::three_regions_at_thresholds_y_and_z([255, 0, 0], BASE, [255, 128, 128])]
#[case::the_third_past_threshold_y([0, 255, 0], with_threshold([1.0, 0.5, 1.0]), [128, 255, 255])]
#[case::the_third_past_threshold_z([255, 0, 0], with_threshold([1.0, 1.0, 0.5]), [255, 128, 255])]
#[case::half_the_rate([0, 255, 255], MaskConstants { rate: [0.5; 3], ..BASE }, [202, 255, 255])]
fn the_colour_mask_tints_each_region_by_its_colour_and_thresholds(
    #[case] mask: [u8; 3],
    #[case] constants: MaskConstants,
    #[case] expected: [u8; 3],
) {
    let [r, g, b] = mask;
    let texel = color_mask([255, 255, 255, 77], [r, g, b, 255], &constants);
    assert_eq!(texel, [expected[0], expected[1], expected[2], 77]);
}

#[rstest]
#[case::black(0, 0)]
#[case::a_quarter(64, 64)]
#[case::half(128, 128)]
#[case::white(255, 255)]
fn an_untinted_albedo_comes_back_through_gamma_2(#[case] value: u8, #[case] expected: u8) {
    let texel = color_mask([value; 4], [255; 4], &BASE);
    assert_eq!(texel[0], expected);
}

#[rstest]
#[case::thirty(30.0, 0.5)]
#[case::zero(0.0, 1.0)]
#[case::negative(-4.0, 1.0)]
#[case::two(2.0, 0.840_896_4)]
fn the_roughness_is_the_blinn_phong_exponent_s(#[case] shininess: f32, #[case] expected: f32) {
    assert!((roughness(shininess) - expected).abs() < 1e-6);
}

/// The paths the material names.
const ALBEDO: &str = "obj\\test\\body_NUKI";
const MASK: &str = "obj\\test\\body_CMM";

/// The fixture's effect file with the colour mask's objects: 3 `FAlbedo`, 4
/// `FAlbedoMapAddColorMask`, 5 `tColorMaskMap`, 6 `CBColorMask`, 7 `$Globals`.
fn colour_effect() -> Effect {
    let layout = extra(
        vec![element("TexCoord", 0, Format::F16, 2, 12)],
        &[0, 0x38, 0, 0x3c],
    );
    let mut effect = effect(&layout);
    let kept = || {
        ObjectBody::Kept(Kept {
            layout: Layout::Pc,
            at: 0,
            annotation_num: 0,
            annotations: 0,
            bytes: Vec::new(),
        })
    };
    let variable = |name: &str, offset, size| Variable {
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
    };
    let buffer = |variables, words| {
        ObjectBody::ConstantBuffer(ConstantBuffer {
            id: 0,
            variables,
            initial_values: vec![0; words],
        })
    };
    let object = |name: &str, kind, body| {
        Some(Object {
            name: Some(Text::from(name)),
            sname: None,
            kind,
            attr: 0,
            sindex: 0,
            index: 0,
            hash: 0,
            body,
        })
    };
    effect.objects.extend([
        object("FAlbedo", 2, kept()),
        object("FAlbedoMapAddColorMask", 2, kept()),
        object("tColorMaskMap", 1, kept()),
        object(
            "CBColorMask",
            0,
            buffer(
                vec![
                    variable("fColorMaskRate", 0, 3),
                    variable("fColorMaskThreshold", 4, 3),
                    variable("fColorMaskColor1", 8, 4),
                    variable("fColorMaskColor2", 12, 4),
                    variable("fColorMaskColor3", 16, 4),
                ],
                20,
            ),
        ),
        object(
            "$Globals",
            0,
            buffer(
                vec![
                    variable("fSpecularColor", 0, 3),
                    variable("fShininess", 3, 1),
                ],
                4,
            ),
        ),
    ]);
    effect
}

/// One STATE: its type, value and handle.
fn state(kind: u32, value: u32, handle: u32) -> [u32; 3] {
    [kind, value, handle]
}

/// A material file whose material [`MATERIAL`] chooses the colour mask, samples [`ALBEDO`] and
/// [`MASK`], and holds `CBColorMask` (rate and thresholds 1, colours white) and `$Globals`
/// (specular 0.5, shininess 30).
fn colour_materials() -> Materials {
    let states = [
        state(0, 4, 3),
        state(3, 1, 2),
        state(3, 2, 5),
        state(1, 60, 6),
        state(1, 140, 7),
    ];
    let mut words: Vec<u32> = states.iter().flatten().copied().collect();
    let mask: [f32; 20] = [
        1.0, 1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
        1.0, 1.0,
    ];
    words.extend(mask.iter().map(|value| value.to_bits()));
    words.extend([0.5f32, 0.5, 0.5, 30.0].iter().map(|value| value.to_bits()));
    let data: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    let path = |path: &str| TextureInfo {
        dti: 0x241f_5deb,
        data: TextureData::Path {
            path: Text::from(path),
            fill: vec![0; 64 - path.len() - 1],
        },
    };
    Materials {
        shader_version: 0,
        textures: vec![path(ALBEDO), path(MASK)],
        materials: vec![MaterialInfo {
            dti: 0x655a_905b,
            name: name_hash(MATERIAL.as_bytes()),
            state_bufsize: u32::try_from(data.len()).expect("a small block"),
            bsstate: 0,
            dsstate: 0,
            rsstate: 0,
            state_num: 5,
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
            blend_factor: [1.0; 4],
            animation_bufsize: 0,
            states: RelOffset(Some(0)),
            animation_list: RelOffset(None),
        }],
        data: Rest(data),
    }
}

/// A 4×4 BC1 texture of one colour: red for the albedo, and for the mask (whose red channel
/// marks no region and whose green and blue mark the second and third in full).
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

/// The second colour's red channel of each set: a quarter, none, all.
const SECOND: [f32; 3] = [0.25, 0.0, 1.0];

/// A montage of `model_type` with three colour sets for material slot 0, set `n`'s second
/// colour [`SECOND`]`[n]` and its specular `n`.
fn montage(model_type: u32) -> Montage {
    let mut data = Vec::new();
    for (set, second) in SECOND.iter().enumerate() {
        let mut record = [0u8; 0x60];
        let mut put = |at: usize, value: f32| {
            record[at..at + 4].copy_from_slice(&value.to_le_bytes());
        };
        let specular = f32::from(u8::try_from(set).expect("a set"));
        for (at, value) in [(0, specular), (4, specular), (8, specular)] {
            put(at, value);
        }
        for channel in 0..4 {
            put(0x20 + 4 * channel, 1.0);
            put(0x30 + 4 * channel, *second);
            put(0x40 + 4 * channel, 1.0);
        }
        data.extend(record);
    }
    Montage {
        model_type,
        parts_num: 0,
        montage_num: 0,
        montage_max: 0,
        color_num: 3,
        material_num: 1,
        other: OtherInfo {
            swing: false,
            dummy: 0,
        },
        parts: RelOffset(None),
        mindex: RelOffset(None),
        montage: RelOffset(None),
        color: RelOffset(Some(0)),
        hide: RelOffset(None),
        se: RelOffset(None),
        body: RelOffset(None),
        expression: RelOffset(None),
        data: Rest(data),
    }
}

/// The fixture's model, with texture coordinates, exported with the colour mask's material
/// file and `colors`.
fn exported(colors: Option<&Colors<'_>>) -> Exported {
    let layout = extra(
        vec![element("TexCoord", 0, Format::F16, 2, 12)],
        &[0, 0x38, 0, 0x3c],
    );
    let model = model(&layout, 0);
    let effect = colour_effect();
    let materials = colour_materials();
    let textures = |path: &str| {
        if path == ALBEDO || path == MASK {
            ddon_cli::model::TextureLookup::from(Ok(texture()))
        } else {
            ddon_cli::model::TextureLookup::from(Err(format!("no {path}.tex")))
        }
    };
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect: &effect,
        materials: Some(&materials),
        texture: &textures,
    };
    match colors {
        Some(colors) => export_colored(&source, colors, Container::Gltf, "test"),
        None => export(&source, Container::Gltf, "test"),
    }
    .expect("the model exports")
}

/// The red channel of the first texel of material `material`'s base colour image.
fn base_red(exported: &Exported, gltf: &gltf::Gltf, material: usize) -> u8 {
    let material = gltf.materials().nth(material).expect("the material");
    let info = material
        .pbr_metallic_roughness()
        .base_color_texture()
        .expect("a base colour");
    let uri = match info.texture().source().source() {
        gltf::image::Source::Uri { uri, .. } => Some(uri),
        gltf::image::Source::View { .. } => None,
    };
    let uri = uri.expect("an image file");
    let (_, png) = exported
        .images
        .iter()
        .find(|(name, _)| name == uri)
        .expect("the image is written");
    let image = image::load_from_memory(png).expect("a PNG").to_rgba8();
    image.get_pixel(0, 0).0[0]
}

/// Each variant's material, by the first primitive's mappings, in variant order.
fn variant_materials(gltf: &gltf::Gltf) -> Vec<usize> {
    let mesh = gltf.meshes().next().expect("a mesh");
    let primitive = mesh.primitives().next().expect("a primitive");
    let mut mapped: Vec<(usize, usize)> = primitive
        .mappings()
        .flat_map(|mapping| {
            let material = mapping.material().index().expect("a material");
            mapping
                .variants()
                .iter()
                .map(move |variant| (usize::try_from(*variant).expect("a variant"), material))
                .collect::<Vec<_>>()
        })
        .collect();
    mapped.sort_unstable();
    mapped.into_iter().map(|(_, material)| material).collect()
}

#[rstest]
#[case::the_first_set(0, 0, Some(0), 128)]
#[case::past_color_num_wraps(4, 0, Some(1), 0)]
#[case::color_no_below_0_picks_none(-1, 0, None, 255)]
#[case::model_type_9_with_no_montage_picks_none(0, 9, None, 255)]
fn each_colour_set_is_a_variant_and_the_item_s_set_the_document_s_own(
    #[case] color_no: i32,
    #[case] model_type: u32,
    #[case] set: Option<u32>,
    #[case] own_red: u8,
) {
    let montage = montage(model_type);
    let colors = Colors {
        montage: &montage,
        item: ItemColor {
            model_parts: 0,
            color_no,
        },
    };
    let exported = exported(Some(&colors));
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    let color = exported.sidecar.color.as_ref().expect("the colour sets");
    assert_eq!((color.sets, color.set), (3, set));
    assert_eq!(gltf.variants().map(Iterator::count), Some(3));
    assert_eq!(base_red(&exported, &gltf, 0), own_red);
    let reds: Vec<u8> = variant_materials(&gltf)
        .into_iter()
        .map(|material| base_red(&exported, &gltf, material))
        .collect();
    assert_eq!(reds, [128, 0, 255]);
    let material = gltf.materials().next().expect("a material");
    assert_eq!(material.alpha_mode(), gltf::material::AlphaMode::Mask);
    assert_eq!(material.alpha_cutoff(), Some(121.0 / 255.0));
}

#[test]
fn a_material_without_a_montage_keeps_one_material_with_its_own_colours() {
    let exported = exported(None);
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    assert!(exported.sidecar.color.is_none());
    assert!(gltf.variants().is_none());
    assert_eq!(gltf.materials().count(), 1);
    assert_eq!(base_red(&exported, &gltf, 0), 255);
    let material = gltf.materials().next().expect("a material");
    assert!((material.pbr_metallic_roughness().roughness_factor() - 0.5).abs() < 1e-6);
    let specular = material.specular().expect("KHR_materials_specular");
    assert_eq!(specular.specular_color_factor(), [0.5; 3]);
    let extras = material.extras().as_ref().expect("the material's extras");
    let extras: serde_json::Value = serde_json::from_str(extras.get()).expect("JSON");
    let functions = &extras["ddon"]["states"]["functions"];
    assert_eq!(functions["FAlbedo"], "FAlbedoMapAddColorMask");
}
