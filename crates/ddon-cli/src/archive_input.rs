//! In-place reading of archive entries for asset commands when an input path names an archive
//! entry rather than a local file.

use crate::model::lookup::{self, Client};
use crate::{Context, Failure};
use ddon_client::container::Cipher;
use ddon_client::dti::{extension_of, type_id_of_class};
use ddon_client::index::{ByteSource, SourceName};
use ddon_client_fs::ClientFolder;
use std::path::{Path, PathBuf};

/// An entry resolved and read in place from a client folder's archives or loose files.
pub(crate) struct ResolvedEntry {
    /// Archive path under `rom` (`None` when read from a loose file under `nativePC`).
    pub(crate) archive: Option<String>,
    /// Archive-internal path without extension (`\`-separated).
    pub(crate) path: String,
    /// Resource DTI class type id.
    pub(crate) type_id: u32,
    /// Inflated entry bytes.
    pub(crate) bytes: Vec<u8>,
}

/// A loaded input file, either read directly from disk or resolved from a client archive.
pub(crate) struct LoadedInput {
    /// Display or archive source path (with extension for archive entries).
    pub(crate) source_path: String,
    /// File stem of the input.
    pub(crate) stem: String,
    /// Raw file bytes (inflated if from an archive).
    pub(crate) bytes: Vec<u8>,
    /// Whether the input came from a local file on disk.
    pub(crate) is_local: bool,
}

enum ClientState {
    Unopened,
    Unavailable,
    Open(Box<(Client, Cipher)>),
}

/// Lazily opens the client folder and PC cipher only when at least one requested input is not a
/// local file on disk.
pub(crate) struct InputLoader<'a> {
    client_arg: Option<&'a Option<PathBuf>>,
    archive: Option<&'a str>,
    context: &'a Context,
    state: ClientState,
}

impl<'a> InputLoader<'a> {
    pub(crate) fn new(
        client_arg: Option<&'a Option<PathBuf>>,
        archive: Option<&'a str>,
        context: &'a Context,
    ) -> Self {
        Self {
            client_arg,
            archive,
            context,
            state: ClientState::Unopened,
        }
    }

    /// Opens (or reuses) the `(Client, Cipher)` pair if a client folder is available.
    pub(crate) fn client(&mut self) -> Result<Option<(&Client, &Cipher)>, Failure> {
        if matches!(self.state, ClientState::Unopened) {
            self.state = match open_client(self.client_arg, self.context)? {
                Some(client) => ClientState::Open(Box::new((
                    client,
                    Cipher::pc().map_err(Failure::Container)?,
                ))),
                None => ClientState::Unavailable,
            };
        }
        Ok(match &self.state {
            ClientState::Open(pair) => Some((&pair.0, &pair.1)),
            ClientState::Unopened | ClientState::Unavailable => None,
        })
    }

    /// Loads one input from disk if it exists locally, otherwise from the client archive.
    pub(crate) fn load_one(
        &mut self,
        path: &Path,
        classes: &[&str],
    ) -> Result<LoadedInput, Failure> {
        if path.is_file() {
            return read_local_input(path);
        }
        let archive = self.archive;
        if let Some((client, cipher)) = self.client()? {
            let resolved = read_entry(client, cipher, path, classes, archive)?;
            let slashed = resolved.path.replace('\\', "/");
            let stem = stem_of(Path::new(&slashed));
            let ext = extension_of(resolved.type_id);
            return Ok(LoadedInput {
                source_path: format!("{slashed}.{ext}"),
                stem,
                bytes: resolved.bytes,
                is_local: false,
            });
        }
        read_local_input(path)
    }

    /// Loads every path in `paths`, opening the client only if at least one is not a local file.
    pub(crate) fn load_many(
        &mut self,
        paths: &[PathBuf],
        classes: &[&str],
    ) -> Result<Vec<LoadedInput>, Failure> {
        paths
            .iter()
            .map(|path| self.load_one(path, classes))
            .collect()
    }
}

