use super::{GuiMessage, Index, MAGIC, MAX_HASH, VERSION};
use crate::core::{FieldTable, Resource};
use crate::{Error, Layout, Text};
use rstest::rstest;

fn index(at: u32, name: &str, link: i64) -> Index {
    Index {
        index: at,
        same_hash_different_name: at % 2 == 1,
        hash_a: 0x1234_5678 ^ at,
        hash_b: 0xdead_beef ^ at,
        name: Text::from(name),
        link,
    }
}

/// A package of `keys` keys and `messages` messages; a key's link is -1 (entry 0) for the
/// second, 0 for the others, and the hash table points at entry 0 and entry 1.
fn package(keys: usize, messages: usize) -> GuiMessage {
    let indices: Vec<Index> = (0..keys)
        .map(|at| {
            let at32 = u32::try_from(at).expect("few keys");
            index(at32, &format!("KEY_{at}"), if at == 1 { -1 } else { 0 })
        })
        .collect();
    let mut hash_table = if keys == 0 { vec![] } else { vec![0; MAX_HASH] };
    if let Some(node) = hash_table.get_mut(7) {
        *node = -1;
    }
    if let Some(node) = hash_table.get_mut(255) {
        *node = 1;
    }
    GuiMessage {
        language_id: 0,
        update_time: 0x0102_0304_0506_0708,
        package_name: Text::from("TextWeb"),
        indices,
        hash_table,
        messages: (0..messages)
            .map(|at| Text::from(if at == 0 { "" } else { "a message" }))
            .collect(),
    }
}

#[rstest]
#[case::empty(package(0, 0))]
#[case::messages_without_keys(package(0, 3))]
#[case::one_key(package(1, 1))]
#[case::many_keys(package(5, 9))]
#[case::code_page_932(GuiMessage {
    messages: vec![Text::Bytes(vec![0x82, 0xa0])],
    ..package(1, 0)
})]
fn a_package_round_trips_and_crosses_layouts(#[case] package: GuiMessage) {
    for layout in Layout::ALL {
        let bytes = package.write(layout).expect("writes");
        let read = GuiMessage::read(&bytes, layout).expect("reads");
        assert_eq!(read, package, "{layout}");
        assert_eq!(read.write(layout), Ok(bytes), "{layout}");
    }
    let pc = package.write(Layout::Pc).expect("writes");
    let ps4 = GuiMessage::read(&pc, Layout::Pc)
        .and_then(|read| read.write(Layout::Ps4))
        .expect("crosses to the PS4");
    let back = GuiMessage::read(&ps4, Layout::Ps4).and_then(|read| read.write(Layout::Pc));
    assert_eq!(back, Ok(pc));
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
    // Entry 1's link, -1, is all ones at either width; its name offset is 6.
    let link = header + index + index - node;
    assert_eq!(&bytes[link..link + node], vec![0xff; node].as_slice());
    let offset = link - node;
    assert_eq!(bytes[offset], 6);
}

fn set_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// The PC bytes of `package(2, 2)`: the name is at 0x28, the first index at 0x30.
const FIRST_INDEX: usize = 0x30;

#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "the magic", at: 0 })]
#[case::not_gmd(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 0, 0x0058_4554); bytes },
    Error::Unexpected { what: "the magic", at: 0, found: 0x0058_4554, expected: MAGIC.into() }
)]
#[case::another_version(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 4, 0x10301); bytes },
    Error::Unexpected { what: "the version", at: 4, found: 0x10301, expected: VERSION.into() }
)]
#[case::a_package_name_without_its_nul(
    |mut bytes: Vec<u8>| { bytes[0x2f] = b'!'; bytes },
    Error::NonZero { what: "the package name's NUL", at: 0x2f }
)]
#[case::a_name_out_of_order(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, FIRST_INDEX + 20 + 12, 0); bytes },
    Error::Unexpected { what: "INDEX::offset", at: FIRST_INDEX + 20 + 12, found: 0, expected: 6 }
)]
#[case::more_message_bytes_than_messages(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 0x18, 1); bytes },
    Error::Trailing { at: FIRST_INDEX + 40 + 1024 + 12 + 1, count: 10 }
)]
#[case::a_byte_after_the_messages(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Error::Trailing { at: FIRST_INDEX + 40 + 1024 + 12 + 11, count: 1 }
)]
fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = package(2, 2).write(Layout::Pc).expect("writes");
    assert_eq!(GuiMessage::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn the_ps4_padding_must_be_zero() {
    let mut bytes = package(1, 0).write(Layout::Ps4).expect("writes");
    bytes[FIRST_INDEX + 12] = 1;
    assert_eq!(
        GuiMessage::read(&bytes, Layout::Ps4),
        Err(Error::NonZero {
            what: "INDEX::padding",
            at: FIRST_INDEX + 12
        })
    );
}

#[rstest]
#[case::a_link_past_32_bits(
    |package: &mut GuiMessage| package.indices[0].link = i64::from(i32::MAX) + 1,
    Error::Overflow { what: "INDEX::linkOffst" }
)]
#[case::an_index_past_31_bits(
    |package: &mut GuiMessage| package.indices[0].index = 1 << 31,
    Error::Overflow { what: "INDEX::index" }
)]
#[case::a_short_hash_table(
    |package: &mut GuiMessage| { package.hash_table.pop(); },
    Error::Invalid { what: "the hash table", why: "it has 256 nodes when there is a key and none otherwise" }
)]
#[case::a_nul_in_a_message(
    |package: &mut GuiMessage| package.messages[0] = Text::from("a\0b"),
    Error::Invalid { what: "a message", why: "a string holds a NUL" }
)]
fn a_model_the_pc_layout_cannot_hold_is_refused(
    #[case] spoil: fn(&mut GuiMessage),
    #[case] expected: Error,
) {
    let mut package = package(2, 2);
    spoil(&mut package);
    assert_eq!(package.write(Layout::Pc), Err(expected));
}

#[test]
fn a_package_exports_to_json_and_back() {
    let package = package(2, 2);
    let json = serde_json::to_string(&package).expect("serializes");
    assert!(json.contains("\"name\":\"KEY_1\""), "{json}");
    assert_eq!(
        serde_json::from_str::<GuiMessage>(&json).expect("and back"),
        package
    );
}

#[rstest]
#[case::pc(Layout::Pc, 16, 0x10)]
#[case::ps4(Layout::Ps4, 17, 0x18)]
fn the_field_table_places_the_words_by_layout(
    #[case] layout: Layout,
    #[case] rows: usize,
    #[case] link_at: usize,
) {
    let table = GuiMessage::field_table(layout);
    assert_eq!(table.len(), rows);
    let link = table
        .iter()
        .find(|row| row.name == "linkOffst")
        .expect("a link");
    assert_eq!(link.offset, Some(link_at));
}
