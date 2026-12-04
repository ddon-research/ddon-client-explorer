//! `model export` writes the game's materials: the colour mask baked into the base colour per
//! colour set of the montage, each set a `KHR_materials_variants` variant, and the specular and
//! roughness of the material's states.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod model_fixture;

use ddon_cli::model::{
    Colors, Container, Edit, Exported, MaskConstants, PaletteVariants, SkinConstants, Source,
    albedo_color, color_mask, detail_normal, edit_skin, export, export_colored, export_edited,
    roughness,
};
use ddon_cli::verify::{self, Files};
use ddon_cli::{Context, Failure, run};
use ddon_client::character_edit::colors::{EditPalettes, EditPart};
use ddon_client::character_edit::{EditParam, EditValues};
use ddon_client::core::{RelOffset, Resource, Rest};
use ddon_client::material::{MaterialInfo, Materials, TextureData, TextureInfo, name_hash};
use ddon_client::model::vertex::Format;
use ddon_client::montage::color::ItemColor;
use ddon_client::montage::{Montage, OtherInfo};
use ddon_client::shader::{ConstantBuffer, Effect, Kept, Object, ObjectBody, Variable};
use ddon_client::tbl2::types::{Bool, F32};
use ddon_client::tbl2::{CCharacterEditColorDef, CharacterEditColorDef, Tbl2Body};
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::{Layout, Text};
use ddon_client_fs::{ClientFolder, Unavailable};
use model_fixture::{MATERIAL, effect, element, extra, model};
use rstest::rstest;
use std::path::Path;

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

/// An object kept as bytes: a function or a texture slot.
fn kept() -> ObjectBody {
    ObjectBody::Kept(Kept {
        layout: Layout::Pc,
        at: 0,
        annotation_num: 0,
        annotations: 0,
        bytes: Vec::new(),
    })
}

/// A constant buffer's member `name`, `size` words at word `offset`.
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

/// A constant buffer of `words` words.
fn buffer(variables: Vec<Variable>, words: usize) -> ObjectBody {
    ObjectBody::ConstantBuffer(ConstantBuffer {
        id: 0,
        variables,
        initial_values: vec![0; words],
    })
}

/// An effect-file object `name` of `kind`.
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

/// The fixture's effect file with `objects` from object 3.
fn effect_with(objects: [Object; 5]) -> Effect {
    let layout = extra(
        vec![element("TexCoord", 0, Format::F16, 2, 12)],
        &[0, 0x38, 0, 0x3c],
    );
    let mut effect = effect(&layout);
    effect.objects.extend(objects.map(Some));
    effect
}

/// The fixture's effect file with the colour mask's objects: 3 `FAlbedo`, 4
/// `FAlbedoMapAddColorMask`, 5 `tColorMaskMap`, 6 `CBColorMask`, 7 `$Globals`.
fn colour_effect() -> Effect {
    effect_with([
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
    ])
}

/// One STATE: its type, value and handle.
fn state(kind: u32, value: u32, handle: u32) -> [u32; 3] {
    [kind, value, handle]
}

/// A material file whose material [`MATERIAL`] chooses the colour mask, samples [`ALBEDO`] and
/// [`MASK`], and holds `CBColorMask` (rate and thresholds 1, colours white) and `$Globals`
/// (specular 0.5, shininess 30).
fn colour_materials() -> Materials {
    let mask: [f32; 20] = [
        1.0, 1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
        1.0, 1.0,
    ];
    materials_of(&mask, &[0.5, 0.5, 0.5, 30.0], 0)
}