fn read_local_input(path: &Path) -> Result<LoadedInput, Failure> {
    let bytes = std::fs::read(path)
        .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))?;
    Ok(LoadedInput {
        source_path: path.display().to_string(),
        stem: stem_of(path),
        bytes,
        is_local: true,
    })
}

fn stem_of(path: &Path) -> String {
    path.file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
}

/// Opens the client folder named by `--client` (if given) or `DDON_CLIENT_DIR` when available.
/// Returns `Ok(None)` when `--client` was omitted and `DDON_CLIENT_DIR` is not set.
pub(crate) fn open_client(
    client_arg: Option<&Option<PathBuf>>,
    context: &Context,
) -> Result<Option<Client>, Failure> {
    let folder = match client_arg {
        Some(Some(dir)) => {
            ClientFolder::resolve(Some(dir.clone().into_os_string()), context.is_dir)
        }
        Some(None) => context.client_from_env.clone(),
        None => match &context.client_from_env {
            ClientFolder::Available(_) => context.client_from_env.clone(),
            ClientFolder::Unavailable(_) => return Ok(None),
        },
    };
    lookup::client(Some(folder))
}

/// Resolves and reads `raw_path` from `client`'s archive index (or loose files), matching any
/// class in `classes`.
pub(crate) fn read_entry(
    client: &Client,
    cipher: &Cipher,
    raw_path: &Path,
    classes: &[&str],
    own_archive: Option<&str>,
) -> Result<ResolvedEntry, Failure> {
    let normalized = raw_path
        .to_string_lossy()
        .replace('/', "\\")
        .trim_start_matches('\\')
        .to_owned();
    let given_ext = Path::new(&normalized)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);

    let mut candidates = Vec::new();
    for &class_name in classes {
        let Some(type_id) = type_id_of_class(class_name) else {
            continue;
        };
        let ext = extension_of(type_id);
        let stripped = strip_ext_ci(&normalized, &ext);
        let ext_matches = given_ext
            .as_deref()
            .is_none_or(|found| found.eq_ignore_ascii_case(&ext));
        if classes.len() > 1 && given_ext.is_some() && !ext_matches {
            continue;
        }
        candidates.push((stripped.to_owned(), type_id, ext));
    }

    for (entry_path, type_id, ext) in &candidates {
        if let Some(holder) = client.index.resolve(entry_path, *type_id, own_archive) {
            let bytes = client
                .index
                .read_entry(holder, &client.source, cipher)
                .map_err(|error| Failure::Refused(error.to_string()))?;
            return Ok(ResolvedEntry {
                archive: Some(client.index.archive_of(holder).to_owned()),
                path: holder.info.path_text(),
                type_id: *type_id,
                bytes,
            });
        }
        if own_archive.is_none()
            && let Some(loose_name) = ddon_client::index::loose_name(entry_path, ext)
            && let Some(loose) = client.index.loose_file(&loose_name)
        {
            let bytes = client
                .source
                .read(&SourceName::Loose(loose.to_owned()))
                .map_err(|error| Failure::Refused(format!("{loose}: {error}")))?;
            return Ok(ResolvedEntry {
                archive: None,
                path: entry_path.clone(),
                type_id: *type_id,
                bytes,
            });
        }
    }

    let expected = classes.join(" or ");
    Err(Failure::Refused(format!(
        "{}: no {expected} entry in the client's archives",
        raw_path.display()
    )))
}

fn strip_ext_ci<'a>(path: &'a str, ext: &str) -> &'a str {
    let suffix = format!(".{ext}");
    let tail = path.len().saturating_sub(suffix.len());
    if path
        .as_bytes()
        .get(tail..)
        .is_some_and(|end| end.eq_ignore_ascii_case(suffix.as_bytes()))
    {
        &path[..tail]
    } else {
        path
    }
}
