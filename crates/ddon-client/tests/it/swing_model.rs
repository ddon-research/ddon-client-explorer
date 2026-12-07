//! rSwingModel: a swing reads and writes back with its primitive records as fields, their fill
//! and their word of bit fields written, its vertex buffer as bytes and the counts computed,
//! the header's `dummy` comes back as read, records or a buffer past the end, a fill byte other
//! than 0xCD and a trailing byte are refused, high bits past 4 bits are not written, and
//! another version is kept as bytes.

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, SizedPayload, VersionStatus};
use ddon_client::swing_model::{QuantInfo, Swing, SwingModel};
use ddon_client::tbl2::types::{Array, F32};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// One primitive record's bytes.
const QUANT: usize = 0x40;
/// The fill the records' padding holds in the client's files.
const FILL: u8 = 0xcd;

fn bytes(count: usize) -> Vec<u8> {
    (0..=u8::MAX).cycle().take(count).collect()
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

fn swing(dummy: u16, prims: u8, vertices: usize) -> Swing {
    Swing {
        dummy,
        prim_quant_info: (0..u16::from(prims)).map(|n| quant(n + 0x15)).collect(),
        vertices: SizedPayload(bytes(vertices)),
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
#[case::one_primitive(swing(0, 1, 4), 1, 4)]
#[case::many_primitives(swing(0, 3, 4096), 3, 4096)]
#[case::a_dummy_kept(swing(0xcdcd, 1, 0), 1, 0)]
fn a_swing_model_round_trips(#[case] swing: Swing, #[case] prims: u32, #[case] size: u32) {
    let model = SwingModel::V3805(swing.clone());
    let bytes = round_trip(&model);
    let size_at = 12 + QUANT * swing.prim_quant_info.len();
    assert_eq!(&bytes[6..8], &swing.dummy.to_le_bytes(), "the dummy");
    assert_eq!(word(&bytes, 8), prims, "the primitive count");
    assert_eq!(word(&bytes, size_at), size, "the vertex buffer's size");
    assert_eq!(bytes.len(), size_at + 4 + swing.vertices.0.len() + 12);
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
    let model = SwingModel::V3805(swing(0, 1, 8));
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
        matches!(
            written,
            Err(Error::Binary { .. }) | Err(Error::Overflow { .. })
        ),
        "{written:?}"
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&SwingModel::V3805(swing(0, 1, 2)), 3806);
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
