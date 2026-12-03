//! rItemList: the catalogue round-trips with its pool sizes derived from the items, an item's
//! equipment record follows its category, an id finds its item the way the index table does,
//! another version is kept as bytes, and a short or inconsistent file is refused.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Resource};
use ddon_client::item_list::{
    EquipParamS8, Equipment, FormValue, ItemList, ItemParam, Items, Param, ProtectorParam,
    VsEnemyParam, WeaponParam,
};
use ddon_client::parts_display::Slot;
use ddon_client::tbl2::types::List;
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// An item of `category` and equipment category `equip`, with nothing attached.
fn item(id: u32, category: u8, equip: u8) -> ItemParam {
    ItemParam {
        item_id: id,
        name_id: 1,
        category2: u32::from(equip) | 0x0005_0000,
        price: 2,
        sort_no: 3,
        name_sort_no: 4,
        attack_status: 5,
        is_use_job: 6,
        flag: 7,
        icon_no: 8,
        is_use_lv: 9,
        category,
        stack_max: 10,
        rank: 11,
        grade: 12,
        icon_col_no: 13,
        params: List(vec![]),
        vs_enemy: List(vec![]),
        weapon: None,
        protector: None,
    }
}

fn bonuses(values: &[FormValue]) -> Vec<EquipParamS8> {
    values
        .iter()
        .map(|&value| EquipParamS8 {
            kind_type: 4,
            value,
        })
        .collect()
}

fn weapon(tag: u32, equip_params: Vec<EquipParamS8>) -> WeaponParam {
    WeaponParam {
        model_tag_id: tag,
        power_rev: 1,
        chance: 2,
        defense: 3,
        magic_defense: 4,
        durability: 5,
        wep_category: 8,
        attack: 6,
        magic_attack: 7,
        shield_stagger: 8,
        weight: 9,
        max_hp_rev: 10,
        max_st_rev: 11,
        color_no: 29,
        sex: 0,
        model_parts: 3,
        ele_slot: 1,
        physical_type: 2,
        element_type: 3,
        equip_params,
    }
}

fn protector(tag: u32, equip_params: Vec<EquipParamS8>) -> ProtectorParam {
    ProtectorParam {
        model_tag_id: tag,
        power_rev: 1,
        chance: 2,
        defense: 3,
        magic_defense: 4,
        durability: 5,
        attack: 6,
        magic_attack: 7,
        weight: 9,
        max_hp_rev: 10,
        max_st_rev: 11,
        color_no: 20,
        sex: 1,
        model_parts: 2,
        ele_slot: 0,
        equip_params,
    }
}

/// One item of each kind: a potion with an effect and an enemy bonus, a sword with two
/// bonuses, a body armour with one and a costume of equipment category 0 with none.
fn catalogue() -> Vec<ItemParam> {
    let mut potion = item(34, 1, 0);
    potion.params = List(vec![Param {
        kind_type: -1,
        param1: 200,
        param2: 0,
        param3: 7,
    }]);
    potion.vs_enemy = List(vec![VsEnemyParam {
        kind_type: 3,
        param: 50,
    }]);
    let mut sword = item(10104, 3, 1);
    sword.weapon = Some(weapon(
        309,
        bonuses(&[FormValue::S8(-3), FormValue::U16(0xffff)]),
    ));
    let mut body = item(10120, 3, 4);
    body.protector = Some(protector(12, bonuses(&[FormValue::Other { form: 9 }])));
    let mut costume = item(10125, 3, 0);
    costume.protector = Some(protector(13, vec![]));
    vec![potion, sword, body, costume]
}

fn list(items: Vec<ItemParam>) -> ItemList {
    ItemList::V58(Items { items })
}

#[rstest]
#[case::no_item(vec![], [0; 6])]
#[case::one_of_each_pool(catalogue(), [4, 1, 1, 1, 2, 3])]
fn a_catalogue_round_trips_with_its_pool_sizes(
    #[case] items: Vec<ItemParam>,
    #[case] sizes: [u32; 6],
) {
    let bytes = round_trip(&list(items));
    assert_eq!(&bytes[..4], b"ipa\0");
    assert_eq!(word(&bytes, 4), 58);
    assert_eq!([8, 12, 16, 20, 24, 28].map(|at| word(&bytes, at)), sizes);
}

