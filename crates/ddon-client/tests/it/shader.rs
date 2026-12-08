//! rShader2 reads and writes back in both layouts, its input elements' bit fields keep their
//! boundary values and refuse a value past their width, an object kept as bytes stays where it
//! was read, and another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::core::{Resource, VersionStatus};
use ddon_client::shader::{
    self, ConstantBuffer, Effect, InputElement, InputLayout, Kept, Object, ObjectBody, Shader,
    Variable,
};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, set_word, word};

fn element(sname: &str, format: u8, count: u8, offset: u16) -> InputElement {
    InputElement {
        sname: Some(Text::from(sname)),
        sindex: 0,
        format,
        count,
        start: 0,
        offset,
        instance: false,
    }
}

fn object(name: &str, kind: u8, body: ObjectBody) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind,
        attr: 0x40,
        sindex: 1,
        index: 2,
        hash: 0xdead_beef,
        body,
    }
}

fn variable(name: &str, offset: u16, initial_values: Option<Vec<u32>>) -> Variable {
    Variable {
        name: Some(Text::from(name)),
        attr: 0x8000,
        ctype: 2,
        size: 1,
        type_info: 0x0010_0111,
        sname: None,
        sindex: 0,
        offset,
        svalue: 0,
        annotations: Vec::new(),
        initial_values,
    }
}

/// An effect file with a null object, an input layout and a constant buffer whose variable has
/// an annotation with an initial value.
fn effect() -> Shader {
    let layout = InputLayout {
        stride: 0x14,
        elements: vec![
            element("Position", 1, 3, 0),
            element("TexCoord", 2, 2, 12),
            element("Position", 9, 4, 16),
        ],
    };
    let mut fog = variable("fFog", 0, None);
    fog.annotations = vec![variable("UIMin", 0, Some(vec![0x3f80_0000]))];
    let buffer = ConstantBuffer {
        id: 0x1234_5678,
        variables: vec![fog, variable("fNear", 1, None)],
        initial_values: vec![0, 0x3f80_0000, 7],
    };
    Shader::V33(Effect {
        shader_version: 0x4363_cdf4,
        objects: vec![
            None,
            Some(object(
                "IATest",
                shader::INPUTLAYOUT,
                ObjectBody::InputLayout(layout),
            )),
            Some(object(
                "CBTest",
                shader::CBUFFER,
                ObjectBody::ConstantBuffer(buffer),
            )),
        ],
        string_pool: shader::pool_texts(POOL).expect("ends in a NUL"),
        fill: 0,
    })
}

/// The pool `effect`'s names give, from one that holds only `IATest`.
const POOL: &[u8] = b"\0IATest\0Position\0TexCoord\0CBTest\0fFog\0fNear\0UIMin\0";

#[test]
fn an_effect_file_round_trips_in_both_layouts_with_new_names_added_to_its_pool() {
    let model = effect();
    let pc = round_trip(&model);
    // From a pool with `IATest` alone, each new name is added once, in the order written.
    let mut short = model;
    short.effect_mut().expect("version 33").string_pool =
        shader::pool_texts(b"\0IATest\0").expect("ends in a NUL");
    assert_eq!(short.write(Layout::Pc), Ok(pc.clone()));
    let read = Shader::read(&pc, Layout::Pc).expect("reads");
    let effect = read.effect().expect("version 33");
    assert_eq!(effect.kinds().get("INPUTLAYOUT"), Some(&1));
    assert_eq!(effect.kinds().get("null"), Some(&1));
}

#[rstest]
#[case::zero(0, 0, 0, 0, 0, false)]
#[case::each_at_its_maximum(63, 31, 127, 15, 511, true)]
#[case::low_fields_full(63, 31, 0, 0, 0, false)]
#[case::high_fields_full(0, 0, 127, 15, 511, true)]
fn an_input_element_keeps_each_field_at_its_boundary(
    #[case] sindex: u8,
    #[case] format: u8,
    #[case] count: u8,
    #[case] start: u8,
    #[case] offset: u16,
    #[case] instance: bool,
) {
    let element = InputElement {
        sname: None,
        sindex,
        format,
        count,
        start,
        offset,
        instance,
    };
    let bits = element.bits().expect("fits");
    assert_eq!(InputElement::from_bits(None, bits), element);
}

