//! The text classes: rGUIMessage, rMsgSet and rQuestTextData read, write back, refuse what
//! their writes would not give back, and keep another version as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::gui_message::{GuiMessage, Index, MAX_HASH, Package};
use ddon_client::msg_set::{Groups, MsgData, MsgGroup, MsgSet, Slot};
use ddon_client::quest_text::{QuestText, TextData, Texts};
use ddon_client::tbl2::types::Bool;
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt::Debug;

/// The model written in each layout reads back as itself, and through JSON.
fn round_trip<T>(model: &T)
where
    T: Resource + PartialEq + Debug + Serialize + DeserializeOwned,
{
    for layout in Layout::ALL {
        let bytes = model.write(layout).expect("writes");
        assert_eq!(T::read(&bytes, layout).as_ref(), Ok(model), "{layout}");
    }
    let json = serde_json::to_string(model).expect("serializes");
    assert_eq!(&serde_json::from_str::<T>(&json).expect("and back"), model);
}

fn set_u32(mut bytes: Vec<u8>, at: usize, value: u32) -> Vec<u8> {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    bytes
}

/// A package of `keys` keys `KEY_n` naming message `n` of `messages`, as it reads back: its
/// derived fields, which the writer computes from the names, filled in.
fn contents(keys: u32, messages: usize) -> Package {
    let package = GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0x0102_0304_0506_0708,
        package_name: Text::from("TextWeb"),
        indices: (0..keys)
            .map(|at| Index {
                index: at,
                same_hash_different_name: None,
                hash_a: None,
                hash_b: None,
                name: Text::from(format!("KEY_{at}").as_str()),
                link: None,
            })
            .collect(),
        hash_table: None,
        messages: (0..messages)
            .map(|at| Text::from(if at == 0 { "" } else { "a message" }))
            .collect(),
    });
    let bytes = package.write(Layout::Pc).expect("writes");
    match GuiMessage::read(&bytes, Layout::Pc) {
        Ok(GuiMessage::V10302(package)) => Some(package),
        _ => None,
    }
    .expect("reads back as version 0x10302")
}

fn package(keys: u32, messages: usize) -> GuiMessage {
    GuiMessage::V10302(contents(keys, messages))
}

#[rstest]
#[case::empty(package(0, 0))]
#[case::messages_without_keys(package(0, 3))]
#[case::one_key(package(1, 1))]
#[case::many_keys(package(5, 9))]
#[case::code_page_932(GuiMessage::V10302(Package {
    messages: vec![Text::Bytes(vec![0x82, 0xa0])],
    ..contents(1, 1)
}))]
fn a_package_round_trips_and_crosses_layouts(#[case] package: GuiMessage) {
    round_trip(&package);
    let pc = package.write(Layout::Pc).expect("writes");
    let ps4 = GuiMessage::read(&pc, Layout::Pc)
        .and_then(|read| read.write(Layout::Ps4))
        .expect("crosses to the PS4");
    let back = GuiMessage::read(&ps4, Layout::Ps4).and_then(|read| read.write(Layout::Pc));
    assert_eq!(back, Ok(pc));
    assert_eq!(
        package.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::pc(Layout::Pc, 20, 4)]
#[case::ps4(Layout::Ps4, 32, 8)]
fn an_index_and_a_node_take_the_layout_width(
    #[case] layout: Layout,
    #[case] index: usize,
    #[case] node: usize,
) {
    let header = 0x28 + "TextWeb".len() + 1;
    let names = "KEY_0\0KEY_1\0".len();
    let messages = "\0a message\0".len();
    let bytes = package(2, 2).write(layout).expect("writes");
    assert_eq!(
        bytes.len(),
        header + 2 * index + MAX_HASH * node + names + messages
    );
    // Entry 0's bucket's node, -1, is all ones at either width; entry 1's name offset is 6.
    let bucket = usize::try_from(crc::Crc::<u32>::new(&crc::CRC_32_JAMCRC).checksum(b"KEY_0"))
        .expect("fits")
        % MAX_HASH;
    let node_at = header + 2 * index + bucket * node;
    assert_eq!(&bytes[node_at..node_at + node], vec![0xff; node].as_slice());
    assert_eq!(bytes[header + 2 * index - 2 * node], 6);
}

/// The PC bytes of `package(2, 2)`: the name is at 0x28, the first index at 0x30.
const FIRST_INDEX: usize = 0x30;
/// Where its names start, after two indices and the hash table.
const NAMES: usize = FIRST_INDEX + 40 + 1024;

#[rstest]
#[case::a_package_name_without_its_nul(
    |mut bytes: Vec<u8>| { bytes[0x2f] = b'!'; bytes },
    Error::NonZero { what: "the package name's NUL", at: 0x2f }
)]
#[case::a_name_out_of_order(
    |bytes: Vec<u8>| set_u32(bytes, FIRST_INDEX + 20 + 12, 0),
    Error::Unexpected { what: "INDEX::offset", at: NAMES + 6, found: 0, expected: 6 }
)]
#[case::more_message_bytes_than_messages(
    |bytes: Vec<u8>| set_u32(bytes, 0x18, 1),
    Error::Trailing { at: NAMES + 12 + 1, count: 10 }
)]
#[case::a_message_without_its_nul(
    |bytes: Vec<u8>| set_u32(bytes, 0x18, 3),
    Error::Truncated { what: "the messages", at: NAMES + 12 + 11 }
)]
#[case::a_byte_after_the_messages(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Error::Trailing { at: NAMES + 12 + 11, count: 1 }
)]
fn a_malformed_package_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = package(2, 2).write(Layout::Pc).expect("writes");
    assert_eq!(GuiMessage::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn a_package_of_another_version_reads_as_bytes() {
    let bytes = set_u32(package(1, 1).write(Layout::Pc).expect("writes"), 4, 0x10301);
    let model = GuiMessage::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(0x10301)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn the_ps4_padding_must_be_zero() {
    let mut bytes = package(1, 1).write(Layout::Ps4).expect("writes");
    bytes[FIRST_INDEX + 12] = 1;
    assert_eq!(
        GuiMessage::read(&bytes, Layout::Ps4),
        Err(Error::NonZero {
            what: "padding",
            at: FIRST_INDEX + 12
        })
    );
}

#[rstest]
#[case::a_link_past_32_bits(
    |package: &mut Package| package.indices[0].link = Some(i64::from(i32::MAX) + 1),
    Error::Invalid { what: "a link or hash table node", why: "it names an entry past the keys" }
)]
#[case::a_short_hash_table(
    |package: &mut Package| { package.hash_table.as_mut().map(Vec::pop); },
    Error::Invalid { what: "the hash table", why: "it has 256 nodes when there is a key and none otherwise" }
)]
#[case::a_nul_in_a_message(
    |package: &mut Package| package.messages[0] = Text::from("a\0b"),
    Error::Invalid { what: "a string", why: "a string holds a NUL" }
)]
fn a_package_the_pc_layout_cannot_hold_is_refused(
    #[case] spoil: fn(&mut Package),
    #[case] expected: Error,
) {
    let mut contents = contents(2, 2);
    spoil(&mut contents);
    assert_eq!(
        GuiMessage::V10302(contents).write(Layout::Pc),
        Err(expected)
    );
}

