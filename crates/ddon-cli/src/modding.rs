//! `mod build` and `mod diff`: a mod is a folder of edited documents and a manifest
//! (`mod.json` or `mod.yaml`) naming, for each document, the archive and the entry it replaces
//! and the SHA-256 of the entry it was made from.
//!
//! `mod build` reads each document as `check` does, finds its entry in the client's archive,
//! refuses it when the client's entry is not the one the mod was made from, and writes each
//! archive with its entries replaced into the output folder, at its path under the client
//! folder. `mod diff` compares edited archives with the client's and writes the mod that
//! rebuilds them: each entry whose content differs as a document, and the manifest.

mod diff;

use crate::Failure;
use crate::document::TextForm;
use crate::inputs;
use crate::pack::{archive_bytes, entry_named};
use clap::{Args, Subcommand};
use ddon_client::container::{Archive, Cipher, ResourceArchive};
use ddon_client::dti::class_of;
use ddon_client_fs::{Finding, relative_path};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

pub use diff::DiffArgs;

/// A mod's manifest: the client build it is made for, and each edited file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModManifest {
    /// The client build the mod is made for, as the client names its version (`02030004`).
    pub client: String,
    /// The edited files, each replacing one archive entry.
    pub files: Vec<ModFile>,
}

/// One edited file: its document, the entry it replaces, and the entry it was made from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModFile {
    /// The document, relative to the mod's folder, `/`-separated.
    pub document: String,
    /// The archive, relative to the client's `rom` folder, `/`-separated.
    pub archive: String,
    /// The entry, as `extract` names its file inside the archive's folder:
    /// `<path>.<extension>`.
    pub entry: String,
    /// The SHA-256 of the entry's content in the client the mod is made from, in hex.
    pub base_sha256: String,
}

/// The manifest's names in a mod's folder, in the order they are looked for.
const MANIFESTS: [(&str, TextForm); 2] =
    [("mod.json", TextForm::Json), ("mod.yaml", TextForm::Yaml)];

/// The manifest's JSON Schema (draft 2020-12), for an editor to check a manifest as it is
/// written.
pub fn manifest_schema() -> serde_json::Value {
    schemars::generate::SchemaSettings::draft2020_12()
        .for_deserialize()
        .into_generator()
        .root_schema_for::<ModManifest>()
        .to_value()
}

/// The arguments of `mod`.
#[derive(Args, Debug)]
pub(crate) struct ModArgs {
    #[command(subcommand)]
    command: ModCommand,
}

#[derive(Subcommand, Debug)]
enum ModCommand {
    /// Write each archive a mod edits, its entries replaced by the mod's documents, into a
    /// folder; then print how many archives and files. Exits 1 naming each problem, and
    /// writes nothing, when a document does not check, an entry is not in the client's
    /// archive, or the client's entry is not the one the mod was made from.
    Build(BuildArgs),
    /// Compare edited archives with the client's and write the mod that rebuilds them: each
    /// entry whose content differs as a document, and the manifest.
    Diff(DiffArgs),
}

/// The arguments of `mod build`.
#[derive(Args, Debug)]
pub(crate) struct BuildArgs {
    /// The mod's folder: its manifest and its documents.
    folder: PathBuf,
    /// The client's `rom` folder, which the archives are read from and never written to.
    #[arg(long)]
    client: PathBuf,
    /// Where the archives go, each at its path under the client folder.
    #[arg(long)]
    out: PathBuf,
}

pub(crate) fn run(args: &ModArgs, out: &mut impl Write) -> Result<(), Failure> {
    match &args.command {
        ModCommand::Build(args) => build(args, out),
        ModCommand::Diff(args) => diff::run(args, out),
    }
}

/// `mod build`.
fn build(args: &BuildArgs, out: &mut impl Write) -> Result<(), Failure> {
    let manifest = read_manifest(&args.folder)?;
    let mut by_archive = BTreeMap::<&str, Vec<&ModFile>>::new();
    for file in &manifest.files {
        by_archive.entry(&file.archive).or_default().push(file);
    }
    let mut built = Vec::new();
    let mut findings = Vec::new();
    for (archive, files) in by_archive {
        match build_archive(args, archive, &files) {
            Ok(written) => built.push(written),
            Err(found) => findings.extend(found),
        }
    }
    if !findings.is_empty() {
        return print_findings(&findings, out);
    }
    for (path, bytes) in &built {
        inputs::write(path, bytes).map_err(Failure::Output)?;
    }
    writeln!(
        out,
        "built\t{} archives\t{} files",
        built.len(),
        manifest.files.len()
    )?;
    Ok(())
}

