//! `model export` applies a character edit's textures: the eyebrow texture and its UV offset on
//! the body's id 6 material, the makeup and scar textures baked on the makeup model's id 10
//! material, the part display bits in the document's `extras`; a texture the palettes or the
//! archives do not hold leaves the material's own, with why; a blend map read at another place
//! than the albedo map is not baked.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::fixture::model as model_fixture;

use ddon_client::character_edit::colors::{EditPalettes, EditPart};
use ddon_client::character_edit::textures::{
    PaletteSet, TexturePalettes, TextureRow, edit_textures,
};
use ddon_client::character_edit::{EditParam, EditValue, EditValues, VALUE_NAMES};
use ddon_client::core::Resource;
use ddon_client::dti::ResPathId;
use ddon_client::material::{
    MaterialInfo, Materials, State, StateBlock, StateKind, TextureData, TextureInfo, name_hash,
};
use ddon_client::model::vertex::Format;
use ddon_client::shader::{ConstantBuffer, Effect, Kept, Object, ObjectBody, Variable};
use ddon_client::tbl2::types::F32;
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::{Layout, Text};
use ddon_export::model::{
    Container, Edit, EditTextureSource, Exported, MakeupConstants, PaletteVariants, Source,
    TextureLookup, albedo_color, edit_makeup, export_edited,
};
use model_fixture::{MATERIAL, effect, element, extra, model};
use rstest::rstest;

/// The material's own textures, and the edit's.
const OWN: &str = "obj\\test\\own_BM";
const OWN_BLEND: &str = "obj\\test\\own_blend_BM";
const EYEBROW: &str = "obj\\test\\eyebrow_00_BM";
const MAKEUP: &str = "obj\\test\\mk_001_BM";
const SCAR: &str = "obj\\test\\scar_100_BM";

/// The resource ids the palettes hold for [`EYEBROW`], [`MAKEUP`] and [`SCAR`], and one no
/// archive entry has.
const EYEBROW_ID: u64 = 0x241f_5deb_0000_0001;
const MAKEUP_ID: u64 = 0x241f_5deb_0000_0002;
const SCAR_ID: u64 = 0x241f_5deb_0000_0003;
const NO_ENTRY_ID: u64 = 0x241f_5deb_0000_0004;

/// An object kept as bytes: a function or a texture slot.
fn kept(name: &str, kind: u8) -> Object {
    let body = ObjectBody::Kept(Kept {
        layout: Layout::Pc,
        at: 0,
        annotation_num: 0,
        annotations: 0,
        bytes: Vec::new(),
    });
    object(name, kind, body)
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

/// The fixture's effect file with, from object 3: `FAlbedo`, the albedo program `program`,
/// `tAlbedoBlendMap`, `$Globals` (`fAlbedoColor` and `fAlbedoBlendColor`), `FUVAlbedoMap`,
/// `FUVAlbedoBlendMap`, `FUVPrimary` and `FUVSecondary`.
fn edit_effect(program: &str) -> Effect {
    let layout = extra(
        vec![element("TexCoord", 0, Format::F16, 2, 12)],
        &[0, 0x38, 0, 0x3c],
    );
    let mut effect = effect(&layout);
    let globals = ObjectBody::ConstantBuffer(ConstantBuffer {
        id: 0,
        variables: vec![
            variable("fAlbedoColor", 0, 3),
            variable("fAlbedoBlendColor", 4, 4),
        ],
        initial_values: vec![0; 8],
    });
    effect.objects.extend(
        [
            kept("FAlbedo", 2),
            kept(program, 2),
            kept("tAlbedoBlendMap", 1),
            object("$Globals", 0, globals),
            kept("FUVAlbedoMap", 2),
            kept("FUVAlbedoBlendMap", 2),
            kept("FUVPrimary", 2),
            kept("FUVSecondary", 2),
        ]
        .map(Some),
    );
    effect
}

/// Where the blend map is read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum BlendAt {
    /// `FUVPrimary`, where the albedo map is read.
    TheAlbedoMap,
    /// `FUVSecondary`.
    Elsewhere,
}

