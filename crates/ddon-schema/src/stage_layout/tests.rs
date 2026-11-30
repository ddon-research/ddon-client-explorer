use super::{KINDS, NEED_NUMS, SetInfo, StageLayout, UNKNOWN_KIND};
use crate::core::{FieldTable, Resource};
use crate::tbl2::{Kind, Value};
use crate::{Error, Layout, Text};
use rstest::rstest;

/// A value of `kind`, different per field so a swapped read would show.
fn value(kind: Kind, seed: u8) -> Value {
    match kind {
        Kind::U8 => Value::U8(seed),
        Kind::S8 => Value::S8(-1),
        Kind::Bool | Kind::Bool32 => Value::Bool(seed % 2 == 1),
        Kind::U16 => Value::U16(u16::from(seed) << 4),
        Kind::S16 => Value::S16(-2),
        Kind::U32 => Value::U32(u32::from(seed) * 1000),
        Kind::S32 => Value::S32(-i32::from(seed)),
        Kind::F32 => Value::F32(f32::from(seed) / 4.0),
        Kind::U64 => Value::U64(u64::from(seed) << 40),
        Kind::Vector3 => Value::Vector3([1.0, -0.0, f32::from(seed)]),
        Kind::String => Value::String(Text::from(format!("om{seed}").as_str())),
        Kind::Resource => Value::Resource(None),
        Kind::Words => Value::Words(vec![u32::from(seed); usize::from(seed % 4)]),
        // No layout field is an embedded table.
        Kind::List(_) | Kind::Table(_) => Value::List(vec![]),
    }
}

fn record(kind: u32, id: i32) -> SetInfo {
    let class = &KINDS[usize::try_from(kind).expect("small")];
    let values = class
        .fields()
        .zip(0u8..)
        .map(|(field, seed)| value(field.kind, seed))
        .collect();
    SetInfo { id, kind, values }
}

fn layout(kinds: &[u32]) -> StageLayout {
    let mut need_nums = [0; NEED_NUMS];
    need_nums[3] = u32::try_from(kinds.len()).expect("few");
    StageLayout {
        need_nums,
        records: kinds
            .iter()
            .zip(0..)
            .map(|(kind, id)| record(*kind, id))
            .collect(),
    }
}

#[rstest]
#[case::empty(layout(&[]))]
#[case::one_object(layout(&[0]))]
#[case::every_kind(layout(&(0..27).collect::<Vec<_>>()))]
#[case::many_of_one(layout(&[6, 6, 6]))]
fn a_layout_round_trips_in_both_layouts(#[case] model: StageLayout) {
    let pc = model.write(Layout::Pc).expect("writes");
    for client in Layout::ALL {
        let read = StageLayout::read(&pc, client).expect("reads");
        assert_eq!(read, model, "{client}");
        assert_eq!(read.write(client).as_ref(), Ok(&pc), "{client}");
    }
    let json = serde_json::to_string(&model).expect("serializes");
    assert_eq!(
        serde_json::from_str::<StageLayout>(&json).expect("and back"),
        model
    );
}

#[test]
fn the_field_table_lists_every_class() {
    let rows = StageLayout::field_table(Layout::Pc);
    for class in &KINDS {
        let count = rows.iter().filter(|row| row.record == class.class).count();
        assert_eq!(count, class.fields().count(), "{}", class.class);
    }
    let coord = rows
        .iter()
        .find(|row| row.record == "cSetInfoOm" && row.name == "mUnitID")
        .expect("listed");
    assert_eq!(coord.offset, None, "after the name, a string");
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "the magic", at: 0 })]
#[case::another_version(
    |mut b: Vec<u8>| { b[4] = 0x74; b },
    Error::Unexpected { what: "the version", at: 4, found: 0x74, expected: 0x75 }
)]
#[case::a_kind_past_the_table(|mut b: Vec<u8>| { b[0x68] = 27; b }, UNKNOWN_KIND)]
#[case::a_bool_of_two(
    |mut b: Vec<u8>| { b[0x6c] = 2; b },
    Error::Unexpected { what: "a bool", at: 0x6c, found: 2, expected: 1 }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 0xc4, count: 1 }
)]
fn a_malformed_layout_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = layout(&[0]).write(Layout::Pc).expect("writes");
    assert_eq!(StageLayout::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::unknown_kind(SetInfo { kind: 27, ..record(0, 0) }, UNKNOWN_KIND)]
#[case::a_value_short(
    SetInfo { values: vec![], ..record(5, 0) },
    Error::Invalid { what: "a set-info record", why: "its values are not its class's fields" }
)]
#[case::a_value_over(
    SetInfo { values: { let mut v = record(5, 0).values; v.push(Value::U8(0)); v }, ..record(5, 0) },
    Error::Invalid { what: "a set-info record", why: "it has more values than its class's fields" }
)]
#[case::a_value_of_another_kind(
    SetInfo { values: { let mut v = record(5, 0).values; v[0] = Value::F32(1.0); v }, ..record(5, 0) },
    Error::Invalid { what: "a record", why: "its values are not the class's fields" }
)]
fn a_record_that_is_not_its_class_is_refused(#[case] record: SetInfo, #[case] expected: Error) {
    let model = StageLayout {
        need_nums: [0; NEED_NUMS],
        records: vec![record],
    };
    assert_eq!(model.write(Layout::Pc), Err(expected));
}
