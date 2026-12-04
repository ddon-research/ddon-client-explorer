//! The files a built entry names that the client does not hold: each resource the entry's
//! class names ([`ddon_client::deps::references`]) that the client's own entry does not,
//! looked up through the client's archives with what it names in turn. A layout record whose
//! unit has no object parameter record, or whose object's model no archive holds, is one.

use crate::model::client::{self, Opened};
use crate::{Context, Failure};
use ddon_client::Layout;
use ddon_client::deps::{Named, Need, Reading, Reference, names_references, references};
use ddon_client_fs::Status;
use std::cell::OnceCell;
use std::path::{Path, PathBuf};

/// The client a check looks references up in, opened the first time an entry adds one.
pub(super) struct ClientLookup<'a> {
    rom: PathBuf,
    context: &'a Context,
    opened: OnceCell<Result<Opened, String>>,
}

/// An entry set beside the client's: its class's DTI id, its path in the archives (without the
/// extension), its archive (relative to `rom`), and its content in the client and as built.
pub(super) struct Compared<'a> {
    pub(super) type_id: u32,
    pub(super) path: &'a str,
    pub(super) archive: &'a Path,
    pub(super) client: &'a [u8],
    pub(super) built: &'a [u8],
}

impl<'a> ClientLookup<'a> {
    pub(super) fn new(rom: &Path, context: &'a Context) -> Self {
        Self {
            rom: rom.to_path_buf(),
            context,
            opened: OnceCell::new(),
        }
    }

    /// Each resource `compared`'s built entry needs, and the client's does not name, that is
    /// missing from the client, with why.
    pub(super) fn missing(&self, compared: &Compared<'_>) -> Result<Vec<String>, String> {
        let added = added(compared)?;
        if added.is_empty() {
            return Ok(Vec::new());
        }
        let opened = self
            .opened
            .get_or_init(|| {
                client::open(Some(&self.rom), self.context).map_err(|failure: Failure| {
                    format!("the client's archives do not open: {failure}")
                })
            })
            .as_ref()
            .map_err(Clone::clone)?;
        let reader = opened.reader();
        let files = opened
            .files(&reader)
            .map_err(|failure| failure.to_string())?;
        let resolver = client::resolver(&files, Some(compared.archive));
        let objects = ddon_client_fs::object_table(&resolver).ok();
        let reading = Reading {
            layout: Layout::Pc,
            effect: Some(files.effect),
            objects: objects.as_ref(),
        };
        let mut missing = Vec::new();
        for reference in &added {
            let tree = resolver.tree(&reference.key, &reading);
            for placed in tree.walk() {
                if !matches!(placed.node.status(), Status::Absent | Status::Unreadable) {
                    continue;
                }
                let reaches = if placed.path.is_empty() {
                    String::new()
                } else {
                    format!(
                        ", which reaches {} through {}",
                        placed.node.key, placed.path
                    )
                };
                missing.push(format!(
                    "it names {} ({}){reaches}: {}",
                    reference.key,
                    reference.edge,
                    placed.node.why().unwrap_or_default()
                ));
            }
        }
        Ok(missing)
    }
}

/// The resources `compared`'s built entry needs that the client's entry does not name.
fn added(compared: &Compared<'_>) -> Result<Vec<Reference>, String> {
    if !names_references(compared.type_id) {
        return Ok(Vec::new());
    }
    let reading = Reading {
        layout: Layout::Pc,
        effect: None,
        objects: None,
    };
    let of = |bytes| {
        let named = Named {
            type_id: compared.type_id,
            path: compared.path,
            bytes,
        };
        references(&named, &reading).map_err(|error| error.to_string())
    };
    let before = of(compared.client)?;
    Ok(of(compared.built)?
        .into_iter()
        .filter(|reference| reference.need == Need::Required && !before.contains(reference))
        .collect())
}
