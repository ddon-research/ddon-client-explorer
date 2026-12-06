//! rModel's vertices: each input element format reads its units to values and writes them
//! back, refuses a value it cannot hold, and a primitive's vertices decode through the effect
//! file's input layout its handle names and encode back.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::Word;
use ddon_client::model::vertex::{
    ALIASES_DISAGREE, BAD_ELEMENT, ElementValues, Format, Influence, NO_LAYOUT, NOT_A_JOINT,
    OUT_OF_RANGE, PAST_THE_BUFFER, Quantisation, VALUE_COUNT, Vertices,
};
use ddon_client::model::{Joint, Model, ModelInfo, Primitive};
use ddon_client::shader::{Effect, InputElement, InputLayout, Object, ObjectBody};
use ddon_client::{Layout, Text};
use rstest::rstest;

/// The values a unit reads to in `layout`'s client.
fn read(layout: Layout, format: Format, unit: &[u8]) -> Vec<f32> {
    let mut values = vec![0.0; format.values()];
    format.read(layout, unit, &mut values).expect("reads");
    values
}

/// The unit that holds `values` in `layout`'s client.
fn write(layout: Layout, format: Format, values: &[f32]) -> Result<Vec<u8>, ddon_client::Error> {
    let mut unit = vec![0; format.size()];
    format.write(layout, values, &mut unit).map(|()| unit)
}

/// Bit patterns compared, so a NaN equals itself and -0 differs from 0.
fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

/// A PC packed normal's unit: three bytes and the top byte.
fn bytes(x: u8, y: u8, z: u8) -> Vec<u8> {
    vec![x, y, z, 0xff]
}

/// A PS4 packed normal's word of three 10-bit values and the top bits.
fn packed(x: u32, y: u32, z: u32) -> Vec<u8> {
    (0xc000_0000 | x | (y << 10) | (z << 20))
        .to_le_bytes()
        .to_vec()
}

fn u8nl(n: u8) -> f32 {
    let c = f32::from(n) * (1.0 / 255.0);
    c / (1.001 - c)
}