#[rstest]
#[case::pc(Layout::Pc, 16, 0x10)]
#[case::ps4(Layout::Ps4, 17, 0x18)]
fn a_package_s_field_table_places_the_words_by_layout(
    #[case] layout: Layout,
    #[case] rows: usize,
    #[case] link_at: usize,
) {
    let table = GuiMessage::field_table(layout);
    let index: Vec<_> = table.iter().filter(|row| row.record == "INDEX").collect();
    assert_eq!(index.len(), rows - 10, "{index:?}");
    let link = index
        .iter()
        .find(|row| row.name == "linkOffst")
        .expect("a link");
    assert_eq!(link.offset, Some(link_at));
}

fn message(serial: u32) -> MsgData {
    MsgData {
        msg_serial: serial,
        gmd_index: serial + 1,
        msg_type: 2,
        jump_group_serial: 3,
        disp_type: 4,
        disp_time: 5,
        set_motion: 6,
        voice_req_no: -1,
        talk_face_type: 7,
    }
}

/// An enabled group's slot holding `messages`' slots.
fn group(messages: Vec<Option<MsgData>>) -> Slot<MsgGroup> {
    Slot(Some(MsgGroup {
        group_serial: 10,
        npc_id: 11,
        group_name_serial: 12,
        group_type: 13,
        name_disp_off: Bool(true),
        messages: messages.into_iter().map(Slot).collect(),
    }))
}

const DISABLED: Slot<MsgGroup> = Slot(None);

fn talk(groups: Vec<Slot<MsgGroup>>) -> MsgSet {
    MsgSet::V3(Groups { groups })
}

#[rstest]
#[case::empty(talk(vec![]))]
#[case::one_empty_group(talk(vec![group(vec![])]))]
#[case::one_message(talk(vec![group(vec![Some(message(1))])]))]
#[case::many(talk(vec![
    group(vec![Some(message(1)), Some(message(2))]),
    group(vec![Some(message(3))]),
]))]
#[case::disabled_slots(talk(vec![DISABLED, group(vec![None, Some(message(4))]), DISABLED]))]
fn a_talk_file_round_trips(#[case] set: MsgSet) {
    round_trip(&set);
}

