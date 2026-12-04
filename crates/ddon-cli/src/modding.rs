//! `mod build`, `mod check` and `mod diff`: a mod is a folder of edited files and a manifest
//! (`mod.json` or `mod.yaml`) naming, for each file, the archive and the entry it replaces and
//! the SHA-256 of the entry it was made from.
//!
//! An edited file is a JSON or YAML document of the entry's class, a glTF document of a
//! model, a motion list or a camera list with the sidecar its export wrote, or a PNG image of
//! a texture (`edited`).
//!
//! `mod build` reads each file through its importer (a document as `check` does), finds its
//! entry in the client's archive, refuses it when the client's entry is not the one the mod
//! was made from, and writes each archive with its entries replaced into the output folder, at
//! its path under the client folder. `mod check` sets each built entry beside its edited file
//! and the other entries beside the client's (`check`). `mod diff` compares edited archives
//! with the client's and writes the mod that rebuilds them: each entry whose content differs
//! as a document, and the manifest.

mod check;
mod diff;
mod edited;
mod references;

use crate::document::TextForm;
use crate::inputs;
use crate::pack::{archive_bytes, entry_named};
use crate::{Context, Failure};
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

pub use check::CheckArgs;
pub use diff::DiffArgs;
use edited::{Edited, Tools};

/// A mod's manifest: the client build it is made for, and each edited file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModManifest {
    /// The client build the mod is made for, as the client names its version (`02030004`).
    pub client: String,
    /// The edited files, each replacing one archive entry.
    pub files: Vec<ModFile>,
}

/// One edited file, the entry it replaces, and the entry it was made from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModFile {
    /// The edited file, relative to the mod's folder, `/`-separated: a `.json`, `.yaml` or
    /// `.yml` document of the entry's class; a `.gltf` or `.glb` document of a model, a motion
    /// list or a camera list; or a `.png` image of a texture's first level.
    pub document: String,
    /// The sidecar a glTF document's export wrote, relative to the mod's folder; without it,
    /// the file beside the document under the name the export gives it (`<stem>.ddon.json`
    /// for a model, `<document>.ddon-motion.json`, `<document>.ddon-camera.json`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidecar: Option<String>,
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
    /// Write each archive a mod edits, its entries replaced by the mod's edited files, into a
    /// folder; then print what each import changed beyond its file's values and how many
    /// archives and files. Exits 1 naming each problem, and writes nothing, when a file does
    /// not import, an entry is not in the client's archive, or the client's entry is not the
    /// one the mod was made from.
    Build(BuildArgs),
    /// Set each entry of the archives `mod build` wrote beside its edited file, in the file's
    /// own unit, and every other entry beside the client's; exits 1 on a distance past its
    /// tolerance, an entry that does not read back or an unnamed entry that differs.
    Check(CheckArgs),
    /// Compare edited archives with the client's and write the mod that rebuilds them: each
    /// entry whose content differs as a document, and the manifest.
    Diff(DiffArgs),
}

/// The arguments of `mod build`.
#[derive(Args, Debug)]
pub(crate) struct BuildArgs {
    /// The mod's folder: its manifest and its edited files.
    folder: PathBuf,
    /// The client's `rom` folder, which the archives are read from and never written to.
    #[arg(long)]
    client: PathBuf,
    /// The effect file a model's vertices are written through; without it, the client
    /// folder's.
    #[arg(long)]
    effect: Option<PathBuf>,
    /// Where the archives go, each at its path under the client folder.
    #[arg(long)]
    out: PathBuf,
}

pub(crate) fn run(
    args: &ModArgs,
    context: &Context,
    given: Option<ddon_client::BuildNumber>,
    out: &mut impl Write,
) -> Result<(), Failure> {
    match &args.command {
        ModCommand::Build(args) => build(args, context, out),
        ModCommand::Check(args) => check::run(args, context, out),
        ModCommand::Diff(args) => diff::run(args, given, out),
    }
}

