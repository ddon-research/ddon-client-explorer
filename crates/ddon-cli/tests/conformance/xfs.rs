//! The XFS graphs' documents: every entry of the client's archives of a standalone XFS class
//! or of rZone, whose model holds graphs of its own, exported as a document and imported back,
//! byte for byte, with the values each class's documents still hold as raw bytes counted.

use crate::support::rom;
use ddon_client::Layout;
use ddon_client::catalog::{ClassInfo, by_extension};
use ddon_client::container::{Archive, Cipher};
use ddon_client::core::Family;
use ddon_client::document::{TextForm, export, import};
use ddon_client::dti::extension_of;
use ddon_client_fs::archive_paths;
use rayon::prelude::*;
use serde_json::Value;
use std::collections::BTreeMap;

/// The class whose model holds XFS graphs of its own.
const ZONE: &str = "rZone";

/// What one class's files gave: how many, how many came back byte for byte, and how many
/// values their documents hold as raw bytes.
#[derive(Default)]
struct Tally {
    files: usize,
    identical: usize,
    raw: usize,
    /// The documents whose graph keeps the form of its model.
    model_form: usize,
    /// The readable documents that keep every object's id.
    ids_kept: usize,
}

/// What one document holds.
#[derive(Default)]
struct Held {
    raw: usize,
    model_form: bool,
    ids_kept: bool,
}

/// One entry's outcome: its class, and its raw values or why it did not come back.
type Outcome = (&'static str, Result<Held, String>);

#[test]
#[ignore = "milestone: every XFS entry of every archive"]
fn every_xfs_file_comes_back_from_its_document() {
    let Some(rom) = rom() else {
        return;
    };
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let archives = archive_paths(&rom).expect("the folder lists");
    let outcomes: Vec<Outcome> = archives
        .par_iter()
        .flat_map_iter(|relative| {
            let bytes = std::fs::read(rom.join(relative)).expect("the archive reads");
            let Ok(Archive::Resources(archive)) = Archive::read(&bytes, &cipher) else {
                return Vec::new();
            };
            archive
                .entries
                .iter()
                .filter_map(|entry| {
                    let format = by_extension(&extension_of(entry.info().type_id))?;
                    (format.family == Family::Xfs || format.class == ZONE).then_some((entry, format))
                })
                .map(|(entry, format)| {
                    let name = format!("{}:{}", relative.display(), entry.info().path_text());
                    let outcome = entry
                        .inflate()
                        .map_err(|error| error.to_string())
                        .and_then(|inflated| round_trip(format, &inflated.data))
                        .map_err(|error| format!("{name}: {error}"));
                    (format.class, outcome)
                })
                .collect()
        })
        .collect();
    let mut classes: BTreeMap<&str, Tally> = BTreeMap::new();
    let mut failures = Vec::new();
    for (class, outcome) in outcomes {
        let tally = classes.entry(class).or_default();
        tally.files += 1;
        match outcome {
            Ok(held) => {
                tally.identical += 1;
                tally.raw += held.raw;
                tally.model_form += usize::from(held.model_form);
                tally.ids_kept += usize::from(held.ids_kept);
            }
            Err(error) => failures.push(error),
        }
    }
    for (class, tally) in &classes {
        eprintln!(
            "conformance: XFS document {class}: files {} identical {} raw values {} model form {} ids kept {}",
            tally.files, tally.identical, tally.raw, tally.model_form, tally.ids_kept
        );
    }
    for failure in failures.iter().take(20) {
        eprintln!("conformance: XFS document refused: {failure}");
    }
    assert!(classes.len() >= 21, "{} XFS classes", classes.len());
    assert!(failures.is_empty(), "{} files did not come back", failures.len());
}

/// The values a document holds as raw bytes: each `raw` (or `$raw`) object in it.
fn raw_values(value: &Value) -> usize {
    match value {
        Value::Array(values) => values.iter().map(raw_values).sum(),
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| {
                let raw = usize::from(matches!(key.as_str(), "raw" | "$raw") && value.is_object());
                raw + raw_values(value)
            })
            .sum(),
        _ => 0,
    }
}

/// A file of `format` exported as a JSON document and imported back: its raw values, or why
/// it did not come back byte for byte.
fn round_trip(format: &ClassInfo, bytes: &[u8]) -> Result<Held, String> {
    let exported = export(format, bytes, Layout::Pc, TextForm::Json, "unused")
        .map_err(|error| format!("export: {error}"))?;
    let document: Value =
        serde_json::from_slice(&exported.document).map_err(|error| error.to_string())?;
    let imported = import(&exported.document, TextForm::Json, None, |_| {
        Err(std::io::ErrorKind::NotFound.into())
    })
    .map_err(|error| format!("import: {error}"))?;
    if imported.bytes == bytes {
        let graph = document["data"]["xfs"]
            .as_object()
            .and_then(|classes| classes.values().next())
            .map(|class| &class["V15"]);
        let root = graph.map(|graph| &graph["root"]);
        let model_form = root.is_some_and(|root| root.get("instance").is_some() || root.get("null").is_some());
        Ok(Held {
            raw: raw_values(&document),
            model_form,
            ids_kept: !model_form && graph.is_some_and(|graph| graph.get("max_object_id").is_some()),
        })
    } else {
        Err("the imported file differs".to_owned())
    }
}
