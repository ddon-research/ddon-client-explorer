//! rEffectStrip and rEffect2D: a strip reads and writes back with none, one and many parts,
//! the writer computing the buffer's size, the part count, the parts' offsets and their vertex
//! counts, each part's triangles running to the next part; a table past the buffer, a first
//! offset other than the table's end, an offset past the buffer or before the part before
//! it, a part too short for its vertices, index bytes that are not whole entries, a size past
//! the end and a trailing byte are refused. A 2D effect reads and writes back with an empty, a
//! one-byte and a longer parameter buffer; another version of either is kept as bytes.

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::effect_2d::{self, Effect2D};
use ddon_client::effect_strip::{EffectStrip, IndexParam, PartParam, Parts, Strip, VertexParam};
use ddon_client::tbl2::types::{Array, F32};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn strip(parts: Vec<PartParam>) -> EffectStrip {
    EffectStrip::V20080912(Strip {
        header_320c: 0,
        joint_num: 2,
        total_vertex_num: 9,
        total_index_num: 3,
        params: Parts(parts),
    })
}

/// A vertex whose values follow from `n`.
fn vertex(n: u8) -> VertexParam {
    let x = f32::from(n);
    VertexParam {
        position: Array([F32(x), F32(-x), F32(0.5)]),
        joints: [n, n + 1, n + 2, n + 3],
        normal: Array([F32(0.0), F32(0.0), F32(1.0)]),
        weights: [255 - n, n, 0, 0],
    }
}

fn index(n: u16) -> IndexParam {
    IndexParam {
        vertices: [n, n + 1, n + 2],
        word_6: 0,
    }
}

