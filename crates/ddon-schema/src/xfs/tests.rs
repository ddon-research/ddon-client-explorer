use super::{Bytes, Class, ObjectType, Property, PropertyRef, PropertyTarget, Values, Xfs};
use crate::{Error, Layout, Text};
use rstest::rstest;

fn property(name: Text, kind: u8, bytes: Bytes) -> Property {
    Property {
        name,
        kind,
        attr: 0x20,
        bytes,
        disable: false,
        offset: 0x10,
        count: 1,
        setter: 0,
        setcount: 0,
    }
}

/// Object type 0 holds a property of every value family; type 1 two raw ones, one of them
/// named in code page 932 and one sharing a name with type 0.
fn objects() -> Vec<ObjectType> {
    vec![
        ObjectType {
            dti: 0x1111_1111,
            init: true,
            reserved: 0,
            properties: vec![
                property("mChild".into(), 1, Bytes::Pointer),
                property("mName".into(), 14, Bytes::Pointer),
                property("mProp".into(), 23, Bytes::Fixed(8)),
                property("mCustom".into(), 128, Bytes::Pointer),
                property("mValues".into(), 6, Bytes::Fixed(4)),
                property("mText".into(), 32, Bytes::Fixed(4)),
            ],
        },
        ObjectType {
            dti: 0x2222_2222,
            init: false,
            reserved: 3,
            properties: vec![
                property("mValues".into(), 6, Bytes::Fixed(4)),
                property(Text::Bytes(vec![0x96, 0xbc]), 3, Bytes::Fixed(1)),
            ],
        },
    ]
}

fn raw(count: u32, bytes: &[u8]) -> Values {
    Values::Raw {
        count,
        bytes: bytes.to_vec(),
    }
}

fn child() -> Class {
    Class::Instance {
        object: 1,
        id: 1,
        properties: vec![raw(2, &[1, 0, 0, 0, 2, 0, 0, 0]), raw(1, &[9])],
    }
}

fn file() -> Xfs {
    Xfs {
        minor_version: 0x10,
        max_object_id: 2,
        reserved: 0,
        objects: objects(),
        root: Class::Instance {
            object: 0,
            id: 0,
            properties: vec![
                Values::Classes(vec![
                    child(),
                    Class::Reference { object: 1, id: 1 },
                    Class::Null { inst: false, id: 0 },
                ]),
                Values::Strings(vec!["a".into(), Text::from(&b""[..])]),
                Values::Properties(vec![
                    PropertyRef {
                        classdata: 1 << 1 | 1 << 16,
                        target: Some(PropertyTarget {
                            kind: 6,
                            name: "mValues".into(),
                        }),
                    },
                    PropertyRef {
                        classdata: 0x7fff << 1,
                        target: None,
                    },
                ]),
                Values::Custom(vec![vec!["x".into(), "y".into()], vec![]]),
                raw(0, &[]),
                Values::Strings(vec!["c".into()]),
            ],
        },
    }
}

/// The file's size: header, table, records and the 4-aligned pool of 7 names (44 bytes), then
/// the values (85 bytes plus the two objects' size fields).
#[rstest]
#[case::pc(Layout::Pc, 0x18 + 2 * 4 + (8 + 6 * 0x18) + (8 + 2 * 0x18) + 44 + 85 + 2 * 4)]
#[case::ps4(Layout::Ps4, 0x18 + 2 * 8 + (0x10 + 6 * 0x50) + (0x10 + 2 * 0x50) + 44 + 85 + 2 * 8)]
fn a_file_round_trips_in_its_layout(#[case] layout: Layout, #[case] size: usize) {
    let bytes = file().write(layout).expect("the file writes");
    assert_eq!(bytes.len(), size);
    assert_eq!(bytes[..4], *b"XFS\0");
    assert_eq!(Xfs::read(&bytes, layout), Ok(file()));
}

#[test]
fn a_file_moves_between_the_layouts() {
    let pc = file().write(Layout::Pc).expect("the PC file writes");
    let ps4 = Xfs::read(&pc, Layout::Pc).and_then(|xfs| xfs.write(Layout::Ps4));
    let back = ps4
        .and_then(|ps4| Xfs::read(&ps4, Layout::Ps4))
        .and_then(|xfs| xfs.write(Layout::Pc));
    assert_eq!(back, Ok(pc));
    let ps4 = file().write(Layout::Ps4).expect("the PS4 file writes");
    assert!(Xfs::read(&ps4, Layout::Pc).is_err());
}

#[test]
fn a_file_serializes_and_back() {
    let json = serde_json::to_string(&file()).expect("serializes");
    assert_eq!(
        serde_json::from_str::<Xfs>(&json).expect("and back"),
        file()
    );
}

/// The file in `layout`, with `edit` applied.
fn edited(layout: Layout, edit: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut bytes = file().write(layout).expect("the file writes");
    edit(&mut bytes);
    bytes
}

