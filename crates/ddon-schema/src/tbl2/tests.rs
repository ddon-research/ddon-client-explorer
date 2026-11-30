use super::{CLASSES, Field, Kind, Table, Tbl2Class, Value, by_extension};
use crate::{Error, FieldRow, Layout, Text};
use rstest::rstest;

const fn field(name: &'static str, kind: Kind, member_offset: usize) -> Field {
    Field {
        name,
        kind,
        member_offset: Some(member_offset),
    }
}

/// A class with one field of every type, as a test's own schema.
const EVERY_KIND: Tbl2Class = Tbl2Class {
    class: "rTest",
    element: "cTest",
    extension: "tst",
    version: 7,
    head: &[],
    fields: &[
        field("mU8", Kind::U8, 0x8),
        field("mS8", Kind::S8, 0x9),
        field("mBool", Kind::Bool, 0xa),
        field("mU16", Kind::U16, 0xc),
        field("mS16", Kind::S16, 0xe),
        field("mU32", Kind::U32, 0x10),
        field("mS32", Kind::S32, 0x14),
        field("mF32", Kind::F32, 0x18),
        field("mU64", Kind::U64, 0x20),
        field("mVector", Kind::Vector3, 0x30),
        field("mName", Kind::String, 0x40),
        field("mLast", Kind::U8, 0x48),
    ],
};

fn record(seed: u8, name: &str) -> Vec<Value> {
    vec![
        Value::U8(seed),
        Value::S8(-1),
        Value::Bool(seed % 2 == 1),
        Value::U16(0x1234),
        Value::S16(-2),
        Value::U32(0xdead_beef),
        Value::S32(-3),
        Value::F32(1.5),
        Value::U64(u64::MAX),
        Value::Vector3([0.0, -1.0, 2.5]),
        Value::String(Text::from(name)),
        Value::U8(0xff),
    ]
}

fn table(records: usize) -> Table {
    let names = ["", "a", "東京"];
    Table {
        head: vec![],
        records: (0..records)
            .map(|index| {
                let seed = u8::try_from(index).expect("few records");
                record(seed, names[index % 3])
            })
            .collect(),
    }
}

#[rstest]
#[case::empty(0, 8)]
#[case::one(1, 8 + 41)]
#[case::many(3, 8 + 41 * 3 + 1 + 6)]
fn a_table_round_trips_in_both_layouts(#[case] records: usize, #[case] size: usize) {
    let table = table(records);
    for layout in Layout::ALL {
        let bytes = EVERY_KIND.write(&table, layout).expect("the table writes");
        assert_eq!(bytes.len(), size, "{layout}");
        assert_eq!(bytes[..4], 7u32.to_le_bytes());
        assert_eq!(
            EVERY_KIND.read(&bytes, layout),
            Ok(table.clone()),
            "{layout}"
        );
    }
}

#[test]
fn a_table_serializes_and_back() {
    let table = table(3);
    let json = serde_json::to_string(&table).expect("serializes");
    assert_eq!(
        serde_json::from_str::<Table>(&json).expect("and back"),
        table
    );
}

/// One record's bytes, with `edit` applied to the file.
fn edited(edit: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut bytes = EVERY_KIND
        .write(&table(1), Layout::Pc)
        .expect("the table writes");
    edit(&mut bytes);
    bytes
}

#[rstest]
#[case::another_version(
    edited(|bytes| bytes[0] = 8),
    Error::Unexpected { what: "the version", at: 0, found: 8, expected: 7 }
)]
#[case::no_count(vec![7, 0, 0, 0], Error::Truncated { what: "the record count", at: 4 })]
#[case::a_record_short(
    edited(|bytes| bytes.truncate(10)),
    Error::Truncated { what: "a record's field", at: 10 }
)]
#[case::a_string_without_its_nul(
    edited(|bytes| bytes.truncate(8 + 39)),
    Error::Truncated { what: "a record's field", at: 8 + 39 }
)]
#[case::a_byte_after(edited(|bytes| bytes.push(0)), Error::Trailing { at: 8 + 41, count: 1 })]
#[case::a_bool_of_two(
    edited(|bytes| bytes[10] = 2),
    Error::Unexpected { what: "a bool", at: 10, found: 2, expected: 1 }
)]
fn a_file_the_writer_would_not_give_back_is_refused(#[case] bytes: Vec<u8>, #[case] error: Error) {
    assert_eq!(EVERY_KIND.read(&bytes, Layout::Pc), Err(error));
}

fn with_first(value: Value) -> Table {
    let mut values = record(0, "");
    values[0] = value;
    Table {
        head: vec![],
        records: vec![values],
    }
}

#[rstest]
#[case::a_value_missing(Table { head: vec![], records: vec![record(0, "")[1..].to_vec()] }, "a record")]
#[case::a_value_of_another_type(with_first(Value::U16(0)), "a record")]
#[case::a_string_with_a_nul(Table { head: vec![], records: vec![record(0, "a\0b")] }, "a record's string")]
fn a_table_the_class_cannot_hold_is_not_written(#[case] table: Table, #[case] what: &str) {
    let refused = EVERY_KIND.write(&table, Layout::Pc);
    assert!(
        matches!(&refused, Err(Error::Invalid { what: found, .. }) if *found == what),
        "{refused:?}"
    );
}

#[test]
fn the_field_table_gives_each_field_its_offset_until_a_string() {
    let rows = EVERY_KIND.field_table(Layout::Ps4);
    let row = |name: &str| rows.iter().find(|row| row.name == name).expect("the row");
    assert_eq!(rows.len(), 2 + EVERY_KIND.fields.len());
    assert_eq!(
        (row("count").offset, row("count").width),
        (Some(4), Some(4))
    );
    assert_eq!(
        row("mVector"),
        &FieldRow {
            record: "cTest",
            name: "mVector",
            kind: "vector3",
            offset: Some(27),
            width: Some(12),
            member_offset: Some(0x30),
        }
    );
    assert_eq!((row("mName").offset, row("mName").width), (Some(39), None));
    assert_eq!((row("mLast").offset, row("mLast").width), (None, Some(1)));
}

#[rstest]
#[case::a_table("acv", Some("rAchievement"))]
#[case::another("btb", Some("rBitTable"))]
#[case::an_xfs_extension("fsm", None)]
#[case::empty("", None)]
fn an_extension_names_its_table_class(#[case] extension: &str, #[case] class: Option<&str>) {
    assert_eq!(by_extension(extension).map(|found| found.class), class);
}

#[test]
fn every_listed_class_has_its_own_extension_and_fields() {
    let mut extensions: Vec<_> = CLASSES.iter().map(|class| class.extension).collect();
    extensions.sort_unstable();
    extensions.dedup();
    assert_eq!(extensions.len(), CLASSES.len());
    assert!(CLASSES.iter().all(|class| !class.fields.is_empty()));
}
