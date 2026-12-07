//! A standalone XFS class's document in its readable form: each value type reads as itself, an
//! array as an array, a reference as its target's id, the ids left out where they follow the
//! write order and kept where they do not, a type with no reading kept raw, and the form of
//! the model still imported; each document imports back to the file's bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::catalog::by_extension;
use ddon_client::core::Resource as _;
use ddon_client::document::{TextForm, export, import};
use ddon_client::xfs::{
    Bytes, Class, ObjectType, Property, QuestList, Refusal, Values, Xfs, XfsFile, readability,
};
use rstest::rstest;
use serde_json::{Value, json};

/// `rTexture`'s DTI id, a class the table names.
const R_TEXTURE: u32 = 0x241f_5deb;

fn property(name: &str, kind: u8, bytes: Bytes) -> Property {
    Property {
        name: name.into(),
        kind,
        attr: 0,
        bytes,
        disable: false,
        offset: 0,
        count: 1,
        setter: 0,
        setcount: 0,
    }
}

fn raw(count: u32, bytes: &[u8]) -> Values {
    Values::Raw {
        count,
        bytes: bytes.to_vec(),
    }
}

/// A graph of one object of a type holding one property.
fn one(kind: u8, width: u16, values: Values) -> Xfs {
    Xfs {
        minor_version: 1,
        max_object_id: 1,
        reserved: 0,
        objects: vec![ObjectType {
            dti: R_TEXTURE,
            init: false,
            reserved: 0,
            properties: vec![property("v", kind, Bytes::Fixed(width))],
        }],
        root: Class::Instance {
            object: 0,
            id: 0,
            properties: vec![values],
        },
    }
}

/// A root of an unnamed type holding `mChild`, the children, and a child type holding a `u32`.
fn tree(children: Vec<Class>, max_object_id: u32) -> Xfs {
    Xfs {
        minor_version: 1,
        max_object_id,
        reserved: 0,
        objects: vec![
            ObjectType {
                dti: 0x1111_1111,
                init: false,
                reserved: 0,
                properties: vec![property("mChild", 1, Bytes::Pointer)],
            },
            ObjectType {
                dti: R_TEXTURE,
                init: false,
                reserved: 0,
                properties: vec![property("mValue", 6, Bytes::Fixed(4))],
            },
        ],
        root: Class::Instance {
            object: 0,
            id: 0,
            properties: vec![Values::Classes(children)],
        },
    }
}

fn child(id: u16, value: u32) -> Class {
    Class::Instance {
        object: 1,
        id,
        properties: vec![raw(1, &value.to_le_bytes())],
    }
}

fn file(graph: Xfs) -> Vec<u8> {
    QuestList(XfsFile::V15(graph))
        .write(Layout::Pc)
        .expect("the graph writes")
}

fn document_of(bytes: &[u8]) -> Value {
    let format = by_extension("qst").expect("rQuestList is in the catalog");
    let exported = export(format, bytes, Layout::Pc, TextForm::Json, "unused").expect("exports");
    serde_json::from_slice(&exported.document).expect("the document is JSON")
}

fn imported(document: &Value) -> Vec<u8> {
    let text = serde_json::to_vec(document).expect("the document writes");
    import(&text, TextForm::Json, None, |_| {
        Err(std::io::ErrorKind::NotFound.into())
    })
    .expect("the document imports")
    .bytes
}

/// The graph under the document's `data`.
fn graph_of(document: &mut Value) -> &mut Value {
    document["data"]["xfs"]
        .as_object_mut()
        .and_then(|classes| classes.values_mut().next())
        .map(|class| &mut class["V15"])
        .expect("the document holds a graph")
}

/// The document of `graph`'s file, which imports back to the same bytes.
fn round_trip(graph: Xfs) -> Value {
    let bytes = file(graph);
    let mut document = document_of(&bytes);
    assert_eq!(imported(&document), bytes);
    graph_of(&mut document).clone()
}

