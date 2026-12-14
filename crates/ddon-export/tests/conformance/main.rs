//! Conformance of the exports: every loose file imports back from its JSON and YAML
//! export, and each family's files export and import on the real client folder `DDON_CLIENT_DIR` names (its
//! `nativePC/rom`). Each family's own checks are in its module. Without the folder each test
//! reports `unavailable` and checks nothing.
//!
//! A test that walks the folder's files is a milestone row, `#[ignore = "milestone: …"]` with
//! what it walks: it runs only when the whole suite does. The other rows read named files.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

/// What the families share, from the test kit.
mod support {
    pub(crate) use ddon_client_test::conformance::*;
}

/// The families, each a module of its own.
macro_rules! families {
    ($($family:ident),* $(,)?) => {
        $(mod $family;)*
    };
}

families!(
    camera,
    collision,
    font_export,
    framed,
    gui,
    material_blend,
    model_gltf,
    motion,
    motion_relayout,
    npc,
    scheduler,
    stage,
    texture_paths,
);

#[cfg(feature = "shader")]
mod shader;

use ddon_client::Layout;
use ddon_client::catalog::ClassInfo;
use ddon_export::document::{self, TextForm};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use support::{format_of, shown, walked};

#[test]
#[ignore = "milestone: every loose file, through JSON and YAML"]
fn every_loose_file_imports_back_from_its_json_and_yaml_export() {
    use support::rayon::prelude::*;
    let Some((rom, paths)) = walked() else {
        return;
    };
    let files: Vec<(&PathBuf, &ClassInfo)> = paths
        .iter()
        .filter_map(|path| Some((path, format_of(path)?)))
        .collect();
    // Each file is read once and goes through both forms.
    let rom = rom.as_path();
    let failures: Vec<String> = files
        .par_iter()
        .flat_map_iter(|&(path, format)| {
            let bytes = support::read(path).expect("the file reads");
            [TextForm::Json, TextForm::Yaml]
                .into_iter()
                .filter_map(move |form| match through(format, &bytes, form) {
                    Ok(back) if back == bytes => None,
                    Ok(_) => Some(format!("{form:?} {}: differs", shown(path, rom))),
                    Err(error) => Some(format!("{form:?} {}: {error}", shown(path, rom))),
                })
        })
        .collect();
    let mut families = BTreeMap::<&str, (usize, usize)>::new();
    let mut classes = BTreeSet::new();
    for (_, format) in &files {
        let family = families.entry(format.family.name()).or_default();
        family.0 += 1;
        if classes.insert(format.class) {
            family.1 += 1;
        }
    }
    for (family, (count, classes)) in families {
        eprintln!("conformance: export: {family}: {classes} classes, {count} files");
    }
    eprintln!(
        "conformance: export: {} files, each through JSON and YAML: {} failures",
        files.len(),
        failures.len()
    );
    let shown = &failures[..failures.len().min(20)];
    assert!(failures.is_empty(), "{} failed: {shown:#?}", failures.len());
}

/// Each class's document schema, compiled.
static SCHEMAS: std::sync::LazyLock<BTreeMap<&'static str, jsonschema::Validator>> =
    std::sync::LazyLock::new(|| {
        document::json_schemas()
            .into_iter()
            .map(|(class, schema)| {
                let validator = jsonschema::validator_for(&schema).expect("the schema compiles");
                (class, validator)
            })
            .collect()
    });

/// A file exported as a document, its JSON form checked against its class's schema, and
/// imported back, the texture's pixels through memory.
fn through(format: &ClassInfo, bytes: &[u8], form: TextForm) -> Result<Vec<u8>, String> {
    let exported = document::export(format, bytes, Layout::Pc, form, "t.pixels")
        .map_err(|error| format!("export: {error}"))?;
    if form == TextForm::Json {
        let value: serde_json::Value =
            serde_json::from_slice(&exported.document).map_err(|error| error.to_string())?;
        let schema = SCHEMAS.get(format.class).ok_or("no schema")?;
        schema
            .validate(&value)
            .map_err(|error| format!("schema: {} at {}", error, error.instance_path()))?;
    }
    let pixels = exported.pixels.unwrap_or_default();
    let imported = document::import(&exported.document, form, None, |_| Ok(pixels))
        .map_err(|error| format!("import: {error}"))?;
    Ok(imported.bytes)
}