/// A material file whose material [`MATERIAL`], of `MATERIAL_INFO.id` `id`, chooses object 4
/// for `FAlbedo` (object 3), samples [`ALBEDO`] (object 2) and [`MASK`] (object 5), and holds the
/// words `first` for the buffer of object 6 and `second` for that of object 7.
fn materials_of(first: &[f32], second: &[f32], id: u16) -> Materials {
    let first_at = 60;
    let second_at = first_at + 4 * u32::try_from(first.len()).expect("a few words");
    let states = [
        state(0, 4, 3),
        state(3, 1, 2),
        state(3, 2, 5),
        state(1, first_at, 6),
        state(1, second_at, 7),
    ];
    let mut words: Vec<u32> = states.iter().flatten().copied().collect();
    words.extend(first.iter().chain(second).map(|value| value.to_bits()));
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
            id,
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

/// The edited skin's constants at rest: the blend colour white, both rates 0.
const SKIN_REST: SkinConstants = SkinConstants {
    blend_color: [1.0; 4],
    rate: 0.0,
    rate2: 0.0,
};

/// A mid-grey albedo texel, opaque or clear.
const GREY: [u8; 4] = [128, 128, 128, 255];
const CLEAR_GREY: [u8; 4] = [128, 128, 128, 0];
const WHITE: [u8; 4] = [255; 4];

#[rstest]
#[case::a_white_opaque_mask_at_rest(GREY, WHITE, SKIN_REST, [128, 128, 128, 255])]
#[case::a_white_opaque_mask_tinted(GREY, WHITE, SkinConstants { blend_color: [0.25, 1.0, 1.0, 1.0], ..SKIN_REST }, [64, 128, 128, 255])]
#[case::a_grey_mask_darkens_at_rest(GREY, GREY, SKIN_REST, [64, 64, 64, 255])]
#[case::a_clear_mask_blends_nothing(GREY, CLEAR_GREY, SKIN_REST, [128, 128, 128, 255])]
#[case::albedo_alpha_0_takes_the_second_rate(CLEAR_GREY, WHITE, SkinConstants { rate2: 1.0, ..SKIN_REST }, [64, 64, 64, 0])]
#[case::opaque_albedo_ignores_the_second_rate(GREY, WHITE, SkinConstants { rate2: 1.0, ..SKIN_REST }, [128, 128, 128, 255])]
#[case::the_first_rate(GREY, WHITE, SkinConstants { rate: 1.0, ..SKIN_REST }, [64, 64, 64, 255])]
fn the_edited_skin_blends_its_mask_by_the_edit_s_constants(
    #[case] albedo: [u8; 4],
    #[case] blend: [u8; 4],
    #[case] constants: SkinConstants,
    #[case] expected: [u8; 4],
) {
    assert_eq!(edit_skin(albedo, blend, &constants), expected);
}

#[rstest]
#[case::white(GREY, [1.0; 3], [128, 128, 128, 255])]
#[case::a_quarter_red_four_times_blue(GREY, [0.25, 1.0, 4.0], [64, 128, 255, 255])]
#[case::black_keeps_its_alpha(CLEAR_GREY, [0.0; 3], [0, 0, 0, 0])]
fn the_albedo_colour_multiplies_the_squared_albedo(
    #[case] albedo: [u8; 4],
    #[case] color: [f32; 3],
    #[case] expected: [u8; 4],
) {
    assert_eq!(albedo_color(albedo, color), expected);
}

/// The fixture's effect file with the edited skin's objects: 3 `FAlbedo`, 4
/// `FEditSimpleAlbedoMapAlphaMap`, 5 `tAlbedoBlendMap`, 6 `CBBurnCommon`, 7 `$Globals`.
fn skin_effect() -> Effect {
    effect_with([
        object("FAlbedo", 2, kept()),
        object("FEditSimpleAlbedoMapAlphaMap", 2, kept()),
        object("tAlbedoBlendMap", 1, kept()),
        object(
            "CBBurnCommon",
            0,
            buffer(
                vec![
                    variable("fBAlbedoBlendRate", 0, 1),
                    variable("fBAlbedoBlendRate2", 1, 1),
                ],
                2,
            ),
        ),
        object(
            "$Globals",
            0,
            buffer(vec![variable("fAlbedoBlendColor", 0, 4)], 4),
        ),
    ])
}

/// A character edit whose skin colour is row `skin`, every other index 0 and every slider 0.
fn edit_param(skin: i32) -> EditParam {
    EditParam {
        version: 0,
        unit_type: 2,
        flag: 0,
        body_type: 0,
        hair: 0,
        beard: 0,
        makeup: 0,
        scar: 0,
        voice: 0,
        voice_pitch: 0,
        race: 0,
        personality: 0,
        speech_freq: 0,
        eye_preset_no: 0,
        nose_preset_no: 0,
        mouth_preset_no: 0,
        eyebrow_tex_no: 0,
        color_skin: skin,
        color_hair: 0,
        color_beard: 0,
        color_eyebrow: 0,
        color_r_eye: 0,
        color_l_eye: 0,
        color_makeup: 0,
        values: EditValues::default(),
    }
}

/// Palettes of one row each, the skin's a quarter red.
fn edit_palettes() -> EditPalettes {
    let palette = |color: [f32; 4]| {
        CharacterEditColorDef::V34(Tbl2Body {
            head: (),
            records: vec![CCharacterEditColorDef {
                icon_no: 0,
                release_version: 0,
                flag: 0,
                use_: Bool(true),
                color_x: F32(color[0]),
                color_y: F32(color[1]),
                color_z: F32(color[2]),
                color_w: F32(color[3]),
                r32: 0,
                g32: 0,
                b32: 0,
                a32: 0,
            }],
        })
    };
    let white = palette([1.0; 4]);
    EditPalettes::new(&palette([0.25, 1.0, 1.0, 1.0]), &white, &white).expect("the palettes")
}

/// Whether the blend map reads.
#[derive(Clone, Copy)]
enum BlendMap {
    Reads,
    Missing,
}

#[rstest]
#[case::at_rest(None, BlendMap::Reads, 255, 0, false)]
#[case::the_edit_s_skin(Some(0), BlendMap::Reads, 128, 3, false)]
#[case::an_index_past_the_palette(Some(1), BlendMap::Reads, 255, 1, false)]
#[case::a_blend_map_that_does_not_read(None, BlendMap::Missing, 255, 0, true)]
fn the_skin_is_baked_with_the_edit_s_constants(
    #[case] skin: Option<i32>,
    #[case] blend: BlendMap,
    #[case] red: u8,
    #[case] written: usize,
    #[case] listed: bool,
) {
    let layout = extra(
        vec![element("TexCoord", 0, Format::F16, 2, 12)],
        &[0, 0x38, 0, 0x3c],
    );
    let model = model(&layout, 0);
    let effect = skin_effect();
    let materials = materials_of(&[0.0, 0.0], &[1.0; 4], 4);
    let textures = |path: &str| match (path, blend) {
        (ALBEDO, _) | (MASK, BlendMap::Reads) => {
            ddon_cli::model::TextureLookup::from(Ok(texture()))
        }
        _ => ddon_cli::model::TextureLookup::from(Err(format!("no {path}.tex"))),
    };
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect: &effect,
        materials: Some(&materials),
        texture: &textures,
    };
    let palettes = edit_palettes();
    let exported = match skin {
        Some(skin) => {
            let param = edit_param(skin);
            let edit = Edit {
                param: &param,
                palettes: &palettes,
                part: EditPart::Body,
                textures: None,
                variants: PaletteVariants::Off,
            };
            export_edited(&source, None, &edit, Container::Gltf, "test")
        }
        None => export(&source, Container::Gltf, "test"),
    }
    .expect("the model exports");
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    assert_eq!(base_red(&exported, &gltf, 0), red);
    let material = gltf.materials().next().expect("a material");
    let extras = material.extras().as_ref().expect("the material's extras");
    let extras: serde_json::Value = serde_json::from_str(extras.get()).expect("JSON");
    let constants = extras["ddon"]["edit"]["constants"]
        .as_array()
        .map_or(0, Vec::len);
    assert_eq!(constants, written);
    let not_applied = &exported.sidecar.materials[0].not_applied;
    assert_eq!(
        not_applied
            .iter()
            .any(|why| why.contains("tAlbedoBlendMap")),
        listed,
        "{not_applied:?}"
    );
}

