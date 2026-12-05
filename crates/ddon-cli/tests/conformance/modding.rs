//! A sample of the client folder's archives through `mod diff` and `mod build`: one archive in
//! every [`STRIDE`] in path order, and of each its first rTbl2 table. The client's archive
//! diffed against itself gives a mod of no document; a table with one field of its first
//! record changed builds into the archive, whose entry is then the edited document's file,
//! and the mod `mod diff` writes from the built archive builds the same bytes again.

use crate::support::{run_cli, shown, walked};
use ddon_client::Layout;
use ddon_client::catalog::{self, ClassInfo};
use ddon_client::container::{Archive, Cipher, Entry};
use ddon_client::core::Family;
use ddon_client::dti::{class_of, extension_of};
use ddon_client_fs::entry_file;
use ddon_export::document::{self, TextForm};
use rayon::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One archive in this many is sampled, in path order.
const STRIDE: usize = 10;

/// How one sampled archive ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Outcome {
    /// The edit built, and rebuilt from its diff to the same bytes.
    Edited,
    /// No rTbl2 table with a whole-number field in its first record: only the diff of the
    /// unedited archive ran.
    NoTable,
    /// An ARCS file.
    Ids,
}

#[test]
#[ignore = "milestone: a sample across every archive"]
fn a_sample_of_archives_round_trips_an_edit_through_mod_build_and_mod_diff() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let sample: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("arc"))
        })
        .step_by(STRIDE)
        .collect();
    let outcomes: Vec<(String, Result<Outcome, String>)> = sample
        .par_iter()
        .map(|path| {
            let relative = shown(path, &rom);
            let outcome = round_trip(&rom, path, &relative, &cipher);
            (relative, outcome)
        })
        .collect();
    let mut counts = BTreeMap::<Outcome, usize>::new();
    let mut failed = Vec::new();
    for (archive, outcome) in outcomes {
        match outcome {
            Ok(outcome) => *counts.entry(outcome).or_default() += 1,
            Err(what) => failed.push(format!("{archive}: {what}")),
        }
    }
    eprintln!(
        "conformance: mod diff and mod build: {} archives sampled, {counts:?}, {} failed",
        sample.len(),
        failed.len()
    );
    let shown = &failed[..failed.len().min(20)];
    assert!(failed.is_empty(), "{shown:#?}");
}

/// The archive at `path` (`relative` under `rom`) diffed unedited, then edited and rebuilt.
fn round_trip(rom: &Path, path: &Path, relative: &str, cipher: &Cipher) -> Result<Outcome, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let Archive::Resources(archive) = Archive::read(&bytes, cipher).map_err(|e| e.to_string())?
    else {
        return Ok(Outcome::Ids);
    };
    let scratch = tempfile::tempdir().map_err(|error| error.to_string())?;
    let out = scratch.path();
    let unedited = mod_diff(path, Some(relative), rom, &out.join("unedited"))?;
    if unedited != "documents\t0\n" {
        return Err(format!("the unedited archive's diff: {unedited}"));
    }
    let edited = archive.entries.iter().find_map(|entry| {
        let (format, data) = table(entry)?;
        Some((entry, edit(format, &data)?))
    });
    let Some((entry, edited)) = edited else {
        return Ok(Outcome::NoTable);
    };
    let built = build_edit(rom, out, relative, entry, &edited)?;
    check_built(&built, entry, &edited, cipher)?;
    let rediffed = out.join("rediffed");
    let documents = mod_diff(&out.join("built"), None, rom, &rediffed)?;
    if documents != "documents\t1\n" {
        return Err(format!("the edited archive's diff: {documents}"));
    }
    let again = mod_build(&rediffed, rom, &out.join("again"), relative)?;
    if again != built {
        return Err("the mod diffed from the built archive builds other bytes".into());
    }
    Ok(Outcome::Edited)
}

