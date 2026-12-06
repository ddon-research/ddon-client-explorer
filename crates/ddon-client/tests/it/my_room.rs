//! rEmoteGroup, rNPCEmoMyRoom, rNPCMotMyRoom and rPartnerPawnTalk: a PC file reads and writes
//! back with no, one and many records and lists, the writer computing the counts and the
//! block's size; a count past the end, another size and a trailing byte are refused, as is the
//! PS4 layout by name; another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use crate::placed;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::tbl2::types::{Bool, List};
use ddon_client::{Error, Layout, emote_group, npc_emo_my_room, npc_mot_my_room};
use ddon_client::{partner_pawn_talk, partner_pawn_talk::PartnerPawnTalk};
use emote_group::EmoteGroup;
use npc_emo_my_room::NpcEmoMyRoom;
use npc_mot_my_room::NpcMotMyRoom;
use placed::{pc_round_trip, row, set_word, word};
use rstest::rstest;

/// An emote group file whose groups hold `lists` emotes each.
fn emote_groups(lists: &[u8]) -> EmoteGroup {
    let group = |&emotes: &u8| emote_group::Info {
        emotes: List(
            (0..emotes)
                .map(|at| emote_group::MotData {
                    emo: i16::from(at) - 1,
                })
                .collect(),
        ),
    };
    EmoteGroup::V1(emote_group::Groups {
        groups: lists.iter().map(group).collect(),
    })
}

/// A room emote file whose emotes hold `lists` motions each.
fn room_emotes(lists: &[u8]) -> NpcEmoMyRoom {
    let emote = |&motions: &u8| npc_emo_my_room::Info {
        trans_off: Bool(motions % 2 == 1),
        uid: 0xffff_ff00 | u32::from(motions),
        motions: List(
            (0..motions)
                .map(|at| npc_emo_my_room::MotData {
                    mot_no_m: i16::from(at),
                    mot_no_w: -1,
                    finger: 230,
                    loop_count: 1,
                })
                .collect(),
        ),
    };
    NpcEmoMyRoom::V2(npc_emo_my_room::Emotes {
        emotes: lists.iter().map(emote).collect(),
    })
}

/// A room motion file whose sets hold `lists` motions each.
fn room_motions(lists: &[u8]) -> NpcMotMyRoom {
    let set = |&motions: &u8| npc_mot_my_room::Info {
        trans_off: Bool(motions % 2 == 1),
        motions: List(
            (0..motions)
                .map(|at| npc_mot_my_room::MotData {
                    bank_no: 8,
                    mot_no_m: i16::from(at),
                    mot_no_w: -1,
                    wait: 40,
                    rand_wait: 0,
                    probability: 50,
                    next: -1,
                    cancel: 4,
                    frame: -128,
                    have_item: 0xffff,
                    item_mot_no: 264,
                    message: -1,
                })
                .collect(),
        ),
    };
    NpcMotMyRoom::V4(npc_mot_my_room::Sets {
        sets: lists.iter().map(set).collect(),
    })
}

/// A partner pawn talk file whose groups hold `lists` talks each.
fn talk_groups(lists: &[u8]) -> PartnerPawnTalk {
    let group = |&talks: &u8| partner_pawn_talk::Info {
        talks: List(
            (0..talks)
                .map(|at| partner_pawn_talk::TalkData {
                    talk: 12 + u16::from(at),
                    kind: 1,
                })
                .collect(),
        ),
    };
    PartnerPawnTalk::V1(partner_pawn_talk::Groups {
        groups: lists.iter().map(group).collect(),
    })
}

/// What a class's file is made of: its magic and version, the bytes of a record before its
/// list's count and of a list's item, and its PS4 refusal.
struct Shape {
    head: &'static [u8; 8],
    record: usize,
    item: usize,
    refused: Error,
}

const EMOTE_GROUP: Shape = Shape {
    head: b"peg\0\x01\0\0\0",
    record: 0,
    item: 2,
    refused: emote_group::PS4_REFUSED,
};
const ROOM_EMOTES: Shape = Shape {
    head: b"nem\0\x02\0\0\0",
    record: 5,
    item: 8,
    refused: npc_emo_my_room::PS4_REFUSED,
};
const ROOM_MOTIONS: Shape = Shape {
    head: b"nmm\0\x04\0\0\0",
    record: 1,
    item: 19,
    refused: npc_mot_my_room::PS4_REFUSED,
};
const TALK_GROUPS: Shape = Shape {
    head: b"ppt\0\x01\0\0\0",
    record: 0,
    item: 4,
    refused: partner_pawn_talk::PS4_REFUSED,
};

