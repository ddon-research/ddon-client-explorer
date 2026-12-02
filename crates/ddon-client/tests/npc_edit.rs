//! rNpcEditData: the equipment round-trips with the count it holds, each slot reads by its
//! name, another version is kept as bytes, and a short or foreign file is refused.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource};
use ddon_client::npc_edit::{EQUIP_SLOTS, EquipSlot, NpcEdit, NpcEditData};
use ddon_client::tbl2::types::List;
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// A file of `count` slots, slot `i` holding `10100 + i`, and `mItem` 7.
fn edit(count: u32) -> NpcEditData {
    NpcEditData::V3(NpcEdit {
        equip: List((0..count).map(|slot| 10100 + slot).collect()),
        item: 7,
    })
}

#[rstest]
#[case::no_slot(0)]
#[case::the_slots_save_writes(16)]
#[case::one_past_them(17)]
fn a_file_round_trips_with_its_count(#[case] count: u32) {
    let bytes = round_trip(&edit(count));
    assert_eq!(&bytes[..4], b"NED\0");
    let at = 12 + 4 * usize::try_from(count).expect("a small count");
    assert_eq!([word(&bytes, 4), word(&bytes, 8)], [3, count]);
    assert_eq!((bytes.len(), word(&bytes, at)), (at + 4, 7));
}

#[rstest]
#[case::the_first(EquipSlot::EquipDummy, 0)]
#[case::the_main_weapon(EquipSlot::WepMain, 1)]
#[case::the_body_wear(EquipSlot::WearBody, 5)]
#[case::the_last(EquipSlot::Lantern, 15)]
fn a_slot_reads_by_its_name(#[case] slot: EquipSlot, #[case] index: u32) {
    let file = edit(16);
    assert_eq!(file.equipment(slot), Some(10100 + index));
    assert_eq!(EquipSlot::ALL.get(slot.index()), Some(&slot));
    assert_eq!(file.item(), Some(7));
    assert_eq!(
        edit(index).equipment(slot),
        None,
        "a count that stops before it"
    );
}

#[test]
fn the_slots_are_the_members_in_order() {
    let names = EquipSlot::ALL.map(EquipSlot::name);
    assert_eq!(names.len(), EQUIP_SLOTS);
    assert_eq!(
        [names[0], names[1], names[9], names[15]],
        ["mEquipDummy", "mWepMain", "mAccessory", "mLantern"]
    );
}

#[test]
fn another_version_reads_and_writes_back_as_bytes() {
    let (read, bytes) = with_version(&edit(16), 2);
    let read = read.expect("reads");
    assert!(matches!(read, NpcEditData::Unknown { version: 2, .. }));
    assert_eq!(
        (read.equipment(EquipSlot::WepMain), read.item()),
        (None, None)
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rNpcEditData", at: 0 })]
#[case::no_item(|mut b: Vec<u8>| { b.truncate(b.len() - 4); b }, Error::Truncated { what: "rNpcEditData", at: 0 })]
#[case::a_count_past_the_file(|b: Vec<u8>| set_word(b, 8, 17), Error::Truncated { what: "rNpcEditData", at: 0 })]
#[case::another_magic(
    |b: Vec<u8>| set_word(b, 0, 0x0054_4445),
    Error::Binary { at: Some(0), why: "the magic is 5522501".to_owned() }
)]
fn a_short_or_foreign_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = edit(16).write(Layout::Pc).expect("writes");
    assert_eq!(NpcEditData::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn the_field_table_names_the_members() {
    let rows = NpcEditData::field_table(Layout::Pc);
    let equip = row(&rows, "rNpcEditData", "mEquip");
    let item = row(&rows, "rNpcEditData", "mItem");
    assert_eq!(
        (equip.offset, equip.member_offset, item.member_offset),
        (Some(8), Some(0x70), Some(0xb0))
    );
}