#[test]
fn a_talk_file_counts_the_group_slots_and_the_enabled_messages() {
    let set = talk(vec![
        DISABLED,
        group(vec![None, Some(message(4)), Some(message(5))]),
    ]);
    let bytes = set.write(Layout::Pc).expect("writes");
    assert_eq!(&bytes[..4], &1_953_720_173u32.to_le_bytes());
    assert_eq!(&bytes[4..6], &3u16.to_le_bytes());
    assert_eq!(&bytes[6..10], &2u32.to_le_bytes());
    assert_eq!(&bytes[10..14], &2u32.to_le_bytes());
    // The disabled group's byte, then the group's enable byte and its serials in load order.
    assert_eq!(&bytes[14..16], &[0, 1]);
    assert_eq!(&bytes[16..20], &10u32.to_le_bytes());
    assert_eq!(bytes.len(), 14 + 1 + 1 + 21 + 1 + 2 * 34);
}

fn one() -> Vec<u8> {
    talk(vec![group(vec![Some(message(1))])])
        .write(Layout::Pc)
        .expect("writes")
}

#[rstest]
#[case::a_message_count_off_by_one(
    |mut bytes: Vec<u8>| { bytes[10] = 2; bytes },
    Error::Unexpected { what: "the message count", at: 10, found: 2, expected: 1 }
)]
#[case::an_enable_byte_of_two(
    |mut bytes: Vec<u8>| { bytes[14] = 2; bytes },
    Error::Unexpected { what: "a bool", at: 14, found: 2, expected: 1 }
)]
#[case::a_short_message(
    |mut bytes: Vec<u8>| { bytes.pop(); bytes },
    Error::Truncated { what: "rMsgSet", at: 0 }
)]
#[case::a_trailing_byte(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Error::Trailing { at: 14 + 1 + 21 + 1 + 33, count: 1 }
)]
fn a_malformed_talk_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    assert_eq!(MsgSet::read(&spoil(one()), Layout::Pc), Err(expected));
}

#[test]
fn a_talk_file_of_another_version_reads_as_bytes() {
    let mut bytes = one();
    bytes[4] = 2;
    let model = MsgSet::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(
        model,
        MsgSet::Unknown {
            version: 2,
            bytes: Rest(bytes[6..].to_vec())
        }
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn a_talk_file_s_field_table_lists_the_load_order() {
    let table = MsgSet::field_table(Layout::Pc);
    let group: Vec<&str> = table
        .iter()
        .filter(|row| row.record == "cMsgGroup")
        .map(|row| row.name)
        .collect();
    assert_eq!(
        group,
        [
            "mGroupSerial",
            "mNpcId",
            "mGroupNameSerial",
            "mGroupType",
            "mNameDispOff",
            "message count",
            "mMsgData"
        ]
    );
    let data = table.iter().filter(|row| row.record == "cMsgData").count();
    assert_eq!(data, 9);
}

fn texts(count: u32) -> QuestText {
    QuestText::V2(Texts {
        texts: (0..count)
            .map(|at| TextData {
                kind: at % 3,
                msg_gmd_idx: at,
            })
            .collect(),
    })
}

#[rstest]
#[case::empty(texts(0), 12)]
#[case::one(texts(1), 20)]
#[case::many(texts(9), 84)]
fn quest_texts_round_trip(#[case] texts: QuestText, #[case] size: usize) {
    round_trip(&texts);
    assert_eq!(texts.write(Layout::Pc).map(|bytes| bytes.len()), Ok(size));
}

#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Err(Error::Truncated { what: "rQuestTextData", at: 0 }))]
#[case::another_version(
    |mut bytes: Vec<u8>| { bytes[4] = 1; bytes },
    Ok(VersionStatus::Uncited(1))
)]
#[case::a_count_past_the_texts(
    |mut bytes: Vec<u8>| { bytes[8] = 3; bytes },
    Err(Error::Truncated { what: "rQuestTextData", at: 0 })
)]
#[case::a_trailing_byte(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Err(Error::Trailing { at: 28, count: 1 })
)]
fn quest_texts_other_bytes(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Result<VersionStatus, Error>,
) {
    let bytes = spoil(texts(2).write(Layout::Pc).expect("writes"));
    let read = QuestText::read(&bytes, Layout::Pc);
    assert_eq!(
        read.clone()
            .map(|model| model.version_status(&ddon_client::Layout::Pc.into())),
        expected
    );
    if let Ok(model) = read {
        assert_eq!(model.write(Layout::Pc), Ok(bytes));
    }
}

#[test]
fn quest_texts_field_table_follows_the_count_with_the_text() {
    let names: Vec<_> = QuestText::field_table(Layout::Pc)
        .iter()
        .map(|row| (row.record, row.name, row.offset))
        .collect();
    assert_eq!(
        names,
        [
            ("rQuestTextData", "magic", Some(0)),
            ("rQuestTextData", "version", Some(4)),
            ("rQuestTextData", "count", Some(8)),
            ("rQuestTextData", "mTextDataArray", Some(12)),
            ("cTextData", "mType", Some(0)),
            ("cTextData", "mMsgGmdIdx", Some(4)),
        ]
    );
}
