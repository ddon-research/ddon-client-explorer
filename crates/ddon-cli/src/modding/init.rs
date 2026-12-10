//! `mod init` and `mod add`: creating and updating a mod's `mod.json` manifest.

use super::{ModFile, ModManifest, read_resources, sha256};
use crate::pack::entry_named;
use crate::{Context, Failure, inputs};
use clap::Args;
use ddon_client::BuildNumber;
use ddon_client_fs::{ClientFolder, relative_path};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The arguments of `mod init`.
#[derive(Args, Debug)]
pub(crate) struct InitArgs {
    /// The client folder (its native folder or `rom`), used to read the build from
    /// `dlinfo/versionlist`; without it, the one `DDON_CLIENT_DIR` names.
    #[arg(long, visible_alias = "rom")]
    client: Option<PathBuf>,
    /// The mod's folder where `mod.json` is written.
    #[arg(short = 'o', long)]
    out: PathBuf,
}

/// The arguments of `mod add`.
#[derive(Args, Debug)]
pub(crate) struct AddArgs {
    /// The mod's folder, holding `mod.json`.
    folder: PathBuf,
    /// The archive the entry replaces, relative to the client's `rom` folder.
    #[arg(long)]
    archive: String,
    /// The entry inside the archive, as `extract` names its file (`<path>.<ext>`).
    #[arg(long)]
    entry: String,
    /// The edited file (or extracted shader package directory) inside the mod's folder.
    #[arg(long)]
    file: PathBuf,
    /// The client folder (its native folder or `rom`) to compute `base_sha256` from; without
    /// it, the one `DDON_CLIENT_DIR` names.
    #[arg(long, visible_alias = "rom")]
    client: Option<PathBuf>,
    /// The sidecar file for a glTF or BMFont document, inside the mod's folder.
    #[arg(long)]
    sidecar: Option<PathBuf>,
    /// The base entry's SHA-256 in hex when no client folder is available.
    #[arg(long)]
    base_sha256: Option<String>,
}

/// `mod init`: writes or updates `<out>/mod.json` with the client build.
pub(super) fn run_init(
    args: &InitArgs,
    context: &Context,
    given: Option<BuildNumber>,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let client = resolve_build_string(args.client.as_deref(), context, given)?;
    let yaml_path = args.out.join("mod.yaml");
    if yaml_path.is_file() {
        return Err(Failure::Refused(format!(
            "{}: a mod's folder already holds mod.yaml",
            args.out.display()
        )));
    }
    let manifest_path = args.out.join("mod.json");
    let mut manifest = if manifest_path.is_file() {
        let bytes = std::fs::read(&manifest_path).map_err(Failure::Input)?;
        let mut existing = ModManifest::from_json_slice(&bytes)
            .map_err(|error| Failure::Refused(format!("{}: {error}", manifest_path.display())))?;
        existing.client.clone_from(&client);
        existing
    } else {
        ModManifest {
            client: client.clone(),
            files: Vec::new(),
        }
    };
    write_validated_manifest(&manifest_path, &mut manifest)?;
    writeln!(out, "wrote\t{}\tclient {client}", manifest_path.display())?;
    Ok(())
}

/// `mod add`: adds or updates one entry in `<folder>/mod.json`.
pub(super) fn run_add(
    args: &AddArgs,
    context: &Context,
    given: Option<BuildNumber>,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let manifest_path = args.folder.join("mod.json");
    if !manifest_path.is_file() {
        return Err(Failure::Refused(format!(
            "{}: no mod.json in this folder; run `mod init` first",
            args.folder.display()
        )));
    }
    let bytes = std::fs::read(&manifest_path).map_err(Failure::Input)?;
    let mut manifest = ModManifest::from_json_slice(&bytes)
        .map_err(|error| Failure::Refused(format!("{}: {error}", manifest_path.display())))?;

    let archive_rel = relative_path(&args.archive)
        .map_err(|error| Failure::Refused(format!("{}: {error}", args.archive)))?;
    let archive = crate::archive_name(&archive_rel);
    let entry_rel = relative_path(&args.entry)
        .map_err(|error| Failure::Refused(format!("{}: {error}", args.entry)))?;
    let entry = crate::archive_name(&entry_rel);

    let document = resolve_in_mod(&args.folder, &args.file)?;
    let sidecar = args
        .sidecar
        .as_deref()
        .map(|path| resolve_in_mod(&args.folder, path))
        .transpose()?;

    let base_sha256 = compute_base_sha256(
        args.client.as_deref(),
        &archive_rel,
        &entry,
        args.base_sha256.as_deref(),
        context,
        given,
    )?;

    let new_file = ModFile {
        document: document.clone(),
        sidecar,
        archive: archive.clone(),
        entry: entry.clone(),
        base_sha256,
    };

    let action = if let Some(existing) = manifest.files.iter_mut().find(|existing| {
        existing
            .archive
            .replace('\\', "/")
            .eq_ignore_ascii_case(&archive)
            && existing
                .entry
                .replace('\\', "/")
                .eq_ignore_ascii_case(&entry)
    }) {
        *existing = new_file;
        "updated"
    } else {
        manifest.files.push(new_file);
        "added"
    };

    write_validated_manifest(&manifest_path, &mut manifest)?;
    writeln!(out, "{action}\t{archive}\t{entry}\t{document}")?;
    Ok(())
}

