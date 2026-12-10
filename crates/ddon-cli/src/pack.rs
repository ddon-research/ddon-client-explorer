//! `pack` and `replace`: client archives written from files.
//!
//! An extracted archive's manifest (`<archive>.arc.json`, which `extract` writes beside the
//! archive's folder) holds what the folder's files do not ([`manifest`]). `pack` reads each
//! entry's file from the folder, writes it with the stream the manifest keeps for it while the
//! file is unchanged or else compresses it the client's way ([`Entry::new`]), and places the
//! entries at the manifest's offsets or lays the archive out afresh; an ARCS file it writes
//! from the manifest's ids alone. `replace` gives one entry of an archive new content and lays
//! it out again. Both keep the archive's cipher and version.

mod manifest;

pub(crate) use manifest::{KeptStream, Manifest};

use crate::Failure;
use crate::inputs;
use clap::Args;
use ddon_client::container::{
    Archive, Cipher, Ciphering, ContainerError, Entry, EntryName, IdList, ResourceArchive,
};
use ddon_client::dti::{extension_of, type_id_of};
use ddon_client_fs::{Finding, entry_file};
use manifest::{ManifestEntry, ManifestKind};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Where `extract` writes the manifest of the archive at `archive` (relative to the client
/// folder) under the output folder: the archive's path with `.json` appended.
pub(crate) fn manifest_path(out: &Path, archive: &Path) -> PathBuf {
    out.join(inputs::with_suffix(archive, "json"))
}

/// The arguments of `pack`.
#[derive(Args, Debug)]
pub(crate) struct PackArgs {
    /// An archive's folder as `extract` writes it: each entry at `<path>.<extension>` (not
    /// read for an ARCS file, which holds ids only).
    folder: PathBuf,
    /// The archive's manifest, as `extract` writes it beside the folder.
    #[arg(long)]
    manifest: PathBuf,
    /// The archive to write.
    #[arg(short = 'o', long)]
    out: PathBuf,
}

/// The arguments of `replace`.
#[derive(Args, Debug)]
pub(crate) struct ReplaceArgs {
    /// The archive.
    archive: PathBuf,
    /// The entry, as `extract` names its file inside the archive's folder:
    /// `<path>.<extension>`, with `/` or `\` separators.
    entry: String,
    /// The entry's new content.
    file: PathBuf,
    /// The archive to write.
    #[arg(short = 'o', long)]
    out: PathBuf,
}

/// `pack`: the archive the manifest lists, from the folder's files.
pub(crate) fn pack(args: &PackArgs, out: &mut impl Write) -> Result<(), Failure> {
    let text = std::fs::read(&args.manifest).map_err(Failure::Input)?;
    let refused = |what: String| Failure::Refused(format!("{}: {what}", args.manifest.display()));
    let manifest = Manifest::parse(&text).map_err(refused)?;
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let (ciphering, listed) = match (manifest.kind, manifest.entries, manifest.ids) {
        (ManifestKind::Ids, None, ids) => {
            let ids: Vec<u64> = ids.unwrap_or_default().iter().map(|id| id.0).collect();
            let count = ids.len();
            let list = IdList {
                version: manifest.version,
                ids,
            };
            let bytes = Archive::Ids(list)
                .write(&cipher)
                .map_err(|error| refused(error.to_string()))?;
            inputs::write(&args.out, &bytes).map_err(Failure::Output)?;
            writeln!(out, "ids\t{count}")?;
            return Ok(());
        }
        (ManifestKind::Ids, Some(_), _) => {
            return Err(refused(
                "an ARCS manifest lists `ids`, not `entries`".into(),
            ));
        }
        (_, _, Some(_)) => {
            return Err(refused(
                "an ARC or ARCC manifest lists `entries`, not `ids`".into(),
            ));
        }
        (ManifestKind::Plain, entries, None) => (Ciphering::Plain, entries.unwrap_or_default()),
        (ManifestKind::Ciphered, entries, None) => {
            (Ciphering::Blowfish, entries.unwrap_or_default())
        }
    };
    let offsets = offsets(&listed).map_err(refused)?;
    let entries = match entries(&args.folder, &listed)? {
        Ok(entries) => entries,
        Err(findings) => {
            for finding in &findings {
                writeln!(
                    out,
                    "finding\t{}\t{}",
                    finding.archive.display(),
                    finding.what
                )?;
            }
            return Err(Failure::Findings(findings.len()));
        }
    };
    let mut archive = ResourceArchive {
        ciphering,
        version: manifest.version,
        entries,
    };
    let Some(offsets) = offsets else {
        return write_archive(&mut archive, &args.out, out);
    };
    for (entry, offset) in archive.entries.iter_mut().zip(offsets) {
        entry.set_offset(offset);
    }
    let count = archive.entries.len();
    let bytes = Archive::Resources(archive)
        .write(&cipher)
        .map_err(|error| match error {
            ContainerError::SharedBytes { .. } => refused(format!(
                "{error}: give the entry another `offset`, or drop every `offset` to lay the \
                 archive out afresh"
            )),
            _ => refused(error.to_string()),
        })?;
    inputs::write(&args.out, &bytes).map_err(Failure::Output)?;
    writeln!(out, "entries\t{count}")?;
    Ok(())
}

/// The entries' offsets: each entry's, or `None` when no entry has one.
fn offsets(listed: &[ManifestEntry]) -> Result<Option<Vec<u32>>, String> {
    let offsets: Vec<u32> = listed.iter().filter_map(|entry| entry.offset).collect();
    match offsets.len() {
        0 => Ok(None),
        given if given == listed.len() => Ok(Some(offsets)),
        given => Err(format!(
            "{given} of {} entries have an `offset`: give every entry one, or none to lay the \
             archive out afresh",
            listed.len()
        )),
    }
}

/// `replace`: the archive with one entry's content replaced.
pub(crate) fn replace(args: &ReplaceArgs, out: &mut impl Write) -> Result<(), Failure> {
    let bytes = std::fs::read(&args.archive).map_err(Failure::Input)?;
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let refused = |what: String| Failure::Refused(format!("{}: {what}", args.archive.display()));
    let mut archive = match Archive::read(&bytes, &cipher) {
        Ok(Archive::Resources(archive)) => archive,
        Ok(Archive::Ids(_)) => return Err(refused("an ARCS file holds ids, not entries".into())),
        Err(error) => return Err(refused(error.to_string())),
    };
    let entry = entry_named(&mut archive, &args.entry).map_err(refused)?;
    let data = std::fs::read(&args.file).map_err(Failure::Input)?;
    entry
        .set_content(&data)
        .map_err(|error| refused(format!("{}: {error}", args.entry)))?;
    write_archive(&mut archive, &args.out, out)
}

/// The entry of `archive` whose file `extract` names `name` inside the archive's folder:
/// `<path>.<extension>`, with `/` or `\` separators.
pub(crate) fn entry_named<'a>(
    archive: &'a mut ResourceArchive,
    name: &str,
) -> Result<&'a mut Entry, String> {
    let wanted: PathBuf = name
        .split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .collect();
    let mut matching = archive
        .entries
        .iter_mut()
        .filter(|entry| entry_file_of(entry).is_ok_and(|file| file == wanted));
    match (matching.next(), matching.next()) {
        (Some(entry), None) => Ok(entry),
        _ => Err(format!(
            "no single entry is `{name}`; `extract` names each entry's file"
        )),
    }
}

