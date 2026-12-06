//! rLanguageResIDConverter: a file reads and writes back with no, one and many resources,
//! twelve bytes a resource after the 1032 of the header, the writer computing their count; a
//! count past the end and a trailing byte are refused; another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::language_res_id::{Converter, LanguageResIdConverter, ResList};
use ddon_client::tbl2::types::Array;
use ddon_client::{Error, Layout};
use rstest::rstest;

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn set_word(mut bytes: Vec<u8>, at: usize, value: u32) -> Vec<u8> {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    bytes
}

fn resource(number: u32) -> ResList {
    ResList {
        dti_id: 0x241f_5deb,
        hash_base: 0x1000_0000 + number,
        hash_lng: u32::MAX - number,
    }
}

fn converter(resources: u32) -> LanguageResIdConverter {
    let mut top_ofs = [0; 256];
    let mut node_num = [0; 256];
    top_ofs[255] = 0x8001;
    node_num[0] = 7;
    LanguageResIdConverter::V1(Box::new(Converter {
        top_ofs: Array(top_ofs),
        node_num: Array(node_num),
        resources: (0..resources).map(resource).collect(),
    }))
}

#[rstest]
#[case::empty(0)]
#[case::one(1)]
#[case::many(300)]
fn a_converter_round_trips_12_bytes_a_resource(#[case] resources: u32) {
    let model = converter(resources);
    let bytes = model.write(Layout::Pc).expect("writes");
    for layout in Layout::ALL {
        let read = LanguageResIdConverter::read(&bytes, layout).expect("reads");
        assert_eq!(read, model, "{layout}");
        assert_eq!(read.write(layout).as_ref(), Ok(&bytes), "{layout}");
    }
    let json = serde_json::to_string(&model).expect("serializes");
    assert_eq!(serde_json::from_str(&json).ok().as_ref(), Some(&model));
    assert_eq!(
        bytes.len(),
        1032 + 12 * usize::try_from(resources).expect("few")
    );
    assert_eq!((word(&bytes, 0), word(&bytes, 4)), (1, resources));
    assert_eq!(word(&bytes, 8 + 2 * 254), 0x8001_0000, "topOfs[255]");
    assert_eq!(word(&bytes, 0x208), 7, "nodeNum[0]");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rLanguageResIDConverter", at: 0 })]
#[case::half_a_header(
    |b: Vec<u8>| b[..516].to_vec(),
    Error::Truncated { what: "rLanguageResIDConverter", at: 0 }
)]
#[case::a_count_past_the_end(
    |b: Vec<u8>| set_word(b, 4, 2),
    Error::Truncated { what: "rLanguageResIDConverter", at: 0 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 1044, count: 1 }
)]
fn a_malformed_converter_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = converter(1).write(Layout::Pc).expect("writes");
    assert_eq!(
        LanguageResIdConverter::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let bytes = set_word(converter(1).write(Layout::Pc).expect("writes"), 0, 2);
    let model = LanguageResIdConverter::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(
        model,
        LanguageResIdConverter::Unknown {
            version: 2,
            bytes: Rest(bytes[4..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(2)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_count("rLanguageResIDConverter::stHeader", "num", Some(4), Some(0x4))]
#[case::the_second_table(
    "rLanguageResIDConverter::stHeader",
    "nodeNum",
    Some(0x208),
    Some(0x208)
)]
#[case::the_resources("rLanguageResIDConverter::stHeader", "dat", Some(0x408), Some(0x408))]
#[case::a_language_hash("rLanguageResIDConverter::stResList", "hashLng", Some(8), Some(0x8))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] offset: Option<usize>,
    #[case] member_offset: Option<usize>,
) {
    let rows = LanguageResIdConverter::field_table(Layout::Pc);
    let row = rows
        .iter()
        .find(|row| (row.record, row.name) == (record, name))
        .expect("the member's row");
    assert_eq!((row.offset, row.member_offset), (offset, member_offset));
}
