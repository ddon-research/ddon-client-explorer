//! A document exported with enrichment: each stage number a client folder's stage list and
//! stage names name is named in `enriched` beside the values, a number with no entry is left
//! out and reported, and the import ignores the section, so the file comes back byte for byte.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::document::{self, ClientEnricher, TextForm, Views};
use ddon_client::core::Resource;
use ddon_client::enrich::{Enricher, NameKind, STAGE_LIST, STAGE_NAMES, Translation, Unnamed};
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::stage_list::{Info, StageList, Stages};
use ddon_client::tbl2::types::List;
use ddon_client::{ClientBuild, Layout, Platform, Text, catalog};

/// The build the synthetic files are of: the Windows client, no number.
const PC: ClientBuild = ClientBuild {
    platform: Platform::Pc,
    number: None,
};
use rstest::rstest;
use serde_json::Value;
use std::collections::BTreeMap;

/// A stage list whose records hold `numbers`, each named by message `index + 1`.
fn stage_list(numbers: &[u32]) -> Vec<u8> {
    let stages = numbers
        .iter()
        .zip(1..)
        .map(|(&stage_no, message_id)| Info {
            stage_no,
            message_id,
            ..Info::default()
        })
        .collect();
    StageList::V34(Stages {
        stages: List(stages),
    })
    .write(Layout::Pc)
    .expect("writes")
}

/// The stage names: message 0 unused, then one name per stage of [`STAGES`].
fn stage_names() -> Vec<u8> {
    let messages = ["", "Lestania", "The White Dragon Temple"];
    GuiMessage::V10302(Package {
        language_id: 1,
        update_time: 0,
        package_name: Text::from("stage_list"),
        indices: vec![],
        hash_table: None,
        messages: messages.into_iter().map(Text::from).collect(),
    })
    .write(Layout::Pc)
    .expect("writes")
}

/// The stages the client folder's list names.
const STAGES: [u32; 2] = [200, 1];

/// A client folder holding the stage list and its names.
fn enricher(translation: Option<Translation>) -> ClientEnricher {
    let files = BTreeMap::from([
        (STAGE_LIST.to_owned(), stage_list(&STAGES)),
        (STAGE_NAMES.to_owned(), stage_names()),
    ]);
    Enricher::new(Box::new(move |path| files.get(path).cloned()), translation)
}

/// The exported document of a stage list holding `numbers`, through `views`, as JSON, and the
/// values it left unnamed.
fn export(numbers: &[u32], views: &Views<'_>) -> (Value, Vec<Unnamed>, Vec<u8>) {
    let format = catalog::by_class("rStageList").expect("a class the schema reads");
    let bytes = stage_list(numbers);
    let exported = document::export_viewed(
        format,
        &bytes,
        PC,
        TextForm::Json,
        "s.pixels",
        views,
    )
    .expect("exports");
    let json = serde_json::from_slice(&exported.document).expect("JSON");
    (json, exported.unnamed, exported.document)
}

/// The place of record `index`'s stage number in a stage list's document.
fn place(index: usize) -> String {
    format!("data.class.stage_list.V34.stages[{index}].stage_no")
}

#[rstest]
#[case::without_enrichment(false, &[200], &[], &[])]
#[case::a_known_stage(true, &[200], &[(0, "Lestania", 1)], &[])]
#[case::two_known_stages(true, &[1, 200], &[(0, "The White Dragon Temple", 2), (1, "Lestania", 1)], &[])]
#[case::a_stage_with_no_entry(true, &[7], &[], &[(0, 7)])]
#[case::a_known_stage_and_one_without(true, &[200, 7], &[(0, "Lestania", 1)], &[(1, 7)])]
fn a_stage_number_is_named_from_the_stage_list(
    #[case] enriched: bool,
    #[case] numbers: &[u32],
    #[case] names: &[(usize, &str, u32)],
    #[case] unnamed: &[(usize, i128)],
) {
    let enricher = enricher(None);
    let views = Views {
        effect: None,
        enricher: enriched.then_some(&enricher),
        file: None,
    };
    let (json, left, _) = export(numbers, &views);
    let expected: BTreeMap<String, Value> = names
        .iter()
        .map(|&(index, name, message)| {
            let named = serde_json::json!({
                "kind": "stage",
                "name": name,
                "gmd": STAGE_NAMES,
                "message": message,
            });
            (place(index), named)
        })
        .collect();
    let found: BTreeMap<String, Value> = json
        .get("enriched")
        .and_then(Value::as_object)
        .map_or_default(|section| {
            section
                .clone()
                .into_iter()
                .filter(|(place, _)| place.ends_with(".stage_no"))
                .collect()
        });
    assert_eq!(found, expected);
    // The list's own message ids are named beside its stage numbers.
    assert_eq!(json.get("enriched").is_some(), enriched);
    let left: Vec<(String, NameKind, i128)> = left
        .into_iter()
        .map(|value| (value.path, value.kind, value.value))
        .collect();
    let expected_left: Vec<(String, NameKind, i128)> = unnamed
        .iter()
        .map(|&(index, value)| (place(index), NameKind::Stage, value))
        .collect();
    assert_eq!(left, expected_left);
}

