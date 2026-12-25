//! Atomic in-memory archive patching, SHA-256 base verification, entry read-back validation,
//! and unchanged-entry byte-for-byte comparison.

use super::diff::{entry_key, entry_slashed, normalize_entry_name};
use super::error::{ApplyError, ModdingError};
use super::validate::sha256_hex;
use ddon_client::container::{Archive, Cipher, Entry, ResourceArchive};
use ddon_client::core::ReadContext;
use ddon_client::dti::class_of;
use ddon_client::{Layout, catalog};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Reads an ARC or ARCC resource archive from `bytes` under `cipher`.
///
/// # Errors
///
/// The bytes do not parse as an archive, or hold an ARCS id list rather than entries.
pub fn read_resource_archive(
    bytes: &[u8],
    cipher: &Cipher,
) -> Result<ResourceArchive, ModdingError> {
    match Archive::read(bytes, cipher)? {
        Archive::Resources(resources) => Ok(resources),
        Archive::Ids(_) => Err(ModdingError::ArcsArchiveHasIds),
    }
}

/// Lays out `archive` afresh and serializes it under `cipher`.
///
/// # Errors
///
/// Relayout or container serialization fails.
pub fn write_resource_archive(
    archive: &mut ResourceArchive,
    cipher: &Cipher,
) -> Result<Vec<u8>, ModdingError> {
    archive.relayout()?;
    Ok(Archive::Resources(archive.clone()).write(cipher)?)
}

/// Finds the unique entry of `archive` whose `<path>.<extension>` matches `name` (with `/` or
/// `\` separators).
///
/// # Errors
///
/// Zero or multiple entries match `name`.
pub fn entry_named<'a>(
    archive: &'a mut ResourceArchive,
    name: &str,
) -> Result<&'a mut Entry, ModdingError> {
    let wanted = normalize_entry_name(name);
    let mut matching = archive
        .entries
        .iter_mut()
        .filter(|entry| normalize_entry_name(&entry_slashed(entry)) == wanted);
    match (matching.next(), matching.next()) {
        (Some(entry), None) => Ok(entry),
        _ => Err(ModdingError::EntryNotUnique {
            name: name.to_owned(),
        }),
    }
}

/// One entry replacement to apply to an archive in memory.
#[derive(Debug, Clone, Copy)]
pub struct EntryPatch<'a> {
    /// Entry file name (`<path>.<extension>`, `/` or `\` separated).
    pub entry: &'a str,
    /// Expected SHA-256 hex digest of the entry's original bytes in the archive.
    pub expected_base_sha256: &'a str,
    /// Replacement resource bytes.
    pub new_bytes: &'a [u8],
}

/// A resource archive built in memory after applying patches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchedArchive {
    /// Serialized ARC/ARCC archive bytes.
    pub bytes: Vec<u8>,
    /// Number of entries replaced.
    pub replaced: usize,
    /// Total number of entries in the archive.
    pub total_entries: usize,
}

/// Applies `patches` atomically to `archive_bytes` in memory, checking duplicate targets and
/// verifying every entry's `expected_base_sha256` before writing the patched archive bytes.
///
/// # Errors
///
/// Returns every error found across the archive and patches; nothing is partially returned.
pub fn patch_archive(
    archive_bytes: &[u8],
    patches: &[EntryPatch<'_>],
    cipher: &Cipher,
) -> Result<PatchedArchive, ModdingError> {
    let mut archive = read_resource_archive(archive_bytes, cipher)?;
    let mut errors = Vec::new();
    let mut seen = BTreeSet::new();
    let mut replaced = 0;

    for patch in patches {
        let normalized = normalize_entry_name(patch.entry);
        if !seen.insert(normalized) {
            errors.push(format!("another edit also replaces `{}`", patch.entry));
            continue;
        }
        let entry = match entry_named(&mut archive, patch.entry) {
            Ok(entry) => entry,
            Err(what) => {
                errors.push(format!("{}: {what}", patch.entry));
                continue;
            }
        };
        let base = match entry.inflate() {
            Ok(base) => base,
            Err(error) => {
                errors.push(format!("{}: {error}", patch.entry));
                continue;
            }
        };
        let found = sha256_hex(&base.data);
        if !found.eq_ignore_ascii_case(patch.expected_base_sha256) {
            errors.push(format!(
                "{}: the archive's entry does not match base_sha256 (found {found}, expected {})",
                patch.entry, patch.expected_base_sha256
            ));
            continue;
        }
        if let Err(error) = entry.set_content(patch.new_bytes) {
            errors.push(format!("{}: {error}", patch.entry));
            continue;
        }
        replaced += 1;
    }

    if !errors.is_empty() {
        return Err(ModdingError::PreflightErrors(errors));
    }
    let total_entries = archive.entries.len();
    let bytes = write_resource_archive(&mut archive, cipher)?;
    Ok(PatchedArchive {
        bytes,
        replaced,
        total_entries,
    })
}

/// Result of reading back every entry in a built archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadBackResult {
    /// Count of entries that inflated, round-tripped byte for byte, and had no load findings.
    pub read_ok: usize,
    /// Total entries inspected.
    pub total: usize,
    /// `(entry_name, message)` pairs for every entry that failed read-back or had findings.
    pub findings: Vec<(String, String)>,
}