#[rstest]
#[case::f32_zero(Format::F32, vec![0, 0, 0, 0], vec![0.0])]
#[case::f32_negative_zero(Format::F32, (-0.0f32).to_le_bytes().to_vec(), vec![-0.0])]
#[case::f32_maximum(Format::F32, f32::MAX.to_le_bytes().to_vec(), vec![f32::MAX])]
#[case::f32_minimum(Format::F32, f32::MIN.to_le_bytes().to_vec(), vec![f32::MIN])]
#[case::f32_signalling_nan(Format::F32, vec![1, 0, 0xa0, 0x7f], vec![f32::from_bits(0x7fa0_0001)])]
#[case::f16_zero(Format::F16, vec![0, 0], vec![0.0])]
#[case::f16_maximum(Format::F16, vec![0xff, 0x7b], vec![65504.0])]
#[case::f16_minimum(Format::F16, vec![0xff, 0xfb], vec![-65504.0])]
#[case::f16_smallest_step(Format::F16, vec![1, 0], vec![2.0f32.powi(-24)])]
#[case::f16_infinity(Format::F16, vec![0, 0x7c], vec![f32::INFINITY])]
#[case::f16_signalling_nan(Format::F16, vec![1, 0x7c], vec![f32::from_bits(0x7f80_2000)])]
#[case::s16_zero(Format::S16, vec![0, 0], vec![0.0])]
#[case::s16_maximum(Format::S16, vec![0xff, 0x7f], vec![32767.0])]
#[case::s16_minimum(Format::S16, vec![0, 0x80], vec![-32768.0])]
#[case::u16_maximum(Format::U16, vec![0xff, 0xff], vec![65535.0])]
#[case::u16_zero(Format::U16, vec![0, 0], vec![0.0])]
#[case::s16n_zero(Format::S16N, vec![0, 0], vec![0.0])]
#[case::s16n_maximum(Format::S16N, vec![0xff, 0x7f], vec![1.0])]
#[case::s16n_minus_one(Format::S16N, vec![1, 0x80], vec![-1.0])]
#[case::s16n_minimum(Format::S16N, vec![0, 0x80], vec![-32768.0 * (1.0 / 32767.0)])]
#[case::s16n_one_step(Format::S16N, vec![1, 0], vec![1.0 / 32767.0])]
#[case::u16n_maximum(Format::U16N, vec![0xff, 0xff], vec![1.0])]
#[case::u16n_one_step(Format::U16N, vec![1, 0], vec![1.0 / 65535.0])]
#[case::u16n_zero(Format::U16N, vec![0, 0], vec![0.0])]
#[case::s8_minimum(Format::S8, vec![0x80], vec![-128.0])]
#[case::s8_maximum(Format::S8, vec![0x7f], vec![127.0])]
#[case::s8_zero(Format::S8, vec![0], vec![0.0])]
#[case::u8_maximum(Format::U8, vec![0xff], vec![255.0])]
#[case::u8_zero(Format::U8, vec![0], vec![0.0])]
#[case::s8n_minimum(Format::S8N, vec![0], vec![-1.0])]
#[case::s8n_one_step(Format::S8N, vec![0x80], vec![1.0 / 127.0])]
#[case::s8n_one(Format::S8N, vec![0xfe], vec![1.0])]
#[case::s8n_maximum(Format::S8N, vec![0xff], vec![128.0 * (1.0 / 127.0)])]
#[case::s8n_zero(Format::S8N, vec![0x7f], vec![0.0])]
#[case::u8n_maximum(Format::U8N, vec![0xff], vec![1.0])]
#[case::u8n_one_step(Format::U8N, vec![1], vec![1.0 / 255.0])]
#[case::u8n_zero(Format::U8N, vec![0], vec![0.0])]
#[case::u8nl_zero(Format::U8NL, vec![0], vec![0.0])]
#[case::u8nl_maximum(Format::U8NL, vec![0xff], vec![u8nl(255)])]
#[case::u8nl_one_step(Format::U8NL, vec![1], vec![u8nl(1)])]
#[case::color4n_bytes(Format::Color4N, vec![0, 0x80, 0xff, 1], vec![0.0, 128.0 / 255.0, 1.0, 1.0 / 255.0])]
fn each_format_reads_its_unit_and_writes_it_back(
    #[case] format: Format,
    #[case] unit: Vec<u8>,
    #[case] values: Vec<f32>,
    #[values(Layout::Pc, Layout::Ps4)] layout: Layout,
) {
    assert_eq!(bits(&read(layout, format, &unit)), bits(&values));
    assert_eq!(write(layout, format, &values), Ok(unit));
}