#[rstest]
#[case::bool_true(3, 1, &[1], json!(true))]
#[case::bool_false(3, 1, &[0], json!(false))]
#[case::u8(4, 1, &[0xff], json!(255))]
#[case::u16(5, 2, &[0x34, 0x12], json!(0x1234))]
#[case::u32(6, 4, &[1, 0, 0, 0x80], json!(0x8000_0001_u32))]
#[case::u64(7, 8, &[0xff; 8], json!(u64::MAX))]
#[case::s8(8, 1, &[0xff], json!(-1))]
#[case::s16(9, 2, &[0x00, 0x80], json!(i16::MIN))]
#[case::s32(10, 4, &[0xfe, 0xff, 0xff, 0xff], json!(-2))]
#[case::s64(11, 8, &[0, 0, 0, 0, 0, 0, 0, 0x80], json!(i64::MIN))]
#[case::f32(12, 4, &0.1_f32.to_le_bytes(), json!(0.1))]
#[case::f32_negative_zero(12, 4, &(-0.0_f32).to_le_bytes(), json!(-0.0))]
#[case::f32_nan(12, 4, &[1, 0, 0xc0, 0x7f], json!("nan:0x7fc00001"))]
#[case::f64(13, 8, &1.5_f64.to_le_bytes(), json!(1.5))]
#[case::color(15, 4, &[0x44, 0x33, 0x22, 0x11], json!("#11223344"))]
#[case::vector3(20, 16, &floats(&[1.0, 2.0, 3.0, 0.0]), json!([1.0, 2.0, 3.0, 0.0]))]
#[case::float3(35, 12, &floats(&[1.0, -2.5, 0.5]), json!([1.0, -2.5, 0.5]))]
#[case::vector2(64, 8, &floats(&[0.25, 4.0]), json!([0.25, 4.0]))]
#[case::matrix33(65, 48, &floats(&[1.5; 12]), json!(([1.5; 12])))]
#[case::matrix(19, 64, &floats(&[-2.0; 16]), json!(([-2.0; 16])))]
fn a_value_reads_as_its_type(
    #[case] kind: u8,
    #[case] width: u16,
    #[case] bytes: &[u8],
    #[case] expected: Value,
) {
    let graph = round_trip(one(kind, width, raw(1, bytes)));
    assert_eq!(graph["root"]["v"], expected);
    assert_eq!(graph["root"]["$class"], "rTexture");
}

