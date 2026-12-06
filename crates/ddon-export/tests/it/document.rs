//! A resource's document through the export's enricher: written, read back, and its schema.
#![expect(
    clippy::expect_used,
    reason = "the helper outside the test functions fails the test through expect"
)]

use ddon_client::ability_list::{Abilities, AbilityList};
use ddon_client::catalog;
use ddon_client::core::Resource;
use ddon_client::enrich::Enricher;
use ddon_client::{ClientBuild, Layout, Platform};
use ddon_export::document::{self, ClientEnricher, ClientReader, TextForm, Views};
use rstest::rstest;

fn bytes() -> Vec<u8> {
    AbilityList::V8(Abilities::default())
        .write(Layout::Pc)
        .expect("the list writes")
}

fn enricher() -> ClientEnricher {
    let read: ClientReader = Box::new(|_| None);
    Enricher::new(read, None)
}

const PC: ClientBuild = ClientBuild {
    platform: Platform::Pc,
    number: None,
};

#[rstest]
#[case::plain_json(TextForm::Json, false)]
#[case::plain_yaml(TextForm::Yaml, false)]
#[case::enriched_json(TextForm::Json, true)]
#[case::enriched_yaml(TextForm::Yaml, true)]
fn a_document_imports_as_the_file_it_was_exported_from(
    #[case] form: TextForm,
    #[case] enriched: bool,
) {
    let format = catalog::by_class(AbilityList::CLASS).expect("a class the schema reads");
    let enricher = enricher();
    let views = Views {
        enricher: enriched.then_some(&enricher),
        ..Views::default()
    };
    let exported =
        document::export_viewed(format, &bytes(), PC, form, "p", &views).expect("the list exports");
    assert_eq!((exported.named, exported.unnamed.len()), (0, 0));
    assert_eq!(exported.pixels, None);
    let imported = document::import(&exported.document, form, None, |_| {
        Err(std::io::Error::other("no pixels"))
    })
    .expect("the document imports");
    assert_eq!(
        (imported.class, imported.layout, imported.bytes),
        (AbilityList::CLASS, Layout::Pc, bytes())
    );
}

#[test]
fn a_plain_export_is_the_enriched_route_s_with_no_enricher() {
    let format = catalog::by_class(AbilityList::CLASS).expect("a class the schema reads");
    let plain = document::export(format, &bytes(), Layout::Pc, TextForm::Json, "p")
        .expect("the list exports");
    let viewed =
        document::export_viewed(format, &bytes(), PC, TextForm::Json, "p", &Views::default())
            .expect("the list exports");
    assert_eq!(plain.document, viewed.document);
}

#[rstest]
#[case::the_enriched_section("/properties/enriched")]
#[case::a_named_value_s_kind("/$defs/Named/properties/kind")]
fn a_class_s_schema_describes_the_enricher_s_names(#[case] pointer: &str) {
    let schemas = document::json_schemas();
    let schema = schemas
        .get(AbilityList::CLASS)
        .expect("the class has a schema");
    assert!(schema.pointer(pointer).is_some(), "{schema}");
}