fn resolve_client(
    named: Option<&Path>,
    context: &Context,
) -> Result<Option<ClientFolder>, Failure> {
    match named {
        Some(dir) => {
            let folder = ClientFolder::resolve(Some(dir.as_os_str().to_owned()), context.is_dir);
            match &folder {
                ClientFolder::Available(_) => Ok(Some(folder)),
                ClientFolder::Unavailable(reason) => {
                    Err(Failure::Refused(format!("no client folder: {reason}")))
                }
            }
        }
        None => match &context.client_from_env {
            ClientFolder::Available(_) => Ok(Some(context.client_from_env.clone())),
            ClientFolder::Unavailable(_) => Ok(None),
        },
    }
}

fn resolve_build_string(
    named: Option<&Path>,
    context: &Context,
    given: Option<BuildNumber>,
) -> Result<String, Failure> {
    let from_folder = match resolve_client(named, context)? {
        Some(folder) => {
            crate::folder_build(&folder, given, context.files.read)?.and_then(|build| build.number)
        }
        None => None,
    };
    from_folder
        .or(given)
        .map(|build| build.to_string())
        .ok_or_else(|| {
            Failure::Refused(
                "mod init needs --client-build or a client folder with dlinfo/versionlist"
                    .to_owned(),
            )
        })
}

fn resolve_in_mod(mod_dir: &Path, target: &Path) -> Result<String, Failure> {
    if let Ok(rel) = target.strip_prefix(mod_dir) {
        let joined = mod_dir.join(rel);
        if !joined.exists() {
            return Err(Failure::Refused(format!("{}: not found", target.display())));
        }
        return normalize_rel(rel, target);
    }
    if target.is_relative() && mod_dir.join(target).exists() {
        return normalize_rel(target, target);
    }
    if let (Ok(canon_mod), Ok(canon_target)) = (
        std::fs::canonicalize(mod_dir),
        std::fs::canonicalize(target),
    ) && let Ok(rel) = canon_target.strip_prefix(&canon_mod)
    {
        return normalize_rel(rel, target);
    }
    if target.exists() {
        return Err(Failure::Refused(format!(
            "{}: edited file must be inside {}",
            target.display(),
            mod_dir.display()
        )));
    }
    Err(Failure::Refused(format!("{}: not found", target.display())))
}

fn normalize_rel(rel: &Path, display_path: &Path) -> Result<String, Failure> {
    let normalized = relative_path(&crate::archive_name(rel))
        .map_err(|error| Failure::Refused(format!("{}: {error}", display_path.display())))?;
    let text = crate::archive_name(&normalized);
    if text.is_empty() {
        return Err(Failure::Refused(format!(
            "{}: path inside the mod folder is empty",
            display_path.display()
        )));
    }
    Ok(text)
}

fn compute_base_sha256(
    client_arg: Option<&Path>,
    archive_rel: &Path,
    entry: &str,
    given_sha: Option<&str>,
    context: &Context,
    given_build: Option<BuildNumber>,
) -> Result<String, Failure> {
    let parsed_given = given_sha.map(validate_sha256).transpose()?;
    let Some(ClientFolder::Available(dirs)) = resolve_client(client_arg, context)? else {
        return parsed_given.ok_or_else(|| {
            Failure::Refused(
                "no client folder to compute base_sha256: pass --client, set DDON_CLIENT_DIR, or pass --base-sha256".to_owned(),
            )
        });
    };
    if given_build.is_some() {
        let folder = ClientFolder::Available(dirs.clone());
        crate::folder_build(&folder, given_build, context.files.read)?;
    }
    let source = dirs.rom.join(archive_rel);
    let mut resources = read_resources(&source)
        .map_err(|what| Failure::Refused(format!("{}: {what}", source.display())))?;
    let found_entry = entry_named(&mut resources, entry).map_err(|what| {
        Failure::Refused(format!("{entry} in {}: {what}", archive_rel.display()))
    })?;
    let base = found_entry.inflate().map_err(|error| {
        Failure::Refused(format!("{entry} in {}: {error}", archive_rel.display()))
    })?;
    let computed = sha256(&base.data);
    if let Some(given_hex) = parsed_given
        && !given_hex.eq_ignore_ascii_case(&computed)
    {
        return Err(Failure::Refused(format!(
            "--base-sha256 {given_hex} disagrees with the client entry's SHA-256 {computed}"
        )));
    }
    Ok(computed)
}

fn validate_sha256(hex: &str) -> Result<String, Failure> {
    if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(hex.to_ascii_lowercase())
    } else {
        Err(Failure::Refused(format!(
            "{hex}: expected 64 hexadecimal digits for SHA-256"
        )))
    }
}

fn write_validated_manifest(path: &Path, manifest: &mut ModManifest) -> Result<(), Failure> {
    let text = manifest
        .to_json_pretty()
        .map_err(|error| Failure::Refused(error.to_string()))?;
    *manifest = ModManifest::from_json_slice(text.as_bytes())
        .map_err(|error| Failure::Refused(error.to_string()))?;
    inputs::write(path, text.as_bytes()).map_err(Failure::Output)
}
