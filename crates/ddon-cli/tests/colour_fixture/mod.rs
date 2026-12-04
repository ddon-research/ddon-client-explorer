//! The colour mask's effect and material file over the fixture's model, and its export,
//! for the material tests.

use crate::model_fixture::{MATERIAL, effect, element, extra, model};
use ddon_cli::model::{
    Colors, Container, Exported, Source, export, export_colored, export_with_set,
};
use ddon_client::core::Resource;
use ddon_client::material::{self, MaterialInfo, Materials, TextureData, TextureInfo, name_hash};
use ddon_client::model::vertex::Format;
use ddon_client::montage::color::MaterialColor;
use ddon_client::shader::{ConstantBuffer, Effect, Kept, Object, ObjectBody, Variable};
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::{Layout, Text};

/// The paths the material names.
pub(crate) const ALBEDO: &str = "obj\\test\\body_NUKI";
pub(crate) const MASK: &str = "obj\\test\\body_CMM";

/// An object kept as bytes: a function or a texture slot.
pub(crate) fn kept() -> ObjectBody {
    ObjectBody::Kept(Kept {
        layout: Layout::Pc,
        at: 0,
        annotation_num: 0,
        annotations: 0,
        bytes: Vec::new(),
    })
}

/// A constant buffer's member `name`, `size` words at word `offset`.
pub(crate) fn variable(name: &str, offset: u16, size: u16) -> Variable {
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
pub(crate) fn buffer(variables: Vec<Variable>, words: usize) -> ObjectBody {
    ObjectBody::ConstantBuffer(ConstantBuffer {
        id: 0,
        variables,
        initial_values: vec![0; words],
    })
}

/// An effect-file object `name` of `kind`.
pub(crate) fn object(name: &str, kind: u8, body: ObjectBody) -> Object {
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
pub(crate) fn effect_with(objects: [Object; 5]) -> Effect {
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
pub(crate) fn colour_effect() -> Effect {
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
                    variable("fAlbedoColor", 4, 3),
                ],
                7,
            ),
        ),
    ])
}

/// One STATE: its type, value and handle.
pub(crate) fn state(kind: u8, value: u32, handle: u32) -> material::State {
    material::State {
        kind: kind.into(),
        group: 0,
        index: 0,
        value,
        handle,
    }
}

/// A material file whose material [`MATERIAL`] chooses the colour mask, samples [`ALBEDO`] and
/// [`MASK`], and holds `CBColorMask` (rate and thresholds 1, colours white) and `$Globals`
/// (specular 0.5, shininess 30, albedo colour white).
pub(crate) fn colour_materials() -> Materials {
    let mask: [f32; 20] = [
        1.0, 1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
        1.0, 1.0,
    ];
    materials_of(&mask, &[0.5, 0.5, 0.5, 30.0, 1.0, 1.0, 1.0], 0)
}

/// A material file whose material [`MATERIAL`], of `MATERIAL_INFO.id` `id`, chooses object 4
/// for `FAlbedo` (object 3), samples [`ALBEDO`] (object 2) and [`MASK`] (object 5), and holds the
/// words `first` for the buffer of object 6 and `second` for that of object 7.
pub(crate) fn materials_of(first: &[f32], second: &[f32], id: u16) -> Materials {
    let first_at = 64;
    let second_at = first_at + 4 * u32::try_from(first.len()).expect("a few words");
    let states = [
        state(0, 4, 3),
        state(3, 1, 2),
        state(3, 2, 5),
        state(1, first_at, 6),
        state(1, second_at, 7),
    ];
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
            bsstate: 0,
            dsstate: 0,
            rsstate: 0,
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
            states: material::StateBlock {
                states: states.to_vec(),
                constants: first
                    .iter()
                    .chain(second)
                    .flat_map(|f| f.to_le_bytes())
                    .collect(),
            },
            animation: None,
        }],
    }
}

/// A 4×4 BC1 texture of one colour: red for the albedo, and for the mask (whose red channel
/// marks no region and whose green and blue mark the second and third in full).
pub(crate) fn texture() -> Vec<u8> {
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

/// What an export of the colour mask's material applies over its own states.
pub(crate) enum Applied<'a> {
    /// Nothing.
    Own,
    /// A montage's colour sets.
    Colors(&'a Colors<'a>),
    /// An enemy montage's colour set.
    Set(&'a [MaterialColor]),
}

/// The fixture's model, with texture coordinates, exported with the colour mask's material
/// file and what `applied` names.
pub(crate) fn exported(applied: &Applied<'_>) -> Exported {
    exported_with(&colour_effect(), &colour_materials(), applied)
}

/// The fixture's model, with texture coordinates, exported with the effect file `effect`, the
/// material file `materials` (whose textures are [`ALBEDO`] and [`MASK`]) and what `applied`
/// names.
pub(crate) fn exported_with(
    effect: &Effect,
    materials: &Materials,
    applied: &Applied<'_>,
) -> Exported {
    let layout = extra(
        vec![element("TexCoord", 0, Format::F16, 2, 12)],
        &[0, 0x38, 0, 0x3c],
    );
    let model = model(&layout, 0);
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
        effect,
        materials: Some(materials),
        texture: &textures,
    };
    match applied {
        Applied::Own => export(&source, Container::Gltf, "test"),
        Applied::Colors(colors) => export_colored(&source, colors, Container::Gltf, "test"),
        Applied::Set(set) => export_with_set(&source, set, Container::Gltf, "test"),
    }
    .expect("the model exports")
}

/// The red channel of the first texel of material `material`'s base colour image.
pub(crate) fn base_red(exported: &Exported, gltf: &gltf::Gltf, material: usize) -> u8 {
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