/// The file of `lists` round-trips, `shape`'s bytes long, its block `size` bytes.
fn round_trips<T>(model: &T, shape: &Shape, lists: &[u8], size: u32)
where
    T: Resource + PartialEq + std::fmt::Debug + serde::Serialize + serde::de::DeserializeOwned,
{
    let items: usize = lists.iter().map(|&list| usize::from(list)).sum();
    let bytes = pc_round_trip(model, &shape.refused);
    let records = (shape.record + 4) * lists.len();
    assert_eq!(bytes.len(), 16 + records + shape.item * items);
    assert_eq!(&bytes[..8], shape.head, "the magic and the version");
    assert_eq!(
        usize::try_from(word(&bytes, 8)),
        Ok(lists.len()),
        "the count"
    );
    assert_eq!(word(&bytes, 12), size, "nSizeBinary");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::no_record(&[], [0, 0, 0, 0])]
#[case::a_record_without_items(&[0], [16, 32, 16, 16])]
#[case::one(&[1], [32, 48, 48, 32])]
#[case::many(&[2, 0, 3], [48 + 16 + 32, 64 + 32 + 48, 48 + 48 + 80, 48 + 16 + 32])]
fn a_file_round_trips_with_its_block_s_size(#[case] lists: &[u8], #[case] sizes: [u32; 4]) {
    round_trips(&emote_groups(lists), &EMOTE_GROUP, lists, sizes[0]);
    round_trips(&room_emotes(lists), &ROOM_EMOTES, lists, sizes[1]);
    round_trips(&room_motions(lists), &ROOM_MOTIONS, lists, sizes[2]);
    round_trips(&talk_groups(lists), &TALK_GROUPS, lists, sizes[3]);
}

#[test]
fn a_record_is_its_members_its_count_then_its_items_in_the_save_s_order() {
    let bytes = room_emotes(&[1]).write(Layout::Pc).expect("writes");
    assert_eq!(bytes[16], 1, "mTransOff");
    assert_eq!(word(&bytes, 17), 0xffff_ff01, "mUID");
    assert_eq!(word(&bytes, 21), 1, "the motion count");
    assert_eq!(bytes[25..33], [0, 0, 0xff, 0xff, 230, 0, 1, 0], "a motion");
    let bytes = room_motions(&[1]).write(Layout::Pc).expect("writes");
    assert_eq!(bytes[16], 1, "mTransOff");
    assert_eq!(word(&bytes, 17), 1, "the motion count");
    assert_eq!(
        bytes[21..40],
        [
            8, 0, 0, 0xff, 0xff, 40, 0, 0, 0, 50, 0xff, 4, 0x80, 0xff, 0xff, 8, 1, 0xff, 0xff
        ],
        "a motion"
    );
    let bytes = talk_groups(&[2]).write(Layout::Pc).expect("writes");
    assert_eq!(bytes[20..28], [12, 0, 1, 0, 13, 0, 1, 0], "two talks");
    let bytes = emote_groups(&[2]).write(Layout::Pc).expect("writes");
    assert_eq!(bytes[20..24], [0xff, 0xff, 0, 0], "two emotes");
}

/// `read` refuses each spoiled form of `bytes` (a file of one record with one item, `shape`'s).
fn refuses<T: std::fmt::Debug + PartialEq>(
    read: fn(&[u8], Layout) -> Result<T, Error>,
    bytes: &[u8],
    shape: &Shape,
    class: &'static str,
) {
    let size = word(bytes, 12);
    let list_at = 16 + shape.record;
    let truncated = Err(Error::Truncated { what: class, at: 0 });
    assert_eq!(read(&[], Layout::Pc), truncated, "an empty file");
    let spoiled = set_word(bytes.to_vec(), 8, 2);
    assert_eq!(
        read(&spoiled, Layout::Pc),
        truncated,
        "a record count past the end"
    );
    let spoiled = set_word(bytes.to_vec(), list_at, 100);
    let expected = Error::Truncated {
        what: "a list's count",
        at: list_at,
    };
    assert_eq!(
        read(&spoiled, Layout::Pc),
        Err(expected),
        "a list's count past the end"
    );
    let spoiled = set_word(bytes.to_vec(), 12, size + 16);
    let expected = Error::Unexpected {
        what: "nSizeBinary",
        at: 12,
        found: u64::from(size) + 16,
        expected: size.into(),
    };
    assert_eq!(read(&spoiled, Layout::Pc), Err(expected), "another size");
    let mut spoiled = bytes.to_vec();
    spoiled.push(0);
    let expected = Error::Trailing {
        at: bytes.len(),
        count: 1,
    };
    assert_eq!(read(&spoiled, Layout::Pc), Err(expected), "a trailing byte");
}

