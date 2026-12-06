//! rSoundBossBgm, rAbilityList and rMagicCommandList: a file reads and writes back with no,
//! one and many records, the writer computing every count; a count past the end and a
//! trailing byte are refused; another version of the two versioned classes is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::ability_list::{Abilities, AbilityData, AbilityList, AbilityParam, ParamData};
use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::magic_command::{CommandList, MagicCommand, MagicCommandList};
use ddon_client::sound_boss_bgm::{BossBgm, BossBgms, SoundBossBgm};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::{Error, FieldRow, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn boss_bgms(count: u32) -> SoundBossBgm {
    let bgm = |at: u32| BossBgm {
        enemy_id: 0x0001_5000 + at,
        bgm_no: 60,
        srqr_id: 0x167d_bbff_6c34_d522,
    };
    SoundBossBgm::V1(BossBgms {
        bgms: List((0..count).map(bgm).collect()),
    })
}

/// An ability list whose abilities hold one parameter for each of `levels`, with that many
/// level values.
fn abilities(levels: &[&[u8]], buffer_need_size: u32) -> AbilityList {
    let param = |&levels: &u8| AbilityParam {
        param_type: 43,
        correct_type: -1,
        data: List(
            (0..levels)
                .map(|lv| ParamData {
                    lv: i32::from(lv) + 1,
                    param: -115,
                })
                .collect(),
        ),
    };
    let ability = |params: &&[u8]| AbilityData {
        params: List(params.iter().map(param).collect()),
    };
    AbilityList::V8(Abilities {
        buffer_need_size,
        abilities: List(levels.iter().map(ability).collect()),
    })
}

/// A chant command file of `lists` lists, each of one easy, two normal and no hard command.
fn commands(lists: u8) -> MagicCommandList {
    let degrees = |degrees: &[f32]| {
        List(
            degrees
                .iter()
                .map(|&degree| MagicCommand {
                    degree: F32(degree),
                })
                .collect(),
        )
    };
    let list = |at: u8| CommandList {
        easy: degrees(&[f32::from(at)]),
        normal: degrees(&[337.0, -0.0]),
        hard: degrees(&[]),
    };
    MagicCommandList {
        lists: List((0..lists).map(list).collect()),
    }
}

#[rstest]
#[case::empty(0)]
#[case::one(1)]
#[case::many(3)]
fn a_boss_music_file_round_trips_16_bytes_a_record(#[case] count: u32) {
    let model = boss_bgms(count);
    let bytes = round_trip(&model);
    assert_eq!(bytes.len(), 12 + 16 * usize::try_from(count).expect("few"));
    assert_eq!(&bytes[..8], b"SBB\0\x01\0\0\0", "the magic and the version");
    assert_eq!(word(&bytes, 8), count, "the count");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn a_boss_music_record_is_its_enemy_its_music_then_its_request() {
    let bytes = boss_bgms(2).write(Layout::Pc).expect("writes");
    assert_eq!(word(&bytes, 28), 0x0001_5001, "mEnemyId");
    assert_eq!(word(&bytes, 32), 60, "mBgmNo");
    assert_eq!(
        (word(&bytes, 36), word(&bytes, 40)),
        (0x6c34_d522, 0x167d_bbff),
        "mSrqrId"
    );
}

#[rstest]
#[case::empty(&[], 16)]
#[case::an_ability_without_parameters(&[&[][..]], 16 + 4)]
#[case::one(&[&[1][..]], 16 + 4 + 12 + 8)]
#[case::many(&[&[2, 0][..], &[], &[6]], 16 + 3 * 4 + 3 * 12 + 8 * 8)]
fn an_ability_list_round_trips_and_keeps_its_buffer_size(
    #[case] levels: &[&[u8]],
    #[case] len: usize,
) {
    let model = abilities(levels, 98_728);
    let bytes = round_trip(&model);
    assert_eq!(bytes.len(), len);
    assert_eq!(&bytes[..8], b"abl0\x08\0\0\0", "the magic and the version");
    assert_eq!(word(&bytes, 8), 98_728, "BufferNeedSize");
    assert_eq!(
        usize::try_from(word(&bytes, 12)),
        Ok(levels.len()),
        "the count"
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn an_ability_is_its_parameters_each_its_types_then_its_levels() {
    let bytes = abilities(&[&[2]], 0).write(Layout::Pc).expect("writes");
    let words: Vec<u32> = (16..bytes.len())
        .step_by(4)
        .map(|at| word(&bytes, at))
        .collect();
    let minus = |value: u32| 0_u32.wrapping_sub(value);
    assert_eq!(words, [1, 43, minus(1), 2, 1, minus(115), 2, minus(115)]);
}

#[rstest]
#[case::empty(0)]
#[case::one(1)]
#[case::many(27)]
fn a_chant_command_file_round_trips_24_bytes_a_list(#[case] lists: u8) {
    let model = commands(lists);
    let bytes = round_trip(&model);
    assert_eq!(bytes.len(), 4 + 24 * usize::from(lists));
    assert_eq!(word(&bytes, 0), u32::from(lists), "the count");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn a_command_list_is_its_easy_its_normal_then_its_hard_commands() {
    let bytes = commands(1).write(Layout::Pc).expect("writes");
    let words: Vec<u32> = (4..bytes.len())
        .step_by(4)
        .map(|at| word(&bytes, at))
        .collect();
    let expected = [1, 0, 2, 337.0_f32.to_bits(), (-0.0_f32).to_bits(), 0];
    assert_eq!(words, expected);
}

#[rstest]
#[case::no_boss_music(
    SoundBossBgm::read(&[], Layout::Pc).err(),
    Error::Truncated { what: "rSoundBossBgm", at: 0 }
)]
#[case::a_boss_music_count_past_the_end(
    SoundBossBgm::read(&set_word(boss_bgms(1).write(Layout::Pc).expect("writes"), 8, 20), Layout::Pc).err(),
    Error::Truncated { what: "a list's count", at: 8 }
)]
#[case::a_byte_after_the_boss_music(
    SoundBossBgm::read(&longer(boss_bgms(1).write(Layout::Pc)), Layout::Pc).err(),
    Error::Trailing { at: 28, count: 1 }
)]
#[case::no_ability_list(
    AbilityList::read(&[], Layout::Pc).err(),
    Error::Truncated { what: "rAbilityList", at: 0 }
)]
#[case::an_ability_count_past_the_end(
    AbilityList::read(&set_word(abilities(&[&[1]], 0).write(Layout::Pc).expect("writes"), 12, 30), Layout::Pc).err(),
    Error::Truncated { what: "a list's count", at: 12 }
)]
#[case::a_level_count_past_the_end(
    AbilityList::read(&set_word(abilities(&[&[1]], 0).write(Layout::Pc).expect("writes"), 28, 9), Layout::Pc).err(),
    Error::Truncated { what: "a list's count", at: 28 }
)]
#[case::a_byte_after_the_abilities(
    AbilityList::read(&longer(abilities(&[&[1]], 0).write(Layout::Pc)), Layout::Pc).err(),
    Error::Trailing { at: 40, count: 1 }
)]
#[case::no_chant_command(
    MagicCommandList::read(&[], Layout::Pc).err(),
    Error::Truncated { what: "rMagicCommandList", at: 0 }
)]
#[case::a_command_count_past_the_end(
    MagicCommandList::read(&set_word(commands(1).write(Layout::Pc).expect("writes"), 12, 20), Layout::Pc).err(),
    Error::Truncated { what: "a list's count", at: 12 }
)]
#[case::a_byte_after_the_commands(
    MagicCommandList::read(&longer(commands(1).write(Layout::Pc)), Layout::Pc).err(),
    Error::Trailing { at: 28, count: 1 }
)]
fn a_malformed_file_is_refused(#[case] read: Option<Error>, #[case] expected: Error) {
    assert_eq!(read, Some(expected));
}