/// A material file whose material [`MATERIAL`], of `MATERIAL_INFO.id` `id`, chooses the program
/// (object 4), samples [`OWN`] and [`OWN_BLEND`], holds white for both colours of `$Globals`,
/// and reads the albedo map at `FUVPrimary` and the blend map at `blend`.
fn materials_of(id: u16, blend: BlendAt) -> Materials {
    let blend_uv = match blend {
        BlendAt::TheAlbedoMap => 9,
        BlendAt::Elsewhere => 10,
    };
    let states: [[u32; 3]; 6] = [
        [0, 4, 3],
        [3, 1, 2],
        [3, 2, 5],
        [1, 80, 6],
        [0, 9, 7],
        [0, blend_uv, 8],
    ];
    let path = |path: &str| TextureInfo {
        dti: 0x241f_5deb,
        data: TextureData::Path {
            path: Text::from(path),
        },
    };
    Materials {
        shader_version: 0,
        textures: vec![path(OWN), path(OWN_BLEND)],
        materials: vec![MaterialInfo {
            dti: 0x655a_905b,
            name: name_hash(MATERIAL.as_bytes()),
            bsstate: 0,
            dsstate: 0,
            rsstate: 0,
            reserved1: false,
            id,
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
            states: state_block(&states, &[1.0f32; 8].map(f32::to_bits)),
            animation: None,
        }],
    }
}

/// A state block of the STATEs `[bits, value, handle]` and the constant buffers' `words`.
fn state_block(states: &[[u32; 3]], words: &[u32]) -> StateBlock {
    StateBlock {
        states: states
            .iter()
            .map(|&[bits, value, handle]| State {
                kind: StateKind::from(u8::try_from(bits & 0xf).expect("a type")),
                group: u16::try_from((bits >> 4) & 0xffff).expect("a group"),
                index: u16::try_from(bits >> 20).expect("an index"),
                value,
                handle,
            })
            .collect(),
        constants: words.to_vec(),
    }
}

/// A 4×4 BC1 texture of the one 5:6:5 colour `color`.
fn texture(color: u16) -> Vec<u8> {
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
    let [low, high] = color.to_le_bytes();
    let image = Image {
        header,
        sh_factor: None,
        subresources: vec![vec![low, high, low, high, 0, 0, 0, 0]],
    };
    Texture::V209d(image)
        .write(Layout::Pc)
        .expect("the texture writes")
}

/// The 5:6:5 colours of the textures: the own ones white, the eyebrow blue, the makeup red, the
/// scar green.
const WHITE: u16 = 0xffff;
const BLUE: u16 = 0x001f;
const RED: u16 = 0xf800;
const GREEN: u16 = 0x07e0;

/// Every texture of the fixture by its path.
fn textures(path: &str) -> TextureLookup {
    let color = match path {
        OWN | OWN_BLEND => WHITE,
        EYEBROW => BLUE,
        MAKEUP => RED,
        SCAR => GREEN,
        _ => {
            return TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(format!(
                "no {path}.tex"
            ))));
        }
    };
    TextureLookup::from(Ok(texture(color)))
}

/// The path of the archive entry with resource id `id`.
fn path_of(id: ResPathId) -> Result<String, ddon_export::model::EditPathError> {
    match id.0 {
        EYEBROW_ID => Ok(EYEBROW.to_owned()),
        MAKEUP_ID => Ok(MAKEUP.to_owned()),
        SCAR_ID => Ok(SCAR.to_owned()),
        other => Err(ddon_export::model::EditPathError::MissingEntry {
            id: ResPathId(other),
        }),
    }
}

/// Eyebrow uids 0 and 1 (the second in no archive), makeup uid 1, scar uid 100.
fn texture_palettes() -> TexturePalettes {
    let row = |uid, id| TextureRow {
        uid,
        path: ResPathId(id),
    };
    TexturePalettes {
        eyebrow: vec![row(0, EYEBROW_ID), row(1, NO_ENTRY_ID)],
        makeup: vec![row(1, MAKEUP_ID)],
        scar: vec![row(100, SCAR_ID)],
    }
}

/// One row each: the skin's `(0.5, 1, 1, 0.5)`, the hair's white, the makeup's `(1, 0.25, 1)`.
fn color_palettes() -> EditPalettes {
    EditPalettes {
        skin: vec![[0.5, 1.0, 1.0, 0.5]],
        hair: vec![[1.0; 4]],
        makeup: vec![[1.0, 0.25, 1.0, 1.0]],
    }
}

