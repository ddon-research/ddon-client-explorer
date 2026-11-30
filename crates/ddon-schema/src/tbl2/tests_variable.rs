//! The variable-width kinds: a `loadCore` head, bit sets, resources, lists and four-byte bools.

use super::{
    Field, Kind, List, ResourceRef, Table, Tbl2Class, UNREAD, Value, by_extension, f, list,
};
use crate::{Error, Layout, Text};
use rstest::rstest;

const ELEMENT: &[Field] = &[
    f("mId", Kind::U16, Some(0x8)),
    f("mOn", Kind::Bool, Some(0xa)),
];

/// A class with a head and one field of each variable kind.
const VARIABLE: Tbl2Class = Tbl2Class {
    class: "rTest",
    element: "cTest",
    extension: "tst",
    version: 3,
    head: &[f("magic", Kind::U32, None)],
    fields: &[
        f("mFlag", Kind::Words, Some(0x8)),
        f("mRes", Kind::Resource, Some(0x18)),
        list("mList", "cElement", Some(0x20), ELEMENT),
        f("mWide", Kind::Bool32, Some(0x40)),
    ],
};

fn resource(class: &str, path: &str) -> Value {
    Value::Resource(Some(ResourceRef {
        class: Text::from(class),
        path: Text::from(path),
    }))
}

fn record(words: &[u32], res: Value, items: usize, wide: bool) -> Vec<Value> {
    let items = (0..items)
        .map(|index| {
            let id = u16::try_from(index).expect("few items");
            vec![Value::U16(id), Value::Bool(index % 2 == 0)]
        })
        .collect();
    vec![
        Value::Words(words.to_vec()),
        res,
        Value::List(items),
        Value::Bool(wide),
    ]
}

#[rstest]
#[case::empty_parts(record(&[], Value::Resource(None), 0, false), 4 + 1 + 4 + 4)]
#[case::one_of_each(record(&[7], resource("rEffect", "a\\b"), 1, true), 8 + 8 + 4 + 4 + 3 + 4)]
#[case::many(record(&[1, 2, 3, 4], resource("r", ""), 3, true), 20 + 3 + 4 + 9 + 4)]
fn a_record_of_variable_kinds_round_trips(#[case] record: Vec<Value>, #[case] size: usize) {
    let table = Table {
        head: vec![Value::U32(0xfeed)],
        records: vec![record],
    };
    for layout in Layout::ALL {
        let bytes = VARIABLE.write(&table, layout).expect("the table writes");
        assert_eq!(bytes.len(), 4 + 4 + 4 + size, "{layout}");
        assert_eq!(bytes[4..8], 0xfeed_u32.to_le_bytes());
        assert_eq!(VARIABLE.read(&bytes, layout), Ok(table.clone()), "{layout}");
    }
}

fn file(record: &[u8]) -> Vec<u8> {
    let mut bytes = vec![3, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0];
    bytes.extend_from_slice(record);
    bytes
}

#[rstest]
#[case::words_past_the_end(
    file(&[9, 0, 0, 0, 1, 0, 0, 0]),
    Error::Truncated { what: "a bit set's word count", at: 12 }
)]
#[case::a_list_past_the_end(
    file(&[0, 0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff]),
    Error::Truncated { what: "a list's count", at: 17 }
)]
#[case::a_resource_without_its_path(
    file(&[0, 0, 0, 0, b'r', 0]),
    Error::Truncated { what: "a resource's path", at: 18 }
)]
#[case::a_wide_bool_of_two(
    file(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0]),
    Error::Unexpected { what: "a bool", at: 21, found: 2, expected: 1 }
)]
fn a_variable_record_the_writer_would_not_give_back_is_refused(
    #[case] bytes: Vec<u8>,
    #[case] error: Error,
) {
    assert_eq!(VARIABLE.read(&bytes, Layout::Pc), Err(error));
}

fn table_of(head: Vec<Value>, record: Vec<Value>) -> Table {
    Table {
        head,
        records: vec![record],
    }
}

#[rstest]
#[case::an_empty_resource_class(
    table_of(vec![Value::U32(0)], record(&[], resource("", "a"), 0, false)),
    "a resource's class"
)]
#[case::a_list_record_of_other_kinds(
    table_of(
        vec![Value::U32(0)],
        vec![Value::Words(vec![]), Value::Resource(None), Value::List(vec![vec![Value::U8(0)]]), Value::Bool(false)],
    ),
    "a record"
)]
#[case::a_head_missing(table_of(vec![], record(&[], Value::Resource(None), 0, false)), "a record")]
fn a_variable_table_the_class_cannot_hold_is_not_written(#[case] table: Table, #[case] what: &str) {
    let refused = VARIABLE.write(&table, Layout::Pc);
    assert!(
        matches!(&refused, Err(Error::Invalid { what: found, .. }) if *found == what),
        "{refused:?}"
    );
}

#[test]
fn the_field_table_lists_the_head_then_the_record_then_each_list() {
    let rows = VARIABLE.field_table(Layout::Pc);
    let shown: Vec<_> = rows
        .iter()
        .map(|row| (row.record, row.name, row.kind, row.offset))
        .collect();
    assert_eq!(
        shown,
        [
            ("rTbl2", "version", "u32", Some(0)),
            ("rTest", "magic", "u32", Some(4)),
            ("rTbl2", "count", "u32", Some(8)),
            ("cTest", "mFlag", "words", Some(0)),
            ("cTest", "mRes", "resource", None),
            ("cTest", "mList", "list", None),
            ("cTest", "mWide", "bool32", None),
            ("cElement", "mId", "u16", Some(0)),
            ("cElement", "mOn", "bool", Some(2)),
        ]
    );
}

#[test]
fn a_kind_names_itself_and_its_width() {
    let list = Kind::List(List {
        element: "cElement",
        fields: ELEMENT,
    });
    let kinds = [Kind::Bool32, Kind::Resource, Kind::Words, list];
    let named: Vec<_> = kinds
        .iter()
        .map(|kind| (kind.name(), kind.width()))
        .collect();
    assert_eq!(
        named,
        [
            ("bool32", Some(4)),
            ("resource", None),
            ("words", None),
            ("list", None)
        ]
    );
}

#[test]
fn an_unread_class_is_not_read_and_says_why() {
    for unread in UNREAD {
        assert!(!unread.reason.is_empty(), "{}", unread.class);
        assert!(by_extension(unread.extension).is_none(), "{}", unread.class);
    }
}
