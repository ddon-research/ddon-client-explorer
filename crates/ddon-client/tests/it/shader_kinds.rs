//! rShader2's textures, samplers, rasterizer states, structures and techniques read field by
//! field in the PC and PS4 layouts with their annotations, members and passes, and write back
//! byte for byte; a field past its width is refused; a write mask keeps its channels; and the
//! string pool reads as its texts.

use ddon_client::core::Resource;
use ddon_client::shader::{
    self, Effect, Object, ObjectBody, POOL_UNENDED, Pass, Rasterizer, RasterizerSwitches, Sampler,
    Shader, Structure, Technique, TechniquePass, Texture, Variable, WriteMask,
};
use ddon_client::{Layout, Text};
use rstest::rstest;

fn variable(name: &str, initial_values: Option<Vec<u32>>) -> Variable {
    Variable {
        name: Some(Text::from(name)),
        attr: 0x8000,
        ctype: 2,
        size: 1,
        type_info: 0x0010_0111,
        sname: Some(Text::from("Height")),
        sindex: 0,
        offset: 0,
        svalue: 0,
        annotations: Vec::new(),
        initial_values,
    }
}

/// `count` annotations, the first with an annotation and a value of its own.
fn annotations(count: usize) -> Vec<Variable> {
    (0..count)
        .map(|index| {
            let mut annotation = variable(&format!("UI{index}"), Some(vec![0x3f80_0000]));
            if index == 0 {
                annotation.annotations = vec![variable("UIMin", None)];
            }
            annotation
        })
        .collect()
}

fn texture(count: usize) -> ObjectBody {
    ObjectBody::Texture(Texture {
        ttype: 6,
        bits: 0x0004_1010,
        values: [1.0; 4],
        annotations: annotations(count),
    })
}

fn sampler(count: usize) -> Sampler {
    Sampler {
        filter: 7,
        address_u: 2,
        address_v: 2,
        address_w: 2,
        max_aniso: 16,
        cmp_func: 0,
        reserved: 0,
        lod_bias: 0.0,
        lod_min: 0.0,
        lod_max: f32::MAX,
        border_color: [0.0; 4],
        annotations: annotations(count),
    }
}

fn rasterizer(count: usize) -> ObjectBody {
    ObjectBody::Rasterizer(Rasterizer {
        fill_mode: 1,
        cull_mode: 2,
        switches: RasterizerSwitches {
            dclip_enable: true,
            msaa_enable: true,
            ..RasterizerSwitches::default()
        },
        reserved: 0,
        dbias: -32,
        dbias_clamp: 0.0,
        dbias_slope: 0.0,
        annotations: annotations(count),
    })
}

fn structure(members: usize, count: usize) -> ObjectBody {
    ObjectBody::Structure(Structure {
        size: 8,
        rcount: 2,
        members: annotations(members),
        annotations: annotations(count),
    })
}

fn technique(passes: usize, count: usize) -> ObjectBody {
    ObjectBody::Technique(Technique {
        segmentation: true,
        reserved: 0,
        passes: (0..passes)
            .map(|index| TechniquePass {
                pass: Pass {
                    vs_handle: 0x9000_0001,
                    ps_handle: 0x9000_0002,
                    states: 0x1b87_0585,
                    technique: 3,
                    ..Pass::default()
                },
                name: Some(Text::from(format!("P{index}").as_str())),
                annotations: annotations(index),
            })
            .collect(),
        annotations: annotations(count),
    })
}

fn kind_of(body: &ObjectBody) -> u8 {
    match body {
        ObjectBody::Texture(_) => shader::TEXTURE,
        ObjectBody::Sampler(_) => shader::SAMPLER,
        ObjectBody::SamplerCmp(_) => shader::SAMPLERCMP,
        ObjectBody::Rasterizer(_) => shader::RASTERIZER,
        ObjectBody::Structure(_) => shader::STRUCT,
        _ => shader::TECHNIQUE,
    }
}

/// An effect file whose second object is `body`, after a null slot, and whose pool holds
/// `SprHeight`, whose tail names `Height`.
fn effect(body: ObjectBody) -> Shader {
    let object = Object {
        name: Some(Text::from("OTest")),
        sname: None,
        kind: kind_of(&body),
        attr: 0,
        sindex: 0,
        index: 1,
        hash: 0x1234,
        body,
    };
    Shader::V33(Effect {
        shader_version: 0x4363_cdf4,
        objects: vec![None, Some(object.clone()), Some(object)],
        string_pool: vec![Text::default(), Text::from("SprHeight")],
        fill: 0,
    })
}