/// Inflates every entry of `built` and, for every known catalog class, verifies byte-for-byte
/// round-trip serialization and empty [`ddon_client::catalog::ClassInfo::findings`].
#[must_use]
pub fn verify_read_back(built: &ResourceArchive, layout: Layout) -> ReadBackResult {
    verify_read_back_in(built, layout)
}

/// Inflates every entry of `built` and, for every known catalog class, verifies byte-for-byte
/// round-trip serialization in `ctx` and empty [`ddon_client::catalog::ClassInfo::findings`].
#[must_use]
pub fn verify_read_back_in(built: &ResourceArchive, ctx: impl Into<ReadContext>) -> ReadBackResult {
    let ctx = ctx.into();
    let mut read_ok = 0;
    let mut findings = Vec::new();
    for entry in &built.entries {
        match entry_reads_back_in(entry, ctx) {
            Ok(()) => read_ok += 1,
            Err(what) => findings.push((entry_slashed(entry), what.to_string())),
        }
    }
    ReadBackResult {
        read_ok,
        total: built.entries.len(),
        findings,
    }
}

/// Checks one entry's inflation, round-trip, and class load findings.
///
/// # Errors
///
/// Inflation fails, the class fails to round-trip byte for byte, or class findings are non-empty.
pub fn entry_reads_back(entry: &Entry, layout: Layout) -> Result<(), ModdingError> {
    entry_reads_back_in(entry, layout)
}

/// Checks one entry's inflation, round-trip in `ctx`, and class load findings.
///
/// # Errors
///
/// Inflation fails, the class fails to round-trip byte for byte, or class findings are non-empty.
pub fn entry_reads_back_in(entry: &Entry, ctx: impl Into<ReadContext>) -> Result<(), ModdingError> {
    let ctx = ctx.into();
    let content = entry.inflate()?.data;
    let class = class_of(entry.info().type_id).and_then(|class| catalog::by_class(class.name));
    let Some(class) = class else {
        return Ok(());
    };
    match class.round_trip_in(&content, ctx)? {
        written if written == content => {}
        _ => return Err(ModdingError::RoundTripMismatch),
    }
    let findings = class.findings(&content, ctx.layout())?;
    if findings.is_empty() {
        Ok(())
    } else {
        Err(ModdingError::LoadFindings { findings })
    }
}

/// Result of comparing every non-modded entry of a built archive against the client's original.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnchangedResult {
    /// Count of unnamed entries matching the client byte for byte.
    pub same: usize,
    /// Total unnamed entries compared.
    pub total: usize,
    /// `(entry_name, message)` pairs for every unexpected difference, addition, or omission.
    pub findings: Vec<(String, String)>,
}

