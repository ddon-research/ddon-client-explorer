//! rLocationData: version 16 reads and writes back with the count the writer computes, a
//! count past the end, a bool that is not 0 or 1 and a trailing byte are refused, and another
//! version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::location::{Data, LocationData, Locations};
use ddon_client::tbl2::types::{Array, Bool, F32, List};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// One location's bytes in the file.
const DATA: usize = 33;

fn location(message_no: u16, safe_zone: bool) -> Data {
    Data {
        pos: Array([F32(-1_250.5), F32(-0.0), F32(3.0e4)]),
        radius: F32(500.0),
        angle: F32(90.0),
        range: F32(f32::MIN_POSITIVE),
        message_no,
        kind: 2,
        warp_point_id: u32::MAX,
        safe_zone: Bool(safe_zone),
    }
}

fn v16(count: u16) -> LocationData {
    LocationData::V16(Locations {
        data: List((0..count).map(|n| location(n, n % 2 == 1)).collect()),
    })
}

#[rstest]
#[case::empty(0)]
#[case::one(1)]
#[case::many(3)]
fn a_location_list_round_trips(#[case] count: u16) {
    let model = v16(count);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, 8), u32::from(count), "the count");
    assert_eq!(bytes.len(), 12 + DATA * usize::from(count));
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rLocationData", at: 0 })]
#[case::a_count_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 1000),
    Error::Truncated { what: "a list's count", at: 8 }
)]
#[case::a_cut_location(
    |mut b: Vec<u8>| { b.truncate(b.len() - 1); b },
    Error::Truncated { what: "rLocationData", at: 0 }
)]
#[case::a_safe_zone_of_2(
    |mut b: Vec<u8>| { b[12 + 32] = 2; b },
    Error::Unexpected { what: "a bool", at: 44, found: 2, expected: 1 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 45, count: 1 }
)]
fn a_malformed_location_list_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = v16(1).write(Layout::Pc).expect("writes");
    assert_eq!(LocationData::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&v16(2), 15);
    let model = read.expect("reads");
    assert_eq!(
        model,
        LocationData::Unknown {
            version: 15,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(15)
    );
    assert_eq!(model.locations(), None);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_list("rLocationData", "mpArray", Some(0x70))]
#[case::the_position("rLocationData::Data", "mPos", Some(0x10))]
#[case::the_safe_zone("rLocationData::Data", "mSafeZone", Some(0x34))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = LocationData::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}