#[test]
fn a_malformed_file_is_refused() {
    let bytes = emote_groups(&[1]).write(Layout::Pc).expect("writes");
    refuses(EmoteGroup::read, &bytes, &EMOTE_GROUP, "rEmoteGroup");
    let bytes = room_emotes(&[1]).write(Layout::Pc).expect("writes");
    refuses(NpcEmoMyRoom::read, &bytes, &ROOM_EMOTES, "rNPCEmoMyRoom");
    let bytes = room_motions(&[1]).write(Layout::Pc).expect("writes");
    refuses(NpcMotMyRoom::read, &bytes, &ROOM_MOTIONS, "rNPCMotMyRoom");
    let bytes = talk_groups(&[1]).write(Layout::Pc).expect("writes");
    refuses(
        PartnerPawnTalk::read,
        &bytes,
        &TALK_GROUPS,
        "rPartnerPawnTalk",
    );
}

#[test]
fn a_flag_that_is_neither_0_nor_1_is_refused() {
    let mut bytes = room_motions(&[1]).write(Layout::Pc).expect("writes");
    bytes[16] = 2;
    let expected = Error::Unexpected {
        what: "a bool",
        at: 16,
        found: 2,
        expected: 1,
    };
    assert_eq!(NpcMotMyRoom::read(&bytes, Layout::Pc), Err(expected));
}

/// A file of another version reads as its bytes and writes them back.
fn keeps_another_version<T: Resource + PartialEq + std::fmt::Debug>(
    model: &T,
    version: u32,
    unknown: fn(u32, Rest) -> T,
) {
    let bytes = set_word(model.write(Layout::Pc).expect("writes"), 4, version);
    let read = T::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(read, unknown(version, Rest(bytes[8..].to_vec())));
    assert_eq!(
        read.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(version)
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

#[test]
fn another_version_is_kept_as_bytes() {
    keeps_another_version(&emote_groups(&[1]), 2, |version, bytes| {
        EmoteGroup::Unknown { version, bytes }
    });
    keeps_another_version(&room_emotes(&[1]), 3, |version, bytes| {
        NpcEmoMyRoom::Unknown { version, bytes }
    });
    keeps_another_version(&room_motions(&[1]), 5, |version, bytes| {
        NpcMotMyRoom::Unknown { version, bytes }
    });
    keeps_another_version(&talk_groups(&[1]), 0, |version, bytes| {
        PartnerPawnTalk::Unknown { version, bytes }
    });
}

#[rstest]
#[case::the_emote_group_s_size(
    EmoteGroup::field_table,
    "rEmoteGroup",
    "nSizeBinary",
    Some(12),
    None
)]
#[case::an_emote(
    EmoteGroup::field_table,
    "rEmoteGroup::InfoBinary::MotDataBinary",
    "mEmo",
    Some(0),
    Some(0x8)
)]
#[case::a_room_emote_s_id(
    NpcEmoMyRoom::field_table,
    "rNPCEmoMyRoom::InfoBinary",
    "mUID",
    Some(1),
    Some(0x18)
)]
#[case::a_room_motion_s_item(
    NpcMotMyRoom::field_table,
    "rNPCMotMyRoom::InfoBinary::MotDataBinary",
    "mHaveItem",
    Some(13),
    Some(0x16)
)]
#[case::the_talk_groups(
    PartnerPawnTalk::field_table,
    "rPartnerPawnTalk",
    "mpArray",
    Some(16),
    Some(0x70)
)]
#[case::a_talk_s_type(
    PartnerPawnTalk::field_table,
    "rPartnerPawnTalk::InfoBinary::TalkDataBinary",
    "mType",
    Some(2),
    Some(0xa)
)]
fn the_field_table_names_each_member(
    #[case] table: fn(Layout) -> Vec<ddon_client::FieldRow>,
    #[case] record: &str,
    #[case] name: &str,
    #[case] offset: Option<usize>,
    #[case] member_offset: Option<usize>,
) {
    let rows = table(Layout::Pc);
    let row = row(&rows, record, name);
    assert_eq!((row.offset, row.member_offset), (offset, member_offset));
}