#[test]
fn the_bonus_runs_follow_their_records_in_file_order() {
    let mut sword = item(1, 3, 2);
    sword.weapon = Some(weapon(5, bonuses(&[FormValue::U8(1), FormValue::S16(-2)])));
    let bytes = list(vec![sword]).write(Layout::Pc).expect("writes");
    let tail: Vec<u8> = bytes[bytes.len() - 8..].to_vec();
    assert_eq!(
        tail,
        [2, 4, 1, 1, 4, 2, 0xfe, 0xff],
        "the count, then each run"
    );
}

#[rstest]
#[case::a_weapon(10104, Some(Equipment { category: 1, model_tag: 309, model_parts: 3, color_no: 29, weapon_category: Some(8) }))]
#[case::an_armour(10120, Some(Equipment { category: 4, model_tag: 12, model_parts: 2, color_no: 20, weapon_category: None }))]
#[case::equipment_category_0(10125, Some(Equipment { category: 0, model_tag: 13, model_parts: 2, color_no: 20, weapon_category: None }))]
#[case::not_equipment(34, None)]
#[case::an_id_no_item_has(35, None)]
#[case::past_the_largest_id(10126, None)]
fn an_id_gives_its_equipment(#[case] id: u32, #[case] expected: Option<Equipment>) {
    assert_eq!(list(catalogue()).equipment(id), expected);
}

#[test]
fn the_last_item_with_an_id_is_the_one_found() {
    let mut items = catalogue();
    let mut again = item(10104, 1, 0);
    again.price = 99;
    items.push(again);
    let found = list(items).item(10104).map(|item| item.price);
    assert_eq!(found, Some(99));
}

#[rstest]
#[case::helm(3, Some(Slot::ArmorHelm))]
#[case::body_armour(4, Some(Slot::ArmorBody))]
#[case::body_wear(5, Some(Slot::WearBody))]
#[case::arms(6, Some(Slot::ArmorArm))]
#[case::legs(7, Some(Slot::ArmorLeg))]
#[case::leg_wear(8, Some(Slot::WearLeg))]
#[case::accessory(9, Some(Slot::ArmorAccessory))]
#[case::a_weapon(1, None)]
#[case::jewellery(10, None)]
fn an_equipment_category_fills_its_slot(#[case] category: u8, #[case] expected: Option<Slot>) {
    assert_eq!(Slot::of_equip_category(category), expected);
}

#[test]
fn another_version_reads_and_writes_back_as_bytes() {
    let (read, bytes) = with_version(&list(catalogue()), 57);
    let read = read.expect("reads");
    assert!(matches!(read, ItemList::Unknown { version: 57, .. }));
    assert_eq!((read.items(), read.equipment(10104)), (None, None));
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

const POOL_SIZES: Error = Error::Invalid {
    what: "the pool sizes",
    why: "are not the totals of the items' records",
};

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rItemList", at: 0 })]
#[case::a_pool_cut_short(|mut b: Vec<u8>| { b.truncate(b.len() - 3); b }, Error::Truncated { what: "rItemList", at: 0 })]
#[case::a_pool_size_too_large(|b: Vec<u8>| set_word(b, 12, 2), POOL_SIZES)]
#[case::a_pool_size_too_small(|b: Vec<u8>| set_word(b, 28, 2), POOL_SIZES)]
fn a_short_or_inconsistent_file_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = list(catalogue()).write(Layout::Pc).expect("writes");
    assert_eq!(ItemList::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::a_weapon_record_on_armour(|i: &mut ItemParam| i.weapon = Some(weapon(1, vec![])))]
#[case::no_record_on_a_weapon(|i: &mut ItemParam| { i.category2 = 1; i.protector = None; })]
#[case::a_form_with_a_value_kept_as_another(|i: &mut ItemParam| {
    i.protector = Some(protector(1, bonuses(&[FormValue::Other { form: 2 }])));
})]
fn a_model_the_format_cannot_hold_is_refused(#[case] spoil: fn(&mut ItemParam)) {
    let mut items = catalogue();
    spoil(&mut items[2]);
    let written = list(items).write(Layout::Pc);
    assert!(matches!(written, Err(Error::Invalid { .. })), "{written:?}");
}

#[test]
fn the_field_table_names_each_record_s_members() {
    let rows = ItemList::field_table(Layout::Pc);
    let sizes = row(&rows, "rItemList", "mArrayEquipParamS8DataNum");
    let tag = row(&rows, "rItemList::rWeaponParam", "mModelTagId");
    let colour = row(&rows, "rItemList::rProtectorParam", "mColorNo");
    assert_eq!(
        (sizes.offset, tag.member_offset, colour.member_offset),
        (Some(0x1c), Some(0x8), Some(0x36))
    );
}