/// Where the PC database's first property record starts: header, table, object 0's head.
const PC_PROPERTY: usize = 0x18 + 2 * 4 + 8;
/// Where the PC value stream starts.
const PC_VALUES: usize = 0x18 + 2 * 4 + (8 + 6 * 0x18) + (8 + 2 * 0x18) + 44;

#[rstest]
#[case::another_magic(
    edited(Layout::Pc, |bytes| bytes[0] = b'Y'),
    Error::Unexpected { what: "the magic", at: 0, found: 0x0053_4659, expected: 0x0053_4658 }
)]
#[case::another_major_version(
    edited(Layout::Pc, |bytes| bytes[4] = 14),
    Error::Unexpected { what: "the major version", at: 4, found: 14, expected: 15 }
)]
#[case::no_header(vec![0; 0x12], Error::Unexpected { what: "the magic", at: 0, found: 0, expected: 0x0053_4658 })]
#[case::a_short_header(
    edited(Layout::Pc, |bytes| bytes.truncate(0x12)),
    Error::Truncated { what: "object_num", at: 0x10 }
)]
#[case::a_short_database(
    edited(Layout::Pc, |bytes| bytes.truncate(0x40)),
    Error::Truncated { what: "the database", at: 0x18 }
)]
#[case::a_byte_after(edited(Layout::Pc, |bytes| bytes.push(0)), Error::Trailing { at: PC_VALUES + 85 + 8, count: 1 })]
#[case::an_object_offset_elsewhere(
    edited(Layout::Pc, |bytes| bytes[0x18] = 4),
    Error::Unexpected { what: "an object offset", at: 0x18, found: 4, expected: 8 }
)]
#[case::a_pointer_of_eight_bytes(
    edited(Layout::Pc, |bytes| bytes[PC_PROPERTY + 6] = 8),
    Error::Unexpected { what: "a pointer-sized property's bytes", at: PC_PROPERTY, found: 8, expected: 4 }
)]
#[case::a_name_past_the_end(
    edited(Layout::Pc, |bytes| bytes[PC_PROPERTY..PC_PROPERTY + 2].copy_from_slice(&[0, 0x7f])),
    Error::Truncated { what: "a property's name", at: 0x7f00 + 0x18 }
)]
#[case::an_object_size_off(
    edited(Layout::Pc, |bytes| bytes[PC_VALUES + 4] += 1),
    Error::Unexpected { what: "an object's size", at: PC_VALUES, found: 85 + 8 - 4 + 1, expected: 85 + 8 - 4 }
)]
fn a_file_the_writer_would_not_give_back_is_refused(#[case] bytes: Vec<u8>, #[case] error: Error) {
    assert_eq!(Xfs::read(&bytes, Layout::Pc), Err(error));
}

#[rstest]
#[case::a_ps4_object_padding(
    edited(Layout::Ps4, |bytes| bytes[0x18 + 16 + 0xc] = 1),
    Error::NonZero { what: "an object's padding", at: 0x18 + 16 + 0xc }
)]
#[case::a_ps4_property_padding(
    edited(Layout::Ps4, |bytes| bytes[0x18 + 16 + 0x10 + 0x20] = 1),
    Error::NonZero { what: "a property's padding", at: 0x18 + 16 + 0x10 + 0x20 }
)]
fn a_ps4_byte_no_field_holds_must_be_zero(#[case] bytes: Vec<u8>, #[case] error: Error) {
    assert_eq!(Xfs::read(&bytes, Layout::Ps4), Err(error));
}

#[rstest]
#[case::names_out_of_order(|bytes: &mut Vec<u8>| bytes.swap(PC_PROPERTY, PC_PROPERTY + 0x18), "the string pool")]
#[case::an_unknown_object_type(|bytes: &mut Vec<u8>| bytes[PC_VALUES] = 5 << 1 | 1, "an object")]
fn a_file_the_model_cannot_hold_is_refused(#[case] edit: fn(&mut Vec<u8>), #[case] what: &str) {
    let refused = Xfs::read(&edited(Layout::Pc, edit), Layout::Pc);
    assert!(
        matches!(&refused, Err(Error::Invalid { what: found, .. }) if *found == what),
        "{refused:?}"
    );
}

fn with_root(properties: Vec<Values>) -> Xfs {
    Xfs {
        root: Class::Instance {
            object: 1,
            id: 0,
            properties,
        },
        ..file()
    }
}

fn with_property(index: usize, edit: fn(&mut Property)) -> Xfs {
    let mut xfs = file();
    edit(&mut xfs.objects[0].properties[index]);
    xfs
}