/// Verifies that every entry of `built` not in `named` matches its corresponding entry in
/// `client` byte for byte, and that no entry was added or dropped.
#[must_use]
pub fn verify_unchanged(
    built: &ResourceArchive,
    client: &ResourceArchive,
    named: &BTreeSet<(String, u32)>,
) -> UnchangedResult {
    let mut unmatched = BTreeMap::<(String, u32), Vec<&Entry>>::new();
    for entry in client.entries.iter().rev() {
        unmatched.entry(entry_key(entry)).or_default().push(entry);
    }
    let (mut same, mut total) = (0, 0);
    let mut findings = Vec::new();
    for entry in &built.entries {
        let Some(before) = unmatched.get_mut(&entry_key(entry)).and_then(Vec::pop) else {
            findings.push((
                entry_slashed(entry),
                "the client's archive has no such entry".to_owned(),
            ));
            continue;
        };
        if named.contains(&entry_key(entry)) {
            continue;
        }
        total += 1;
        match (entry.inflate(), before.inflate()) {
            (Ok(now), Ok(before)) if now.data == before.data => same += 1,
            (Ok(_), Ok(_)) => findings.push((
                entry_slashed(entry),
                "it is not the client's entry, and the mod does not name it".to_owned(),
            )),
            _ => findings.push((entry_slashed(entry), "it does not inflate".to_owned())),
        }
    }
    for entry in unmatched.values().flatten() {
        findings.push((
            entry_slashed(entry),
            "the built archive lacks this entry".to_owned(),
        ));
    }
    UnchangedResult {
        same,
        total,
        findings,
    }
}

/// Applies `patches` to `archive_bytes`, then re-reads the resulting archive and runs full
/// pre-flight verification ([`verify_read_back`] and [`verify_unchanged`]).
///
/// # Errors
///
/// Patching fails, or any post-build read-back or unchanged-entry check reports a finding.
pub fn build_and_verify_archive(
    archive_bytes: &[u8],
    patches: &[EntryPatch<'_>],
    cipher: &Cipher,
    layout: Layout,
) -> Result<PatchedArchive, ModdingError> {
    let patched = patch_archive(archive_bytes, patches, cipher)?;
    let client = read_resource_archive(archive_bytes, cipher)?;
    let built = read_resource_archive(&patched.bytes, cipher)?;
    let mut named = BTreeSet::new();
    let mut client_for_lookup = client.clone();
    for patch in patches {
        if let Ok(entry) = entry_named(&mut client_for_lookup, patch.entry) {
            named.insert(entry_key(entry));
        }
    }
    let mut errors = Vec::new();
    let read_back = verify_read_back(&built, layout);
    for (entry, what) in read_back.findings {
        errors.push(format!("{entry}: {what}"));
    }
    let unchanged = verify_unchanged(&built, &client, &named);
    for (entry, what) in unchanged.findings {
        errors.push(format!("{entry}: {what}"));
    }
    if errors.is_empty() {
        Ok(patched)
    } else {
        Err(ModdingError::PreflightErrors(errors))
    }
}

/// One entry replacement stored in an owned [`ReplaceArchivePlan`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceEntryPayload {
    /// Entry file name inside the archive (`<path>.<extension>`).
    pub entry: String,
    /// Expected SHA-256 hex digest of the base entry on disk before overwriting.
    pub expected_base_sha256: String,
    /// Compiled replacement resource bytes.
    pub new_bytes: Vec<u8>,
}

/// Verified plan to overwrite one archive after explicit user confirmation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceArchivePlan {
    /// Archive path relative to `rom` (for example `obj/m01.arc`).
    pub archive: String,
    /// Target file path on disk shown in the confirmation modal.
    pub target_path: String,
    /// Whether to write `<target>.bak` before overwriting.
    pub create_backup: bool,
    /// Layout used for post-patch read-back verification.
    pub layout: Layout,
    /// Entry patches to apply atomically.
    pub entries: Vec<ReplaceEntryPayload>,
}

/// Result of executing a [`ReplaceArchivePlan`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceOutcome {
    /// Archive path relative to `rom`.
    pub archive: String,
    /// Number of entries replaced.
    pub entries_replaced: usize,
    /// Whether a `.bak` backup file was written before overwriting.
    pub backup_written: bool,
}