#[test]
fn an_edit_part_without_an_edit_is_refused() {
    let context = Context {
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: verify::walk,
            read: |path| std::fs::read(path),
        },
    };
    let args = [
        "ddon-client-explorer",
        "model",
        "export",
        "a.mod",
        "--edit-part",
        "body",
        "--out",
        "a.gltf",
    ];
    let result = run(args, &context, &mut Vec::new());
    assert!(matches!(result, Err(Failure::Usage(_))), "{result:?}");
}

/// The paths of the normal map and the detail normal map.
const NORMAL: &str = "obj\\test\\body_NM";
const DETAIL: &str = "obj\\test\\body_DM";

/// A 4×4 RGBA texture of the one texel `texel`.
fn rgba_texture(texel: [u8; 4]) -> Vec<u8> {
    let header = Header {
        attr: 0,
        prebias: 0,
        kind: 2,
        level_count: 1,
        width: 4,
        height: 4,
        array_count: 1,
        format: 7,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    };
    let image = Image {
        header,
        sh_factor: None,
        subresources: vec![texel.repeat(16)],
    };
    Texture::V209d(image)
        .write(Layout::Pc)
        .expect("the texture writes")
}

/// The first texel of the normal texture, and its file, of a material that chooses
/// `FBumpDetailNormalMap` at detail power `power` with a flat normal map and a detail normal
/// map leaning along X in full.
fn detail_normal_texel(power: f32) -> ([u8; 4], String) {
    let layout = extra(
        vec![element("TexCoord", 0, Format::F16, 2, 12)],
        &[0, 0x38, 0, 0x3c],
    );
    let model = model(&layout, 0);
    let effect = effect_with([
        object("FBump", 2, kept()),
        object("FBumpDetailNormalMap", 2, kept()),
        object("tNormalMap", 1, kept()),
        object("tDetailNormalMap", 1, kept()),
        object(
            "$Globals",
            0,
            buffer(vec![variable("fDetailNormalPower", 0, 1)], 1),
        ),
    ]);
    let mut materials = materials_of(&[], &[], 0);
    let states = [
        state(0, 4, 3),
        state(3, 1, 5),
        state(3, 2, 6),
        state(1, 48, 7),
    ];
    let mut words: Vec<u32> = states.iter().flatten().copied().collect();
    words.push(power.to_bits());
    materials.data = Rest(words.iter().flat_map(|word| word.to_le_bytes()).collect());
    materials.materials[0].state_num = 4;
    materials.materials[0].state_bufsize = 52;
    let path = |path: &str| TextureData::Path {
        path: Text::from(path),
        fill: vec![0; 64 - path.len() - 1],
    };
    materials.textures[0].data = path(NORMAL);
    materials.textures[1].data = path(DETAIL);
    let textures = |path: &str| match path {
        NORMAL => ddon_cli::model::TextureLookup::from(Ok(rgba_texture([127, 127, 255, 255]))),
        DETAIL => ddon_cli::model::TextureLookup::from(Ok(rgba_texture([255, 127, 255, 255]))),
        _ => ddon_cli::model::TextureLookup::from(Err(format!("no {path}.tex"))),
    };
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect: &effect,
        materials: Some(&materials),
        texture: &textures,
    };
    let exported = export(&source, Container::Gltf, "test").expect("the model exports");
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    let material = gltf.materials().next().expect("a material");
    let normal = material.normal_texture().expect("a normal texture");
    let uri = match normal.texture().source().source() {
        gltf::image::Source::Uri { uri, .. } => uri,
        gltf::image::Source::View { .. } => "",
    };
    let (_, png) = exported
        .images
        .iter()
        .find(|(name, _)| name == uri)
        .expect("the image is written");
    let image = image::load_from_memory(png).expect("a PNG").to_rgba8();
    (image.get_pixel(0, 0).0, uri.to_owned())
}

