//! rLinkageEnemy: a PC file reads and writes back with no, one and many enemies, operate
//! parameters and parameter ids, each list its count then its entries in `save`'s order; a
//! count past the file, another magic and a trailing byte are refused, as is the PS4 layout by
//! name; another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use crate::placed;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::linkage_enemy::{self, EmInfo, EmOperateParam, EmParamInfo, LinkageEnemy, Lists};
use ddon_client::tbl2::types::List;
use ddon_client::{Error, Layout, catalog};
use placed::{pc_round_trip, row, set_word, word};
use rstest::rstest;

/// A file whose enemies hold `operates` operate parameters each, with `params` parameter ids.
fn linkage(operates: &[u8], params: u8) -> LinkageEnemy {
    let info = |(at, &count): (usize, &u8)| EmInfo {
        u8_04: count,
        s32_08: i32::try_from(at).expect("a small index") - 1,
        s32_0c: 0x0102_0304,
        operates: List(
            (0..count)
                .map(|op| EmOperateParam {
                    u8_04: op,
                    s32_08: -i32::from(op),
                })
                .collect(),
        ),
    };
    LinkageEnemy::V1(Lists {
        infos: List(operates.iter().enumerate().map(info).collect()),
        params: List(
            (1..=params)
                .map(|param_id| EmParamInfo { param_id })
                .collect(),
        ),
    })
}

/// The bytes before the first enemy: the magic, the version and the enemy count.
const HEAD: usize = 12;
/// An enemy's bytes before its operate parameters: the `u8`, two `s32`s and their count.
const INFO: usize = 13;
/// An operate parameter's bytes.
const OPERATE: usize = 5;

#[rstest]
#[case::no_entry(&[], 0)]
#[case::one(&[1], 1)]
#[case::an_enemy_without_operates(&[0], 3)]
#[case::many(&[2, 0, 3], 5)]
fn a_file_round_trips(#[case] operates: &[u8], #[case] params: u8) {
    let model = linkage(operates, params);
    let bytes = pc_round_trip(&model, &linkage_enemy::PS4_REFUSED);
    let operate_bytes: usize = operates
        .iter()
        .map(|&count| INFO + OPERATE * usize::from(count))
        .sum();
    let params_at = HEAD + operate_bytes;
    assert_eq!(bytes.len(), params_at + 4 + usize::from(params));
    assert_eq!(&bytes[..8], b"lae\0\x01\0\0\0", "the magic and the version");
    assert_eq!(usize::try_from(word(&bytes, 8)), Ok(operates.len()));
    assert_eq!(word(&bytes, params_at), u32::from(params));
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn an_enemy_is_its_members_its_count_then_its_operates_in_the_save_s_order() {
    let bytes = linkage(&[2], 1).write(Layout::Pc).expect("writes");
    assert_eq!(bytes[12], 2, "the u8");
    assert_eq!(word(&bytes, 13), u32::MAX, "the first s32");
    assert_eq!(word(&bytes, 17), 0x0102_0304, "the second s32");
    assert_eq!(word(&bytes, 21), 2, "the operate count");
    assert_eq!(bytes[25..35], [0, 0, 0, 0, 0, 1, 0xff, 0xff, 0xff, 0xff]);
    assert_eq!(bytes[35..], [1, 0, 0, 0, 1], "the parameter ids");
}

#[rstest]
#[case::an_empty_file(vec![], Error::Truncated { what: "rLinkageEnemy", at: 0 })]
#[case::an_enemy_count_past_the_end(
    set_word(one(), 8, 100),
    Error::Truncated { what: "a list's count", at: 8 }
)]
#[case::an_operate_count_past_the_end(
    set_word(one(), 21, 100),
    Error::Truncated { what: "a list's count", at: 21 }
)]
#[case::a_parameter_count_past_the_end(
    set_word(one(), 30, 100),
    Error::Truncated { what: "a list's count", at: 30 }
)]
#[case::a_trailing_byte([one(), vec![0]].concat(), Error::Trailing { at: 35, count: 1 })]
fn a_malformed_file_is_refused(#[case] bytes: Vec<u8>, #[case] expected: Error) {
    assert_eq!(LinkageEnemy::read(&bytes, Layout::Pc), Err(expected));
}

/// The file of one enemy with one operate parameter and one parameter id, 35 bytes.
fn one() -> Vec<u8> {
    linkage(&[1], 1).write(Layout::Pc).expect("writes")
}

#[test]
fn another_magic_is_refused() {
    let bytes = set_word(one(), 0, u32::from_le_bytes(*b"lae1"));
    assert!(LinkageEnemy::read(&bytes, Layout::Pc).is_err());
}

#[test]
fn another_version_is_kept_as_bytes() {
    let bytes = set_word(one(), 4, 2);
    let read = LinkageEnemy::read(&bytes, Layout::Pc).expect("reads");
    let kept = LinkageEnemy::Unknown {
        version: 2,
        bytes: Rest(bytes[8..].to_vec()),
    };
    assert_eq!(read, kept);
    assert_eq!(
        read.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(2)
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

#[test]
fn the_catalog_reads_lae_files_as_rlinkageenemy() {
    let info = catalog::by_file_extension("lae").expect("a class reads .lae");
    assert_eq!(info.class, "rLinkageEnemy");
    assert_eq!(info.ps4.name(), "refused");
    assert_eq!(info.round_trip(&one(), Layout::Pc), Ok(one()));
}

#[rstest]
#[case::the_enemies("rLinkageEnemy", "mLinkageEnemyInfoList", Some(8))]
#[case::the_parameter_ids("rLinkageEnemy", "mEmParamInfoList", None)]
#[case::an_enemy_s_second_s32("rLinkageEnemy::cEmInfo", "s32_0c", Some(5))]
#[case::an_operate_s_s32("rLinkageEnemy::cEmOperateParam", "s32_08", Some(1))]
#[case::a_parameter_id("rLinkageEnemy::cEmParamInfo", "mParamID", Some(0))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] offset: Option<usize>,
) {
    let rows = LinkageEnemy::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).offset, offset);
}
