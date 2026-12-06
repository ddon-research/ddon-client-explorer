//! A material's states named by the effect file: its class, function choices, textures,
//! samplers and constant buffers by member, and the states no name covers.

use ddon_client::material::{
    BUFFER_PAST_THE_BLOCK, ClassName, EffectNames, MEMBER_PAST_THE_BUFFER, MaterialClass,
    MaterialInfo, Materials, NamedMaterial, State, StateBlock, StateKind, TextureData, TextureInfo,
    name_hash,
};
use ddon_client::shader::{ConstantBuffer, Effect, Kept, Object, ObjectBody, Variable};
use ddon_client::{Layout, Text};
use rstest::rstest;

/// The class id of `nDraw::DDMrlStdEstObj`.
const OBJ: u32 = 0x655a_905b;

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
        annotations: vec![],
        initial_values: None,
    }
}

fn object(name: Option<&str>, kind: u8, body: ObjectBody) -> Object {
    Object {
        name: name.map(Text::from),
        sname: None,
        kind,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body,
    }
}

fn kept() -> ObjectBody {
    ObjectBody::Kept(Kept {
        layout: Layout::Pc,
        at: 0,
        annotation_num: 0,
        annotations: 0,
        bytes: vec![],
    })
}

/// The effect file: 0 `CBColorMask` (two members of four words, the second at the buffer's
/// last word), 1 `tAlbedoMap`, 2 `FAlbedo`, 3 `FAlbedoMapAddColorMask`, 4 `SSAlbedoMap`,
/// 5 `TDDMaterialStdEstObj`, 6 absent, 7 a function with no name, 8 `CBKept` kept as bytes,
/// 9 `CBShort`, whose member lies past its words.
fn effect() -> Effect {
    let buffer = |variables, words| {
        ObjectBody::ConstantBuffer(ConstantBuffer {
            id: 0,
            variables,
            initial_values: vec![0; words],
        })
    };
    Effect {
        shader_version: 0,
        objects: vec![
            Some(object(
                Some("CBColorMask"),
                0,
                buffer(
                    vec![
                        variable("fColorMaskRate", 0, 4),
                        variable("fColorMaskThreshold", 4, 4),
                    ],
                    8,
                ),
            )),
            Some(object(Some("tAlbedoMap"), 1, kept())),
            Some(object(Some("FAlbedo"), 2, kept())),
            Some(object(Some("FAlbedoMapAddColorMask"), 2, kept())),
            Some(object(Some("SSAlbedoMap"), 3, kept())),
            Some(object(Some("TDDMaterialStdEstObj"), 7, kept())),
            None,
            Some(object(None, 2, kept())),
            Some(object(Some("CBKept"), 0, kept())),
            Some(object(
                Some("CBShort"),
                0,
                buffer(vec![variable("fWide", 2, 4)], 4),
            )),
        ],
        string_pool: vec![],
        fill: 0,
    }
}

fn info(dti: u32, states: StateBlock) -> MaterialInfo {
    MaterialInfo {
        dti,
        name: name_hash(b"body"),
        bsstate: 0,
        dsstate: 0,
        rsstate: 0,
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
        blend_factor: [0.0; 4],
        states,
        animation: None,
    }
}

/// The STATEs `(type, value, handle)`, then the constant buffers' words 1.0 to 8.0, the first
/// `constants` of their bytes; the constants start at the block's byte 16.
fn named(
    dti: u32,
    states: &[(u8, u32, u32)],
    constants: usize,
) -> Result<NamedMaterial, ddon_client::Error> {
    let mut words: Vec<u8> = (1..=8u8)
        .flat_map(|value| f32::from(value).to_le_bytes())
        .collect();
    words.truncate(constants);
    let block = StateBlock {
        states: states
            .iter()
            .map(|&(kind, value, handle)| State {
                kind: StateKind::from(kind),
                group: 1,
                index: 1,
                value,
                handle,
            })
            .collect(),
        constants: words,
    };
    let file = Materials {
        shader_version: 0,
        textures: vec![
            TextureInfo {
                dti: 0x241f_5deb,
                data: TextureData::Path {
                    path: Text::from("obj\\ab\\ab210000_0_NUKI"),
                    fill: vec![0; 40],
                },
            },
            TextureInfo {
                dti: 0,
                data: TextureData::Lut(ddon_client::material::LutInfo {
                    kind: 0,
                    format: 0,
                    width: 0,
                    height: 0,
                    min_value: 0.0,
                    max_value: 0.0,
                    param1: 0.0,
                    param2: 0.0,
                    hermite_x: [0; 8],
                    hermite_y: [0; 8],
                }),
            },
        ],
        materials: vec![info(dti, block)],
    };
    let effect = effect();
    file.named(0, &EffectNames::new(&effect))
}