#[rstest]
#[case::a_pointer_type_of_fixed_bytes(with_property(0, |p| p.bytes = Bytes::Fixed(4)), "a property's bytes")]
#[case::a_fixed_type_of_pointer_bytes(with_property(4, |p| p.bytes = Bytes::Pointer), "a property's bytes")]
#[case::a_name_with_a_nul(with_property(4, |p| p.name = "a\0b".into()), "a property's name")]
#[case::a_value_missing(with_root(vec![raw(0, &[])]), "an object")]
#[case::values_of_another_type(with_root(vec![Values::Strings(vec![]), raw(0, &[])]), "a property's values")]
#[case::raw_bytes_not_count_times_bytes(with_root(vec![raw(1, &[0]), raw(0, &[])]), "a property's values")]
#[case::an_object_type_not_in_the_database(
    Xfs { root: Class::Reference { object: 2, id: 0 }, ..file() },
    "an object"
)]
#[case::a_property_value_naming_nothing(
    Xfs {
        root: Class::Instance {
            object: 0,
            id: 0,
            properties: vec![
                Values::Classes(vec![]),
                Values::Strings(vec![]),
                Values::Properties(vec![PropertyRef { classdata: 0x7fff << 1, target: Some(PropertyTarget { kind: 1, name: "x".into() }) }]),
                Values::Custom(vec![]),
                raw(0, &[]),
                Values::Strings(vec![]),
            ],
        },
        ..file()
    },
    "a property value"
)]
fn a_model_the_layout_cannot_hold_is_not_written(#[case] xfs: Xfs, #[case] what: &str) {
    for layout in Layout::ALL {
        let refused = xfs.write(layout);
        assert!(
            matches!(&refused, Err(Error::Invalid { what: found, .. }) if *found == what),
            "{layout}: {refused:?}"
        );
    }
}

/// The file with an object type numbered past `type`'s 15 bits.
fn with_type_past_15_bits() -> Xfs {
    let empty = ObjectType {
        dti: 0,
        init: false,
        reserved: 0,
        properties: vec![],
    };
    Xfs {
        objects: vec![empty; 0x8001],
        root: Class::Reference {
            object: 0x8000,
            id: 0,
        },
        ..file()
    }
}

fn with_custom_parameters(count: usize) -> Xfs {
    let mut xfs = file();
    if let Class::Instance { properties, .. } = &mut xfs.root {
        properties[3] = Values::Custom(vec![vec![Text::from("p"); count]]);
    }
    xfs
}

#[rstest]
#[case::bytes_past_15_bits(
    with_property(4, |p| p.bytes = Bytes::Fixed(0x8000)),
    "a property's bytes"
)]
#[case::an_object_type_past_15_bits(with_type_past_15_bits(), "an object's type")]
#[case::too_many_custom_parameters(with_custom_parameters(256), "a custom value's parameter count")]
fn a_value_past_its_field_is_not_written(#[case] xfs: Xfs, #[case] what: &'static str) {
    assert_eq!(xfs.write(Layout::Pc), Err(Error::Overflow { what }));
}

#[test]
fn a_custom_value_holds_up_to_255_parameters() {
    let xfs = with_custom_parameters(255);
    let bytes = xfs.write(Layout::Pc).expect("writes");
    assert_eq!(Xfs::read(&bytes, Layout::Pc), Ok(xfs));
}

/// A debug build's frames are large: the nesting test runs on a stack of its own.
#[test]
fn objects_nest_up_to_the_bound() {
    let run = std::thread::Builder::new().stack_size(256 << 20);
    let thread = run.spawn(nesting).expect("the thread starts");
    thread.join().expect("the nesting test passes");
}

fn nesting() {
    let objects = vec![ObjectType {
        dti: 1,
        init: false,
        reserved: 0,
        properties: vec![property("mNext".into(), 1, Bytes::Pointer)],
    }];
    let nested = |depth: usize| {
        let mut class = Class::Null { inst: false, id: 0 };
        for _ in 0..depth {
            class = Class::Instance {
                object: 0,
                id: 0,
                properties: vec![Values::Classes(vec![class])],
            };
        }
        Xfs {
            minor_version: 0,
            max_object_id: 0,
            reserved: 0,
            objects: objects.clone(),
            root: class,
        }
    };
    let deepest = nested(255);
    let bytes = deepest.write(Layout::Pc).expect("writes");
    assert_eq!(Xfs::read(&bytes, Layout::Pc), Ok(deepest));
    let bytes = nested(256).write(Layout::Pc).expect("writes");
    let refused = Xfs::read(&bytes, Layout::Pc);
    assert!(
        matches!(
            refused,
            Err(Error::Invalid {
                what: "an object",
                ..
            })
        ),
        "{refused:?}"
    );
}

#[rstest]
#[case::pc(Layout::Pc, 4, 0x10)]
#[case::ps4(Layout::Ps4, 8, 0x30)]
fn the_field_table_gives_each_layouts_offsets(
    #[case] layout: Layout,
    #[case] slot: usize,
    #[case] setter: usize,
) {
    let rows = Xfs::field_table(layout);
    let row = |record: &str, name: &str| {
        let row = rows
            .iter()
            .find(|row| row.record == record && row.name == name)
            .expect("the row");
        (row.offset, row.width)
    };
    assert_eq!(row("HEADER", "database_size"), (Some(0x14), Some(4)));
    assert_eq!(row("OBJECTDATA", "id"), (Some(0), Some(slot)));
    assert_eq!(row("PROPERTYDATA", "param32"), (Some(slot), Some(4)));
    assert_eq!(row("PROPERTYDATA", "setter"), (Some(setter), Some(4)));
}
