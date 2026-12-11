//! `Primitive::vertex_range()` and `Model::vertices()` / `Model::set_vertices()` with
//! `index_base` zero, nonzero, and at overflow boundaries.

use ddon_schema::core::Word;
use ddon_schema::model::vertex::{Format, PAST_THE_BUFFER};
use ddon_schema::model::{Model, ModelInfo, Primitive};
use ddon_schema::shader::{ConstantBuffer, Effect, InputElement, InputLayout, Object, ObjectBody};
use ddon_schema::{Layout, Text};
use rstest::rstest;

fn primitive_with(
    vertex_base: u32,
    vertex_ofs: u32,
    index_base: u32,
    vertex_num: u16,
    vertex_stride: u8,
) -> Primitive {
    Primitive {
        draw_mode: 1,
        vertex_num,
        parts_no: 0,
        material_no: 0,
        lod: 0xff,
        disp: true,
        shape: false,
        sort: false,
        weight_num: 0,
        alphapri: 0,
        vertex_stride,
        topology: 3,
        binormal_flip: false,
        bridge: false,
        vertex_ofs,
        vertex_base,
        inputlayout: 1,
        index_ofs: 0,
        index_num: 0,
        index_base,
        envelope: 0,
        connect_id: 1,
        min_index: 0,
        max_index: vertex_num.saturating_sub(1),
        boundary: Word(0),
        boundaries: Vec::new(),
    }
}

#[rstest]
#[case::index_base_zero(0, 0, 0, 3, 12, 0, 36)]
#[case::vertex_ofs_with_index_base_zero(8, 1, 0, 2, 24, 32, 80)]
#[case::nonzero_index_base(0, 0, 4, 3, 12, 48, 84)]
#[case::vertex_base_ofs_and_index_base_combined(16, 2, 5, 3, 24, 184, 256)]
#[case::zero_vertices_with_nonzero_index_base(16, 2, 5, 0, 24, 184, 184)]
#[case::u32_vertex_sum_does_not_wrap(
    0,
    u32::MAX,
    1,
    2,
    12,
    (u64::from(u32::MAX) + 1) * 12,
    (u64::from(u32::MAX) + 1) * 12 + 24
)]
#[case::max_field_values_do_not_overflow_u64(
    u32::MAX,
    u32::MAX,
    u32::MAX,
    u16::MAX,
    u8::MAX,
    u64::from(u32::MAX) + (u64::from(u32::MAX) * 2) * u64::from(u8::MAX),
    u64::from(u32::MAX)
        + (u64::from(u32::MAX) * 2 + u64::from(u16::MAX)) * u64::from(u8::MAX)
)]
fn primitive_vertex_range_accounts_for_vertex_ofs_and_index_base(
    #[case] vertex_base: u32,
    #[case] vertex_ofs: u32,
    #[case] index_base: u32,
    #[case] vertex_num: u16,
    #[case] vertex_stride: u8,
    #[case] expected_start: u64,
    #[case] expected_end: u64,
) {
    let primitive = primitive_with(
        vertex_base,
        vertex_ofs,
        index_base,
        vertex_num,
        vertex_stride,
    );
    let expected = usize::try_from(expected_start)
        .and_then(|start| usize::try_from(expected_end).map(|end| start..end))
        .map_err(|_| PAST_THE_BUFFER);
    assert_eq!(primitive.vertex_range(), expected);
}

fn position_effect() -> Effect {
    let layout = InputLayout {
        stride: 12,
        elements: vec![InputElement {
            sname: Some(Text::from("Position")),
            sindex: 0,
            format: Format::F32.ief(),
            count: 3,
            start: 0,
            offset: 0,
            instance: false,
        }],
    };
    let buffer = ConstantBuffer {
        id: 0,
        variables: Vec::new(),
        initial_values: Vec::new(),
    };
    Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(Object {
                name: Some(Text::from("IAPos")),
                sname: None,
                kind: 9,
                attr: 0,
                sindex: 0,
                index: 1,
                hash: 0,
                body: ObjectBody::InputLayout(layout),
            }),
            Some(Object {
                name: Some(Text::from("cb")),
                sname: None,
                kind: 1,
                attr: 0,
                sindex: 0,
                index: 1,
                hash: 0,
                body: ObjectBody::ConstantBuffer(buffer),
            }),
        ],
        string_pool: Vec::new(),
        fill: 0,
    }
}

fn model_with(primitive: Primitive, positions: &[[f32; 3]]) -> Model {
    let vertices = positions
        .iter()
        .flat_map(|pos| pos.iter().flat_map(|v| v.to_le_bytes()))
        .collect();
    Model {
        vertex_num: None,
        polygon_num: None,
        texture_num: 0,
        bounding_sphere: [0.0; 4],
        bounding_box: [-10.0, -10.0, -10.0, 0.0, 10.0, 10.0, 10.0, 0.0],
        model_info: ModelInfo {
            middist: 0,
            lowdist: 0,
            light_group: 0,
            memory: 0,
            reserved: 0,
        },
        joints: Vec::new(),
        parts: Vec::new(),
        materials: Vec::new(),
        primitives: vec![primitive],
        vertices,
        indices: Vec::new(),
        rcn: None,
    }
}

#[rstest]
#[case::reads_from_index_base_offset(0, 2, Ok([10.0, 20.0, 30.0]))]
#[case::reads_from_vertex_ofs_plus_index_base(1, 2, Ok([100.0, 200.0, 300.0]))]
#[case::past_buffer_with_nonzero_index_base(0, 4, Err(PAST_THE_BUFFER))]
fn model_vertices_uses_index_base(
    #[case] vertex_ofs: u32,
    #[case] index_base: u32,
    #[case] expected: Result<[f32; 3], ddon_schema::Error>,
) {
    let positions = [
        [0.0, 0.0, 0.0],
        [1.0, 1.0, 1.0],
        [10.0, 20.0, 30.0],
        [100.0, 200.0, 300.0],
    ];
    let mut model = model_with(primitive_with(0, vertex_ofs, index_base, 1, 12), &positions);
    let effect = position_effect();
    let decoded = model.vertices(0, &effect, Layout::Pc);
    match expected {
        Ok(pos) => {
            let mut vertices = decoded.expect("vertices decode");
            assert_eq!(vertices.semantic("Position", 0, 0), Some(pos.to_vec()));
            vertices.elements[0].values = vec![7.0, 8.0, 9.0];
            model
                .set_vertices(0, &effect, &vertices)
                .expect("vertices encode");
            let updated = model.vertices(0, &effect, Layout::Pc).expect("re-decode");
            assert_eq!(
                updated.semantic("Position", 0, 0),
                Some(vec![7.0, 8.0, 9.0])
            );
            assert_eq!(
                model.vertices[0..12],
                [0.0f32; 3].map(f32::to_le_bytes).concat()
            );
        }
        Err(err) => assert_eq!(decoded.map(|_| ()), Err(err)),
    }
}
