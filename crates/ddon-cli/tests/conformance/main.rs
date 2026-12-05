//! Conformance of the command line and the exports on the real client folder `DDON_CLIENT_DIR`
//! names (its `nativePC/rom`): every loose file imports back from its JSON and YAML export; the
//! classes with files and no reader are exactly those `unread.txt` lists. Each class's files
//! and their crossing to the PS4 layout are the resource classes' own suite. That every loose
//! file writes back byte for byte is the `verify` command's check, not this suite's. Each family's
//! own checks are in its module. Without the folder each test reports `unavailable`
//! and checks nothing.
//!
//! A test that walks the folder's files is a milestone row, `#[ignore = "milestone: …"]` with
//! what it walks: it runs only when the whole suite does. The other rows read named files.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod archive;
mod modding;
use ddon_client_test::fixture::motion_gltf;
mod motion_relayout;
mod support;

use ddon_client::Layout;
use ddon_client::catalog::ClassInfo;
use ddon_client_fs::verify::{self, Files, UnreadTally};
use ddon_export::document::{self, TextForm};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use support::{WALKED, format_of, shown, walked};

/// The families, each a module of its own.
macro_rules! families {
    ($($family:ident),* $(,)?) => {
        $(mod $family;)*
    };
}

families!(
    edit,
    framed,
    gui,
    event,
    font_export,
    material,
    material_blend,
    model_gltf,
    motion,
    pose,
    scheduler,
    shader,
    shader_pick,
    sound,
    stage,
    texture,
    texture_paths,
    dependencies,
    stage_deps,
    camera,
    collision,
);

/// The classes that have files under `rom` and no reader, one per line: the row fails on a class
/// with files and no reader that the list does not name, and on a line whose class has a reader
/// or no file, so the list holds exactly the classes still unread.
const UNREAD_CLASSES: &str = include_str!("unread.txt");

#[test]
fn the_classes_with_files_and_no_reader_are_the_listed_ones() {
    let Some((rom, _)) = walked() else {
        return;
    };
    let files = Files {
        walk: |_| Ok(WALKED.get().cloned().unwrap_or_default()),
        read: |path| std::fs::read(path),
    };
    let unread = verify::unread(&rom, &files).expect("the folder lists");
    for line in &unread {
        eprintln!(
            "conformance: unread: .{} {}: {} files",
            line.extension,
            line.class.unwrap_or("no class"),
            line.files
        );
    }
    let tally = UnreadTally::of(&unread);
    eprintln!(
        "conformance: classes with files and no reader: {} ({} files); extensions with no \
         class: {} ({} files)",
        tally.classes, tally.class_files, tally.unclassed, tally.unclassed_files
    );
    let listed: BTreeSet<&str> = UNREAD_CLASSES.lines().collect();
    let found: BTreeSet<&str> = unread.iter().filter_map(|line| line.class).collect();
    let read: Vec<&str> = listed.difference(&found).copied().collect();
    let unlisted: Vec<&str> = found.difference(&listed).copied().collect();
    assert!(
        unlisted.is_empty() && read.is_empty(),
        "classes with files and no reader that `unread.txt` does not list: {unlisted:?}; \
         classes it lists that have a reader or no file: {read:?}"
    );
}

#[test]
#[ignore = "milestone: every loose file, through JSON and YAML"]
fn every_loose_file_imports_back_from_its_json_and_yaml_export() {
    use rayon::prelude::*;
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
            let bytes = std::fs::read(path).expect("the file reads");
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
