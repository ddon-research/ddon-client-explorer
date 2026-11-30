use super::{EffectList, MAGIC, VERSION};
use crate::core::{FieldTable, Resource};
use crate::{Error, Layout};
use rstest::rstest;

fn list(params: usize) -> EffectList {
    EffectList {
        base_fps: 30.0,
        list_num: 2,
        joint_num: 0xffff,
        unit_generator_type: 1,
        unit_move_type: 2,
        joint_share: 3,
        header_0415: 0xf,
        header_1616: 0xabcd,
        header_3218: 7,
        header_321c: 8,
        offsets: [0, 0x10, 0x20, 0x30],
        params: (0..=250).cycle().take(params).collect(),
    }
}

#[rstest]
#[case::no_parameters(list(0))]
#[case::one_byte(list(1))]
#[case::many(list(0x400))]
fn a_list_round_trips_in_both_layouts(#[case] list: EffectList) {
    let pc = list.write(Layout::Pc).expect("writes");
    for layout in Layout::ALL {
        let read = EffectList::read(&pc, layout).expect("reads");
        assert_eq!(read, list, "{layout}");
        assert_eq!(read.write(layout), Ok(pc.clone()), "{layout}");
    }
}

#[test]
fn the_header_packs_its_bit_fields() {
    let bytes = list(2).write(Layout::Pc).expect("writes");
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
    assert_eq!([word(0), word(4), word(8)], [MAGIC, VERSION, 2]);
    assert_eq!(word(0x10), 0xffff_0002);
    assert_eq!(word(0x14), 0xabcd_f321);
    assert_eq!(word(0x2c), 0x30);
    assert_eq!(bytes.len(), 0x30 + 2);
}

fn set_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

#[rstest]
#[case::empty(|_: Vec<u8>| Vec::new(), Error::Truncated { what: "Magic", at: 0 })]
#[case::not_efl(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 0, 0x004e_4145); bytes },
    Error::Unexpected { what: "Magic", at: 0, found: 0x004e_4145, expected: MAGIC.into() }
)]
#[case::another_version(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 4, 0x2012_0224); bytes },
    Error::Unexpected { what: "Version", at: 4, found: 0x2012_0224, expected: VERSION.into() }
)]
#[case::a_short_header(
    |mut bytes: Vec<u8>| { bytes.truncate(0x2e); bytes },
    Error::Truncated { what: "a unit parameter offset", at: 0x2c }
)]
#[case::a_size_past_the_end(
    |mut bytes: Vec<u8>| { set_u32(&mut bytes, 8, 5); bytes },
    Error::Truncated { what: "the parameter buffer", at: 0x30 }
)]
#[case::a_byte_after_the_buffer(
    |mut bytes: Vec<u8>| { bytes.push(0); bytes },
    Error::Trailing { at: 0x34, count: 1 }
)]
fn a_malformed_file_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = list(4).write(Layout::Pc).expect("writes");
    assert_eq!(EffectList::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::a_type_past_4_bits(
    |list: &mut EffectList| list.unit_move_type = 0x10,
    Error::Overflow { what: "UnitMoveType" }
)]
#[case::reserved_bits_past_4(
    |list: &mut EffectList| list.header_0415 = 0x10,
    Error::Overflow { what: "EFLHeader0415" }
)]
fn a_model_the_header_cannot_hold_is_refused(
    #[case] spoil: fn(&mut EffectList),
    #[case] expected: Error,
) {
    let mut list = list(1);
    spoil(&mut list);
    assert_eq!(list.write(Layout::Pc), Err(expected));
}

#[test]
fn a_list_exports_to_json_and_back() {
    let list = list(3);
    let json = serde_json::to_string(&list).expect("serializes");
    assert!(json.contains("\"joint_num\":65535"), "{json}");
    assert_eq!(
        serde_json::from_str::<EffectList>(&json).expect("and back"),
        list
    );
    assert_eq!(EffectList::field_table(Layout::Pc).len(), 18);
}
