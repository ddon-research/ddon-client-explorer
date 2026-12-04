//! rFreeF32Tbl: a PC file reads and writes back with no, one and many tags and the floats
//! after them, the writer computing the tag count; a count past the end and half a float at
//! the end are refused, as is the PS4 layout by name; another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::free_f32_tbl::{FreeF32Tbl, PS4_REFUSED, Table, Tag};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::{Error, Layout};
use rstest::rstest;

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn set_word(mut bytes: Vec<u8>, at: usize, value: u32) -> Vec<u8> {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    bytes
}

/// `tags` tags of one float each, every offset naming its float.
fn tags_and_floats(tags: u32) -> Table {
    let first = 8 + 12 * tags;
    Table {
        tags: List(
            (0..tags)
                .map(|number| Tag {
                    tag: 0x692c_38ec ^ number,
                    kind: 1,
                    val: first + 4 * number,
                })
                .collect(),
        ),
        values: (0..tags)
            .map(|number| F32(f32::from(u8::try_from(number).expect("few")) / 4.0))
            .collect(),
    }
}

fn table(tags: u32) -> FreeF32Tbl {
    FreeF32Tbl::V2(tags_and_floats(tags))
}

#[rstest]
#[case::empty(0)]
#[case::one(1)]
#[case::many(3)]
fn a_table_round_trips_in_the_pc_layout(#[case] tags: u32) {
    let model = table(tags);
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(bytes.len(), 8 + 16 * usize::try_from(tags).expect("few"));
    assert_eq!((word(&bytes, 0), word(&bytes, 4)), (2, tags));
    let read = FreeF32Tbl::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(read, model);
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
    let json = serde_json::to_string(&model).expect("serializes");
    assert_eq!(serde_json::from_str::<FreeF32Tbl>(&json).ok(), Some(model));
}

#[test]
fn floats_no_tag_names_are_kept() {
    let mut model = tags_and_floats(1);
    model.values.extend([F32(-0.0), F32(1.5)]);
    let model = FreeF32Tbl::V2(model);
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(bytes.len(), 8 + 12 + 12);
    assert_eq!(FreeF32Tbl::read(&bytes, Layout::Pc), Ok(model));
}

#[test]
fn the_ps4_layout_is_refused_by_name() {
    let model = table(1);
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(model.write(Layout::Ps4), Err(PS4_REFUSED));
    assert_eq!(FreeF32Tbl::read(&bytes, Layout::Ps4), Err(PS4_REFUSED));
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rFreeF32Tbl", at: 0 })]
#[case::a_count_past_the_end(
    |b: Vec<u8>| set_word(b, 4, 1000),
    Error::Truncated { what: "a list's count", at: 4 }
)]
#[case::half_a_float_at_the_end(
    |mut b: Vec<u8>| { b.extend([0, 0]); b },
    Error::Trailing { at: 24, count: 2 }
)]
fn a_malformed_table_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = table(1).write(Layout::Pc).expect("writes");
    assert_eq!(FreeF32Tbl::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let bytes = set_word(table(1).write(Layout::Pc).expect("writes"), 0, 3);
    let model = FreeF32Tbl::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(
        model,
        FreeF32Tbl::Unknown {
            version: 3,
            bytes: Rest(bytes[4..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(3)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_tags("rFreeF32Tbl::stHeader", "Tags", Some(4), None)]
#[case::a_tags_type("rFreeF32Tbl::stTag", "Type", Some(4), Some(0x4))]
#[case::a_tags_pointer("rFreeF32Tbl::stTag", "pVal", Some(8), Some(0x8))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] offset: Option<usize>,
    #[case] member_offset: Option<usize>,
) {
    let rows = FreeF32Tbl::field_table(Layout::Pc);
    let row = rows
        .iter()
        .find(|row| (row.record, row.name) == (record, name))
        .expect("the member's row");
    assert_eq!((row.offset, row.member_offset), (offset, member_offset));
}