/// The texture fields of an edit, its flag and its eyebrow offset sliders.
#[derive(Clone, Copy, Default)]
struct Fields {
    eyebrow: i32,
    makeup: i32,
    scar: i32,
    flag: u32,
    offset: [f32; 2],
}

/// An edit of `fields`, every colour index and every other member 0.
fn param(fields: Fields) -> EditParam {
    let mut values = EditValues::default();
    for (name, value) in VALUE_NAMES.iter().zip(values.0.iter_mut()) {
        let slider = match *name {
            "mEyebrowUVOffsetX" => fields.offset[0],
            "mEyebrowUVOffsetY" => fields.offset[1],
            _ => 0.0,
        };
        *value = EditValue {
            value: F32(slider),
            ..EditValue::default()
        };
    }
    EditParam {
        version: 0,
        unit_type: 3,
        flag: fields.flag,
        body_type: 0,
        hair: 0,
        beard: 0,
        makeup: fields.makeup,
        scar: fields.scar,
        voice: 0,
        voice_pitch: 0,
        race: 0,
        personality: 0,
        speech_freq: 0,
        eye_preset_no: 0,
        nose_preset_no: 0,
        mouth_preset_no: 0,
        eyebrow_tex_no: fields.eyebrow,
        color_skin: 0,
        color_hair: 0,
        color_beard: 0,
        color_eyebrow: 0,
        color_r_eye: 0,
        color_l_eye: 0,
        color_makeup: 0,
        values,
    }
}

/// What an export of the fixture applies.
#[derive(Clone, Copy)]
struct Case {
    part: EditPart,
    id: u16,
    program: &'static str,
    blend: BlendAt,
    fields: Fields,
}

/// The fixture's model exported with the edit of `case`, its palettes of one row each and no
/// variants.
fn exported(case: Case) -> Exported {
    exported_with(case, &color_palettes(), PaletteVariants::Off)
}

/// The fixture's model exported with the edit of `case` and `palettes`.
fn exported_with(case: Case, palettes: &EditPalettes, variants: PaletteVariants) -> Exported {
    let layout = extra(
        vec![element("TexCoord", 0, Format::F16, 2, 12)],
        &[0, 0x38, 0, 0x3c],
    );
    let model = model(&layout, 0);
    let effect = edit_effect(case.program);
    let materials = materials_of(case.id, case.blend);
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect: &effect,
        materials: Some(&materials),
        texture: &textures,
    };
    let param = param(case.fields);
    let picked = edit_textures(&param, &texture_palettes());
    let texture_source = EditTextureSource {
        textures: &picked,
        set: PaletteSet::OneOffNpc,
        path: &path_of,
    };
    let edit = Edit {
        param: &param,
        palettes,
        part: case.part,
        textures: Some(&texture_source),
        variants,
    };
    export_edited(&source, None, &edit, Container::Gltf, "test").expect("the model exports")
}

/// The document's JSON, which the `gltf` crate validates first.
fn document(exported: &Exported) -> serde_json::Value {
    gltf::Gltf::from_slice(&exported.document).expect("the document validates");
    serde_json::from_slice(&exported.document).expect("JSON")
}

/// The file of the model's material's base colour image, and its first texel.
fn base_color(exported: &Exported, document: &serde_json::Value) -> (String, [u8; 4]) {
    base_color_of(exported, document, 0)
}

/// The file of the base colour image of the document's material `material`, and its first
/// texel.
fn base_color_of(
    exported: &Exported,
    document: &serde_json::Value,
    material: usize,
) -> (String, [u8; 4]) {
    let info = &document["materials"][material]["pbrMetallicRoughness"]["baseColorTexture"];
    let texture = usize::try_from(info["index"].as_u64().expect("a base colour")).expect("small");
    let image = &document["textures"][texture]["source"];
    let image = usize::try_from(image.as_u64().expect("an image")).expect("small");
    let uri = document["images"][image]["uri"].as_str().expect("a file");
    let (_, png) = exported
        .images
        .iter()
        .find(|(name, _)| name == uri)
        .expect("the image is written");
    let texel = image::load_from_memory(png).expect("a PNG").to_rgba8();
    (uri.to_owned(), texel.get_pixel(0, 0).0)
}

