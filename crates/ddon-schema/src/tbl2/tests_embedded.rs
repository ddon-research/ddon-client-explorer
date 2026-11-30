//! A table embedded in a record (`Kind::Table`): the embedded class's whole table, version
//! included, between the record's other values.

use super::{Kind, Table, Tbl2Class, Value, by_class, f};
use crate::{Error, Layout};
use rstest::rstest;

/// A record that embeds the region break table, `rRegionBreakInfo` (version 2, three `s32`).
const EMBEDDING: Tbl2Class = Tbl2Class {
    class: "rTest",
    element: "cTest",
    extension: "tst",
    version: 5,
    head: &[],
    fields: &[
        f("mID", Kind::U32, Some(0x8)),
        f("mpBreakInfo", Kind::Table("rRegionBreakInfo"), Some(0x10)),
    ],
};

/// A record that embeds a class the schema does not have.
const UNKNOWN: Tbl2Class = Tbl2Class {
    fields: &[f("mpNone", Kind::Table("rNone"), None)],
    ..EMBEDDING
};

fn embedded(records: usize) -> Value {
    let records = (0..records)
        .map(|index| {
            let index = i32::try_from(index).expect("few records");
            vec![Value::S32(index), Value::S32(-index), Value::S32(7)]
        })
        .collect();
    Value::Table(Table {
        head: vec![],
        records,
    })
}

fn outer(inner: Value) -> Table {
    Table {
        head: vec![],
        records: vec![vec![Value::U32(9), inner]],
    }
}

#[rstest]
#[case::an_empty_table(0)]
#[case::one_record(1)]
#[case::many_records(3)]
fn a_record_with_an_embedded_table_round_trips(#[case] records: usize) {
    let table = outer(embedded(records));
    for layout in Layout::ALL {
        let bytes = EMBEDDING.write(&table, layout).expect("the table writes");
        // The file's version and count, the record's id, the embedded version and count, and
        // twelve bytes for each embedded record.
        assert_eq!(bytes.len(), 8 + 4 + 8 + 12 * records, "{layout}");
        assert_eq!(bytes[12..16], 2_u32.to_le_bytes());
        assert_eq!(
            EMBEDDING.read(&bytes, layout),
            Ok(table.clone()),
            "{layout}"
        );
    }
}

#[test]
fn an_embedded_table_of_another_version_is_refused() {
    let mut bytes = EMBEDDING
        .write(&outer(embedded(0)), Layout::Pc)
        .expect("the table writes");
    bytes[12] = 3;
    let refused = EMBEDDING.read(&bytes, Layout::Pc);
    assert_eq!(
        refused,
        Err(Error::Unexpected {
            what: "the version",
            at: 12,
            found: 3,
            expected: 2,
        })
    );
}

#[rstest]
#[case::a_class_the_schema_does_not_have(&UNKNOWN, outer(embedded(0)))]
#[case::records_of_other_kinds(&EMBEDDING, outer(Value::Table(Table { head: vec![], records: vec![vec![Value::U8(0)]] })))]
fn an_embedded_table_the_class_cannot_hold_is_not_written(
    #[case] class: &Tbl2Class,
    #[case] table: Table,
) {
    let refused = class.write(&table, Layout::Pc);
    assert!(matches!(refused, Err(Error::Invalid { .. })), "{refused:?}");
}

#[test]
fn an_embedded_class_the_schema_does_not_have_is_not_read() {
    let bytes = [5, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0];
    let refused = UNKNOWN.read(&bytes, Layout::Pc);
    assert!(
        matches!(
            refused,
            Err(Error::Invalid {
                what: "an embedded table",
                ..
            })
        ),
        "{refused:?}"
    );
    assert_eq!(Kind::Table("rNone").name(), "table");
    assert_eq!(Kind::Table("rNone").width(), None);
    assert!(by_class("rRegionBreakInfo").is_some());
}