/// The archive `archive` with each of `files` in its entry, and where it goes; or what stops
/// each file.
fn build_archive(
    args: &BuildArgs,
    archive: &str,
    files: &[&ModFile],
) -> Result<(PathBuf, Vec<u8>), Vec<Finding>> {
    let finding = |path: PathBuf, what: String| Finding {
        archive: path,
        what,
    };
    let relative = relative_path(archive)
        .map_err(|error| vec![finding(PathBuf::from(archive), error.to_string())])?;
    let source = args.client.join(&relative);
    let mut resources =
        read_resources(&source).map_err(|what| vec![finding(source.clone(), what)])?;
    let mut findings = Vec::new();
    let mut taken = Vec::new();
    for file in files {
        let document = args.folder.join(file.document.replace('\\', "/"));
        if taken.contains(&file.entry.as_str()) {
            findings.push(finding(
                document,
                format!("another document also replaces `{}`", file.entry),
            ));
            continue;
        }
        taken.push(file.entry.as_str());
        if let Err(what) = replace_entry(&mut resources, file, &document) {
            findings.push(finding(document, what));
        }
    }
    if !findings.is_empty() {
        return Err(findings);
    }
    let bytes = archive_bytes(&mut resources).map_err(|what| vec![finding(source, what)])?;
    Ok((args.out.join(relative), bytes))
}

/// Puts the document at `document` into `file`'s entry of `archive`, once the entry is the
/// one the mod was made from and of the document's class.
fn replace_entry(
    archive: &mut ResourceArchive,
    file: &ModFile,
    document: &Path,
) -> Result<(), String> {
    let imported = crate::export::read_document(document, None)?;
    let in_archive = |what: String| format!("{} in {}: {what}", file.entry, file.archive);
    let entry = entry_named(archive, &file.entry).map_err(in_archive)?;
    let class = class_of(entry.info().type_id).map(|class| class.name);
    if class != Some(imported.class) {
        return Err(in_archive(format!(
            "the entry is {}, the document {}",
            class.unwrap_or("a class the DTI table does not name"),
            imported.class
        )));
    }
    let base = entry
        .inflate()
        .map_err(|error| in_archive(error.to_string()))?;
    let found = sha256(&base.data);
    if !found.eq_ignore_ascii_case(&file.base_sha256) {
        return Err(in_archive(format!(
            "the client's entry is not the one the mod was made from: its SHA-256 is {found}, the manifest's {}",
            file.base_sha256
        )));
    }
    entry
        .set_content(&imported.bytes)
        .map_err(|error| in_archive(error.to_string()))
}

/// The ARC or ARCC archive at `path`.
fn read_resources(path: &Path) -> Result<ResourceArchive, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("not read: {error}"))?;
    let cipher = Cipher::pc().map_err(|error| error.to_string())?;
    match Archive::read(&bytes, &cipher).map_err(|error| error.to_string())? {
        Archive::Resources(resources) => Ok(resources),
        Archive::Ids(_) => Err("an ARCS file holds ids, not entries".into()),
    }
}

/// The mod's manifest in `folder`: `mod.json` or `mod.yaml`, exactly one of them.
fn read_manifest(folder: &Path) -> Result<ModManifest, Failure> {
    let present: Vec<(PathBuf, TextForm)> = MANIFESTS
        .iter()
        .map(|&(name, form)| (folder.join(name), form))
        .filter(|(path, _)| path.is_file())
        .collect();
    let [(path, form)] = present.as_slice() else {
        return Err(Failure::Refused(format!(
            "{}: a mod's folder holds one manifest, mod.json or mod.yaml; it holds {}",
            folder.display(),
            present.len()
        )));
    };
    let text = std::fs::read(path).map_err(Failure::Input)?;
    let parsed = match form {
        TextForm::Json => serde_json::from_slice(&text).map_err(|error| error.to_string()),
        TextForm::Yaml => serde_saphyr::from_slice(&text).map_err(|error| error.to_string()),
    };
    parsed.map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))
}

/// `manifest` as the text of `form`.
fn manifest_text(manifest: &ModManifest, form: TextForm) -> Result<String, String> {
    match form {
        TextForm::Json => serde_json::to_string_pretty(manifest)
            .map(|text| text + "\n")
            .map_err(|error| error.to_string()),
        TextForm::Yaml => serde_saphyr::to_string(manifest).map_err(|error| error.to_string()),
    }
}

/// The SHA-256 of `data`, in lowercase hex.
pub(crate) fn sha256(data: &[u8]) -> String {
    base16ct::lower::encode_string(&Sha256::digest(data))
}

/// Writes each finding, and fails with their number.
fn print_findings(findings: &[Finding], out: &mut impl Write) -> Result<(), Failure> {
    for finding in findings {
        writeln!(
            out,
            "finding\t{}\t{}",
            finding.archive.display(),
            finding.what
        )?;
    }
    Err(Failure::Findings(findings.len()))
}