fn floats(values: &[f32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

#[rstest]
#[case::none(0, &[], json!([]))]
#[case::many(3, &[1, 0, 2, 0, 3, 0], json!([1, 2, 3]))]
fn a_count_other_than_one_is_an_array(
    #[case] count: u32,
    #[case] bytes: &[u8],
    #[case] expected: Value,
) {
    assert_eq!(
        round_trip(one(5, 2, raw(count, bytes)))["root"]["v"],
        expected
    );
}

#[test]
fn a_vector_array_is_an_array_of_vectors() {
    let graph = round_trip(one(64, 8, raw(2, &floats(&[1.0, 2.0, 3.0, 4.0]))));
    assert_eq!(graph["root"]["v"], json!([[1.0, 2.0], [3.0, 4.0]]));
}

/// A value with no reading here, or whose record's width is not its type's, or that does not
/// come back as written, stays raw with its type.
#[rstest]
#[case::aabb_of_another_size(47, 16, raw(1, &[0; 16]), json!({"$raw": {"type": 47, "count": 1, "bytes": ([0; 16])}}))]
#[case::hermite_curve_of_another_size(57, 32, raw(1, &[0; 32]), json!({"$raw": {"type": 57, "count": 1, "bytes": ([0; 32])}}))]
#[case::rect(18, 16, raw(1, &[7; 16]), json!({"$raw": {"type": 18, "count": 1, "bytes": ([7; 16])}}))]
#[case::wrong_width(6, 2, raw(1, &[1, 2]), json!({"$raw": {"type": 6, "count": 1, "bytes": [1, 2]}}))]
#[case::bool_of_two(3, 1, raw(1, &[2]), json!({"$raw": {"type": 3, "count": 1, "bytes": [2]}}))]
fn an_unread_value_stays_raw(
    #[case] kind: u8,
    #[case] width: u16,
    #[case] values: Values,
    #[case] expected: Value,
) {
    assert_eq!(round_trip(one(kind, width, values))["root"]["v"], expected);
}

#[test]
fn ids_in_the_write_order_are_left_out_but_a_reference_s_target() {
    let graph = round_trip(tree(
        vec![
            child(1, 7),
            Class::Reference { object: 1, id: 1 },
            child(2, 8),
            Class::Null { inst: false, id: 0 },
        ],
        3,
    ));
    assert_eq!(graph.get("max_object_id"), None);
    assert_eq!(
        graph["root"],
        json!({
            "$class": "0x11111111",
            "mChild": [
                {"$class": "rTexture", "$id": 1, "mValue": 7},
                {"$ref": 1},
                {"$class": "rTexture", "mValue": 8},
                null,
            ],
        })
    );
}

#[rstest]
#[case::out_of_order(vec![child(2, 7), child(1, 8)], 3)]
#[case::past_the_last(vec![child(1, 7)], 5)]
fn ids_out_of_the_write_order_are_kept(#[case] children: Vec<Class>, #[case] max: u32) {
    let graph = round_trip(tree(children, max));
    assert_eq!(graph["max_object_id"], max);
    assert_eq!(graph["root"]["$id"], 0);
    assert!(graph["root"]["mChild"].is_array() || graph["root"]["mChild"]["$id"].is_number());
}

#[test]
fn the_form_of_the_model_still_imports() {
    let built = tree(vec![child(1, 7), Class::Reference { object: 1, id: 1 }], 2);
    let bytes = file(built.clone());
    let mut document = document_of(&bytes);
    let graph = graph_of(&mut document);
    graph["root"] = serde_json::to_value(&built.root).expect("the model writes");
    graph["max_object_id"] = json!(2);
    assert_eq!(graph["root"]["instance"]["id"], 0);
    assert_eq!(imported(&document), bytes);
}

#[rstest]
#[case::unknown_property(json!({"$class": "rTexture", "v": 1, "w": 2}), "has no property")]
#[case::unknown_class(json!({"$class": "rModel", "v": 1}), "no type of the graph")]
#[case::value_past_its_width(json!({"$class": "rTexture", "v": 0x1_0000}), "past 2 bytes")]
#[case::id_out_of_place(json!({"$class": "rTexture", "$id": 4, "v": 1}), "not the object's place")]
fn a_readable_document_the_file_cannot_hold_is_refused(#[case] root: Value, #[case] why: &str) {
    let mut document = document_of(&file(one(5, 2, raw(1, &[1, 0]))));
    graph_of(&mut document)["root"] = root;
    let text = serde_json::to_vec(&document).expect("the document writes");
    let error = import(&text, TextForm::Json, None, |_| {
        Err(std::io::ErrorKind::NotFound.into())
    })
    .err()
    .expect("the import refuses");
    assert!(error.to_string().contains(why), "{error}");
}

#[test]
fn a_reference_may_name_an_object_after_it() {
    let graph = round_trip(tree(
        vec![
            Class::Reference { object: 1, id: 2 },
            child(1, 7),
            child(2, 8),
        ],
        3,
    ));
    assert_eq!(
        graph["root"]["mChild"],
        json!([
            {"$ref": 2},
            {"$class": "rTexture", "mValue": 7},
            {"$class": "rTexture", "$id": 2, "mValue": 8},
        ])
    );
}

/// A property name that is not UTF-8, or starts with `$`, is keyed by its bytes.
#[rstest]
#[case::not_utf8(Text::Bytes(vec![0x96, 0xbc]), "$bytes:96bc")]
#[case::a_dollar(Text::from("$x"), "$bytes:2478")]
fn a_name_the_keys_cannot_hold_is_keyed_by_its_bytes(#[case] name: Text, #[case] key: &str) {
    let mut graph = one(4, 1, raw(1, &[9]));
    graph.objects[0].properties[0].name = name;
    assert_eq!(round_trip(graph)["root"][key], 9);
}

/// What a graph's documents keep: raw values by type (every one of a graph that keeps its
/// model's form), and why a graph keeps its model's form.
#[rstest]
#[case::read(one(6, 4, raw(1, &[1, 0, 0, 0])), &[], None)]
#[case::a_raw_value(one(18, 16, raw(1, &[0; 16])), &[(18, 1)], None)]
#[case::two_types_of_one_class(
    Xfs { objects: vec![one(6, 4, raw(0, &[])).objects[0].clone(); 2], ..one(6, 4, raw(1, &[1, 0, 0, 0])) },
    &[(6, 1)],
    Some(Refusal::SharedClass)
)]
#[case::a_reference_to_no_object(
    tree(vec![Class::Reference { object: 1, id: 9 }], 1),
    &[],
    Some(Refusal::NoTarget)
)]
#[case::a_reference_of_another_type(
    tree(vec![child(1, 7), Class::Reference { object: 0, id: 1 }], 2),
    &[(6, 1)],
    Some(Refusal::TargetType)
)]
#[case::two_objects_of_one_id(tree(vec![child(1, 7), child(1, 8)], 2), &[(6, 2)], Some(Refusal::SharedId))]
fn a_graph_s_readability(
    #[case] graph: Xfs,
    #[case] raw: &[(u8, usize)],
    #[case] refused: Option<Refusal>,
) {
    let found = readability(&graph);
    assert_eq!(found.raw.into_iter().collect::<Vec<_>>(), raw);
    assert_eq!(found.refused, refused);
    let bytes = file(graph);
    assert_eq!(imported(&document_of(&bytes)), bytes);
}

