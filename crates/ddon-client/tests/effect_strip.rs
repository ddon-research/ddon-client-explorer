//! rEffectStrip and rEffect2D: a file reads and writes back with an empty, a one-byte and a
//! longer parameter buffer, the writer computing its size; a size past the end and a trailing
//! byte are refused; another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::effect_2d::{self, Effect2D};
use ddon_client::effect_strip::{EffectStrip, Strip};
use ddon_client::tbl2::types::F32;
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn strip(params: Vec<u8>) -> EffectStrip {
    EffectStrip::V20080912(Strip {
        header_320c: 0,
        parts_num: 1,
        joint_num: 2,
        total_vertex_num: 9,
        total_index_num: 3,
        params,
    })
}

fn effect(params: Vec<u8>) -> Effect2D {
    Effect2D::V20120306(effect_2d::Header {
        list_num: 3,
        base_fps: F32(30.0),
        header_3214: 0,
        header_3218: 0,
        header_321c: 0,
        params,
    })
}

/// A parameter buffer of `len` bytes, none of them zero.
fn buffer(len: u8) -> Vec<u8> {
    (1..=len).collect()
}

#[rstest]
#[case::empty(0)]
#[case::one(1)]
#[case::many(200)]
fn a_strip_round_trips_its_header_and_its_buffer(#[case] len: u8) {
    let model = strip(buffer(len));
    let bytes = round_trip(&model);
    assert_eq!(bytes.len(), 32 + usize::from(len));
    assert_eq!(&bytes[..8], b"EFS\0\x12\x09\x08\x20", "Magic and Version");
    assert_eq!(word(&bytes, 8), u32::from(len), "ParamBuffSize");
    let counts = [16, 20, 24, 28].map(|at| word(&bytes, at));
    assert_eq!(counts, [1, 2, 9, 3], "the four counts");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::empty(0)]
#[case::one(1)]
#[case::many(200)]
fn a_2d_effect_round_trips_its_header_and_its_buffer(#[case] len: u8) {
    let model = effect(buffer(len));
    let bytes = round_trip(&model);
    assert_eq!(bytes.len(), 32 + usize::from(len));
    assert_eq!(&bytes[..8], b"E2D\0\x06\x03\x12\x20", "Magic and Version");
    assert_eq!(word(&bytes, 8), u32::from(len), "ParamBuffSize");
    assert_eq!(word(&bytes, 12), 3, "ListNum");
    assert_eq!(word(&bytes, 16), 30.0_f32.to_bits(), "BaseFps");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn the_words_save_writes_as_zero_are_kept() {
    let bytes = set_word(strip(buffer(4)).write(Layout::Pc).expect("writes"), 12, 7);
    let read = EffectStrip::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
    let bytes = set_word(effect(buffer(4)).write(Layout::Pc).expect("writes"), 28, 7);
    let read = Effect2D::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rEffectStrip", at: 0 })]
#[case::a_size_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 5),
    Error::Truncated { what: "rEffectStrip", at: 0 }
)]
#[case::a_trailing_byte(|mut b: Vec<u8>| { b.push(0); b }, Error::Trailing { at: 36, count: 1 })]
fn a_malformed_strip_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = strip(buffer(4)).write(Layout::Pc).expect("writes");
    assert_eq!(EffectStrip::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rEffect2D", at: 0 })]
#[case::a_size_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 5),
    Error::Truncated { what: "rEffect2D", at: 0 }
)]
#[case::a_trailing_byte(|mut b: Vec<u8>| { b.push(0); b }, Error::Trailing { at: 36, count: 1 })]
fn a_malformed_2d_effect_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = effect(buffer(4)).write(Layout::Pc).expect("writes");
    assert_eq!(Effect2D::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&strip(buffer(4)), 0x2008_0911);
    let model = read.expect("reads");
    assert_eq!(
        model,
        EffectStrip::Unknown {
            version: 0x2008_0911,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(0x2008_0911)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
    let (read, bytes) = with_version(&effect(buffer(4)), 0x2012_0305);
    let model = read.expect("reads");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(0x2012_0305)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::a_strips_size(EffectStrip::field_table, "EFS_HEADER", "ParamBuffSize", 8, Some(0x78))]
#[case::a_strips_vertices(
    EffectStrip::field_table,
    "EFS_HEADER",
    "TotalVertexNum",
    24,
    Some(0x84)
)]
#[case::a_strips_buffer(EffectStrip::field_table, "EFS_HEADER", "mpParamBuff", 32, Some(0x70))]
#[case::an_effects_units(Effect2D::field_table, "E2D_HEADER", "ListNum", 12, Some(0x84))]
#[case::an_effects_last_word(Effect2D::field_table, "E2D_HEADER", "E2DHeader321c", 28, None)]
#[case::an_effects_buffer(Effect2D::field_table, "E2D_HEADER", "mpParamBuff", 32, Some(0x78))]
fn the_field_table_names_each_member(
    #[case] table: fn(Layout) -> Vec<ddon_client::FieldRow>,
    #[case] record: &str,
    #[case] name: &str,
    #[case] offset: usize,
    #[case] member_offset: Option<usize>,
) {
    let rows = table(Layout::Pc);
    let row = row(&rows, record, name);
    assert_eq!(
        (row.offset, row.member_offset),
        (Some(offset), member_offset)
    );
}