/// A manifest's files by their archive.
fn by_archive(manifest: &ModManifest) -> BTreeMap<&str, Vec<&ModFile>> {
    let mut by_archive = BTreeMap::<&str, Vec<&ModFile>>::new();
    for file in &manifest.files {
        by_archive.entry(&file.archive).or_default().push(file);
    }
    by_archive
}

/// An archive `mod build` writes: where, its bytes, and a note for each thing an import
/// changed beyond its file's values.
struct Built {
    path: PathBuf,
    bytes: Vec<u8>,
    notes: Vec<String>,
}

/// `mod build`.
fn build(args: &BuildArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let manifest = read_manifest(&args.folder)?;
    let tools = Tools::new(&args.client, args.effect.as_deref(), context);
    let mut built = Vec::new();
    let mut findings = Vec::new();
    for (archive, files) in by_archive(&manifest) {
        match build_archive(args, &tools, archive, &files) {
            Ok(written) => built.push(written),
            Err(found) => findings.extend(found),
        }
    }
    if !findings.is_empty() {
        return print_findings(&findings, out);
    }
    for archive in &built {
        inputs::write(&archive.path, &archive.bytes).map_err(Failure::Output)?;
        for note in &archive.notes {
            writeln!(out, "note\t{note}")?;
        }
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
    tools: &Tools<'_>,
    archive: &str,
    files: &[&ModFile],
) -> Result<Built, Vec<Finding>> {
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
    let mut notes = Vec::new();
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
        match replace_entry(&mut resources, file, &args.folder, tools) {
            Ok(said) => notes.extend(
                said.into_iter()
                    .map(|note| format!("{}\t{note}", document.display())),
            ),
            Err(refused) => findings.extend(
                refused
                    .into_iter()
                    .map(|what| finding(document.clone(), what)),
            ),
        }
    }
    if !findings.is_empty() {
        return Err(findings);
    }
    let bytes = archive_bytes(&mut resources).map_err(|what| vec![finding(source, what)])?;
    Ok(Built {
        path: args.out.join(relative),
        bytes,
        notes,
    })
}

/// Puts the content `file`'s edited file in `folder` gives into `file`'s entry of `archive`,
/// once the entry is of the file's class and the one the mod was made from; then what the
/// import changed beyond the file's values. Fails with each thing that stops it.
fn replace_entry(
    archive: &mut ResourceArchive,
    file: &ModFile,
    folder: &Path,
    tools: &Tools<'_>,
) -> Result<Vec<String>, Vec<String>> {
    let in_archive = |what: String| format!("{} in {}: {what}", file.entry, file.archive);
    let entry = entry_named(archive, &file.entry).map_err(|what| vec![in_archive(what)])?;
    let class = class_of(entry.info().type_id).map(|class| class.name);
    let edited = Edited::open(folder, file, class, tools).map_err(|what| vec![what])?;
    let base = entry
        .inflate()
        .map_err(|error| vec![in_archive(error.to_string())])?;
    let found = sha256(&base.data);
    if !found.eq_ignore_ascii_case(&file.base_sha256) {
        return Err(vec![in_archive(format!(
            "the client's entry is not the one the mod was made from: its SHA-256 is {found}, the manifest's {}",
            file.base_sha256
        ))]);
    }
    let content = edited.content(file, &base.data)?;
    entry
        .set_content(&content.bytes)
        .map_err(|error| vec![in_archive(error.to_string())])?;
    Ok(content.notes)
}

/// The ARC or ARCC archive at `path`.
pub(crate) fn read_resources(path: &Path) -> Result<ResourceArchive, String> {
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
pub(crate) fn manifest_text(manifest: &ModManifest, form: TextForm) -> Result<String, String> {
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
pub(crate) fn print_findings(findings: &[Finding], out: &mut impl Write) -> Result<(), Failure> {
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