/// The path the sidecar gives for the material's texture in `slot`.
fn slot_path<'e>(exported: &'e Exported, slot: &str) -> &'e str {
    let textures = &exported.sidecar.materials[0].textures;
    let texture = textures.iter().find(|texture| texture.slot == slot);
    &texture.expect("the slot").path
}

/// Whether the export wrote the image of the texture at `path`.
fn is_written(exported: &Exported, path: &str) -> bool {
    let stem = path.rsplit('\\').next().expect("a name");
    let file = format!("test.{stem}.png");
    exported.images.iter().any(|(name, _)| *name == file)
}

/// An edit of the body's eyebrow material.
const fn eyebrow_case(fields: Fields) -> Case {
    Case {
        part: EditPart::Body,
        id: 6,
        program: "FAlbedoMap",
        blend: BlendAt::TheAlbedoMap,
        fields,
    }
}

#[rstest]
#[case::the_texture_at_its_offset(0, 0, [0.25, 0.5], EYEBROW, Some([-0.25, 0.5]), 0x1000, None)]
#[case::no_offset(0, 0, [0.0, 0.0], EYEBROW, None, 0x1000, None)]
#[case::both_scars_shown(0, 12, [0.0, 0.0], EYEBROW, None, 0x7000, None)]
#[case::a_number_past_the_palette(2, 4, [0.0, 0.5], OWN, Some([0.0, 0.5]), 0x2000, Some("no record of the palette has the value as its mUID"))]
#[case::an_id_no_archive_holds(1, 0, [0.0, 0.0], OWN, None, 0x1000, Some("no entry of the client's archives has the resource id 0x241f5deb00000004"))]
#[case::a_number_below_0(-1, 8, [0.0, 0.0], OWN, None, 0x4000, Some("the value is below 0"))]
fn the_body_s_id_6_material_takes_the_eyebrow_texture_and_its_offset(
    #[case] eyebrow: i32,
    #[case] flag: u32,
    #[case] sliders: [f32; 2],
    #[case] path: &str,
    #[case] offset: Option<[f32; 2]>,
    #[case] bits: u64,
    #[case] why: Option<&str>,
) {
    let exported = exported(eyebrow_case(Fields {
        eyebrow,
        flag,
        offset: sliders,
        ..Fields::default()
    }));
    let document = document(&exported);
    assert_eq!(slot_path(&exported, "tAlbedoMap"), path);
    let (uri, texel) = base_color(&exported, &document);
    let stem = path.rsplit('\\').next().expect("a name");
    assert_eq!(uri, format!("test.{stem}.png"));
    assert_eq!(texel[2], 255, "the blue channel of either texture");
    assert_eq!(
        texel[0] == 0,
        path == EYEBROW,
        "the eyebrow texture is blue"
    );
    assert_eq!(
        [OWN, EYEBROW].map(|texture| is_written(&exported, texture)),
        [path == OWN, path == EYEBROW],
        "the material's own texture is written only where no eyebrow texture replaces it"
    );
    let info = &document["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"];
    let transform = &info["extensions"]["KHR_texture_transform"]["offset"];
    let written: Option<[f32; 2]> = serde_json::from_value(transform.clone()).ok();
    assert_eq!(written, offset);
    let coordinate_set = info["extensions"]["KHR_texture_transform"]["texCoord"].as_u64();
    assert_eq!(coordinate_set, offset.map(|_| 0));
    let used = document["extensionsUsed"].to_string();
    assert_eq!(used.contains("KHR_texture_transform"), offset.is_some());
    let edit = &document["extras"]["edit"];
    assert_eq!(edit["parts_disp"]["bits"].as_u64(), Some(bits));
    assert_eq!(edit["part"], "body");
    assert_eq!(edit["palette_set"], "np_one");
    let not_applied = &exported.sidecar.materials[0].not_applied;
    match why {
        Some(why) => assert!(
            not_applied.iter().any(|line| line
                .starts_with("tAlbedoMap: the texture of mEyebrowTexNo")
                && line.ends_with(why)),
            "{not_applied:?}"
        ),
        None => assert_eq!(not_applied, &Vec::<String>::new()),
    }
    let sidecar = exported.sidecar.edit.as_ref().expect("the edit's account");
    assert_eq!(
        sidecar.textures[0].path.as_deref() == Some(EYEBROW),
        why.is_none()
    );
    assert_eq!(sidecar.textures[0].missing.is_some(), why.is_some());
}

