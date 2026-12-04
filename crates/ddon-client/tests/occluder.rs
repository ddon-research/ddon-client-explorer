//! rOccluder: a file reads and writes back with no, one and many quads, 65 bytes a quad; a
//! count past the end, a byte no field holds that is not zero and a trailing byte are refused;
//! another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::occluder::{Occluder, Quad, Quads, Vector3};
use ddon_client::tbl2::types::{Array, Bool, F32, List};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn corner(x: f32) -> Vector3 {
    Vector3 {
        xyz: Array([F32(x), F32(-0.0), F32(3790.19)]),
    }
}

fn quad(active: bool) -> Quad {
    Quad {
        active: Bool(active),
        quad: Array([corner(100.0), corner(-100.0), corner(-1434.5), corner(0.0)]),
    }
}

fn occluder(quads: Vec<Quad>) -> Occluder {
    Occluder::V3411(Quads { quads: List(quads) })
}

#[rstest]
#[case::empty(vec![])]
#[case::one(vec![quad(true)])]
#[case::many(vec![quad(true), quad(false), quad(true)])]
fn an_occluder_round_trips_65_bytes_a_quad(#[case] quads: Vec<Quad>) {
    let count = quads.len();
    let model = occluder(quads);
    let bytes = round_trip(&model);
    assert_eq!(bytes.len(), 12 + 65 * count);
    assert_eq!(
        usize::try_from(word(&bytes, 8)),
        Ok(count),
        "mOccluderCount"
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn a_quad_is_its_flag_then_four_corners_of_sixteen_bytes() {
    let bytes = occluder(vec![quad(true)])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(&bytes[..8], b"OCC\0\x53\x0d\0\0", "the header");
    assert_eq!(bytes[12], 1, "mActive");
    assert_eq!(word(&bytes, 13), 100.0_f32.to_bits(), "mQuad[0].x");
    assert_eq!(word(&bytes, 13 + 12), 0, "mQuad[0]'s fourth word");
    assert_eq!(word(&bytes, 13 + 16), (-100.0_f32).to_bits(), "mQuad[1].x");
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rOccluder", at: 0 })]
#[case::a_count_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 66),
    Error::Truncated { what: "a list's count", at: 8 }
)]
#[case::a_count_one_past_the_quads(
    |b: Vec<u8>| set_word(b, 8, 2),
    Error::Truncated { what: "rOccluder", at: 0 }
)]
#[case::a_header_dummy_that_is_not_zero(
    |mut b: Vec<u8>| { b[7] = 1; b },
    Error::NonZero { what: "padding", at: 7 }
)]
#[case::a_flag_that_is_no_bool(
    |mut b: Vec<u8>| { b[12] = 2; b },
    Error::Unexpected { what: "a bool", at: 12, found: 2, expected: 1 }
)]
#[case::a_corners_fourth_word_that_is_not_zero(
    |mut b: Vec<u8>| { b[13 + 16 + 12] = 0x80; b },
    Error::NonZero { what: "padding", at: 41 }
)]
#[case::a_trailing_byte(|mut b: Vec<u8>| { b.push(0); b }, Error::Trailing { at: 77, count: 1 })]
fn a_malformed_occluder_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = occluder(vec![quad(true)])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(Occluder::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&occluder(vec![quad(true)]), 3410);
    let model = read.expect("reads");
    assert_eq!(
        model,
        Occluder::Unknown {
            version: 3410,
            bytes: Rest(bytes[6..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(3410)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn a_document_holds_a_corner_as_its_three_values() {
    let json = serde_json::to_value(corner(1.5)).expect("serializes");
    assert_eq!(json.as_array().map(Vec::len), Some(3));
}

#[rstest]
#[case::the_dummy("rOccluder", "dummy", Some(6), None)]
#[case::the_quads("rOccluder", "mpOccluder", Some(8), Some(0x78))]
#[case::the_flag("rOccluder::cQuad", "mActive", Some(0), Some(0x50))]
#[case::the_corners("rOccluder::cQuad", "mQuad", Some(1), Some(0x10))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] offset: Option<usize>,
    #[case] member_offset: Option<usize>,
) {
    let rows = Occluder::field_table(Layout::Pc);
    let row = row(&rows, record, name);
    assert_eq!((row.offset, row.member_offset), (offset, member_offset));
}
