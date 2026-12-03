//! Where a texture a material names is found: a loose `<path>.tex` under a texture folder
//! first, then the client's archives through their index, the model's own archive before the
//! others. A path the archives hold only as a render target (`rRenderTargetTexture`) is drawn at
//! run time and has no file; the class decides it, never the path.

use super::sidecar::{TextureLookup, TextureOrigin};
use crate::inputs;
use ddon_client::container::Cipher;
use ddon_client::dti;
use ddon_client_fs::{ArchiveIndex, Holder, ReadRange};
use std::path::{Path, PathBuf};

/// The client's archives a lookup reads: their index, how an archive's bytes are read, the
/// cipher, and the model's own archive.
pub struct ClientTextures<'a> {
    /// The index of the client's archives.
    pub index: &'a ArchiveIndex,
    /// Reads a range of an archive by its path in the index.
    pub read: &'a ReadRange<'a>,
    /// The ARCC cipher.
    pub cipher: &'a Cipher,
    /// The model's own archive, as the index names it (relative to `rom`), looked in first.
    pub own: Option<&'a Path>,
}

/// The routes a texture is looked up through, in order: loose files under `roots`, then the
/// client's archives where there are some.
pub struct TextureRoutes<'a> {
    /// The folders a loose `<path>.tex` is looked for under, in order.
    pub roots: Vec<PathBuf>,
    /// The client's archives.
    pub client: Option<ClientTextures<'a>>,
}

impl TextureRoutes<'_> {
    /// The `.tex` file of `path` (as a material names it, without its extension) and where it
    /// was found, or why it was not.
    pub fn lookup(&self, path: &str) -> TextureLookup {
        self.route(path, Reading::Content)
    }

    /// Where the `.tex` file of `path` is, or why there is none, as [`TextureRoutes::lookup`]
    /// finds it, without reading it: an indexed entry names no differing holder.
    pub fn locate(&self, path: &str) -> TextureOrigin {
        let found = self.route(path, Reading::LocationOnly).origin;
        found.unwrap_or_else(|| TextureOrigin::Absent {
            tried: Vec::new(),
            held_as: Vec::new(),
        })
    }

    fn route(&self, path: &str, reading: Reading) -> TextureLookup {
        let mut tried = Vec::new();
        if let Some(found) = loose(&self.roots, path, &mut tried, reading) {
            return found;
        }
        match &self.client {
            Some(client) => client.lookup(path, tried, reading),
            None => absent(path, tried, Vec::new()),
        }
    }
}

/// Whether a lookup reads the file it finds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    /// The file is read, and an indexed entry compared with the other holders.
    Content,
    /// Only where the file is.
    LocationOnly,
}

/// The bytes of a lookup that read nothing.
fn not_read() -> Result<Vec<u8>, String> {
    Err("not read".to_owned())
}

impl ClientTextures<'_> {
    fn lookup(&self, path: &str, mut tried: Vec<String>, reading: Reading) -> TextureLookup {
        let texture = dti::type_id_of_class("rTexture");
        let render_target = dti::type_id_of_class("rRenderTargetTexture");
        if let Some(own) = self.own {
            tried.push(format!("the model's archive {}", shown(own)));
        }
        tried.push(format!(
            "the index of {} archives",
            self.index.archives().len()
        ));
        let found = texture.and_then(|texture| self.index.resolve(path, texture, self.own));
        if let Some(holder) = found {
            return self.found(path, holder, texture, reading);
        }
        let others = self.index.holders_of_path(path);
        if let Some(target) = others
            .iter()
            .find(|holder| Some(holder.info.type_id) == render_target)
        {
            let holder = shown(self.index.archive_of(target));
            return TextureLookup {
                bytes: Err(format!(
                    "{path} is a render target in {holder}, drawn at run time: no file holds it"
                )),
                origin: Some(TextureOrigin::RunTimeOnly { holder }),
            };
        }
        let mut held_as: Vec<String> = others
            .iter()
            .map(|holder| {
                dti::class_of(holder.info.type_id).map_or_else(
                    || format!("0x{:08x}", holder.info.type_id),
                    |class| class.name.to_owned(),
                )
            })
            .collect();
        held_as.dedup();
        absent(path, tried, held_as)
    }

    /// The entry `holder` records, and where it was: the own archive, or another the index
    /// order picked, with the other holders whose content differs.
    fn found(
        &self,
        path: &str,
        holder: &Holder,
        texture: Option<u32>,
        reading: Reading,
    ) -> TextureLookup {
        let archive = self.index.archive_of(holder);
        let bytes = match reading {
            Reading::Content => self
                .index
                .read_entry(holder, self.read, self.cipher)
                .map_err(|error| error.to_string()),
            Reading::LocationOnly => not_read(),
        };
        let is_own = self.own.is_some_and(|own| same_archive(own, archive));
        let origin = if is_own {
            TextureOrigin::OwnArchive {
                archive: shown(archive),
                record: holder.record,
            }
        } else {
            let differing = match (&bytes, texture) {
                (Ok(content), Some(texture)) => self.differing(path, texture, holder, content),
                _ => Vec::new(),
            };
            TextureOrigin::Indexed {
                archive: shown(archive),
                record: holder.record,
                differing,
            }
        };
        TextureLookup {
            origin: Some(origin),
            bytes,
        }
    }

    /// The other archives holding `path` whose entry is not `content`, or does not read.
    fn differing(&self, path: &str, texture: u32, chosen: &Holder, content: &[u8]) -> Vec<String> {
        self.index
            .holders(path, texture)
            .iter()
            .filter(|other| other.archive != chosen.archive)
            .filter(|other| {
                self.index
                    .read_entry(other, self.read, self.cipher)
                    .map_or(true, |other| other != content)
            })
            .map(|other| shown(self.index.archive_of(other)))
            .collect()
    }
}

/// The loose `<path>.tex` under the first of `roots` that holds it, noting the route in
/// `tried` when none does.
fn loose(
    roots: &[PathBuf],
    path: &str,
    tried: &mut Vec<String>,
    reading: Reading,
) -> Option<TextureLookup> {
    let relative: PathBuf = path.split(['\\', '/']).collect();
    for root in roots {
        let file = inputs::with_suffix(&root.join(&relative), "tex");
        if file.is_file() {
            return Some(TextureLookup {
                bytes: match reading {
                    Reading::Content => {
                        std::fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))
                    }
                    Reading::LocationOnly => not_read(),
                },
                origin: Some(TextureOrigin::Loose {
                    file: file.display().to_string(),
                }),
            });
        }
    }
    if !roots.is_empty() {
        tried.push(format!("loose files under {} folders", roots.len()));
    }
    None
}

/// No route found `path`.
fn absent(path: &str, tried: Vec<String>, held_as: Vec<String>) -> TextureLookup {
    let routes = if tried.is_empty() {
        "no texture folder or client folder".to_owned()
    } else {
        tried.join(", ")
    };
    let held = if held_as.is_empty() {
        String::new()
    } else {
        format!("; the archives hold it as {}", held_as.join(", "))
    };
    TextureLookup {
        bytes: Err(format!("no {path}.tex in {routes}{held}")),
        origin: Some(TextureOrigin::Absent { tried, held_as }),
    }
}

/// An archive's path as the sidecar shows it: `/` between folders.
fn shown(archive: &Path) -> String {
    archive.to_string_lossy().replace('\\', "/")
}

/// Whether two archive paths name the same archive: without ASCII case, either separator.
fn same_archive(a: &Path, b: &Path) -> bool {
    shown(a).eq_ignore_ascii_case(&shown(b))
}
