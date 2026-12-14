//! A resource's document with its values named from the client's files.
//!
//! The schema's document ([`ddon_client::document`]) with [`ClientEnricher`] as its enricher:
//! a document exported with one names each stage number and each quest, item, NPC, enemy, job,
//! area, spot or land id among its values ([`ddon_client::enrich::Named`]) as its enricher's
//! [`Placement`](ddon_client::document::Placement) says: in an `enriched` section keyed by the
//! value's place, which the import reads past, or as fields beside each value, in a document
//! the import refuses.

use ddon_client::catalog::ClassInfo;
use ddon_client::document::{self as plain, Plain};
pub use ddon_client::document::{DocumentError, Imported, TextForm, import};
use ddon_client::enrich::{Enricher, Unnamed};
use ddon_client::shader::Effect;
use ddon_client::{ClientBuild, Layout};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The client's files as an enricher reads them: by their path in the client folder.
pub type ClientEnricher = Enricher<ClientReader>;

/// A reader of the client's files by their path in the client folder, `None` for one it does
/// not have.
pub type ClientReader = Box<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

/// The views a document holds beside its values: an rMaterial's states named by an effect
/// file, and the values' names from the client's files.
pub type Views<'a> = plain::Views<'a, ClientEnricher>;

/// An exported file: the document, a texture's pixels for the sidecar file it names, how many
/// values enrichment named, and those it found no name for.
pub type Exported = plain::Exported<Unnamed>;

/// The document of `bytes`, a file of `format` in `layout`; a texture's pixels go to
/// `pixels_file`, a file name beside the document.
///
/// # Errors
///
/// [`DocumentError`] where the file does not read or the document does not write.
pub fn export(
    format: &ClassInfo,
    bytes: &[u8],
    layout: Layout,
    form: TextForm,
    pixels_file: &str,
) -> Result<Exported, DocumentError> {
    export_named(format, bytes, layout, form, pixels_file, None)
}

/// [`export`]'s document, with an rMaterial's states named by `effect` when there is one.
///
/// # Errors
///
/// As [`export`].
pub fn export_named(
    format: &ClassInfo,
    bytes: &[u8],
    layout: Layout,
    form: TextForm,
    pixels_file: &str,
    effect: Option<&Effect>,
) -> Result<Exported, DocumentError> {
    plain::export_named(format, bytes, layout, form, pixels_file, effect).map(named_nothing)
}

/// [`export`]'s document of a file of the client build `build`, with `views` beside its
/// values.
///
/// # Errors
///
/// As [`export`].
pub fn export_viewed(
    format: &ClassInfo,
    bytes: &[u8],
    build: ClientBuild,
    form: TextForm,
    pixels_file: &str,
    views: &Views<'_>,
) -> Result<Exported, DocumentError> {
    plain::export_viewed(format, bytes, build, form, pixels_file, views)
}

/// Every class's document schema, by class name, its `enriched` section of
/// [`ddon_client::enrich::Named`] values.
#[must_use]
pub fn json_schemas() -> BTreeMap<&'static str, Value> {
    static SCHEMAS: OnceLock<BTreeMap<&'static str, Value>> = OnceLock::new();
    SCHEMAS
        .get_or_init(plain::json_schemas::<ClientEnricher>)
        .clone()
}

/// A plain document's export as an enriched one's, which named nothing.
fn named_nothing(exported: plain::Exported<Plain>) -> Exported {
    Exported {
        document: exported.document,
        pixels: exported.pixels,
        named: exported.named,
        unnamed: Vec::new(),
    }
}
