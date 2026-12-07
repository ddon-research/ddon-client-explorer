//! The edit ledger over document schemas: each byte field's kind, a class editable when none
//! is opaque, and the count line.

use ddon_export::edit_ledger::{ByteField, ClassLedger, Edit, count_line, ledger};
use rstest::rstest;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The route the tests' one command serves.
const SERVED: &str = "model import";

/// A document schema whose `data` is an object with `properties`, and `definitions` beside.
fn schema(properties: &Value, definitions: &Value) -> Value {
    json!({
        "properties": {
            "class": { "const": "rTest" },
            "data": { "type": "object", "properties": properties },
        },
        "$defs": definitions,
    })
}

fn base64() -> Value {
    json!({ "type": "string", "contentEncoding": "base64" })
}

fn with_edit(edit: &Value) -> Value {
    let mut bytes = base64();
    if let Some(object) = bytes.as_object_mut() {
        object.insert("x-edit".to_owned(), edit.clone());
    }
    bytes
}

fn payload(route: &str) -> Edit {
    Edit::Payload {
        route: route.to_owned(),
    }
}

fn field(path: &str, edit: Edit) -> ByteField {
    ByteField {
        path: path.to_owned(),
        edit,
    }
}

fn ledger_of(schema: Value) -> ClassLedger {
    let schemas = BTreeMap::from([("rTest", schema)]);
    let mut ledgers = ledger(&schemas, &|route| route == SERVED);
    ledgers.remove(0)
}

#[rstest]
#[case::no_byte_field(
    schema(&json!({ "count": { "type": "integer", "format": "uint32" } }), &json!({})),
    true,
    vec![],
)]
#[case::payload_with_a_route(
    schema(&json!({ "vertices": with_edit(&json!({ "kind": "payload", "route": SERVED })) }), &json!({})),
    true,
    vec![field("data.vertices", payload(SERVED))],
)]
#[case::payload_for_one_case_of_a_shared_field(
    schema(&json!({ "data": with_edit(&json!({ "kind": "payload", "route": SERVED, "only": "data" })) }), &json!({})),
    false,
    vec![field("data.data", Edit::Opaque)],
)]
#[case::payload_whose_route_no_command_serves(
    schema(&json!({ "vertices": with_edit(&json!({ "kind": "payload", "route": "nothing here" })) }), &json!({})),
    false,
    vec![field("data.vertices", Edit::Opaque)],
)]
#[case::derived(
    schema(&json!({ "checksum": with_edit(&json!({ "kind": "derived" })) }), &json!({})),
    true,
    vec![field("data.checksum", Edit::Derived)],
)]
#[case::by_files(
    schema(&json!({ "raw": with_edit(&json!({ "kind": "by-files" })) }), &json!({})),
    false,
    vec![field("data.raw", Edit::ByFiles)],
)]
#[case::by_files_beside_an_opaque_field(
    schema(&json!({ "raw": with_edit(&json!({ "kind": "by-files" })), "params": base64() }), &json!({})),
    false,
    vec![field("data.params", Edit::Opaque), field("data.raw", Edit::ByFiles)],
)]
#[case::opaque(
    schema(&json!({ "params": base64() }), &json!({})),
    false,
    vec![field("data.params", Edit::Opaque)],
)]
#[case::opaque_and_payload(
    schema(
        &json!({
            "params": base64(),
            "vertices": with_edit(&json!({ "kind": "payload", "route": SERVED })),
        }),
        &json!({}),
    ),
    false,
    vec![field("data.params", Edit::Opaque), field("data.vertices", payload(SERVED))],
)]
#[case::uint8_array_is_bytes(
    schema(
        &json!({ "fill": { "type": "array", "items": { "type": "integer", "format": "uint8" } } }),
        &json!({}),
    ),
    false,
    vec![field("data.fill", Edit::Opaque)],
)]
#[case::keyword_of_another_shape_is_opaque(
    schema(&json!({ "vertices": with_edit(&json!({ "kind": "payload" })) }), &json!({})),
    false,
    vec![field("data.vertices", Edit::Opaque)],
)]
#[case::edit_on_a_reference_reaches_its_definition(
    schema(
        &json!({ "keys": { "$ref": "#/$defs/Payload", "x-edit": { "kind": "payload", "route": SERVED } } }),
        &json!({ "Payload": base64() }),
    ),
    true,
    vec![field("data.keys", payload(SERVED))],
)]
#[case::array_items(
    schema(&json!({ "programs": { "type": "array", "items": { "$ref": "#/$defs/Program" } } }),
        &json!({ "Program": { "type": "object", "properties": { "code": base64() } } })),
    false,
    vec![field("data.programs[].code", Edit::Opaque)],
)]
#[case::text_is_left_out(
    schema(
        &json!({ "name": { "$ref": "#/$defs/Text" } }),
        &json!({ "Text": { "anyOf": [
            { "type": "string" },
            { "type": "array", "items": { "type": "integer", "format": "uint8" } },
        ] } }),
    ),
    true,
    vec![],
)]
#[case::unknown_version_is_left_out(
    schema(
        &json!({ "version": { "oneOf": [
            { "type": "object", "properties": { "V1": { "type": "object", "properties": { "count": { "type": "integer" } } } } },
            { "type": "object", "properties": { "Unknown": { "type": "object", "properties": { "bytes": base64() } } } },
        ] } }),
        &json!({}),
    ),
    true,
    vec![],
)]
#[case::recursive_definition_ends(
    schema(
        &json!({ "root": { "$ref": "#/$defs/Node" } }),
        &json!({ "Node": { "type": "object", "properties": {
            "children": { "type": "array", "items": { "$ref": "#/$defs/Node" } },
            "raw": base64(),
        } } }),
    ),
    false,
    vec![field("data.root.raw", Edit::Opaque)],
)]
fn each_byte_field_gets_its_kind(
    #[case] schema: Value,
    #[case] editable: bool,
    #[case] fields: Vec<ByteField>,
) {
    let ledger = ledger_of(schema);
    assert_eq!(ledger.class, "rTest");
    assert_eq!(ledger.fields, fields);
    assert_eq!(ledger.editable, editable);
    assert_eq!(
        ledger.by_files,
        ledger.fields.iter().all(|field| field.edit != Edit::Opaque)
            && ledger
                .fields
                .iter()
                .any(|field| field.edit == Edit::ByFiles)
    );
}

#[rstest]
#[case::none(&[], "classes editable 0 of 0")]
#[case::one_editable(&[(true, false)], "classes editable 1 of 1")]
#[case::one_not(&[(false, false)], "classes editable 0 of 1")]
#[case::many(&[(true, false), (false, false), (true, false)], "classes editable 2 of 3")]
#[case::by_files(&[(true, false), (false, true)], "classes editable 1 of 2; by files 1")]
fn the_count_line_counts_the_editable_classes(
    #[case] editable: &[(bool, bool)],
    #[case] line: &str,
) {
    let ledgers: Vec<ClassLedger> = editable
        .iter()
        .map(|&(editable, by_files)| ClassLedger {
            class: "rTest".to_owned(),
            editable,
            by_files,
            fields: Vec::new(),
        })
        .collect();
    let all: Vec<&ClassLedger> = ledgers.iter().collect();
    assert_eq!(count_line(&all), line);
}