/// The named values as lines, in one order: functions, textures, samplers, constants, unnamed.
fn lines(named: &NamedMaterial) -> Vec<String> {
    let functions = named
        .functions
        .iter()
        .map(|(k, v)| format!("function {k}={v}"));
    let textures = named
        .textures
        .iter()
        .map(|(k, v)| format!("texture {k}={v:?}"));
    let samplers = named
        .samplers
        .iter()
        .map(|(k, v)| format!("sampler {k}={v}"));
    let constants = named
        .constants
        .iter()
        .map(|(k, v)| format!("constant {k}={v:?}"));
    let unnamed = named.unnamed.iter().map(|u| format!("unnamed {:?}", u.why));
    functions
        .chain(textures)
        .chain(samplers)
        .chain(constants)
        .chain(unnamed)
        .collect()
}

#[rstest]
#[case::function(0, 3, 2, &["function FAlbedo=FAlbedoMapAddColorMask"])]
#[case::constant_buffer_to_its_last_word(1, 16, 0, &[
    "constant CBColorMask.fColorMaskRate=[1.0, 2.0, 3.0, 4.0]",
    "constant CBColorMask.fColorMaskThreshold=[5.0, 6.0, 7.0, 8.0]",
])]
#[case::sampler(2, 4, 4, &["sampler SSAlbedoMap=SSAlbedoMap"])]
#[case::texture_path(3, 1, 1, &[r#"texture tAlbedoMap=Path(Utf8("obj\\ab\\ab210000_0_NUKI"))"#])]
#[case::texture_lookup(3, 2, 1, &["texture tAlbedoMap=Lookup(1)"])]
#[case::texture_default(3, 0, 1, &["texture tAlbedoMap=ShaderDefault"])]
#[case::texture_past_the_table(3, 3, 1, &["texture tAlbedoMap=PastTheTable(3)"])]
#[case::procedural(4, 0, 2, &["unnamed NoRule"])]
#[case::past_procedural(15, 0, 2, &["unnamed NoRule"])]
#[case::absent_object(0, 3, 6, &["unnamed NoObject"])]
#[case::object_past_the_table(0, 3, 0xfff, &["unnamed NoObject"])]
#[case::choice_with_no_object(0, 6, 2, &["unnamed NoObject"])]
#[case::object_with_no_name(0, 3, 7, &["unnamed NoName"])]
#[case::object_of_another_kind(3, 1, 2, &["unnamed OtherKind(2)"])]
#[case::kept_buffer(1, 16, 8, &["unnamed KeptBuffer"])]
fn each_state_kind_is_named_by_the_effect_file(
    #[case] kind: u8,
    #[case] value: u32,
    #[case] handle: u32,
    #[case] expected: &[&str],
) {
    let named = named(OBJ, &[(kind, value, handle | 0xabc_d000)], 32).expect("named");
    assert_eq!(lines(&named), expected);
    assert_eq!(named.raw.len(), 1);
}

#[test]
fn a_slot_set_twice_keeps_the_first_and_counts_the_second() {
    let named = named(OBJ, &[(0, 3, 2), (0, 2, 2)], 32).expect("named");
    assert_eq!(
        lines(&named),
        [
            "function FAlbedo=FAlbedoMapAddColorMask",
            "unnamed Repeated"
        ]
    );
}