#[rstest]
#[case::sindex(|e: &mut InputElement| e.sindex = 64, "sindex")]
#[case::format(|e: &mut InputElement| e.format = 32, "format")]
#[case::count(|e: &mut InputElement| e.count = 128, "count")]
#[case::start(|e: &mut InputElement| e.start = 16, "start")]
#[case::offset(|e: &mut InputElement| e.offset = 512, "offset")]
fn an_input_element_refuses_a_value_one_past_its_width(
    #[case] change: fn(&mut InputElement),
    #[case] what: &'static str,
) {
    let mut element = element("Position", 1, 3, 0);
    change(&mut element);
    assert_eq!(element.bits(), Err(Error::Overflow { what }));
}

/// The effect with a kept object after its constant buffer, read back from its PC file.
fn with_kept() -> (Shader, Vec<u8>) {
    let mut model = effect();
    let effect = model.effect_mut().expect("version 33");
    effect.string_pool = shader::pool_texts(&[POOL, b"FTest\0"].concat()).expect("ends in a NUL");
    // Where an empty input layout in its slot starts: after the constant buffer.
    let empty = InputLayout {
        stride: 0,
        elements: Vec::new(),
    };
    let body = ObjectBody::InputLayout(empty);
    effect
        .objects
        .push(Some(object("FTest", shader::INPUTLAYOUT, body)));
    let at = u64::from(word(
        &model.write(Layout::Pc).expect("writes"),
        0x14 + 4 * 3,
    ));
    let effect = model.effect_mut().expect("version 33");
    effect.objects.pop();
    let kept = Kept {
        layout: Layout::Pc,
        at,
        annotation_num: 0,
        annotations: 0,
        bytes: vec![1, 2, 3, 4],
    };
    effect
        .objects
        .push(Some(object("FTest", 2, ObjectBody::Kept(kept))));
    let bytes = model.write(Layout::Pc).expect("writes");
    (model, bytes)
}

#[test]
fn an_object_kept_as_bytes_writes_back_in_place_and_refuses_to_move() {
    let (model, bytes) = with_kept();
    assert_eq!(Shader::read(&bytes, Layout::Pc), Ok(model.clone()));
    assert_eq!(model.write(Layout::Ps4), Err(shader::KEPT_MOVED));
    let mut grown = model;
    let layout = grown
        .effect_mut()
        .and_then(|effect| effect.objects.get_mut(1))
        .and_then(Option::as_mut)
        .and_then(Object::input_layout_mut)
        .expect("the input layout");
    layout.elements.push(element("Normal", 9, 3, 20));
    assert_eq!(grown.write(Layout::Pc), Err(shader::KEPT_MOVED));
}

#[test]
fn a_name_not_at_its_texts_first_place_is_refused() {
    let bytes = effect().write(Layout::Pc).expect("writes");
    // The input layout's name, the first object's first word, pointed at the `Test` inside
    // `CBTest` (pool offset 28), whose text `IATest` holds first (at 3).
    let name = 0x14 + 4 * 3;
    let moved = set_word(bytes, name, 28);
    assert_eq!(
        Shader::read(&moved, Layout::Pc),
        Err(Error::Unexpected {
            what: "an object's name",
            at: name,
            found: 28,
            expected: 3,
        })
    );
}

#[rstest]
#[case::another_minor_version(0x0022_4035, 0x4035, 34)]
#[case::another_major_version(0x0021_4036, 0x4036, 33)]
fn another_version_is_kept_as_bytes(
    #[case] versions: u32,
    #[case] major_version: u16,
    #[case] minor_version: u16,
) {
    let bytes = set_word(effect().write(Layout::Pc).expect("writes"), 4, versions);
    let read = Shader::read(&bytes, Layout::Pc).expect("reads");
    assert!(matches!(
        read,
        Shader::Unknown { major, minor, .. } if (major, minor) == (major_version, minor_version)
    ));
    assert_eq!(
        read.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(minor_version.into())
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}