#[rstest]
#[case::ps4_scmp3n_zero(Layout::Ps4, Format::Scmp3N, packed(511, 511, 511), vec![0.0, 0.0, 0.0])]
#[case::ps4_scmp3n_minimum(Layout::Ps4, Format::Scmp3N, packed(0, 0, 0), vec![-1.0, -1.0, -1.0])]
#[case::ps4_scmp3n_maximum(Layout::Ps4, Format::Scmp3N, packed(1023, 1022, 512), vec![512.0 / 511.0, 1.0, 1.0 / 511.0])]
#[case::ps4_ucmp3n_zero(Layout::Ps4, Format::Ucmp3N, packed(0, 0, 0), vec![0.0, 0.0, 0.0])]
#[case::ps4_ucmp3n_maximum(Layout::Ps4, Format::Ucmp3N, packed(1023, 1, 512), vec![1.0, 1.0 / 1023.0, 512.0 / 1023.0])]
#[case::pc_scmp3n_zero(Layout::Pc, Format::Scmp3N, bytes(127, 127, 127), vec![0.0, 0.0, 0.0])]
#[case::pc_scmp3n_minus_one_and_one(Layout::Pc, Format::Scmp3N, bytes(0, 254, 127), vec![-1.0, 1.0, 0.0])]
#[case::pc_scmp3n_maximum(Layout::Pc, Format::Scmp3N, bytes(255, 128, 126), vec![128.0 / 127.0, 1.0 / 127.0, -1.0 / 127.0])]
#[case::pc_ucmp3n_zero(Layout::Pc, Format::Ucmp3N, bytes(0, 0, 0), vec![0.0, 0.0, 0.0])]
#[case::pc_ucmp3n_maximum(Layout::Pc, Format::Ucmp3N, bytes(255, 1, 254), vec![1.0, 1.0 / 255.0, 254.0 * (1.0 / 255.0)])]
fn a_packed_normal_reads_as_its_client_stores_it(
    #[case] layout: Layout,
    #[case] format: Format,
    #[case] unit: Vec<u8>,
    #[case] values: Vec<f32>,
) {
    assert_eq!(bits(&read(layout, format, &unit)), bits(&values));
    assert_eq!(write(layout, format, &values), Ok(unit));
}

#[rstest]
#[case::scmp3n(Format::Scmp3N)]
#[case::ucmp3n(Format::Ucmp3N)]
fn a_pc_packed_normal_writes_its_top_byte_0xff(#[case] format: Format) {
    let values = read(Layout::Pc, format, &[3, 2, 1, 0]);
    assert_eq!(write(Layout::Pc, format, &values), Ok(bytes(3, 2, 1)));
}

#[test]
fn the_same_unit_reads_as_bytes_on_pc_and_as_10_bit_values_on_ps4() {
    let unit = bytes(127, 127, 127);
    assert_eq!(read(Layout::Pc, Format::Scmp3N, &unit), vec![0.0; 3]);
    let word = u32::from_le_bytes([127, 127, 127, 0xff]);
    let ps4: Vec<f32> = (0..3)
        .map(|index| {
            let n = i16::try_from((word >> (10 * index)) & 0x3ff).expect("10 bits");
            f32::from(n - 511) * (1.0 / 511.0)
        })
        .collect();
    assert_eq!(read(Layout::Ps4, Format::Scmp3N, &unit), ps4);
    assert_ne!(ps4, vec![0.0; 3]);
}

/// Every unit of a format of one or two bytes; for the four-byte ones, each packed value in
/// each place of `layout`'s client and a set of `f32` patterns.
fn units(format: Format, layout: Layout) -> Vec<Vec<u8>> {
    match format.size() {
        1 => (0..=u8::MAX).map(|n| vec![n]).collect(),
        2 => (0..=u16::MAX).map(|n| n.to_le_bytes().to_vec()).collect(),
        _ if format == Format::F32 => [0, 0x8000_0000, 1, 0x7f7f_ffff, 0x7f80_0000, 0x7fc0_1234]
            .iter()
            .map(|word: &u32| word.to_le_bytes().to_vec())
            .collect(),
        _ if format == Format::Color4N => (0..=u8::MAX)
            .map(|n| vec![n, n.wrapping_mul(7), 255 - n, n / 2])
            .collect(),
        _ if layout == Layout::Pc => (0..=u8::MAX)
            .flat_map(|n| [bytes(n, 0, 0), bytes(127, n, 255), bytes(1, 2, n)])
            .collect(),
        _ => (0..1024)
            .flat_map(|n| [packed(n, 0, 0), packed(511, n, 1023), packed(1, 2, n)])
            .collect(),
    }
}

