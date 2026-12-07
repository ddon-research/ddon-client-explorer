//! rSwingModel: a swing reads and writes back with its primitive records as fields, their fill
//! and their word of bit fields written, its vertices in the layout `mHighPrecisionMode` names
//! and the counts computed, the header's `dummy` comes back as read, records or a buffer past
//! the end, a buffer that is not whole vertices, a fill byte other than 0xCD and a trailing byte
//! are refused, high bits past 4 bits and vertices of the other layout are not written, and
//! another version is kept as bytes.

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::swing_model::{
    QuantInfo, Swing, SwingModel, SwingVertex, SwingVertexHp, SwingVertices, U8n, VERTEX_LAYOUT,
    VERTEX_SIZE,
};
use ddon_client::tbl2::types::{Array, F32};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// One primitive record's bytes.
const QUANT: usize = 0x40;
/// The fill the records' padding holds in the client's files.
const FILL: u8 = 0xcd;

/// `count` standard vertices, their bytes counting up from 0.
fn standard(count: usize) -> SwingVertices {
    let mut bytes = (0..=u8::MAX).cycle();
    let mut next = || U8n(bytes.next().unwrap_or_default());
    SwingVertices::Standard(
        (0..count)
            .map(|_| SwingVertex {
                origin: [next(), next(), next()],
                weight: next(),
            })
            .collect(),
    )
}

/// A primitive's record; its word is 0xC204_00nn for `low` nn.
fn quant(low: u16) -> QuantInfo {
    QuantInfo {
        quant_scale: Array([F32(1.5), F32(-2.0), F32(0.25), F32(0.0)]),
        vertex_base: u32::from(low) * 4,
        quant_offset: Array([F32(10.0), F32(20.0), F32(-30.0), F32(0.0)]),
        low,
        stride: 4,
        default_constants: false,
        swing_shader: true,
        bit26: false,
        shader_variant: false,
        high: 0xc,
    }
}

/// A swing of `prims` primitives and `vertices` standard vertices.
fn swing(dummy: u16, prims: u8, vertices: usize) -> Swing {
    Swing {
        dummy,
        prim_quant_info: (0..u16::from(prims)).map(|n| quant(n + 0x15)).collect(),
        vertices: standard(vertices),
        swing_mode: 2,
        frequency_factor: F32(1.5),
        high_precision_mode: 0,
        adjust_position: 1,
        adjust_normal_tangent: 0,
        use_world_position: 1,
    }
}

#[rstest]
#[case::no_primitive(swing(0, 0, 0), 0, 0)]
#[case::one_primitive(swing(0, 1, 1), 1, 4)]
#[case::many_primitives(swing(0, 3, 1024), 3, 4096)]
#[case::a_dummy_kept(swing(0xcdcd, 1, 0), 1, 0)]
fn a_swing_model_round_trips(#[case] swing: Swing, #[case] prims: u32, #[case] size: u32) {
    let model = SwingModel::V3805(swing.clone());
    let bytes = round_trip(&model);
    let size_at = 12 + QUANT * swing.prim_quant_info.len();
    assert_eq!(&bytes[6..8], &swing.dummy.to_le_bytes(), "the dummy");
    assert_eq!(word(&bytes, 8), prims, "the primitive count");
    assert_eq!(word(&bytes, size_at), size, "the vertex buffer's size");
    let size = usize::try_from(size).expect("a small size");
    assert_eq!(bytes.len(), size_at + 4 + size + 12);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::the_commonest_word(quant(0x15), 0xc204_0015)]
