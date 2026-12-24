//! rNPCMotionSet: a PC file reads and writes back with its eight types holding no, one and
//! many sets, the writer computing each type's counts and block size; a count past the end,
//! another size, a flag that is neither 0 nor 1 and a trailing byte are refused, as is the PS4
//! layout by name; another version is kept as bytes.

use crate::placed;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::npc_motion_set::{Info, MotData, NpcMotionSet, PS4_REFUSED, Sets, Types};
use ddon_client::tbl2::types::{Array, Bool, List};
use ddon_client::{Error, Layout};
use placed::{row, set_word, word};
use rstest::rstest;

fn motion(motion_no: i16) -> MotData {
    MotData {
        bank_no: 8,
        motion_no,
        wait: 100,
        rand_wait: -1,
        start_frame: 0,
        probability: 100,
        next: -1,
        frame: 10,
        disp_item: Bool(true),
        play_music: Bool(false),
        disable_cancel: Bool(true),
    }
}

fn set(motions: u8) -> Info {
    Info {
        trans_off: Bool(true),
        random_on: Bool(false),
        talk_mot: -1,
        head_ctrl: 2,
        turn_type: 1,
        motions: List((0..motions).map(|at| motion(i16::from(at))).collect()),
    }
}

/// A file whose first types hold the sets `types` gives, each set a motion count, and whose
/// other types hold none.
fn file(types: &[Vec<u8>]) -> NpcMotionSet {
    let mut all: [Sets; 8] = Default::default();
    for (sets, lists) in all.iter_mut().zip(types) {
        sets.sets = lists.iter().map(|&motions| set(motions)).collect();
    }
    NpcMotionSet::V14(Types { types: Array(all) })
}

#[rstest]
#[case::no_set(vec![], 0, 0, [0, 0])]
#[case::a_set_without_motions(vec![vec![0]], 1, 0, [32, 0])]
#[case::one(vec![vec![1]], 1, 1, [32 + 32, 0])]
#[case::many(vec![vec![2, 0], vec![1, 4, 1]], 5, 8, [48 + 48, 64 + 32 + 80 + 32])]
fn a_motion_set_file_round_trips_with_each_type_s_block_size(
    #[case] types: Vec<Vec<u8>>,
    #[case] sets: usize,
    #[case] motions: usize,
    #[case] sizes: [u32; 2],
) {
    let s2 = ddon_client::core::ReadContext::new(ddon_client::ClientBuild {
        platform: ddon_client::Platform::Pc,
        number: ddon_client::BuildNumber::new(2_030_004),
    });
    let model = file(&types);
    let bytes = model.write(s2).expect("writes");
    let read = NpcMotionSet::read(&bytes, s2).expect("reads");
    assert_eq!(read, model);
    assert_eq!(read.write(s2).as_ref(), Ok(&bytes));
    let json = serde_json::to_string(&model).expect("serializes");
    assert_eq!(
        serde_json::from_str::<NpcMotionSet>(&json).expect("and back"),
        model
    );
    assert_eq!(model.write(Layout::Ps4).as_ref(), Err(&PS4_REFUSED));
    assert_eq!(
        NpcMotionSet::read(&bytes, Layout::Ps4).as_ref(),
        Err(&PS4_REFUSED)
    );
    assert_eq!(bytes.len(), 8 + 8 * 8 + 11 * sets + 15 * motions);
    assert_eq!(&bytes[..8], b"nms\0\x0e\0\0\0", "the magic and the version");
    let first = types.first().map_or(0, Vec::len);
    assert_eq!(
        usize::try_from(word(&bytes, 8)),
        Ok(first),
        "the first count"
    );
    assert_eq!(word(&bytes, 12), sizes[0], "the first nSizeBinary");
    let second_at = 16 + 11 * first + 15 * types.first().map_or(0, |sets| motions_of(sets));
    assert_eq!(
        word(&bytes, second_at + 4),
        sizes[1],
        "the second nSizeBinary"
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

fn motions_of(sets: &[u8]) -> usize {
    sets.iter().map(|&motions| usize::from(motions)).sum()
}

#[test]
fn a_set_is_its_members_its_count_then_its_motions_in_the_save_s_order() {
    let bytes = file(&[vec![1]]).write(Layout::Pc).expect("writes");
    assert_eq!(
        bytes[16..27],
        [1, 0, 0xff, 0xff, 2, 0, 1, 1, 0, 0, 0],
        "a set and its motion count"
    );
    assert_eq!(
        bytes[27..42],
        [8, 0, 0, 100, 0, 0xff, 0xff, 0, 0, 100, 0xff, 10, 1, 0, 1],
        "a motion"
    );
    assert_eq!(bytes[42..], [0; 56], "the seven types without sets");
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rNPCMotionSet", at: 0 })]
#[case::a_set_count_past_the_end(
    |b: Vec<u8>| set_word(b, 8, 9),
    Error::Truncated { what: "rNPCMotionSet", at: 0 }
)]
#[case::a_motion_count_past_the_end(
    |b: Vec<u8>| set_word(b, 23, 100),
    Error::Truncated { what: "a list's count", at: 23 }
)]
#[case::another_size(
    |b: Vec<u8>| set_word(b, 12, 48),
    Error::Unexpected { what: "nSizeBinary", at: 12, found: 48, expected: 64 }
)]
#[case::another_size_of_a_later_type(
    |b: Vec<u8>| set_word(b, 46, 16),
    Error::Unexpected { what: "nSizeBinary", at: 46, found: 16, expected: 0 }
)]
#[case::a_flag_that_is_neither_0_nor_1(
    |mut b: Vec<u8>| { b[39] = 2; b },
    Error::Unexpected { what: "a bool", at: 39, found: 2, expected: 1 }
)]
#[case::a_trailing_byte(|mut b: Vec<u8>| { b.push(0); b }, Error::Trailing { at: 98, count: 1 })]
fn a_malformed_motion_set_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let s2 = ddon_client::core::ReadContext::new(ddon_client::ClientBuild {
        platform: ddon_client::Platform::Pc,
        number: ddon_client::BuildNumber::new(2_030_004),
    });
    let bytes = file(&[vec![1]]).write(s2).expect("writes");
    assert_eq!(NpcMotionSet::read(&spoil(bytes), s2), Err(expected));
}

#[test]
fn another_version_is_kept_as_bytes() {
    let s2 = ddon_client::core::ReadContext::new(ddon_client::ClientBuild {
        platform: ddon_client::Platform::Pc,
        number: ddon_client::BuildNumber::new(2_030_004),
    });
    let bytes = set_word(file(&[]).write(s2).expect("writes"), 4, 13);
    let model = NpcMotionSet::read(&bytes, s2).expect("reads");
    assert_eq!(
        model,
        NpcMotionSet::Unknown {
            version: 13,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(13)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_types("rNPCMotionSet", "mpArray", Some(8), Some(0x70))]
#[case::a_type_s_size("rNPCMotionSet (a type)", "nSizeBinary", Some(4), None)]
#[case::a_set_s_turn("rNPCMotionSet::InfoBinary", "mTurnType", Some(6), Some(0x1a))]
#[case::a_motion_s_last_flag(
    "rNPCMotionSet::InfoBinary::MotDataBinary",
    "mDisableCancel",
    Some(14),
    Some(0x16)
)]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] offset: Option<usize>,
    #[case] member_offset: Option<usize>,
) {
    let rows = NpcMotionSet::field_table(Layout::Pc);
    let row = row(&rows, record, name);
    assert_eq!((row.offset, row.member_offset), (offset, member_offset));
}