#[rstest]
#[case::power_0_keeps_the_normal_map(0.0, [127, 127, 255, 255], "test.body_NM.png")]
#[case::a_part_of_the_detail_leans_the_normal(0.3, [166, 128, 249, 255], "test.body_NM.detail.png")]
#[case::the_whole_detail_lays_it_flat(1.0, [255, 128, 128, 255], "test.body_NM.detail.png")]
fn the_detail_normal_map_is_baked_into_the_normal_map_at_its_power(
    #[case] power: f32,
    #[case] texel: [u8; 4],
    #[case] file: &str,
) {
    assert_eq!(detail_normal_texel(power), (texel, file.to_owned()));
}

#[rstest]
#[case::power_0_writes_the_normal_map_s_own(0.0, [128, 128, 255, 255])]
#[case::a_part_of_the_detail(0.3, [166, 128, 249, 255])]
#[case::past_the_unit_circle_lies_flat(1.0, [255, 128, 128, 255])]
#[case::a_power_that_is_no_number_gives_the_flat_normal(f32::NAN, [128, 128, 255, 255])]
fn a_normal_texel_takes_the_detail_texel_at_its_power(#[case] power: f32, #[case] texel: [u8; 4]) {
    assert_eq!(
        detail_normal([127, 127, 255, 255], [255, 127, 255, 255], power),
        texel
    );
}
