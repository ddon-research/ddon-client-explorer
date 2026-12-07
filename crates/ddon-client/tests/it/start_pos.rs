//! rStartPos: a file of two start positions reads with each value typed by its record's type
//! and writes back byte for byte, its values the bytes the untyped graph holds; a value of a
//! type with no reading is refused by the type, and a typed value not of its record's type is
//! refused on the way out.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::Resource as _;
use ddon_client::tbl2::types::F32;
use ddon_client::xfs::{
    Bytes, Class, Property, QuestList, StartPos, TypedClass, TypedValues, Values, XfsFile,
};
use ddon_client::{Error, Layout};
use ddon_client_test::fixture::start_pos::{position, start_pos, two_positions};
use rstest::rstest;

fn written(model: &StartPos) -> Vec<u8> {
    model.write(Layout::Pc).expect("the start positions write")
}

#[rstest]
#[case::no_position(start_pos(vec![]))]
#[case::one(start_pos(vec![position(2, [0.0; 3], 0.0)]))]
#[case::two(two_positions())]
fn the_typed_file_reads_back_as_it_was_written(#[case] model: StartPos) {
    let bytes = written(&model);
    let read = StartPos::read(&bytes, Layout::Pc).expect("the start positions read");
    assert_eq!(read, model);
    assert_eq!(written(&read), bytes);
}

/// The untyped graph of `bytes`, read as any standalone XFS class is.
fn untyped(bytes: &[u8]) -> XfsFile {
    QuestList::read(bytes, Layout::Pc)
        .expect("the graph reads")
        .0
}

/// The first position's values as the untyped graph holds them.
fn first_position(file: &XfsFile) -> Vec<Values> {
    let XfsFile::V15(graph) = file else {
        return Vec::new();
    };
    let Class::Instance { properties, .. } = &graph.root else {
        return Vec::new();
    };
    let Some(Values::Classes(lists)) = properties.get(1) else {
        return Vec::new();
    };
    let Some(Class::Instance { properties, .. }) = lists.first() else {
        return Vec::new();
    };
    let Some(Values::Classes(positions)) = properties.get(1) else {
        return Vec::new();
    };
    match positions.first() {
        Some(Class::Instance { properties, .. }) => properties.clone(),
        _ => Vec::new(),
    }
}

fn floats(values: &[f32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

#[test]
fn a_position_s_values_are_the_bytes_of_their_types() {
    let values = first_position(&untyped(&written(&two_positions())));
    assert_eq!(
        values,
        [
            Values::Raw {
                count: 1,
                bytes: floats(&[100.0, 5.0, -20.0, 0.0])
            },
            Values::Raw {
                count: 1,
                bytes: floats(&[1.5])
            },
            Values::Raw {
                count: 1,
                bytes: floats(&[1.0, 0.0, -1.0, 0.0])
            },
            Values::Raw {
                count: 1,
                bytes: floats(&[0.25])
            },
        ]
    );
}

/// The two positions' file with the first position's record `place` declared as `record`.
fn with_record(place: usize, record: Property) -> Vec<u8> {
    let XfsFile::V15(mut graph) = untyped(&written(&two_positions())) else {
        return Vec::new();
    };
    if let Some(slot) = graph
        .objects
        .get_mut(2)
        .and_then(|info| info.properties.get_mut(place))
    {
        *slot = record;
    }
    QuestList(XfsFile::V15(graph))
        .write(Layout::Pc)
        .expect("the graph writes")
}

fn record(kind: u8, bytes: Bytes) -> Property {
    Property {
        name: "Ang".into(),
        kind,
        attr: 0,
        bytes,
        disable: false,
        offset: 0,
        count: 0,
        setter: 0,
        setcount: 0,
    }
}

#[rstest]
#[case::a_type_with_no_reading(record(200, Bytes::Fixed(4)))]
#[case::an_undefined_type(record(0, Bytes::Fixed(4)))]
fn a_value_with_no_typed_reading_is_refused(#[case] record: Property) {
    let bytes = with_record(1, record);
    assert!(matches!(
        StartPos::read(&bytes, Layout::Pc),
        Err(Error::Invalid {
            what: "a property's values",
            ..
        })
    ));
}

#[rstest]
#[case::a_bool_for_a_vector(TypedValues::Bool(vec![true]))]
#[case::a_vector_of_three_floats(TypedValues::Floats(vec![vec![F32(1.0); 3]]))]
fn a_typed_value_not_of_its_record_s_type_is_refused(#[case] values: TypedValues) {
    let TypedClass::Instance {
        object, properties, ..
    } = position(2, [0.0; 3], 0.0)
    else {
        return;
    };
    let mut properties = properties;
    if let Some(first) = properties.first_mut() {
        *first = values;
    }
    let model = start_pos(vec![TypedClass::Instance {
        object,
        id: 2,
        properties,
    }]);
    assert!(model.write(Layout::Pc).is_err());
}