fn part(vertices: u8, indices: u16) -> PartParam {
    PartParam {
        word_4: 0,
        vertices: (0..vertices).map(vertex).collect(),
        indices: (0..indices).map(index).collect(),
    }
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

/// The buffer's start in the file.
const BUFFER: usize = 32;

#[rstest]
#[case::no_part(vec![], 0, vec![])]
#[case::one_part(vec![part(1, 0)], 4 + 8 + 32, vec![(4, 1)])]
#[case::many_parts(
    vec![part(2, 1), part(1, 0), part(0, 2)],
    12 + (8 + 64 + 8) + (8 + 32) + (8 + 16),
    vec![(12, 2), (92, 1), (132, 0)]
)]
fn a_strip_round_trips_its_parts(
    #[case] parts: Vec<PartParam>,
    #[case] size: usize,
    #[case] expected: Vec<(usize, u32)>,
) {
    let model = strip(parts.clone());
    let bytes = round_trip(&model);
    assert_eq!(&bytes[..8], b"EFS\0\x12\x09\x08\x20", "Magic and Version");
    assert_eq!(bytes.len(), BUFFER + size);
    assert_eq!(
        word(&bytes, 8),
        u32::try_from(size).expect("small"),
        "ParamBuffSize"
    );
    let counts = [16, 20, 24, 28].map(|at| word(&bytes, at));
    let parts_num = u32::try_from(parts.len()).expect("few parts");
    assert_eq!(counts, [parts_num, 2, 9, 3], "PartsNum and the kept counts");
    for (n, (offset, vertices)) in expected.into_iter().enumerate() {
        let entry = word(&bytes, BUFFER + 4 * n);
        assert_eq!(
            entry,
            u32::try_from(offset).expect("small"),
            "part {n}'s offset"
        );
        assert_eq!(
            word(&bytes, BUFFER + offset),
            vertices,
            "part {n}'s vertex count"
        );
    }
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn a_part_lays_out_its_vertices_then_its_triangles() {
    let mut part = part(1, 1);
    part.word_4 = 0x0102_0304;
    part.indices[0].word_6 = 0xbeef;
    let bytes = round_trip(&strip(vec![part]));
    let at = BUFFER + 4;
    assert_eq!(word(&bytes, at + 4), 0x0102_0304, "the part's second word");
    let vertex = &bytes[at + 8..at + 40];
    assert_eq!(&vertex[..4], &0.0_f32.to_le_bytes(), "the position's x");
    assert_eq!(&vertex[12..16], &[0, 1, 2, 3], "the joints");
    assert_eq!(&vertex[24..28], &1.0_f32.to_le_bytes(), "the normal's z");
    assert_eq!(&vertex[28..], &[255, 0, 0, 0], "the weights");
    assert_eq!(
        &bytes[at + 40..],
        &[0, 0, 1, 0, 2, 0, 0xef, 0xbe],
        "the triangle"
    );
}

#[test]
fn the_words_save_writes_as_zero_are_kept() {
    let bytes = set_word(
        strip(vec![part(1, 0)]).write(Layout::Pc).expect("writes"),
        12,
        7,
    );
    let read = EffectStrip::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
    let bytes = set_word(effect(buffer(4)).write(Layout::Pc).expect("writes"), 28, 7);
    let read = Effect2D::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

/// Two parts: one vertex and one triangle at 8, one vertex at 56; 96 bytes.
fn two_parts() -> Vec<u8> {
    strip(vec![part(1, 1), part(1, 0)])
        .write(Layout::Pc)
        .expect("writes")
}

const AN_OFFSET: Error = Error::Invalid {
    what: "a part's offset",
    why: "it is not the end of the part before it, or the next offset lies before it or past \
          the buffer",
};

const TRIANGLES: Error = Error::Invalid {
    what: "a part's triangles",
    why: "the bytes after its vertices are not whole 8-byte entries",
};

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rEffectStrip", at: 0 })]
#[case::a_size_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 104),
    Error::Truncated { what: "rEffectStrip", at: 0 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: BUFFER + 96, count: 1 }
)]
#[case::no_part_in_a_full_buffer(
    |b: Vec<u8>| set_word(b, 16, 0),
    Error::Trailing { at: BUFFER, count: 96 }
)]
#[case::a_table_past_the_buffer(
    |b: Vec<u8>| set_word(b, 16, 25),
    Error::Truncated { what: "the parts' offsets", at: BUFFER }
)]
#[case::a_first_offset_after_the_table(
    |b: Vec<u8>| set_word(b, BUFFER, 12),
    Error::Unexpected { what: "the first part's offset", at: BUFFER, found: 12, expected: 8 }
)]
#[case::an_offset_past_the_buffer(|b: Vec<u8>| set_word(b, BUFFER + 4, 97), AN_OFFSET)]
#[case::an_offset_before_the_part_before(|b: Vec<u8>| set_word(b, BUFFER + 4, 4), AN_OFFSET)]
#[case::a_part_too_short_for_its_vertices(
    |b: Vec<u8>| set_word(b, BUFFER + 4, 44),
    Error::Truncated { what: "a part's vertices", at: BUFFER + 16 }
)]
#[case::a_vertex_count_past_the_part(
    |b: Vec<u8>| set_word(b, BUFFER + 8, 2),
    Error::Truncated { what: "a part's vertices", at: BUFFER + 16 }
)]
#[case::half_a_triangle(|b: Vec<u8>| set_word(b, BUFFER + 4, 52), TRIANGLES)]
fn a_malformed_strip_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    assert_eq!(
        EffectStrip::read(&spoil(two_parts()), Layout::Pc),
        Err(expected)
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
fn a_document_holds_a_vertex_s_joints_and_weights_as_integers() {
    let document = serde_json::to_value(vertex(1)).expect("serializes");
    assert_eq!(document["joints"], serde_json::json!([1, 2, 3, 4]));
    assert_eq!(document["weights"], serde_json::json!([254, 1, 0, 0]));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&strip(vec![part(1, 0)]), 0x2008_0911);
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
#[case::a_strips_parts(EffectStrip::field_table, "EFS_HEADER", "PartsNum", 16, Some(0x7c))]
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