#[rstest]
#[case::the_buffer_one_byte_past_the_block(&[(1, 16, 0)], 31, BUFFER_PAST_THE_BLOCK)]
#[case::the_buffer_before_the_constants(&[(1, 12, 0)], 32, BUFFER_PAST_THE_BLOCK)]
#[case::a_member_past_its_buffer(&[(1, 16, 9)], 32, MEMBER_PAST_THE_BUFFER)]
fn data_past_its_place_is_refused_by_name(
    #[case] states: &[(u8, u32, u32)],
    #[case] constants: usize,
    #[case] refusal: ddon_client::Error,
) {
    assert_eq!(named(OBJ, states, constants), Err(refusal));
}

#[rstest]
#[case::named_by_its_technique(OBJ, MaterialClass::Named(ClassName {
    class: "nDraw::DDMrlStdEstObj".to_owned(),
    technique: "TDDMaterialStdEstObj".to_owned(),
}))]
#[case::unnamed(0x17eb_ebb4, MaterialClass::Unnamed(0x17eb_ebb4))]
fn a_material_class_is_named_where_a_techniques_class_has_its_id(
    #[case] dti: u32,
    #[case] class: MaterialClass,
) {
    assert_eq!(named(dti, &[], 0).expect("named").class, class);
}

/// The class id of `nDraw::DDMrlStdEstScrVtxAlpBld`.
const ALPBLD: u32 = 0x17eb_ebb4;
/// The class id of `nDraw::DDMrlStdEstScr`.
const SCR: u32 = 0x7a11_6358;

/// An effect file whose objects are `objects`, each a name and its `nDraw::OBJECT_TYPE`.
fn effect_of(objects: &[(&str, u8)]) -> Effect {
    Effect {
        shader_version: 0,
        objects: objects
            .iter()
            .map(|&(name, kind)| Some(object(Some(name), kind, kept())))
            .collect(),
        string_pool: vec![],
        fill: 0,
    }
}

fn class_name(class: &str, technique: &str) -> MaterialClass {
    MaterialClass::Named(ClassName {
        class: class.to_owned(),
        technique: technique.to_owned(),
    })
}

#[rstest]
#[case::the_linked_technique_present(
    &[("TDDMaterialStdEstScr", 7), ("TDDMaterialStdScrVtxAlpBld", 7)],
    ALPBLD,
    class_name("nDraw::DDMrlStdEstScrVtxAlpBld", "TDDMaterialStdScrVtxAlpBld")
)]
#[case::the_linked_technique_absent(&[], ALPBLD, MaterialClass::Unnamed(ALPBLD))]
#[case::a_handle_no_technique_matches(
    &[("TDDMaterialStdEstScr", 7), ("TMaterialNull", 7)],
    ALPBLD,
    MaterialClass::Unnamed(ALPBLD)
)]
#[case::the_linked_name_on_an_object_of_another_kind(
    &[("TDDMaterialStdScrVtxAlpBld", 2)],
    ALPBLD,
    MaterialClass::Unnamed(ALPBLD)
)]
#[case::a_sibling_both_rules_name_alike(
    &[("TDDMaterialStdEstScr", 7)],
    SCR,
    class_name("nDraw::DDMrlStdEstScr", "TDDMaterialStdEstScr")
)]
#[case::a_sibling_the_rules_name_apart(
    &[("TDDMrlStdEstScr", 7), ("TDDMaterialStdEstScr", 7)],
    SCR,
    MaterialClass::Unnamed(SCR)
)]
#[case::the_other_sibling_the_rules_name_apart(
    &[("TDDMrlStdEstObj", 7), ("TDDMaterialStdEstObj", 7)],
    OBJ,
    MaterialClass::Unnamed(OBJ)
)]
#[case::an_id_no_rule_names(
    &[("TDDMaterialStdScrVtxAlpBld", 7)],
    0x1234_5678,
    MaterialClass::Unnamed(0x1234_5678)
)]
fn a_class_whose_instance_sets_its_technique_is_named_by_the_handle(
    #[case] objects: &[(&str, u8)],
    #[case] dti: u32,
    #[case] class: MaterialClass,
) {
    assert_eq!(
        name_hash(b"nDraw::DDMrlStdEstScrVtxAlpBld") & 0x7fff_ffff,
        ALPBLD
    );
    assert_eq!(name_hash(b"nDraw::DDMrlStdEstScr") & 0x7fff_ffff, SCR);
    let effect = effect_of(objects);
    assert_eq!(EffectNames::new(&effect).class(dti), class);
}