/// Where `extract` writes `entry` inside its archive's folder.
pub(crate) fn entry_file_of(entry: &Entry) -> Result<PathBuf, ddon_client_fs::EscapingPath> {
    entry_file(
        &entry.info().path_text(),
        &extension_of(entry.info().type_id),
    )
}

/// The file of `archive`, laid out again, under the PC cipher.
pub(crate) fn archive_bytes(archive: &mut ResourceArchive) -> Result<Vec<u8>, String> {
    let cipher = Cipher::pc().map_err(|error| error.to_string())?;
    archive.relayout().map_err(|error| error.to_string())?;
    Archive::Resources(archive.clone())
        .write(&cipher)
        .map_err(|error| error.to_string())
}

/// Lays `archive` out again, writes it to `path` under the PC cipher and reports its entries.
fn write_archive(
    archive: &mut ResourceArchive,
    path: &Path,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let bytes = archive_bytes(archive)
        .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))?;
    inputs::write(path, &bytes).map_err(Failure::Output)?;
    writeln!(out, "entries\t{}", archive.entries.len())?;
    Ok(())
}

/// Each manifest entry built from its file under `folder`, or what stops each one, and each
/// file no entry takes.
fn entries(
    folder: &Path,
    manifest_entries: &[ManifestEntry],
) -> Result<Result<Vec<Entry>, Vec<Finding>>, Failure> {
    let mut unclaimed: BTreeSet<PathBuf> = ddon_client_fs::walk(folder)
        .map_err(Failure::Input)?
        .into_iter()
        .filter_map(|path| path.strip_prefix(folder).ok().map(Path::to_path_buf))
        .collect();
    let mut entries = Vec::with_capacity(manifest_entries.len());
    let mut findings = Vec::new();
    for listed in manifest_entries {
        match entry(folder, listed, &mut unclaimed) {
            Ok(entry) => entries.push(entry),
            Err(finding) => findings.push(finding),
        }
    }
    findings.extend(unclaimed.into_iter().map(|file| Finding {
        what: "no manifest entry lists it: list it, or move it out of the folder".into(),
        archive: folder.join(file),
    }));
    Ok(if findings.is_empty() {
        Ok(entries)
    } else {
        Err(findings)
    })
}