#[rstest]
#[case::a_texture(texture(0))]
#[case::a_texture_with_one_annotation(texture(1))]
#[case::a_texture_with_many_annotations(texture(3))]
#[case::a_sampler(ObjectBody::Sampler(sampler(0)))]
#[case::a_sampler_with_annotations(ObjectBody::Sampler(sampler(2)))]
#[case::a_comparison_sampler(ObjectBody::SamplerCmp(sampler(1)))]
#[case::a_rasterizer(rasterizer(0))]
#[case::a_rasterizer_with_an_annotation(rasterizer(1))]
#[case::a_structure_without_members(structure(0, 0))]
#[case::a_structure_with_one_member(structure(1, 0))]
#[case::a_structure_with_members_and_annotations(structure(3, 2))]
#[case::a_technique_without_passes(technique(0, 0))]
#[case::a_technique_with_one_pass(technique(1, 0))]
#[case::a_technique_with_annotated_passes_and_annotations(technique(3, 2))]
fn a_kind_read_field_by_field_writes_back_byte_for_byte(#[case] body: ObjectBody) {
    let model = effect(body);
    let bytes = model.write(Layout::Pc).expect("writes");
    let read = Shader::read(&bytes, Layout::Pc).expect("reads");
    let objects = |shader: &Shader| shader.effect().map(|effect| effect.objects.clone());
    assert_eq!(objects(&read), objects(&model));
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::a_texture(texture(2))]
#[case::a_sampler(ObjectBody::Sampler(sampler(1)))]
#[case::a_sampler_cmp(ObjectBody::SamplerCmp(sampler(1)))]
#[case::a_rasterizer(rasterizer(1))]
#[case::a_structure(structure(2, 1))]
#[case::a_technique(technique(2, 1))]
fn the_ps4_layout_round_trips_a_kind_read_field_by_field(#[case] body: ObjectBody) {
    let model = effect(body);
    let bytes = model.write(Layout::Ps4).expect("writes PS4");
    let read = Shader::read(&bytes, Layout::Ps4).expect("reads PS4");
    let objects = |shader: &Shader| shader.effect().map(|effect| effect.objects.clone());
    assert_eq!(objects(&read), objects(&model));
    assert_eq!(read.write(Layout::Ps4), Ok(bytes));
}

#[rstest]
#[case::a_sampler_s_reserved_bits(ObjectBody::Sampler(Sampler { reserved: 64, ..sampler(0) }))]
#[case::a_rasterizer_s_fill_mode(
    match rasterizer(0) {
        ObjectBody::Rasterizer(state) => ObjectBody::Rasterizer(Rasterizer { fill_mode: 8, ..state }),
        other => other,
    }
)]
#[case::a_texture_s_type(ObjectBody::Texture(Texture { ttype: 16, bits: 0, values: [0.0; 4], annotations: Vec::new() }))]
#[case::a_texture_s_bits(ObjectBody::Texture(Texture { ttype: 2, bits: 1 << 28, values: [0.0; 4], annotations: Vec::new() }))]
#[case::a_technique_s_reserved_bits(
    match technique(1, 0) {
        ObjectBody::Technique(technique) => ObjectBody::Technique(Technique { reserved: 1 << 15, ..technique }),
        other => other,
    }
)]
fn a_field_one_past_its_width_is_refused(#[case] body: ObjectBody) {
    assert!(effect(body).write(Layout::Pc).is_err());
}

#[test]
fn a_technique_s_passes_change_in_place() {
    let mut object = effect(technique(2, 1))
        .effect()
        .and_then(|effect| effect.objects[1].clone())
        .expect("an object");
    let mut passes = object.passes().expect("passes");
    passes[1].ps_handle = 7;
    object.set_passes(&passes).expect("writes back");
    assert_eq!(object.passes(), Ok(passes));
    assert_eq!(object.set_passes(&[]), Err(shader::PASS_COUNT));
}

#[rstest]
#[case::none(0, WriteMask::default())]
#[case::every_channel(15, WriteMask::ALL)]
#[case::colour_alone(7, WriteMask { alpha: false, ..WriteMask::ALL })]
#[case::alpha_alone(8, WriteMask { alpha: true, ..WriteMask::default() })]
#[case::a_bit_past_the_channels(0x10, WriteMask { other: 1, ..WriteMask::default() })]
fn a_write_mask_keeps_its_channels(#[case] bits: u8, #[case] mask: WriteMask) {
    assert_eq!(WriteMask::from_bits(bits), mask);
    assert_eq!(mask.bits(), Some(bits));
    assert_eq!(mask.writes(3), mask.alpha);
}

#[test]
fn a_write_mask_whose_other_bits_pass_their_four_is_refused() {
    let mask = WriteMask {
        other: 16,
        ..WriteMask::default()
    };
    assert_eq!(mask.bits(), None);
}

#[rstest]
#[case::empty(b"", &[])]
#[case::one(b"\0", &[""])]
#[case::many(b"\0SprHeight\0Width\0", &["", "SprHeight", "Width"])]
fn the_string_pool_reads_as_its_texts(#[case] bytes: &[u8], #[case] texts: &[&str]) {
    let read = shader::pool_texts(bytes).expect("ends in a NUL");
    let expected: Vec<Text> = texts.iter().map(|text| Text::from(*text)).collect();
    assert_eq!(read, expected);
    assert_eq!(shader::pool_bytes(&read), bytes);
}

#[test]
fn a_string_pool_whose_last_text_has_no_nul_is_refused() {
    assert_eq!(shader::pool_texts(b"\0Width"), Err(POOL_UNENDED));
}
