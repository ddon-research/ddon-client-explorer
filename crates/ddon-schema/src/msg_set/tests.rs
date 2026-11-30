use super::{MAGIC, MsgData, MsgGroup, MsgSet, VERSION};
use crate::core::{FieldTable, Resource};
use crate::{Error, Layout};
use rstest::rstest;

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

fn group(messages: Vec<Option<MsgData>>) -> MsgGroup {
    MsgGroup {
        group_serial: 10,
        npc_id: 11,
        group_name_serial: 12,
        group_type: 13,
        name_disp_off: true,
        messages,
    }
}

#[rstest]
#[case::empty(MsgSet { groups: vec![] })]
#[case::one_empty_group(MsgSet { groups: vec![Some(group(vec![]))] })]
#[case::one_message(MsgSet { groups: vec![Some(group(vec![Some(message(1))]))] })]
#[case::many(MsgSet { groups: vec![
    Some(group(vec![Some(message(1)), Some(message(2))])),
    Some(group(vec![Some(message(3))])),
] })]
#[case::disabled_slots(MsgSet { groups: vec![None, Some(group(vec![None, Some(message(4))])), None] })]
fn a_talk_file_round_trips_in_both_layouts(#[case] set: MsgSet) {
    let pc = set.write(Layout::Pc).expect("writes");
    for layout in Layout::ALL {
        let read = MsgSet::read(&pc, layout).expect("reads");
        assert_eq!(read, set, "{layout}");
        assert_eq!(read.write(layout), Ok(pc.clone()), "{layout}");
    }
}

#[test]
fn the_header_counts_the_group_slots_and_the_enabled_messages() {
    let set = MsgSet {
        groups: vec![
            None,
            Some(group(vec![None, Some(message(4)), Some(message(5))])),
        ],
    };
    let bytes = set.write(Layout::Pc).expect("writes");
    assert_eq!(&bytes[..4], &MAGIC.to_le_bytes());
    assert_eq!(&bytes[4..6], &VERSION.to_le_bytes());
    assert_eq!(&bytes[6..10], &2u32.to_le_bytes());
    assert_eq!(&bytes[10..14], &2u32.to_le_bytes());
    // The disabled group's byte, then the group's enable byte and its serials in load order.
    assert_eq!(&bytes[14..16], &[0, 1]);
    assert_eq!(&bytes[16..20], &10u32.to_le_bytes());
    assert_eq!(bytes.len(), 14 + 1 + 1 + 21 + 1 + 2 * 34);
}

fn one() -> Vec<u8> {
    let set = MsgSet {
        groups: vec![Some(group(vec![Some(message(1))]))],
    };
    set.write(Layout::Pc).expect("writes")
}

#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "the magic", at: 0 })]
#[case::not_mss(
    |mut bytes: Vec<u8>| { bytes[0] = 0; bytes },
    Error::Unexpected { what: "the magic", at: 0, found: u64::from(MAGIC & !0xff), expected: MAGIC.into() }
)]
#[case::another_version(
    |mut bytes: Vec<u8>| { bytes[4] = 2; bytes },
    Error::Unexpected { what: "the version", at: 4, found: 2, expected: 3 }
)]
#[case::a_message_count_off_by_one(
    |mut bytes: Vec<u8>| { bytes[10] = 2; bytes },
    Error::Unexpected { what: "the message count", at: 10, found: 2, expected: 1 }
)]
#[case::an_enable_byte_of_two(
    |mut bytes: Vec<u8>| { bytes[14] = 2; bytes },
    Error::Unexpected { what: "an enable byte", at: 14, found: 2, expected: 1 }
)]
#[case::a_short_message(
    |mut bytes: Vec<u8>| { bytes.pop(); bytes },
    Error::Truncated { what: "mTalkFaceType", at: 14 + 1 + 21 + 1 + 32 }
)]
#[case::a_trailing_byte(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Error::Trailing { at: 14 + 1 + 21 + 1 + 33, count: 1 }
)]
fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    assert_eq!(MsgSet::read(&spoil(one()), Layout::Pc), Err(expected));
}

#[test]
fn a_talk_file_exports_to_json_and_back() {
    let set = MsgSet {
        groups: vec![None, Some(group(vec![Some(message(1))]))],
    };
    let json = serde_json::to_string(&set).expect("serializes");
    assert!(json.contains("\"voice_req_no\":-1"), "{json}");
    assert_eq!(
        serde_json::from_str::<MsgSet>(&json).expect("and back"),
        set
    );
}

#[test]
fn the_field_table_lists_the_load_order() {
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
            "mMsgData"
        ]
    );
}