impl ReplaceArchivePlan {
    /// Re-reads the target archive through `read_target`, re-verifies every entry's
    /// `expected_base_sha256` and post-patch read-back atomically in memory, optionally writes a
    /// backup via `write_backup`, and writes the patched archive via `write_target`.
    ///
    /// # Errors
    ///
    /// Reading fails, `base_sha256` or read-back verification fails, or writing fails.
    pub fn apply_with<E>(
        &self,
        read_target: impl FnOnce() -> Result<Vec<u8>, E>,
        write_backup: impl FnOnce(&[u8]) -> Result<(), E>,
        write_target: impl FnOnce(&[u8]) -> Result<(), E>,
        cipher: &Cipher,
    ) -> Result<ReplaceOutcome, ApplyError<E>> {
        let current = read_target().map_err(ApplyError::Io)?;
        let patches: Vec<EntryPatch<'_>> = self
            .entries
            .iter()
            .map(|entry| EntryPatch {
                entry: &entry.entry,
                expected_base_sha256: &entry.expected_base_sha256,
                new_bytes: &entry.new_bytes,
            })
            .collect();
        let patched = build_and_verify_archive(&current, &patches, cipher, self.layout)
            .map_err(|err| ApplyError::Verify(err.messages()))?;
        if self.create_backup {
            write_backup(&current).map_err(ApplyError::Io)?;
        }
        write_target(&patched.bytes).map_err(ApplyError::Io)?;
        Ok(ReplaceOutcome {
            archive: self.archive.clone(),
            entries_replaced: patched.replaced,
            backup_written: self.create_backup,
        })
    }
}

/// In-memory mod folder (`mod.json` + edited documents and sidecars) ready to write out of
/// place and interoperable with `ddon-cli mod build` and `ddon-cli mod check`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModFolderBundle {
    /// Mod manifest.
    pub manifest: crate::mod_manifest::ModManifest,
    /// Relative `/`-separated file paths and their bytes (`mod.json` included).
    pub files: BTreeMap<String, Vec<u8>>,
}

impl ModFolderBundle {
    /// Writes every file of this bundle through `write`, returning the number of files written.
    ///
    /// # Errors
    ///
    /// Returns the first write error.
    pub fn write_with<E>(
        &self,
        mut write: impl FnMut(&str, &[u8]) -> Result<(), E>,
    ) -> Result<usize, E> {
        for (path, bytes) in &self.files {
            write(path, bytes)?;
        }
        Ok(self.files.len())
    }
}

/// In-memory bundle of atomically built and verified patched archives for out-of-place writing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltArchivesBundle {
    /// Relative `/`-separated archive paths and their built bytes.
    pub archives: BTreeMap<String, PatchedArchive>,
}

impl BuiltArchivesBundle {
    /// Writes every archive of this bundle through `write`, returning the archive count.
    ///
    /// # Errors
    ///
    /// Returns the first write error.
    pub fn write_with<E>(
        &self,
        mut write: impl FnMut(&str, &[u8]) -> Result<(), E>,
    ) -> Result<usize, E> {
        for (archive, patched) in &self.archives {
            write(archive, &patched.bytes)?;
        }
        Ok(self.archives.len())
    }
}

/// One exported mod document entry and its emitted relative files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedModEntry {
    /// Manifest row describing the entry.
    pub file: crate::mod_manifest::ModFile,
    /// Relative `/`-separated files to write (document plus optional `.pixels` sidecar).
    pub emitted: Vec<(String, Vec<u8>)>,
}

fn validate_mod_relative_path(label: &'static str, value: &str) -> Result<(), ModdingError> {
    if value.is_empty() || value.starts_with(['/', '\\']) {
        return Err(ModdingError::InvalidRelativePath {
            label,
            value: value.to_owned(),
        });
    }
    for part in value.split(['/', '\\']) {
        if part.is_empty() || part == "." || part == ".." || part.contains(':') {
            return Err(ModdingError::InvalidRelativePathSegment {
                label,
                value: value.to_owned(),
                segment: part.to_owned(),
            });
        }
    }
    Ok(())
}