#[test]
fn a_name_gains_the_translation_s_text() {
    let csv = "#Index,Key,MsgJp,MsgEn,GmdPath,ArcPath,ArcName,ReadIndex\n\
        0,STAGE_NAME_1,\"レスタニア\",Lestania,ui\\00_message\\common\\stage_list.gmd,\\ui\\gui_cmn.arc,gui_cmn.arc,1\n";
    let translation = Translation::read(csv.as_bytes()).expect("reads");
    let enricher = enricher(Some(translation));
    let views = Views {
        effect: None,
        enricher: Some(&enricher),
        file: None,
    };
    let (json, _, _) = export(&[200], &views);
    let named = &json["enriched"][place(0)];
    assert_eq!(
        (&named["japanese"], &named["english"]),
        (&Value::from("レスタニア"), &Value::from("Lestania"))
    );
}

#[rstest]
#[case::json(TextForm::Json)]
#[case::yaml(TextForm::Yaml)]
fn an_enriched_document_imports_as_the_plain_one(#[case] form: TextForm) {
    let format = catalog::by_class("rStageList").expect("a class the schema reads");
    let bytes = stage_list(&[200, 7]);
    let enricher = enricher(None);
    let views = Views {
        effect: None,
        enricher: Some(&enricher),
        file: None,
    };
    let enriched = document::export_viewed(format, &bytes, PC, form, "s.pixels", &views)
        .expect("exports");
    let plain = document::export_viewed(
        format,
        &bytes,
        PC,
        form,
        "s.pixels",
        &Views::default(),
    )
    .expect("exports");
    assert_ne!(enriched.document, plain.document);
    let unused = |_: &str| Err(std::io::Error::other("no pixels"));
    let from_enriched = document::import(&enriched.document, form, None, unused).expect("imports");
    let from_plain = document::import(&plain.document, form, None, unused).expect("imports");
    assert_eq!(from_enriched.bytes, bytes);
    assert_eq!(from_plain.bytes, bytes);
}

#[test]
fn a_refused_value_is_named_at_the_place_the_section_keys() {
    let format = catalog::by_class("rStageList").expect("a class the schema reads");
    let bytes = stage_list(&[200]);
    let enricher = enricher(None);
    let views = Views {
        effect: None,
        enricher: Some(&enricher),
        file: None,
    };
    let (json, _, _) = export(&[200], &views);
    let key = json["enriched"]
        .as_object()
        .and_then(|section| {
            section
                .keys()
                .find(|key| key.ends_with(".stage_no"))
                .cloned()
        })
        .expect("a named stage number");
    let document = document::export_viewed(format, &bytes, PC, TextForm::Json, "s", &views)
        .expect("exports")
        .document;
    let text = String::from_utf8(document).expect("UTF-8");
    let spoiled = text.replacen("\"stage_no\": 200", "\"stage_no\": \"200\"", 1);
    let refused = document::import(spoiled.as_bytes(), TextForm::Json, None, |_| {
        Err(std::io::Error::other("no pixels"))
    });
    let error = refused.err().map_or_default(|error| error.to_string());
    assert!(error.contains(&format!("{key}:")), "{error} names {key}");
}