/// The constants the fixture's palettes give the makeup material.
const MAKEUP_CONSTANTS: MakeupConstants = MakeupConstants {
    color: [1.0, 0.25, 1.0],
    blend_color: [0.5, 1.0, 1.0, 0.5],
};

/// Texels of the fixture's textures as RGBA.
const RED_TEXEL: [u8; 4] = [255, 0, 0, 255];
const GREEN_TEXEL: [u8; 4] = [0, 255, 0, 255];
const WHITE_TEXEL: [u8; 4] = [255; 4];

/// An edit of the makeup model's material.
const fn makeup_case(makeup: i32, scar: i32, blend: BlendAt) -> Case {
    Case {
        part: EditPart::Makeup,
        id: 10,
        program: "FAlbedoMapBlendMaxAlpha",
        blend,
        fields: Fields {
            eyebrow: 0,
            makeup,
            scar,
            flag: 0,
            offset: [0.0; 2],
        },
    }
}

#[rstest]
#[case::both_textures(1, 100, [MAKEUP, SCAR], RED_TEXEL, GREEN_TEXEL, 0)]
#[case::a_scar_no_record_holds(1, 101, [MAKEUP, OWN_BLEND], RED_TEXEL, WHITE_TEXEL, 1)]
#[case::a_makeup_given_as_a_row_number(0, 100, [OWN, SCAR], WHITE_TEXEL, GREEN_TEXEL, 1)]
#[case::neither(-1, 0, [OWN, OWN_BLEND], WHITE_TEXEL, WHITE_TEXEL, 2)]
fn the_makeup_model_s_id_10_material_takes_both_textures_baked(
    #[case] makeup: i32,
    #[case] scar: i32,
    #[case] paths: [&str; 2],
    #[case] albedo: [u8; 4],
    #[case] blend: [u8; 4],
    #[case] listed: usize,
) {
    let exported = exported(makeup_case(makeup, scar, BlendAt::TheAlbedoMap));
    let document = document(&exported);
    assert_eq!(
        [
            slot_path(&exported, "tAlbedoMap"),
            slot_path(&exported, "tAlbedoBlendMap")
        ],
        paths
    );
    assert_eq!(
        [OWN, MAKEUP, OWN_BLEND, SCAR].map(|texture| is_written(&exported, texture)),
        [OWN, MAKEUP, OWN_BLEND, SCAR].map(|texture| paths.contains(&texture)),
        "a texture the edit replaced is not written"
    );
    let (uri, texel) = base_color(&exported, &document);
    assert!(uri.ends_with(".makeup.png"), "{uri}");
    assert_eq!(texel, edit_makeup(albedo, blend, &MAKEUP_CONSTANTS));
    let not_applied = &exported.sidecar.materials[0].not_applied;
    assert_eq!(not_applied.len(), listed, "{not_applied:?}");
    let edit = exported.sidecar.edit.as_ref().expect("the edit's account");
    assert_eq!(edit.part, "makeup");
    assert!(
        edit.inferred.iter().any(|line| line.contains("not proven")),
        "{:?}",
        edit.inferred
    );
    assert_eq!(
        document["extras"]["edit"]["textures"][1]["field"],
        "mMakeup"
    );
}