/// Exports one edited entry into an [`ExportedModEntry`] (`<archive_stem>/<entry>.<ext>` plus
/// optional `.pixels` sidecar).
///
/// # Errors
///
/// `archive` or `entry` is not a clean relative path, no catalog document form handles `class`,
/// or document export fails.
pub fn export_mod_document_entry(
    archive: &str,
    entry: &str,
    class: &str,
    base_sha256: &str,
    compiled_bytes: &[u8],
    layout: Layout,
    form: crate::document::TextForm,
) -> Result<ExportedModEntry, ModdingError> {
    validate_mod_relative_path("archive", archive)?;
    validate_mod_relative_path("entry", entry)?;
    let class_info =
        catalog::by_class(class).ok_or_else(|| ModdingError::UnknownDocumentClass {
            class: class.to_owned(),
        })?;
    let archive_stem = archive.strip_suffix(".arc").unwrap_or(archive);
    let doc_rel = format!("{archive_stem}/{entry}.{}", form.extension());
    let pixels_rel = format!("{doc_rel}.pixels");
    let pixels_name = pixels_rel
        .rsplit('/')
        .next()
        .ok_or(ModdingError::InvalidPixelsName)?;
    let exported = crate::document::export(class_info, compiled_bytes, layout, form, pixels_name)?;
    let mut emitted = vec![(doc_rel.clone(), exported.document)];
    if let Some(pixels) = exported.pixels {
        emitted.push((pixels_rel, pixels));
    }
    Ok(ExportedModEntry {
        file: crate::mod_manifest::ModFile {
            document: doc_rel,
            sidecar: None,
            archive: archive.to_owned(),
            entry: entry.to_owned(),
            base_sha256: base_sha256.to_owned(),
        },
        emitted,
    })
}

/// Summary of one entry shown in a direct archive overwrite confirmation dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceEntrySummary {
    /// Entry path inside the archive (`<path>.<extension>`).
    pub entry: String,
    /// Class name.
    pub class: &'static str,
    /// Expected `base_sha256` verified against the target archive.
    pub base_sha256: String,
    /// Byte size delta (`edited - base`).
    pub byte_delta: i64,
}

/// State of the explicit confirmation modal guarding direct archive overwrite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceConfirmation {
    /// Archive path relative to `rom` (for example `obj/m01.arc`).
    pub archive: String,
    /// Full target path on disk shown to the user before confirming.
    pub target_path: String,
    /// Entries that will be replaced in this archive.
    pub entries: Vec<ReplaceEntrySummary>,
    /// Whether to write `<target>.bak` before overwriting (defaults to `true`).
    pub create_backup: bool,
    /// Atomic pre-flight errors; non-empty blocks confirmation.
    pub preflight_errors: Vec<String>,
    /// Layout used for read-back verification.
    pub layout: Layout,
    /// Verified replacement payloads carried into [`ReplaceArchivePlan`].
    pub payloads: Vec<ReplaceEntryPayload>,
}

impl ReplaceConfirmation {
    /// Converts a valid confirmation into a [`ReplaceArchivePlan`].
    ///
    /// # Errors
    ///
    /// Pre-flight verification reported errors.
    pub fn into_plan(self) -> Result<ReplaceArchivePlan, ModdingError> {
        if !self.preflight_errors.is_empty() {
            return Err(ModdingError::PreflightErrors(self.preflight_errors));
        }
        Ok(ReplaceArchivePlan {
            archive: self.archive,
            target_path: self.target_path,
            create_backup: self.create_backup,
            layout: self.layout,
            entries: self.payloads,
        })
    }
}

