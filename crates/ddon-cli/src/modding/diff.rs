//! `mod diff <edited> --base <rom> --out <mod> --client-build <build>`: each entry of an edited
//! archive whose content differs from the client's, as a document, and the manifest that
//! rebuilds the edited archives from the client's.

use super::{ModFile, ModManifest, manifest_text, print_findings, read_resources, sha256};
use crate::Failure;
use crate::document::{self, TextForm};
use crate::inputs::{self, with_suffix};
use crate::pack::entry_file_of;
use clap::Args;
use ddon_client::catalog;
use ddon_client::container::{Entry, ResourceArchive};
use ddon_client::dti::class_of;
use ddon_client::{ClientBuild, Platform};
use ddon_client_fs::{Finding, archive_paths};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The arguments of `mod diff`.
#[derive(Args, Debug)]
pub(crate) struct DiffArgs {
    /// An edited archive, or a folder of them at their paths under the client folder (as
    /// `mod build` writes them).
    edited: PathBuf,
    /// The client's `rom` folder, which holds each archive as it was before the edit.
    #[arg(long, visible_alias = "client")]
    base: PathBuf,
    /// For one edited archive: its path under the client folder; without it, its name.
    #[arg(long)]
    archive: Option<PathBuf>,
    /// Where the mod goes: its manifest and its documents, each at
    /// `<archive path without .arc>/<entry>.<json|yaml>`.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// The documents' and the manifest's text.
    #[arg(long, default_value = "json", value_parser = crate::text_form::parser())]
    to: TextForm,
}

/// A document to write: where, and its bytes.
type Written = (PathBuf, Vec<u8>);

pub(super) fn run(
    args: &DiffArgs,
    given: Option<ddon_client::BuildNumber>,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let client = crate::required_build(given, "mod diff")?;
    let build = ClientBuild {
        platform: Platform::Pc,
        number: given,
    };
    let pairs: Vec<(PathBuf, PathBuf)> = if args.edited.is_file() {
        let name = args
            .archive
            .clone()
            .or_else(|| args.edited.file_name().map(PathBuf::from))
            .unwrap_or_default();
        vec![(args.edited.clone(), name)]
    } else {
        archive_paths(&args.edited)
            .map_err(Failure::Input)?
            .into_iter()
            .map(|relative| (args.edited.join(&relative), relative))
            .collect()
    };
    let mut manifest = ModManifest {
        client,
        files: Vec::new(),
    };
    let mut written = Vec::new();
    let mut findings = Vec::new();
    for (edited, relative) in &pairs {
        let finding = |what: String| Finding {
            archive: edited.clone(),
            what,
        };
        let base = args.base.join(relative);
        let edited_archive = match read_resources(edited) {
            Ok(archive) => archive,
            Err(what) => {
                findings.push(finding(what));
                continue;
            }
        };
        let base_archive = match read_resources(&base) {
            Ok(archive) => archive,
            Err(what) => {
                findings.push(Finding {
                    archive: base,
                    what,
                });
                continue;
            }
        };
        let compared = compare(args, build, relative, &edited_archive, &base_archive);
        manifest.files.extend(compared.files);
        written.extend(compared.documents);
        findings.extend(compared.findings.into_iter().map(finding));
    }
    if !findings.is_empty() {
        return print_findings(&findings, out);
    }
    let text = manifest_text(&manifest, args.to).map_err(Failure::Refused)?;
    let name = format!("mod.{}", args.to.extension());
    written.push((args.out.join(name), text.into_bytes()));
    for (path, bytes) in &written {
        inputs::write(path, bytes).map_err(Failure::Output)?;
    }
    writeln!(out, "documents\t{}", manifest.files.len())?;
    Ok(())
}

/// What one archive's comparison gives.
#[derive(Default)]
struct Compared {
    files: Vec<ModFile>,
    documents: Vec<Written>,
    findings: Vec<String>,
}

/// The entries of `edited` whose content differs from `base`'s, as documents and manifest
/// files. Entries are matched by path and type, in record order.
fn compare(
    args: &DiffArgs,
    build: ClientBuild,
    relative: &Path,
    edited: &ResourceArchive,
    base: &ResourceArchive,
) -> Compared {
    let mut compared = Compared::default();
    let mut unmatched = BTreeMap::<(String, u32), Vec<&Entry>>::new();
    for entry in base.entries.iter().rev() {
        unmatched.entry(key(entry)).or_default().push(entry);
    }
    for entry in &edited.entries {
        let Some(before) = unmatched.get_mut(&key(entry)).and_then(Vec::pop) else {
            compared.findings.push(format!(
                "{}: the client's archive has no such entry; a mod replaces entries",
                shown(entry)
            ));
            continue;
        };
        match changed(args, build, relative, entry, before) {
            Ok(None) => {}
            Ok(Some((file, documents))) => {
                compared.files.push(file);
                compared.documents.extend(documents);
            }
            Err(what) => compared.findings.push(format!("{}: {what}", shown(entry))),
        }
    }
    for entry in unmatched.values().flatten() {
        compared.findings.push(format!(
            "{}: the edited archive lacks this entry; a mod replaces entries",
            shown(entry)
        ));
    }
    compared
}

/// `entry`'s manifest file and documents when its content differs from `before`'s.
fn changed(
    args: &DiffArgs,
    build: ClientBuild,
    relative: &Path,
    entry: &Entry,
    before: &Entry,
) -> Result<Option<(ModFile, Vec<Written>)>, String> {
    let content = entry.inflate().map_err(|error| error.to_string())?.data;
    let base = before.inflate().map_err(|error| error.to_string())?.data;
    if content == base {
        return Ok(None);
    }
    let class = class_of(entry.info().type_id)
        .and_then(|class| catalog::by_class(class.name))
        .ok_or("no document form reads this entry's class")?;
    let file = entry_file_of(entry).map_err(|error| error.to_string())?;
    let document = relative.with_extension("").join(&file);
    let document = with_suffix(&document, args.to.extension());
    let pixels = with_suffix(&document, "pixels");
    let pixels_name = pixels
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("the entry's name is not UTF-8")?;
    let exported = document::export_viewed(
        class,
        &content,
        build,
        args.to,
        pixels_name,
        &document::Views::default(),
    )
    .map_err(|error| error.to_string())?;
    let mut documents = vec![(args.out.join(&document), exported.document)];
    documents.extend(exported.pixels.map(|bytes| (args.out.join(&pixels), bytes)));
    let slashed = |path: &Path| path.to_string_lossy().replace('\\', "/");
    let file = ModFile {
        document: slashed(&document),
        sidecar: None,
        archive: slashed(relative),
        entry: slashed(&file),
        base_sha256: sha256(&base),
    };
    Ok(Some((file, documents)))
}

/// What matches an entry across two archives: its path and type.
pub(super) fn key(entry: &Entry) -> (String, u32) {
    ddon_export::modding::diff::entry_key(entry)
}

/// An entry as a finding names it: its file inside the archive's folder.
pub(super) fn shown(entry: &Entry) -> String {
    entry_file_of(entry).map_or_else(
        |_| entry.info().path_text(),
        |file| file.to_string_lossy().replace('\\', "/"),
    )
}