/// A mod of the one document `edited` replacing `entry`, built into `out/built`: the archive.
fn build_edit(
    rom: &Path,
    out: &Path,
    relative: &str,
    entry: &Entry,
    edited: &Value,
) -> Result<Vec<u8>, String> {
    let base = entry.inflate().map_err(|error| error.to_string())?.data;
    let name = entry_file(
        &entry.info().path_text(),
        &extension_of(entry.info().type_id),
    )
    .map_err(|error| error.to_string())?
    .to_string_lossy()
    .replace('\\', "/");
    let folder = out.join("mod");
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let text = serde_json::to_vec_pretty(edited).map_err(|error| error.to_string())?;
    std::fs::write(folder.join("table.json"), &text).map_err(|error| error.to_string())?;
    let manifest = json!({
        "client": "02030004",
        "files": [{
            "document": "table.json",
            "archive": relative.replace('\\', "/"),
            "entry": name,
            "base_sha256": base16ct::lower::encode_string(&Sha256::digest(&base)),
        }],
    });
    std::fs::write(folder.join("mod.json"), manifest.to_string()).map_err(|e| e.to_string())?;
    mod_build(&folder, rom, &out.join("built"), relative)
}

/// Fails unless the built archive's `entry` is the file the document `edited` holds.
fn check_built(built: &[u8], entry: &Entry, edited: &Value, cipher: &Cipher) -> Result<(), String> {
    let text = serde_json::to_vec(edited).map_err(|error| error.to_string())?;
    let expected = document::import(&text, TextForm::Json, None, |_| Ok(Vec::new()))
        .map_err(|error| error.to_string())?
        .bytes;
    let Archive::Resources(rebuilt) = Archive::read(built, cipher).map_err(|e| e.to_string())?
    else {
        return Err("the built archive is an ARCS file".into());
    };
    let replaced = rebuilt
        .entries
        .iter()
        .find(|found| {
            found.info().path_text() == entry.info().path_text()
                && found.info().type_id == entry.info().type_id
        })
        .ok_or("the built archive lacks the entry")?;
    if replaced.inflate().map_err(|error| error.to_string())?.data != expected {
        return Err(format!(
            "{}: the built entry is not the edited document's file",
            entry.info().path_text()
        ));
    }
    Ok(())
}

/// The entry's class and content when it is an rTbl2 table the schema reads.
fn table(entry: &Entry) -> Option<(&'static ClassInfo, Vec<u8>)> {
    let format = class_of(entry.info().type_id).and_then(|class| catalog::by_class(class.name))?;
    if format.family != Family::Tbl2 {
        return None;
    }
    Some((format, entry.inflate().ok()?.data))
}

/// The table's document with the first whole-number field of its first record changed: zero
/// to one, any other value to one less.
fn edit(format: &ClassInfo, data: &[u8]) -> Option<Value> {
    let exported = document::export(format, data, Layout::Pc, TextForm::Json, "p").ok()?;
    let mut document: Value = serde_json::from_slice(&exported.document).ok()?;
    let versions = document["data"]["tbl2"]
        .as_object_mut()?
        .values_mut()
        .next()?;
    let body = versions.as_object_mut()?.values_mut().next()?;
    let record = body["records"].get_mut(0)?.as_object_mut()?;
    let field = record.values_mut().find(|value| value.is_u64())?;
    let value = field.as_u64()?;
    *field = json!(if value == 0 { 1 } else { value - 1 });
    Some(document)
}

/// `mod diff` of `edited` against `rom` into `out`: its output.
fn mod_diff(
    edited: &Path,
    archive: Option<&str>,
    rom: &Path,
    out: &Path,
) -> Result<String, String> {
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let mut args = vec![
        "mod".to_owned(),
        "diff".to_owned(),
        text(edited),
        "--base".to_owned(),
        text(rom),
        "--out".to_owned(),
        text(out),
        "--client-build".to_owned(),
        "02030004".to_owned(),
    ];
    if let Some(archive) = archive {
        args.extend(["--archive".to_owned(), archive.to_owned()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (result, output) = run_cli(&args);
    result.map_err(|failure| format!("mod diff: {failure}: {output}"))?;
    Ok(output)
}

/// `mod build` of the mod in `folder` into `out`: the built archive's bytes.
fn mod_build(folder: &Path, rom: &Path, out: &Path, relative: &str) -> Result<Vec<u8>, String> {
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let (result, output) = run_cli(&[
        "mod",
        "build",
        &text(folder),
        "--client",
        &text(rom),
        "--out",
        &text(out),
    ]);
    result.map_err(|failure| format!("mod build: {failure}: {output}"))?;
    std::fs::read(out.join(relative)).map_err(|error| error.to_string())
}