/// The file with one more byte.
fn longer(bytes: Result<Vec<u8>, Error>) -> Vec<u8> {
    let mut bytes = bytes.expect("writes");
    bytes.push(0);
    bytes
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&boss_bgms(1), 2);
    let model = read.expect("reads");
    let rest = Rest(bytes[8..].to_vec());
    assert_eq!(
        model,
        SoundBossBgm::Unknown {
            version: 2,
            bytes: rest
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(2)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
    let (read, bytes) = with_version(&abilities(&[&[1]], 64), 7);
    let model = read.expect("reads");
    let rest = Rest(bytes[8..].to_vec());
    assert_eq!(
        model,
        AbilityList::Unknown {
            version: 7,
            bytes: rest
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(7)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_boss_music(
    SoundBossBgm::field_table,
    "rSoundBossBgm",
    "mpArrayData",
    Some(8),
    Some(0x70)
)]
#[case::a_boss_music_s_request(
    SoundBossBgm::field_table,
    "rSoundBossBgm::cSoundBossBgm",
    "mSrqrId",
    Some(8),
    Some(0x10)
)]
#[case::the_buffer_size(
    AbilityList::field_table,
    "rAbilityList",
    "BufferNeedSize",
    Some(8),
    None
)]
#[case::the_abilities(
    AbilityList::field_table,
    "rAbilityList",
    "mDataList",
    Some(12),
    Some(0x70)
)]
#[case::a_level_s_value(
    AbilityList::field_table,
    "cAbilityParam::cParamData",
    "mParam",
    Some(4),
    Some(0xc)
)]
#[case::the_command_lists(
    MagicCommandList::field_table,
    "rMagicCommandList",
    "mMagicCommandList",
    Some(0),
    Some(0x70)
)]
#[case::a_command_s_degree(
    MagicCommandList::field_table,
    "cMagicCommand",
    "mDegree",
    Some(0),
    Some(0x8)
)]
fn the_field_table_names_each_member(
    #[case] table: fn(Layout) -> Vec<FieldRow>,
    #[case] record: &str,
    #[case] name: &str,
    #[case] offset: Option<usize>,
    #[case] member_offset: Option<usize>,
) {
    let rows = table(Layout::Pc);
    let row = row(&rows, record, name);
    assert_eq!((row.offset, row.member_offset), (offset, member_offset));
}
