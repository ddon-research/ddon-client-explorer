//! The `rTable` classes and the tables declared in the `rAcquirement` namespace: a file with no
//! record, one or many reads and writes back with the count the writer computes; another
//! version is kept as bytes; a wrong magic is refused; the field table places the header.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::tbl2::types::{Array, Bool, F32, List};
use ddon_client::tbl2::{
    AcquirementAbilityAddData, CEmEffectTable, EmEffectTable, EmEffectTableHead,
    RAcquirementCAbilityAddData, RAcquirementCAbilityLevelData, Tbl2Body,
};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn effect(idx: u32) -> CEmEffectTable {
    CEmEffectTable {
        idx,
        effect_sync_bit_no: 3,
        effect_res_no: 12,
        effect_end_type: -1,
        effect_index_no: 0,
        effect_element_no: 7,
        bone_no: 255,
        offset_pos: Array([F32(0.5), F32(-12.25), F32(100.0)]),
        die_no_call: Bool(idx % 2 == 0),
    }
}

fn effects(records: u32) -> EmEffectTable {
    EmEffectTable::V258(Tbl2Body {
        head: EmEffectTableHead { dmy: 0 },
        records: (0..records).map(effect).collect(),
    })
}

fn ability(id: u16, levels: u16) -> RAcquirementCAbilityAddData {
    RAcquirementCAbilityAddData {
        id,
        sort_category: 4,
        lv_array: List(
            (0..levels)
                .map(|lv| RAcquirementCAbilityLevelData {
                    need_lv: lv + 1,
                    need_jp: u32::from(lv) * 1_000,
                })
                .collect(),
        ),
    }
}

fn abilities(records: u16) -> AcquirementAbilityAddData {
    AcquirementAbilityAddData::V1(Tbl2Body {
        head: (),
        records: (0..records).map(|id| ability(id, id)).collect(),
    })
}

#[rstest]
#[case::no_record(0)]
#[case::one_record(1)]
#[case::many_records(3)]
fn an_rtable_round_trips_with_its_magic_version_and_count(#[case] records: u32) {
    let model = effects(records);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, 0), 0x004c_4254, "TBL\\0");
    assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 258, "the version");
    assert_eq!(word(&bytes, 8), records, "the record count");
    assert_eq!(bytes.len(), 12 + 41 * records as usize);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::no_record(0)]
#[case::one_record(1)]
#[case::many_records(3)]
fn a_table_in_a_namespace_round_trips_with_its_lists(#[case] records: u16) {
    let model = abilities(records);
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, 0), 1, "the version");
    assert_eq!(word(&bytes, 4), u32::from(records), "the record count");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
    assert_eq!(
        AcquirementAbilityAddData::CLASS,
        "rAcquirement-rAbilityAddData"
    );
}

#[test]
fn another_rtable_version_is_kept_as_bytes() {
    // The version word and the kept `u16` after it, as one word: 257 and 0.
    let (read, bytes) = with_version(&effects(1), 257);
    let model = read.expect("reads");
    assert_eq!(
        model,
        EmEffectTable::Unknown {
            version: 257,
            bytes: Rest(bytes[6..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(257)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn another_version_of_a_table_in_a_namespace_is_kept_as_bytes() {
    let bytes = set_word(abilities(2).write(Layout::Pc).expect("writes"), 0, 2);
    let model = AcquirementAbilityAddData::read(&bytes, Layout::Pc).expect("reads");
    let kept = AcquirementAbilityAddData::Unknown {
        version: 2,
        bytes: Rest(bytes[4..].to_vec()),
    };
    assert_eq!(model, kept);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::a_wrong_magic(
    |b: Vec<u8>| set_word(b, 0, 0x004c_4255),
    Error::Binary { at: Some(0), why: "the magic is 4997717".to_owned() }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 94, count: 1 }
)]
fn a_malformed_rtable_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = effects(2).write(Layout::Pc).expect("writes");
    assert_eq!(
        EmEffectTable::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[rstest]
#[case::the_magic("rTable", "magic", Some(0), Some(4))]
#[case::the_version("rTable", "version", Some(4), Some(2))]
#[case::the_kept_word("rEmEffectTable", "dmy", Some(6), Some(2))]
#[case::the_count("rTable", "count", Some(8), Some(4))]
#[case::a_record_member("cEmEffectTable", "mDieNoCall", Some(40), Some(1))]
fn the_rtable_field_table_places_its_header(
    #[case] record: &str,
    #[case] name: &str,
    #[case] offset: Option<usize>,
    #[case] width: Option<usize>,
) {
    let rows = EmEffectTable::field_table(Layout::Pc);
    let found = row(&rows, record, name);
    assert_eq!((found.offset, found.width), (offset, width));
}