/// The entry `listed` names, its content read from its file, which it takes from `unclaimed`,
/// and stored with the stream the manifest keeps for that content, or else compressed afresh.
fn entry(
    folder: &Path,
    listed: &ManifestEntry,
    unclaimed: &mut BTreeSet<PathBuf>,
) -> Result<Entry, Finding> {
    let finding = |what: String| Finding {
        archive: folder.join(listed.path.replace('\\', "/")),
        what,
    };
    let (file, type_id) = match listed.type_id {
        Some(type_id) => {
            let file = entry_file(&listed.path, &extension_of(type_id))
                .map_err(|error| finding(error.to_string()))?;
            let Some(file) = take(unclaimed, &file) else {
                return Err(Finding {
                    what: "no such file, or another entry took it".into(),
                    archive: folder.join(file),
                });
            };
            (file, type_id)
        }
        None => typed_file(&listed.path, unclaimed).map_err(finding)?,
    };
    let data = std::fs::read(folder.join(&file)).map_err(|error| finding(error.to_string()))?;
    let name = EntryName {
        path: &listed.path,
        type_id,
        quality: listed.quality,
    };
    let kept = match &listed.stream {
        Some(stream) => stream.stored_for(&data).map_err(finding)?,
        None => None,
    };
    match kept {
        Some(stored) => Entry::with_stream(name, &data, stored),
        None => Entry::new(name, &data),
    }
    .map_err(|error| finding(error.to_string()))
}

/// Takes `wanted` from `unclaimed`: the file of that path, or else the one file whose path
/// differs from it only in case, as a folder an earlier entry created names it on a file
/// system that ignores case.
fn take(unclaimed: &mut BTreeSet<PathBuf>, wanted: &Path) -> Option<PathBuf> {
    if unclaimed.remove(wanted) {
        return Some(wanted.to_path_buf());
    }
    let mut matching = unclaimed.iter().filter(|file| same_path(file, wanted));
    let found = match (matching.next(), matching.next()) {
        (Some(file), None) => file.clone(),
        _ => return None,
    };
    unclaimed.remove(&found);
    Some(found)
}

/// Whether two relative paths name the same file when case is ignored.
fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy()
        .eq_ignore_ascii_case(&b.to_string_lossy())
}

/// The one file of `unclaimed` whose path is `path` with any extension, case ignored as in
/// [`take`], and the type id its extension names. The entry takes every such file from
/// `unclaimed`, so that a file it cannot use is reported once, against the entry.
fn typed_file(path: &str, unclaimed: &mut BTreeSet<PathBuf>) -> Result<(PathBuf, u32), String> {
    let stem = entry_file(path, "x")
        .map_err(|error| error.to_string())?
        .with_extension("");
    let candidates: Vec<PathBuf> = unclaimed
        .extract_if(.., |file| {
            same_path(&file.with_extension(""), &stem) && file.extension().is_some()
        })
        .collect();
    let file = match candidates.as_slice() {
        [file] => file.clone(),
        [] => return Err("no file has this path; give the entry its file".into()),
        [_, _, ..] => return Err("several files have this path: give the entry a type_id".into()),
    };
    let extension = file
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    match type_id_of(extension) {
        Some(type_id) => Ok((file, type_id)),
        None => Err(format!(
            "the extension `.{extension}` names no class: give the entry a type_id"
        )),
    }
}
