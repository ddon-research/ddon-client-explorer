//! rSwingModel: a swing reads and writes back with its primitive records and vertex buffer as
//! bytes and the buffer's size computed, the header's `dummy` comes back as read, records or a
//! buffer past the end and a trailing byte are refused, records of another length than the
//! primitive count gives are not written, and another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Payload, Resource, Rest, SizedPayload, VersionStatus};
use ddon_client::swing_model::{Swing, SwingModel};
use ddon_client::tbl2::types::F32;
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn bytes(count: usize) -> Vec<u8> {
    (0..=u8::MAX).cycle().take(count).collect()
}

fn swing(dummy: u16, prims: u8, vertices: usize) -> Swing {
    Swing {
        dummy,
        prim_count: u32::from(prims),
        prim_quant_info: Payload(bytes(usize::from(prims) * 0x40)),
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
    let size_at = 12 + swing.prim_quant_info.0.len();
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
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rSwingModel", at: 0 })]
#[case::primitive_records_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 1000),
    Error::Truncated { what: "the primitive quantization records", at: 12 }
)]
#[case::a_vertex_buffer_past_the_end(
    |b: Vec<u8>| set_word(b, 12 + 0x40, 1000),
    Error::Truncated { what: "a buffer's size", at: 12 + 0x40 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 12 + 0x40 + 4 + 8 + 12, count: 1 }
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
#[case::a_byte_short(0x7f)]
#[case::a_byte_long(0x81)]
#[case::empty(0)]
fn primitive_records_of_another_length_are_not_written(#[case] length: usize) {
    let mut swing = swing(0, 2, 0);
    swing.prim_quant_info = Payload(vec![7; length]);
    assert_eq!(
        SwingModel::V3805(swing).write(Layout::Pc),
        Err(Error::Invalid {
            what: "the primitive quantization records",
            why: "its length is not the one the fields before it give",
        })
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
#[case::the_dummy("dummy", None)]
#[case::the_primitive_records("mpPrimQuantInfo", Some(0x70))]
#[case::the_vertex_buffer("mpVertexBuffer", Some(0x78))]
#[case::the_last_flag("mUseWorldPosition", Some(0x83))]
fn the_field_table_names_each_member(#[case] name: &str, #[case] member_offset: Option<usize>) {
    let rows = SwingModel::field_table(Layout::Pc);
    assert_eq!(row(&rows, "rSwingModel", name).member_offset, member_offset);
}