#[rstest]
fn every_unit_reads_to_values_that_write_it_back(
    #[values(
        Format::F32,
        Format::F16,
        Format::S16,
        Format::U16,
        Format::S16N,
        Format::U16N,
        Format::S8,
        Format::U8,
        Format::S8N,
        Format::U8N,
        Format::Scmp3N,
        Format::Ucmp3N,
        Format::U8NL,
        Format::Color4N
    )]
    format: Format,
    #[values(Layout::Pc, Layout::Ps4)] layout: Layout,
) {
    for unit in units(format, layout) {
        let values = read(layout, format, &unit);
        assert_eq!(
            write(layout, format, &values).as_ref(),
            Ok(&unit),
            "{layout:?} {format:?} {values:?}"
        );
    }
}

#[rstest]
#[case::nan_in_an_integer_format(Format::S16, f32::NAN)]
#[case::s16_one_past_its_maximum(Format::S16, 32768.0)]
#[case::u16_below_zero(Format::U16, -1.0)]
#[case::s16n_past_one_by_a_step(Format::S16N, 1.0 + 1.0 / 32767.0)]
#[case::s16n_nan(Format::S16N, f32::NAN)]
#[case::u16n_below_zero(Format::U16N, -2.0 / 65535.0)]
#[case::s8_below_its_minimum(Format::S8, -129.0)]
#[case::u8_past_its_maximum(Format::U8, 256.0)]
#[case::s8n_below_its_minimum(Format::S8N, -1.02)]
#[case::s8n_past_its_maximum(Format::S8N, 1.02)]
#[case::u8n_past_one(Format::U8N, 1.01)]
#[case::u8nl_below_zero(Format::U8NL, -0.01)]
#[case::u8nl_nan(Format::U8NL, f32::NAN)]
#[case::u8nl_past_its_maximum(Format::U8NL, 2000.0)]
#[case::scmp3n_past_its_maximum(Format::Scmp3N, 1.5)]
#[case::scmp3n_below_its_minimum(Format::Scmp3N, -1.02)]
#[case::ucmp3n_below_zero(Format::Ucmp3N, -0.01)]
#[case::color4n_nan(Format::Color4N, f32::NAN)]
fn a_value_no_unit_holds_is_refused(
    #[case] format: Format,
    #[case] value: f32,
    #[values(Layout::Pc, Layout::Ps4)] layout: Layout,
) {
    let values = vec![value; format.values()];
    assert_eq!(write(layout, format, &values), Err(OUT_OF_RANGE));
}

#[rstest]
#[case::a_value_rounds_to_the_nearest_unit(Format::S16N, 0.5 / 32767.0 + 1e-9, vec![1, 0])]
#[case::half_a_step_past_one_still_stores(Format::U8N, 1.0 + 0.4 / 255.0, vec![0xff])]
#[case::a_half_rounds_to_the_nearest_even(Format::F16, 1.0 + 2.0f32.powi(-11), vec![0, 0x3c])]
#[case::a_nan_in_a_half_keeps_its_payload(Format::F16, f32::from_bits(0xffc0_2000), vec![1, 0xfe])]
fn a_value_between_units_stores_the_nearest(
    #[case] format: Format,
    #[case] value: f32,
    #[case] unit: Vec<u8>,
    #[values(Layout::Pc, Layout::Ps4)] layout: Layout,
) {
    assert_eq!(write(layout, format, &[value]), Ok(unit));
}

#[rstest]
#[case::undefined(0, None)]
#[case::f32(1, Some(Format::F32))]
#[case::color4n(14, Some(Format::Color4N))]
#[case::past_the_last(15, None)]
fn a_format_is_its_ief_value(#[case] ief: u8, #[case] format: Option<Format>) {
    assert_eq!(Format::from_ief(ief), format);
    if let Some(format) = format {
        assert_eq!(format.ief(), ief);
    }
}

fn element(sname: &str, format: Format, count: u8, start: u8, offset: u16) -> InputElement {
    InputElement {
        sname: Some(Text::from(sname)),
        sindex: 0,
        format: format.ief(),
        count,
        start,
        offset,
        instance: false,
    }
}