/// Builds a [`ModFolderBundle`] (`mod.json` + exported documents and sidecars) from dirty
/// buffered edits.
///
/// # Errors
///
/// No dirty edits exist, an edit targets `exclude_archive` or has validation errors, or export fails.
pub fn build_mod_folder_bundle(
    client_version: &str,
    edits: &[&super::buffer::BufferedEdit],
    layout: Layout,
    exclude_archive: Option<&str>,
) -> Result<ModFolderBundle, ModdingError> {
    if edits.is_empty() {
        return Err(ModdingError::NoModifiedEntries);
    }
    let mut mod_files = Vec::new();
    let mut files = BTreeMap::new();
    let mut errors = Vec::new();
    for edit in edits {
        if exclude_archive.is_some_and(|skip| edit.key.archive == skip) {
            errors.push(format!(
                "{}: loose files cannot be saved in a mod manifest",
                edit.key.entry
            ));
            continue;
        }
        if !edit.validation.is_valid() {
            errors.push(format!(
                "{} in {}: resolve validation errors before saving",
                edit.key.entry, edit.key.archive
            ));
            continue;
        }
        let form = match &edit.payload {
            super::buffer::EditPayload::Document { form, .. } => *form,
            super::buffer::EditPayload::Resource { .. }
            | super::buffer::EditPayload::RawBytes { .. } => crate::document::TextForm::Json,
        };
        match export_mod_document_entry(
            &edit.key.archive,
            &edit.key.entry,
            edit.class,
            &edit.base_sha256,
            &edit.edited_bytes(),
            layout,
            form,
        ) {
            Ok(exported) => {
                mod_files.push(exported.file);
                files.extend(exported.emitted);
            }
            Err(err) => {
                errors.push(format!("{} in {}: {err}", edit.key.entry, edit.key.archive));
            }
        }
    }
    if !errors.is_empty() {
        return Err(ModdingError::PreflightErrors(errors));
    }
    let manifest = crate::mod_manifest::ModManifest {
        client: client_version.to_owned(),
        files: mod_files,
    };
    let manifest_json = manifest.to_json_pretty()?;
    files.insert("mod.json".to_owned(), manifest_json.into_bytes());
    Ok(ModFolderBundle { manifest, files })
}

/// Applies staged buffered edits for one archive atomically in memory with full pre-flight
/// verification.
///
/// # Errors
///
/// Patching, `base_sha256` verification, read-back, or unchanged-entry comparison fails.
pub fn patch_buffered_archive(
    archive_bytes: &[u8],
    staged: &[&super::buffer::BufferedEdit],
    cipher: &Cipher,
    layout: Layout,
) -> Result<PatchedArchive, ModdingError> {
    let compiled: Vec<(String, String, Vec<u8>)> = staged
        .iter()
        .map(|edit| {
            (
                edit.key.entry.clone(),
                edit.base_sha256.clone(),
                edit.edited_bytes().as_ref().clone(),
            )
        })
        .collect();
    let patches: Vec<EntryPatch<'_>> = compiled
        .iter()
        .map(|(entry, sha, bytes)| EntryPatch {
            entry,
            expected_base_sha256: sha,
            new_bytes: bytes,
        })
        .collect();
    build_and_verify_archive(archive_bytes, &patches, cipher, layout)
}

/// Constructs a [`ReplaceConfirmation`] with atomic in-memory pre-flight verification.
#[must_use]
pub fn build_replace_confirmation<E: fmt::Display>(
    archive: &str,
    rom_dir: &str,
    staged: &[&super::buffer::BufferedEdit],
    archive_bytes: Result<Vec<u8>, E>,
    cipher: &Cipher,
    layout: Layout,
) -> ReplaceConfirmation {
    let mut preflight_errors: Vec<String> = staged
        .iter()
        .filter(|e| !e.validation.is_valid())
        .map(|e| format!("{}: validation errors present", e.key.entry))
        .collect();
    if preflight_errors.is_empty() {
        match archive_bytes {
            Ok(bytes) => {
                if let Err(found) = patch_buffered_archive(&bytes, staged, cipher, layout) {
                    preflight_errors.extend(found.messages());
                }
            }
            Err(error) => preflight_errors.push(format!("{archive}: {error}")),
        }
    }
    let target_path = format!("{}/{archive}", rom_dir.trim_end_matches(['/', '\\']));
    let entries = staged
        .iter()
        .map(|e| ReplaceEntrySummary {
            entry: e.key.entry.clone(),
            class: e.class,
            base_sha256: e.base_sha256.clone(),
            byte_delta: e.byte_delta(),
        })
        .collect();
    let payloads = staged
        .iter()
        .map(|e| ReplaceEntryPayload {
            entry: e.key.entry.clone(),
            expected_base_sha256: e.base_sha256.clone(),
            new_bytes: e.edited_bytes().as_ref().clone(),
        })
        .collect();
    ReplaceConfirmation {
        archive: archive.to_owned(),
        target_path,
        entries,
        create_backup: true,
        preflight_errors,
        layout,
        payloads,
    }
}