#[rstest]
#[case::the_skin_where_the_albedo_map_is(
    "FEditSimpleAlbedoMapAlphaMap",
    EditPart::Body,
    3,
    BlendAt::TheAlbedoMap,
    Some(".skin.png")
)]
#[case::the_skin_elsewhere(
    "FEditSimpleAlbedoMapAlphaMap",
    EditPart::Body,
    3,
    BlendAt::Elsewhere,
    None
)]
#[case::the_makeup_where_the_albedo_map_is(
    "FAlbedoMapBlendMaxAlpha",
    EditPart::Makeup,
    10,
    BlendAt::TheAlbedoMap,
    Some(".makeup.png")
)]
#[case::the_makeup_elsewhere(
    "FAlbedoMapBlendMaxAlpha",
    EditPart::Makeup,
    10,
    BlendAt::Elsewhere,
    None
)]
fn a_blend_map_read_at_another_place_than_the_albedo_map_is_not_baked(
    #[case] program: &'static str,
    #[case] part: EditPart,
    #[case] id: u16,
    #[case] blend: BlendAt,
    #[case] baked: Option<&str>,
) {
    let exported = exported(Case {
        part,
        id,
        program,
        blend,
        fields: Fields {
            makeup: 1,
            scar: 100,
            ..Fields::default()
        },
    });
    let document = document(&exported);
    let (uri, _) = base_color(&exported, &document);
    let not_applied = &exported.sidecar.materials[0].not_applied;
    let refused = not_applied.iter().any(|line| {
        line.starts_with(program)
            && line.contains("tAlbedoBlendMap is read at Some(\"FUVSecondary\")")
            && line.ends_with("so the blend is not baked")
    });
    if let Some(suffix) = baked {
        assert!(uri.ends_with(suffix), "{uri}");
        assert!(!refused, "{not_applied:?}");
    } else {
        assert!(!uri.contains(".skin") && !uri.contains(".makeup"), "{uri}");
        assert!(refused, "{not_applied:?}");
    }
}

/// A mid-grey texel, opaque, half clear and clear.
const GREY: [u8; 4] = [128, 128, 128, 255];
const HALF_GREY: [u8; 4] = [128, 128, 128, 128];
const CLEAR_GREY: [u8; 4] = [128, 128, 128, 0];
const CLEAR_WHITE: [u8; 4] = [255, 255, 255, 0];

/// The makeup's constants at rest: both colours white.
const REST: MakeupConstants = MakeupConstants {
    color: [1.0; 3],
    blend_color: [1.0; 4],
};

#[rstest]
#[case::a_clear_blend_keeps_the_albedo(GREY, CLEAR_WHITE, REST, [128, 128, 128, 255])]
#[case::an_opaque_blend_replaces_it(GREY, WHITE_TEXEL, REST, [255, 255, 255, 255])]
#[case::the_albedo_colour_tints_the_albedo(GREY, CLEAR_WHITE, MakeupConstants { color: [0.25, 1.0, 4.0], ..REST }, [64, 128, 255, 255])]
#[case::the_blend_colour_tints_the_blend(CLEAR_GREY, WHITE_TEXEL, MakeupConstants { blend_color: [0.25, 1.0, 1.0, 1.0], ..REST }, [128, 255, 255, 255])]
#[case::the_blend_colour_s_w_weighs_the_blend(CLEAR_WHITE, [0, 0, 0, 255], MakeupConstants { blend_color: [1.0, 1.0, 1.0, 0.75], ..REST }, [128, 128, 128, 255])]
#[case::the_alpha_is_the_greater(HALF_GREY, CLEAR_GREY, REST, [128, 128, 128, 128])]
#[case::the_alpha_is_the_blend_s_where_greater(CLEAR_GREY, HALF_GREY, REST, [128, 128, 128, 128])]
#[case::both_clear(CLEAR_GREY, CLEAR_WHITE, REST, [128, 128, 128, 0])]
fn the_makeup_blends_its_scar_map_over_its_albedo_and_takes_the_greater_alpha(
    #[case] albedo: [u8; 4],
    #[case] blend: [u8; 4],
    #[case] constants: MakeupConstants,
    #[case] expected: [u8; 4],
) {
    assert_eq!(edit_makeup(albedo, blend, &constants), expected);
}

/// Skin of two rows, hair of three (white, half and quarter grey) and makeup of four.
fn row_palettes() -> EditPalettes {
    EditPalettes {
        skin: vec![[0.5, 1.0, 1.0, 0.5], [1.0, 0.5, 1.0, 0.5]],
        hair: vec![[1.0; 4], [0.5, 0.5, 0.5, 1.0], [0.25, 0.25, 0.25, 1.0]],
        makeup: vec![
            [1.0, 0.25, 1.0, 1.0],
            [0.25, 1.0, 1.0, 1.0],
            [1.0, 1.0, 0.25, 1.0],
            [0.5, 0.5, 0.5, 1.0],
        ],
    }
}