/// A layout of 24 bytes: a position, a packed normal, texture coordinates under two names and
/// three weights in two elements; bytes 23 and on hold no element.
fn layout() -> InputLayout {
    InputLayout {
        stride: 24,
        elements: vec![
            element("Position", Format::F32, 3, 0, 0),
            element("Normal", Format::Scmp3N, 1, 0, 12),
            element("TexCoord", Format::F16, 2, 0, 16),
            element("UV_Primary", Format::F16, 2, 0, 16),
            element("Weight", Format::S16N, 1, 0, 20),
            element("Weight", Format::U8N, 1, 2, 22),
        ],
    }
}

/// Two vertices of [`layout`].
fn stored() -> Vec<u8> {
    let mut bytes = Vec::new();
    for vertex in 0..2u8 {
        for value in [1.5f32, -2.0, f32::from(vertex)] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend(packed(511, 0, 1022 - u32::from(vertex)));
        bytes.extend([0x00, 0x3c, 0x00, 0xbc]);
        bytes.extend(16383i16.to_le_bytes());
        bytes.extend([0x80 + vertex, 0]);
    }
    bytes
}

#[test]
fn a_primitives_vertices_decode_and_encode_back() {
    let vertices = Vertices::decode(&layout(), Layout::Ps4, &stored(), 2).expect("decodes");
    assert_eq!(vertices.count, 2);
    let position = vertices.semantic("Position", 0, 1).expect("a position");
    assert_eq!(position, vec![1.5, -2.0, 1.0]);
    let normal = vertices.semantic("Normal", 0, 1).expect("a normal");
    assert_eq!(normal, vec![0.0, -1.0, 510.0 * (1.0 / 511.0)]);
    assert_eq!(vertices.semantic("UV_Primary", 0, 0), Some(vec![1.0, -1.0]));
    let weights = vertices.semantic("Weight", 0, 0).expect("weights");
    assert_eq!(weights, vec![16383.0 / 32767.0, 0.0, 128.0 / 255.0]);
    assert_eq!(vertices.semantic("Joint", 0, 0), None);
    assert_eq!(vertices.semantic("Position", 1, 0), None);
    assert_eq!(vertices.encode(24), Ok(stored()));
}

#[test]
fn bytes_no_element_holds_encode_as_zeros() {
    let mut bytes = stored();
    bytes[23] = 0x55;
    let vertices = Vertices::decode(&layout(), Layout::Ps4, &bytes, 2).expect("decodes");
    assert_eq!(vertices.encode(24), Ok(stored()));
}

#[rstest]
#[case::aliases_that_disagree(3, ALIASES_DISAGREE)]
#[case::values_short_of_the_count(1, VALUE_COUNT)]
fn vertices_that_do_not_fit_their_layout_are_refused(
    #[case] element: usize,
    #[case] error: ddon_client::Error,
) {
    let mut vertices = Vertices::decode(&layout(), Layout::Ps4, &stored(), 2).expect("decodes");
    let values = &mut vertices.elements[element].values;
    if error == VALUE_COUNT {
        values.pop();
    } else {
        values[0] = 0.5;
    }
    assert_eq!(vertices.encode(24), Err(error));
}

#[rstest]
#[case::an_unknown_format(0, 0)]
#[case::an_element_past_the_stride(1, 22)]
fn a_layout_whose_element_does_not_fit_is_refused(#[case] format: u8, #[case] offset: u16) {
    let mut layout = layout();
    layout.elements[0].format = if format == 0 { 0 } else { Format::F32.ief() };
    layout.elements[0].offset = offset;
    let decoded = Vertices::decode(&layout, Layout::Ps4, &stored(), 2);
    assert_eq!(decoded.map(|_| ()), Err(BAD_ELEMENT));
}

#[test]
fn vertices_past_the_bytes_are_refused() {
    let decoded = Vertices::decode(&layout(), Layout::Ps4, &stored(), 3);
    assert_eq!(decoded.map(|_| ()), Err(PAST_THE_BUFFER));
}

