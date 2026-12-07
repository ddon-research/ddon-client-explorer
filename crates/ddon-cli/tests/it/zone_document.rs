//! rZone's document: its contents pool and each layout element's extension, XFS graphs, in the
//! readable form a standalone XFS class's graph takes, an edited value written back, the
//! model's form still imported, and a value of the wrong type refused at its place.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::catalog::by_extension;
use ddon_client::core::Resource as _;
use ddon_client::document::{TextForm, export, import};
use ddon_client::xfs::{Bytes, Class, ObjectType, Property, Values, Xfs};
use ddon_client::zone::{LayoutElement, Shape, ShapeKind, Zone, ZoneData};
use ddon_client::{Layout, Text};
use rstest::rstest;
use serde_json::{Value, json};

/// The zone's model under its document's `data`.
const ZONE: &str = "/data/class/zone/V2016020100";

/// A graph of one object whose `u32` property holds `value`.
fn graph(value: u8) -> Xfs {
    Xfs {
        minor_version: 1,
        max_object_id: 1,
        reserved: 0,
        objects: vec![ObjectType {
            dti: 0x1234_5678,
            init: true,
            reserved: 0,
            properties: vec![Property {
                name: "mValue".into(),
                kind: 6,
                attr: 0,
                bytes: Bytes::Fixed(4),
                disable: false,
                offset: 0x10,
                count: 1,
                setter: 0,
                setcount: 0,
            }],
        }],
        root: Class::Instance {
            object: 0,
            id: 0,
            properties: vec![Values::Raw {
                count: 1,
                bytes: u32::from(value).to_le_bytes().to_vec(),
            }],
        },
    }
}

fn element(extend: Option<Xfs>) -> LayoutElement {
    LayoutElement {
        priority: -1,
        shape: Shape {
            decay: 0.5,
            is_native_data: 1,
            kind: ShapeKind::None,
        },
        contents_pool_id: 0,
        contents_pool_group_id: -1,
        is_enable: 1,
        index: 0,
        layout_group_index: 0,
        index_of_layout_group: 0,
        unique_id: 0,
        group_id: -1,
        extend,
    }
}

/// A zone whose contents pool holds `pool` and whose elements' extensions hold `extends`.
fn file(pool: u8, extends: &[Option<u8>]) -> Vec<u8> {
    Zone::V2016020100(ZoneData {
        broad_phase_mode: 0,
        category_name: Text::from("Zone"),
        category_dti_id: 0,
        category_attribute: 0,
        contents_list_num: 1,
        contents_pool: graph(pool),
        layout_elements: extends
            .iter()
            .map(|extend| element(extend.map(graph)))
            .collect(),
        groups: Vec::new(),
        grid: None,
        global_layout_indices: Vec::new(),
        unique_ids: Vec::new(),
    })
    .write(Layout::Pc)
    .expect("the zone writes")
}

fn document_of(bytes: &[u8]) -> Value {
    let format = by_extension("zon").expect("rZone is in the catalog");
    let exported = export(format, bytes, Layout::Pc, TextForm::Json, "unused").expect("exports");
    serde_json::from_slice(&exported.document).expect("the document is JSON")
}

fn imported(document: &Value) -> Result<Vec<u8>, String> {
    let text = serde_json::to_vec(document).map_err(|error| error.to_string())?;
    import(&text, TextForm::Json, None, |_| {
        Err(std::io::ErrorKind::NotFound.into())
    })
    .map(|imported| imported.bytes)
    .map_err(|error| error.to_string())
}

fn at<'a>(document: &'a mut Value, pointer: &str) -> &'a mut Value {
    document
        .pointer_mut(&format!("{ZONE}{pointer}"))
        .expect("the document holds the place")
}

#[rstest]
#[case::no_element(&[], &[])]
#[case::an_element_with_no_extension(&[None], &[])]
#[case::extensions(&[Some(8), None, Some(9)], &["/layout_elements/0/extend", "/layout_elements/2/extend"])]
fn a_zone_s_graphs_read_by_name_and_come_back(
    #[case] extends: &[Option<u8>],
    #[case] extensions: &[&str],
) {
    let bytes = file(7, extends);
    let mut document = document_of(&bytes);
    assert_eq!(imported(&document), Ok(bytes));
    assert_eq!(at(&mut document, "/contents_pool/root/mValue"), &json!(7));
    let values: Vec<Value> = extensions
        .iter()
        .map(|place| at(&mut document, &format!("{place}/root/mValue")).clone())
        .collect();
    let expected: Vec<Value> = extends.iter().flatten().map(|value| json!(value)).collect();
    assert_eq!(values, expected);
}

/// The edit sets `place`'s value; the file then holds `pool` and `extends`.
#[rstest]
#[case::the_contents_pool("/contents_pool", 8, 8, &[Some(5)])]
#[case::an_extension("/layout_elements/0/extend", 9, 7, &[Some(9)])]
fn an_edited_value_is_written_back(
    #[case] place: &str,
    #[case] value: u8,
    #[case] pool: u8,
    #[case] extends: &[Option<u8>],
) {
    let mut document = document_of(&file(7, &[Some(5)]));
    *at(&mut document, &format!("{place}/root/mValue")) = json!(value);
    assert_eq!(imported(&document), Ok(file(pool, extends)));
}

#[rstest]
#[case::the_contents_pool("/contents_pool")]
#[case::an_extension("/layout_elements/0/extend")]
fn the_model_s_form_of_a_graph_still_imports(#[case] place: &str) {
    let bytes = file(7, &[Some(8)]);
    let mut document = document_of(&bytes);
    let value = if place == "/contents_pool" { 7 } else { 8 };
    let model = serde_json::to_value(graph(value)).expect("the graph serializes");
    *at(&mut document, place) = model;
    assert_eq!(imported(&document), Ok(bytes));
}

#[rstest]
#[case::the_contents_pool("/contents_pool", "contents_pool")]
#[case::an_extension("/layout_elements/0/extend", "mValue")]
fn a_value_of_another_type_is_refused_at_its_place(#[case] place: &str, #[case] named: &str) {
    let mut document = document_of(&file(7, &[Some(8)]));
    *at(&mut document, &format!("{place}/root/mValue")) = json!("eight");
    let error = imported(&document).expect_err("a string is no u8");
    assert!(error.contains(named), "{error}");
}