/// A material of `part` and `id` drawn by `program`, the eyebrow at an offset.
const fn rows_case(part: EditPart, id: u16, program: &'static str) -> Case {
    Case {
        part,
        id,
        program,
        blend: BlendAt::TheAlbedoMap,
        fields: Fields {
            eyebrow: 0,
            makeup: 1,
            scar: 100,
            flag: 0,
            offset: [0.25, 0.5],
        },
    }
}

use PaletteVariants::{EachRow, Off};

#[rstest]
#[case::off(rows_case(EditPart::Body, 6, "FAlbedoMap"), Off, &[])]
#[case::the_eyebrow_takes_the_hair_s_rows(rows_case(EditPart::Body, 6, "FAlbedoMap"), EachRow, &[("hair", 0, 3)])]
#[case::the_makeup_takes_the_skin_s_and_the_makeup_s(rows_case(EditPart::Makeup, 10, "FAlbedoMapBlendMaxAlpha"), EachRow, &[("skin", 0, 2), ("makeup", 2, 4)])]
#[case::a_material_whose_id_takes_no_colour(rows_case(EditPart::Body, 0, "FAlbedoMap"), EachRow, &[])]
#[case::an_eye_whose_bake_reads_no_colour(rows_case(EditPart::Body, 1, "FAlbedoMapAdd"), EachRow, &[])]
fn each_palette_row_is_a_variant_of_the_materials_that_take_it(
    #[case] case: Case,
    #[case] variants: PaletteVariants,
    #[case] palettes: &[(&str, u32, u32)],
) {
    let exported = exported_with(case, &row_palettes(), variants);
    let document = document(&exported);
    let account = &exported.sidecar.edit.as_ref().expect("the edit").variants;
    let found: Vec<(&str, u32, u32)> = account
        .iter()
        .map(|map| (map.palette.as_str(), map.first, map.rows))
        .collect();
    assert_eq!(found, palettes);
    assert!(account.iter().all(|map| map.materials == 1), "{account:?}");
    let names: Vec<String> = palettes
        .iter()
        .flat_map(|(palette, _, rows)| (0..*rows).map(move |row| format!("{palette} {row}")))
        .collect();
    let root = &document["extensions"]["KHR_materials_variants"]["variants"];
    let written: Vec<String> = root
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|variant| variant["name"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(written, names);
    let used = document["extensionsUsed"].to_string();
    assert_eq!(used.contains("KHR_materials_variants"), !names.is_empty());
    assert_eq!(
        document["extras"]["edit"]["variants"]
            .as_array()
            .map(Vec::len),
        (!palettes.is_empty()).then_some(palettes.len())
    );
    let primitive = &document["meshes"][0]["primitives"][0];
    let mappings = primitive["extensions"]["KHR_materials_variants"]["mappings"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mapped: Vec<u64> = mappings
        .iter()
        .filter_map(|mapping| mapping["variants"][0].as_u64())
        .collect();
    assert_eq!(mapped, (0u64..).take(names.len()).collect::<Vec<_>>());
    // Row 0 of each palette is the edit's own, the document's material 0; each other row has
    // a material of its own after it.
    let materials = document["materials"].as_array().expect("materials");
    assert_eq!(materials.len(), 1 + names.len() - palettes.len());
    for ((mapping, name), variant) in mappings.iter().zip(&names).zip(0u32..) {
        let material =
            usize::try_from(mapping["material"].as_u64().expect("a material")).expect("small");
        let own = palettes.iter().any(|(_, first, _)| *first == variant);
        assert_eq!(material == 0, own, "{name}");
        if !own {
            let expected = format!("{MATERIAL} {name}");
            assert_eq!(materials[material]["name"], expected.as_str());
        }
    }
    if case.id == 6 && !names.is_empty() {
        // Hair row 1 is half grey over the blue eyebrow texture, read at the edit's offset.
        let material =
            usize::try_from(mappings[1]["material"].as_u64().expect("a material")).expect("small");
        let (_, texel) = base_color_of(&exported, &document, material);
        assert_eq!(texel, albedo_color([0, 0, 255, 255], [0.5; 3]));
        let info = &materials[material]["pbrMetallicRoughness"]["baseColorTexture"];
        let offset = &info["extensions"]["KHR_texture_transform"]["offset"];
        let offset: Option<[f32; 2]> = serde_json::from_value(offset.clone()).ok();
        assert_eq!(offset, Some([-0.25, 0.5]));
    }
}