fn primitive(inputlayout: u32, stride: u8, vertex_base: u32) -> Primitive {
    Primitive {
        draw_mode: 0,
        vertex_num: 2,
        parts_no: 0,
        material_no: 0,
        lod: 0xff,
        disp: true,
        shape: false,
        sort: false,
        weight_num: 0,
        alphapri: 0,
        vertex_stride: stride,
        topology: 3,
        binormal_flip: false,
        bridge: false,
        vertex_ofs: 1,
        vertex_base,
        inputlayout,
        index_ofs: 0,
        index_num: 0,
        index_base: 0,
        envelope: 0,
        connect_id: 1,
        min_index: 0,
        max_index: 1,
        boundary: Word(0),
        boundaries: Vec::new(),
    }
}

/// A model of one primitive, whose vertices are [`stored`]'s after 8 bytes and one vertex,
/// with `joints` joints.
fn model(primitive: Primitive, joints: u8) -> Model {
    let mut vertices = vec![0xee; 8 + 24];
    vertices.extend(stored());
    Model {
        vertex_num: None,
        polygon_num: None,
        texture_num: 0,
        bounding_sphere: [0.0; 4],
        bounding_box: [-1.0, -3.0, 2.0, 0.0, 4.0, 1.0, 5.0, 0.0],
        model_info: ModelInfo {
            middist: 0,
            lowdist: 0,
            light_group: 0,
            memory: 0,
            reserved: 0,
        },
        joints: (0..joints)
            .map(|no| Joint {
                no,
                parent: 0xff,
                symmetry: no,
                reserved: 0,
                radius: 0.0,
                length: 0.0,
                offset: [0.0; 3],
                local: [0.0; 16],
                inverse: [0.0; 16],
            })
            .collect(),
        joint_table: if joints == 0 { vec![] } else { vec![0xff; 256] },
        parts: Vec::new(),
        materials: Vec::new(),
        primitives: vec![primitive],
        vertices,
        indices: Vec::new(),
        rcn: None,
    }
}

/// An effect file whose object 1 is [`layout`] and object 2 a constant buffer.
fn effect() -> Effect {
    let object = |body| Object {
        name: Some(Text::from("IATest")),
        sname: None,
        kind: 9,
        attr: 0,
        sindex: 0,
        index: 1,
        hash: 0,
        body,
    };
    let buffer = ddon_client::shader::ConstantBuffer {
        id: 0,
        variables: Vec::new(),
        initial_values: Vec::new(),
    };
    Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(object(ObjectBody::InputLayout(layout()))),
            Some(object(ObjectBody::ConstantBuffer(buffer))),
        ],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[test]
fn a_models_primitive_decodes_through_the_layout_its_handle_names_and_encodes_back() {
    let mut model = model(primitive(0x5a5a_a001, 24, 8), 0);
    let vertices = model.vertices(0, &effect(), Layout::Ps4).expect("decodes");
    assert_eq!(
        vertices,
        Vertices::decode(&layout(), Layout::Ps4, &stored(), 2).expect("decodes")
    );
    let before = model.clone();
    model
        .set_vertices(0, &effect(), &vertices)
        .expect("encodes");
    assert_eq!(model, before);
    let mut moved = vertices;
    moved.elements[0].values[0] = 7.0;
    model.set_vertices(0, &effect(), &moved).expect("encodes");
    assert_eq!(model.vertices[32..36], 7.0f32.to_le_bytes());
}

#[rstest]
#[case::an_absent_object(primitive(0x000, 24, 8), NO_LAYOUT)]
#[case::an_object_of_another_kind(primitive(0x002, 24, 8), NO_LAYOUT)]
#[case::past_the_table(primitive(0xfff, 24, 8), NO_LAYOUT)]
#[case::another_stride(primitive(0x001, 20, 8), NO_LAYOUT)]
#[case::vertices_past_the_buffer(primitive(0x001, 24, 9), PAST_THE_BUFFER)]
fn a_primitive_whose_layout_or_vertices_are_not_there_is_refused(
    #[case] primitive: Primitive,
    #[case] error: ddon_client::Error,
) {
    let model = model(primitive, 0);
    assert_eq!(
        model.vertices(0, &effect(), Layout::Ps4).map(|_| ()),
        Err(error)
    );
}