/// The floats `0.0`, `1.0`, … `count - 1` as a value's bytes.
fn counting(count: u16) -> Vec<u8> {
    (0..count)
        .flat_map(|at| f32::from(at).to_le_bytes())
        .collect()
}

/// A struct value reads as its named fields, each padding word a field of its own, and writes
/// back as its bytes.
#[rstest]
#[case::aabb(47, 32, json!({"minpos": [0.0, 1.0, 2.0], "minpos_pad": 3.0, "maxpos": [4.0, 5.0, 6.0], "maxpos_pad": 7.0}))]
#[case::sphere(45, 16, json!({"pos": [0.0, 1.0, 2.0], "r": 3.0}))]
#[case::cylinder(49, 48, json!({"p0": [0.0, 1.0, 2.0], "p0_pad": 3.0, "p1": [4.0, 5.0, 6.0], "p1_pad": 7.0, "r": 8.0, "tail_pad": [9.0, 10.0, 11.0]}))]
#[case::obb(48, 80, json!({
    "coord": [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0],
    "extent": [16.0, 17.0, 18.0],
    "extent_pad": 19.0,
}))]
#[case::hermite_curve(57, 64, json!({
    "x": [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
    "y": [8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0],
}))]
#[case::quaternion(22, 16, json!({"x": 0.0, "y": 1.0, "z": 2.0, "w": 3.0}))]
fn a_struct_reads_as_its_fields(#[case] kind: u8, #[case] width: u16, #[case] expected: Value) {
    let graph = round_trip(one(kind, width, raw(1, &counting(width / 4))));
    assert_eq!(graph["root"]["v"], expected);
}

#[test]
fn a_struct_s_non_zero_padding_comes_back() {
    let mut bytes = counting(8);
    bytes[12..16].copy_from_slice(&[0xff; 4]);
    let graph = round_trip(one(47, 32, raw(1, &bytes)));
    assert_eq!(graph["root"]["v"]["minpos_pad"], "nan:0xffffffff");
}

/// A graph of one object whose type holds `v` twice, of `kinds`, each a 4-byte value.
fn twice(kinds: [u8; 2], values: [u32; 2]) -> Xfs {
    let mut graph = one(kinds[0], 4, raw(1, &values[0].to_le_bytes()));
    let second = Property {
        kind: kinds[1],
        ..graph.objects[0].properties[0].clone()
    };
    graph.objects[0].properties.push(second);
    if let Class::Instance { properties, .. } = &mut graph.root {
        properties.push(raw(1, &values[1].to_le_bytes()));
    }
    graph
}

#[test]
fn a_name_two_properties_share_holds_their_values_in_order() {
    let graph = round_trip(twice([6, 6], [1, 2]));
    assert_eq!(graph["root"]["v"], json!([1, 2]));
}

#[test]
fn an_edited_value_of_a_shared_name_is_written_at_its_place() {
    let mut document = document_of(&file(twice([6, 6], [1, 2])));
    graph_of(&mut document)["root"]["v"][1] = json!(5);
    let edited = imported(&document);
    assert_eq!(edited, file(twice([6, 6], [1, 5])));
}

#[rstest]
#[case::one_more(json!([1, 2, 3]))]
#[case::one_fewer(json!([1]))]
#[case::not_a_list(json!(1))]
fn a_shared_name_s_list_keeps_its_length(#[case] list: Value) {
    let mut document = document_of(&file(twice([6, 6], [1, 2])));
    graph_of(&mut document)["root"]["v"] = list;
    let text = serde_json::to_vec(&document).expect("the document writes");
    let error = import(&text, TextForm::Json, None, |_| {
        Err(std::io::ErrorKind::NotFound.into())
    })
    .err()
    .expect("the import refuses");
    assert!(error.to_string().contains("holds `v` 2 times"), "{error}");
}

#[test]
fn a_name_shared_by_two_types_keeps_the_model_s_form() {
    let graph = twice([6, 10], [1, 2]);
    assert_eq!(readability(&graph).refused, Some(Refusal::SharedKey));
    assert!(round_trip(graph)["root"].get("instance").is_some());
}