#[case::every_bit(
    QuantInfo {
        low: 0xffff,
        stride: 0xff,
        default_constants: true,
        swing_shader: true,
        bit26: true,
        shader_variant: true,
        high: 0xf,
        ..quant(0)
    },
    u32::MAX
)]
#[case::the_default_constants(QuantInfo { default_constants: true, swing_shader: false, ..quant(0x23) }, 0xc104_0023)]
#[case::the_second_shader(QuantInfo { shader_variant: true, ..quant(0x0b) }, 0xca04_000b)]
#[case::unswung(QuantInfo { stride: 0, bit26: true, high: 0, ..quant(0x81) }, 0x0600_0081)]
fn a_primitive_record_writes_its_bit_fields_and_fill(
    #[case] record: QuantInfo,
    #[case] expected: u32,
) {
    let mut model = swing(0, 1, 0);
    model.prim_quant_info = vec![record];
    let bytes = round_trip(&SwingModel::V3805(model));
    assert_eq!(word(&bytes, 12 + 0x10), record.vertex_base, "vertex_base");
    assert_eq!(word(&bytes, 12 + 0x30), expected, "the word of bit fields");
    assert_eq!(bytes[12 + 0x14..12 + 0x20], [FILL; 12]);
    assert_eq!(bytes[12 + 0x34..12 + 0x40], [FILL; 12]);
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rSwingModel", at: 0 })]
#[case::primitive_records_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 1000),
    Error::Truncated { what: "rSwingModel", at: 0 }
)]
#[case::a_vertex_buffer_past_the_end(
    |b: Vec<u8>| set_word(b, 12 + QUANT, 1000),
    Error::Truncated { what: "a buffer's size", at: 12 + QUANT }
)]
#[case::a_fill_byte_after_vertex_base(
    |mut b: Vec<u8>| { b[12 + 0x14] = 0; b },
    Error::Unexpected { what: "fill", at: 12 + 0x14, found: 0, expected: 0xcd }
)]
#[case::the_last_fill_byte(
    |mut b: Vec<u8>| { b[12 + 0x3f] = 0xcc; b },
    Error::Unexpected { what: "fill", at: 12 + 0x3f, found: 0xcc, expected: 0xcd }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 12 + QUANT + 4 + 8 + 12, count: 1 }
)]
fn a_malformed_swing_model_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let model = SwingModel::V3805(swing(0, 1, 2));
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(SwingModel::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::one_past_four_bits(0x10)]
#[case::the_maximum(u8::MAX)]
fn high_bits_past_four_bits_are_not_written(#[case] high: u8) {
    let mut swing = swing(0, 2, 0);
    swing.prim_quant_info[1].high = high;
    let written = SwingModel::V3805(swing).write(Layout::Pc);
    assert!(
        matches!(written, Err(Error::Binary { .. } | Error::Overflow { .. })),
        "{written:?}"
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&SwingModel::V3805(swing(0, 1, 1)), 3806);
    let model = read.expect("reads");
    assert_eq!(
        model,
        SwingModel::Unknown {
            version: 3806,
            bytes: Rest(bytes[6..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(3806)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_dummy("rSwingModel", "dummy", None)]
#[case::the_primitive_records("rSwingModel", "mpPrimQuantInfo", Some(0x70))]
#[case::the_vertex_buffer("rSwingModel", "mpVertexBuffer", Some(0x78))]
#[case::the_last_flag("rSwingModel", "mUseWorldPosition", Some(0x83))]
#[case::a_record_s_offset("rSwingModel::PRIMITIVE_QUANT_INFO", "quant_offset", Some(0x20))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = SwingModel::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}

/// A swing of one primitive holding `vertices` under `mHighPrecisionMode` `mode`.
fn holding(vertices: SwingVertices, mode: u8) -> Swing {
    Swing {
        vertices,
        high_precision_mode: mode,
        ..swing(0, 1, 0)
    }
}

/// The vertex buffer's place after one primitive record: its size, then its bytes.
const BUFFER_AT: usize = 12 + QUANT;

#[rstest]
#[case::no_standard_vertex(holding(SwingVertices::Standard(vec![]), 0), &[])]
#[case::standard_vertices(
    holding(SwingVertices::Standard(vec![
        SwingVertex { origin: [U8n(1), U8n(2), U8n(3)], weight: U8n(255) },
        SwingVertex { origin: [U8n(0), U8n(128), U8n(254)], weight: U8n(0) },
    ]), 0),
    &[1, 2, 3, 255, 0, 128, 254, 0]
)]
#[case::no_high_precision_vertex(holding(SwingVertices::HighPrecision(vec![]), 1), &[])]
#[case::high_precision_vertices(
    holding(SwingVertices::HighPrecision(vec![
        SwingVertexHp { origin: [1, -1, i16::MAX], weight: i16::MIN },
    ]), 1),
    &[1, 0, 0xff, 0xff, 0xff, 0x7f, 0, 0x80]
)]
#[case::high_precision_under_another_mode_byte(
    holding(SwingVertices::HighPrecision(vec![
        SwingVertexHp { origin: [0, 2, 0], weight: 7 },
    ]), 0xcd),
    &[0, 0, 2, 0, 0, 0, 7, 0]
)]
fn the_vertices_are_read_in_the_layout_the_mode_names(
    #[case] swing: Swing,
    #[case] expected: &[u8],
) {
    let bytes = round_trip(&SwingModel::V3805(swing));
    let size = usize::try_from(word(&bytes, BUFFER_AT)).expect("a small size");
    assert_eq!(&bytes[BUFFER_AT + 4..BUFFER_AT + 4 + size], expected);
}

#[rstest]
#[case::a_byte_past_the_standard_stride(SwingVertices::Standard(vec![SwingVertex::default()]), 0, |b: Vec<u8>| grown(b, 1))]
#[case::three_bytes_past_it(SwingVertices::Standard(vec![SwingVertex::default()]), 0, |b: Vec<u8>| grown(b, 3))]
#[case::half_a_high_precision_vertex(SwingVertices::Standard(vec![SwingVertex::default()]), 0, |mut b: Vec<u8>| {
    let mode = b.len() - 4;
    b[mode] = 1;
    b
})]
#[case::a_high_precision_byte_past_its_stride(SwingVertices::HighPrecision(vec![SwingVertexHp::default()]), 1, |b: Vec<u8>| grown(b, 1))]
fn a_buffer_that_is_not_whole_vertices_is_refused(
    #[case] vertices: SwingVertices,
    #[case] mode: u8,
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
) {
    let bytes = SwingModel::V3805(holding(vertices, mode))
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(
        SwingModel::read(&spoil(bytes), Layout::Pc),
        Err(VERTEX_SIZE)
    );
}

/// `bytes` with `count` zero bytes more in the vertex buffer, its size grown with them.
fn grown(bytes: Vec<u8>, count: u32) -> Vec<u8> {
    let size = word(&bytes, BUFFER_AT);
    let end = BUFFER_AT + 4 + usize::try_from(size).unwrap_or_default();
    let mut bytes = set_word(bytes, BUFFER_AT, size + count);
    bytes.splice(
        end..end,
        std::iter::repeat_n(0, usize::try_from(count).unwrap_or_default()),
    );
    bytes
}

#[rstest]
#[case::standard_under_high_precision(SwingVertices::Standard(vec![]), 1)]
#[case::high_precision_under_standard(SwingVertices::HighPrecision(vec![]), 0)]
fn vertices_of_the_other_layout_are_not_written(#[case] vertices: SwingVertices, #[case] mode: u8) {
    let written = SwingModel::V3805(holding(vertices, mode)).write(Layout::Pc);
    assert!(
        written == Err(VERTEX_LAYOUT) || matches!(written, Err(Error::Binary { .. })),
        "{written:?}"
    );
}