#[rstest]
#[case::without_joints(0, Quantisation { offset: [0.0; 3], scale: 1.0 })]
#[case::with_joints(2, Quantisation { offset: [-1.0, -3.0, 2.0], scale: 8.0 })]
fn a_skinned_models_positions_scale_by_its_box(#[case] joints: u8, #[case] expected: Quantisation) {
    assert_eq!(model(primitive(1, 24, 8), joints).quantisation(), expected);
}

/// One vertex of a `Joint` element of `joint` and, unless empty, a `Weight` element of
/// `weights`, both at start 0.
fn skinned(joint: (Format, Vec<f32>), weights: (Format, Vec<f32>)) -> Vertices {
    let values = |sname: &str, (format, values): (Format, Vec<f32>)| ElementValues {
        element: element(
            sname,
            format,
            u8::try_from(values.len()).expect("few"),
            0,
            0,
        ),
        format,
        values,
    };
    let mut elements = vec![values("Joint", joint)];
    if !weights.1.is_empty() {
        elements.push(values("Weight", weights));
    }
    Vertices {
        count: 1,
        layout: Layout::Ps4,
        elements,
    }
}

fn influence(joint: usize, weight: f32) -> Influence {
    Influence { joint, weight }
}

#[rstest]
#[case::one_joint_and_no_weight(
    skinned((Format::S16, vec![3.0]), (Format::S16N, vec![])),
    Ok(vec![influence(3, 1.0)])
)]
#[case::the_last_joint_takes_what_the_weights_leave(
    skinned((Format::F16, vec![1.0, 2.0]), (Format::S16N, vec![0.25])),
    Ok(vec![influence(1, 0.25), influence(2, 0.75)])
)]
#[case::weights_past_one_leave_the_last_none(
    skinned((Format::U8, vec![1.0, 2.0, 9.0]), (Format::U8N, vec![0.75, 0.5])),
    Ok(vec![influence(1, 0.75), influence(2, 0.5)])
)]
#[case::an_unweighted_joint_past_the_model_is_left_out(
    skinned((Format::U8, vec![4.0, 200.0]), (Format::U8N, vec![1.0, 0.0])),
    Ok(vec![influence(4, 1.0)])
)]
#[case::a_u16_joint_sets_its_top_bit(
    skinned((Format::U16, vec![32770.0, 32769.0]), (Format::S16N, vec![0.5])),
    Ok(vec![influence(2, 0.5), influence(1, 0.5)])
)]
#[case::a_u16_joint_past_the_model(
    skinned((Format::U16, vec![32773.0]), (Format::U8N, vec![])),
    Err(NOT_A_JOINT)
)]
#[case::a_weighted_joint_past_the_model(
    skinned((Format::U8, vec![5.0]), (Format::U8N, vec![])),
    Err(NOT_A_JOINT)
)]
#[case::a_weighted_joint_that_is_not_whole(
    skinned((Format::F16, vec![1.5, 0.0]), (Format::S16N, vec![1.0])),
    Err(NOT_A_JOINT)
)]
fn a_skinned_vertexs_joints_index_the_models_joints(
    #[case] vertices: Vertices,
    #[case] expected: Result<Vec<Influence>, ddon_client::Error>,
) {
    assert_eq!(vertices.influences(0, 5), expected);
}

#[test]
fn a_vertex_without_joints_has_no_influence() {
    let vertices = Vertices::decode(&layout(), Layout::Ps4, &stored(), 2).expect("decodes");
    assert_eq!(vertices.influences(1, 5), Ok(Vec::new()));
}
