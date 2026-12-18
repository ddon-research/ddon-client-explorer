//! Where a resource another names is found, and the tree of every resource a file names.
//!
//! A resource is looked up, in order: as a file the caller names for its key; as a loose file
//! under each loose folder in turn (`<folder>/<path>.<extension>`), or for a file of the native
//! folder under that folder; then in the client's archives through their index, the own
//! archive first, then the archives named as loaded in their order, then the archives in sorted
//! path order. A screen's texture, font or message is first looked for at its loaded variant
//! ([`deps::loaded_variant`]), then at its path as written; a screen's or a font's resource is
//! compared with every other holder of its path. A render target
//! (`rRenderTargetTexture`), named as one or as a texture the archives hold only as one, is drawn
//! at run time and has no file; the class decides it, never the path.
//!
//! The tree walks each resource's references ([`deps::references`]) from a root: each node
//! records where its resource was found or why not, its children sorted by edge and key. A
//! resource that applies only where there is one and is found nowhere is no node; a resource
//! that names one of its own ancestors is unreadable, `cycle`.

mod error;
mod node;

pub use error::{LookupError, ReferencesError};
pub use node::{Completeness, Node, Placed, Status, Strictness};

use crate::container::Cipher;
use crate::deps::{self, Edge, Named, Need, Reading, Reference, ResourceKey};
use crate::dti::{self, ResPathId};
use crate::index::{ArchiveIndex, ByteSource, Holder, SourceName, loose_name, same_archive};
use serde::{Deserialize, Serialize};

/// Where a lookup found a resource's file, or why it found none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "route", rename_all = "snake_case", deny_unknown_fields)]
pub enum Origin {
    /// A loose file, which wins over every archive: a file named for the key, under a loose
    /// folder, or in the native folder.
    Loose {
        /// The file.
        file: String,
    },
    /// An entry of the own archive.
    OwnArchive {
        /// The archive, relative to the client's `rom` folder.
        archive: String,
        /// The entry's place in the archive's table.
        record: usize,
        /// The other archives that hold the path with other content.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        differing: Vec<String>,
    },
    /// An entry the client's archive index found in another archive: the first of the
    /// archives named as loaded that holds it, else the first holder in sorted archive order.
    Indexed {
        /// The archive, relative to the client's `rom` folder.
        archive: String,
        /// The entry's place in the archive's table.
        record: usize,
        /// The other archives that hold the path with other content.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        differing: Vec<String>,
    },
    /// The path is a render target (`rRenderTargetTexture`), which the game draws at run time:
    /// no file holds its pixels.
    RunTimeOnly {
        /// The first archive that holds the render target's record.
        holder: String,
    },
    /// No route found the resource.
    Absent {
        /// The routes tried, in order.
        tried: Vec<String>,
        /// The classes the client's archives hold the path as, where they hold it as other
        /// than the class looked for, by name.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        held_as: Vec<String>,
    },
}

impl Origin {
    /// Whether a route found a file.
    pub fn found(&self) -> bool {
        matches!(
            self,
            Self::Loose { .. } | Self::OwnArchive { .. } | Self::Indexed { .. }
        )
    }
}

/// A lookup: where it went, and the file's bytes or why there are none.
#[derive(Debug)]
pub struct Lookup {
    /// Where the file was found, or why it was not; `None` where the caller does not say.
    pub origin: Option<Origin>,
    /// The file's bytes, or why there are none.
    pub bytes: Result<Vec<u8>, LookupError>,
}

impl From<Result<Vec<u8>, LookupError>> for Lookup {
    /// A lookup that says only what it found.
    fn from(bytes: Result<Vec<u8>, LookupError>) -> Self {
        Self {
            origin: None,
            bytes,
        }
    }
}

/// The client's archives a lookup reads: their index, the source their bytes are read
/// through, the cipher, and the own archive.
pub struct ClientArchives<'a> {
    /// The index of the client's archives.
    pub index: &'a ArchiveIndex,
    /// The source that holds the archives, by their names in the index.
    pub source: &'a dyn ByteSource,
    /// The ARCC cipher.
    pub cipher: &'a Cipher,
    /// The own archive, as the index names it (under `rom`), looked in first.
    pub own: Option<&'a str>,
}

/// A file named for a key, which every other route gives way to.
pub struct Pinned<'a> {
    /// The key.
    pub key: ResourceKey,
    /// The source that holds the file.
    pub source: &'a dyn ByteSource,
    /// The file.
    pub file: SourceName,
}

/// The routes a resource is looked up through, in order.
#[derive(Default)]
pub struct Resolver<'a> {
    /// The files named for keys.
    pub pinned: Vec<Pinned<'a>>,
    /// The folders a loose `<path>.<extension>` is looked for under, in order, each a source
    /// whose loose files are named by their path under it.
    pub roots: Vec<Box<dyn ByteSource + 'a>>,
    /// The client's native folder, which holds the files outside the archives, by their path
    /// under it.
    pub native: Option<&'a dyn ByteSource>,
    /// The client's archives.
    pub archives: Option<ClientArchives<'a>>,
    /// The archives named as loaded, as the index names them, looked in after the own archive
    /// and before the others, in order.
    pub loaded: Vec<String>,
    /// The language short name ([`deps::LANGUAGE_SHORT_NAMES`]) a screen's loaded variants
    /// take; without it a language token stays as written.
    pub language: Option<String>,
}

/// A resource another names, and where a lookup finds it, without reading it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Referenced {
    /// How the resource is named, and the resource.
    pub reference: Reference,
    /// Where its file is, or why there is none.
    pub origin: Origin,
}

/// Whether a lookup reads the file it finds, and compares an indexed entry with the other
/// holders.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// The file is read, and an indexed entry compared with the other holders.
    Compared,
    /// The file is read, and the entry compared with the other holders wherever it is: a
    /// screen's resource, which the game takes from what is loaded.
    ComparedEverywhere,
    /// The file is read.
    Content,
    /// Only where the file is.
    LocationOnly,
}

/// The bytes of a lookup that read nothing.
fn not_read() -> Result<Vec<u8>, LookupError> {
    Err(LookupError::NotRead)
}

impl Resolver<'_> {
    /// The file of `key` and where it was found, or why it was not: an indexed entry with the
    /// other holders whose content differs.
    pub fn lookup(&self, key: &ResourceKey) -> Lookup {
        self.route(key, Mode::Compared)
    }

    /// The file of `key` and where it was found, or why it was not: reads only the chosen
    /// entry without comparing other holders for differences.
    pub fn read_content(&self, key: &ResourceKey) -> Lookup {
        self.route(key, Mode::Content)
    }

    /// Where the file of `key` is, or why there is none, as [`Resolver::lookup`] finds it,
    /// without reading it: an indexed entry names no differing holder.
    pub fn locate(&self, key: &ResourceKey) -> Origin {
        self.route(key, Mode::LocationOnly)
            .origin
            .unwrap_or_else(|| Origin::Absent {
                tried: Vec::new(),
                held_as: Vec::new(),
            })
    }

    /// The resources `key`'s file (or, for a record key, its record) names, one level: each
    /// with where a lookup finds it, none of them read. `Err` where `key`'s file is not found
    /// or does not read.
    pub fn references(
        &self,
        key: &ResourceKey,
        reading: &Reading<'_>,
    ) -> Result<Vec<Referenced>, ReferencesError> {
        let references = if let ResourceKey::Record { table, id } = key {
            deps::record_references(table, *id, reading)?.ok_or_else(|| {
                ReferencesError::MissingRecord {
                    table: (**table).clone(),
                    id: *id,
                }
            })?
        } else {
            let bytes = self.route(key, Mode::Content).bytes?;
            let (Some(type_id), Some(path)) = (key.type_id(), self.path_of(key)) else {
                return Ok(Vec::new());
            };
            let named = Named {
                type_id,
                path: &path,
                bytes: &bytes,
            };
            deps::references(&named, reading)?
        };
        Ok(references
            .into_iter()
            .map(|reference| Referenced {
                origin: self.locate(&reference.key),
                reference,
            })
            .collect())
    }

    /// The tree of `key` and every resource it names, read in `reading`'s layout.
    pub fn tree(&self, key: &ResourceKey, reading: &Reading<'_>) -> Node {
        self.tree_with(key, Vec::new(), reading)
    }

    /// The tree of `key` as [`Resolver::tree`] walks it, with `more`, resources the file does
    /// not name and that load with it (a stage's layouts), walked as its children too.
    pub fn tree_with(
        &self,
        key: &ResourceKey,
        more: Vec<Reference>,
        reading: &Reading<'_>,
    ) -> Node {
        let mut ancestors = Vec::new();
        let mut root = self.node(None, key, Need::Required, reading, &mut ancestors);
        self.append_children(&mut root, more, reading);
        root
    }

    /// Appends `references` as child nodes onto `node` (omitting `WherePresent` entries found
    /// nowhere) and sorts `node.children` by `(edge, key)`.
    pub fn append_children(
        &self,
        node: &mut Node,
        references: Vec<Reference>,
        reading: &Reading<'_>,
    ) {
        let mut ancestors = vec![node.key.clone()];
        self.children(node, references, reading, &mut ancestors);
        node.children
            .sort_by(|a, b| (&a.edge, &a.key).cmp(&(&b.edge, &b.key)));
    }

    /// `references`' nodes, each pushed to `node`'s children but one that applies only where
    /// there is one and is found nowhere.
    fn children(
        &self,
        node: &mut Node,
        references: Vec<Reference>,
        reading: &Reading<'_>,
        ancestors: &mut Vec<ResourceKey>,
    ) {
        for reference in references {
            let child = self.node(
                Some(reference.edge),
                &reference.key,
                reference.need,
                reading,
                ancestors,
            );
            let nowhere = matches!(child.origin, Origin::Absent { .. });
            if !(nowhere && reference.need == Need::WherePresent) {
                node.children.push(child);
            }
        }
    }

    /// Walks the node of the record `id` of `table`, found where its table is: absent where
    /// the table holds no record of its id.
    fn record(
        &self,
        node: &mut Node,
        table: &ResourceKey,
        id: i64,
        reading: &Reading<'_>,
        ancestors: &mut Vec<ResourceKey>,
    ) {
        if !node.origin.found() {
            return;
        }
        match deps::record_references(table, id, reading) {
            Ok(Some(references)) => {
                ancestors.push(node.key.clone());
                self.children(node, references, reading, ancestors);
                ancestors.pop();
            }
            Ok(None) => {
                node.origin = Origin::Absent {
                    tried: vec![format!("the records of {table}")],
                    held_as: Vec::new(),
                };
            }
            Err(error) => node.unreadable = Some(error.to_string()),
        }
    }

    fn node(
        &self,
        edge: Option<Edge>,
        key: &ResourceKey,
        need: Need,
        reading: &Reading<'_>,
        ancestors: &mut Vec<ResourceKey>,
    ) -> Node {
        let placed = |origin: Origin| Node {
            edge: edge.clone(),
            key: key.clone(),
            origin,
            unreadable: None,
            not_applied: Vec::new(),
            children: Vec::new(),
        };
        if let ResourceKey::Record { table, id } = key {
            let mut node = placed(self.locate(table));
            match need {
                Need::NotApplied(why) => node.not_applied.push(why.to_owned()),
                Need::Required | Need::WherePresent => {
                    self.record(&mut node, table, *id, reading, ancestors);
                }
            }
            return node;
        }
        if let Need::NotApplied(why) = need {
            let mut node = placed(self.locate(key));
            node.not_applied.push(why.to_owned());
            return node;
        }
        let walks = key.type_id().is_some_and(deps::names_references);
        let mode = if edge.as_ref().is_some_and(Edge::is_gui) {
            Mode::ComparedEverywhere
        } else if walks {
            Mode::Content
        } else {
            Mode::LocationOnly
        };
        let (key, found) = self.loaded_first(edge.as_ref(), key, mode, reading);
        let key = &key;
        let mut node = Node {
            edge,
            key: key.clone(),
            origin: found.origin.unwrap_or_else(|| Origin::Absent {
                tried: Vec::new(),
                held_as: Vec::new(),
            }),
            unreadable: None,
            not_applied: Vec::new(),
            children: Vec::new(),
        };
        if node.origin.found() && no_reader(key) {
            node.not_applied.push("no reader".to_owned());
        }
        if !walks || !node.origin.found() {
            return node;
        }
        if ancestors.contains(key) {
            node.unreadable = Some("cycle".to_owned());
            return node;
        }
        let bytes = match found.bytes {
            Ok(bytes) => bytes,
            Err(why) => {
                node.unreadable = Some(why.to_string());
                return node;
            }
        };
        let (Some(type_id), Some(path)) = (key.type_id(), self.path_of(key)) else {
            return node;
        };
        let named = Named {
            type_id,
            path: &path,
            bytes: &bytes,
        };
        let references = match deps::references(&named, reading) {
            Ok(references) => references,
            Err(error) => {
                node.unreadable = Some(error.to_string());
                return node;
            }
        };
        ancestors.push(key.clone());
        self.children(&mut node, references, reading, ancestors);
        ancestors.pop();
        node
    }

    /// The lookup of `key` named by `edge`: at its loaded variant where it has one and a route
    /// finds it there, else at `key`, whose absence names the variant tried.
    fn loaded_first(
        &self,
        edge: Option<&Edge>,
        key: &ResourceKey,
        mode: Mode,
        reading: &Reading<'_>,
    ) -> (ResourceKey, Lookup) {
        let variant = match (edge, key) {
            (Some(edge), ResourceKey::Path { type_id, path }) => {
                deps::loaded_variant(edge, path, self.language.as_deref(), reading.layout).map(
                    |path| ResourceKey::Path {
                        type_id: *type_id,
                        path,
                    },
                )
            }
            _ => None,
        };
        let Some(variant) = variant else {
            return (key.clone(), self.route(key, mode));
        };
        let found = self.route(&variant, mode);
        if found
            .origin
            .as_ref()
            .is_some_and(|origin| !matches!(origin, Origin::Absent { .. }))
        {
            return (variant, found);
        }
        let mut found = self.route(key, mode);
        if let Some(Origin::Absent { tried, .. }) = &mut found.origin {
            tried.insert(0, format!("the loaded variant {variant}"));
        }
        (key.clone(), found)
    }

    /// The path of the resource `key` names: a path key's own, or the path of the entry an id
    /// key's lookup finds.
    fn path_of(&self, key: &ResourceKey) -> Option<String> {
        match key {
            ResourceKey::Path { path, .. } => Some(path.clone()),
            ResourceKey::Id(id) => self
                .archives
                .as_ref()?
                .holder_of_id(*id)
                .map(|holder| holder.info.path_text()),
            ResourceKey::File(_) | ResourceKey::Record { .. } => None,
        }
    }

    /// The lookup of `key`; a render target found by any route is drawn at run time.
    fn route(&self, key: &ResourceKey, reading: Mode) -> Lookup {
        let found = self.find(key, reading);
        let render_target = dti::type_id_of_class("rRenderTargetTexture");
        let holder = match &found.origin {
            Some(Origin::Loose { file }) => file,
            Some(Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. }) => archive,
            _ => return found,
        };
        match key {
            ResourceKey::Path { type_id, path } if Some(*type_id) == render_target => {
                run_time_only(path, holder)
            }
            _ => found,
        }
    }

    fn find(&self, key: &ResourceKey, reading: Mode) -> Lookup {
        if let Some(pinned) = self.pinned.iter().find(|pinned| &pinned.key == key) {
            return loose_file(pinned.source, &pinned.file, reading);
        }
        let mut tried = Vec::new();
        match key {
            ResourceKey::Path { type_id, path } => {
                if let Some(found) = self.loose(path, *type_id, &mut tried, reading) {
                    return found;
                }
            }
            ResourceKey::File(path) => return self.find_file(path, key, tried, reading),
            ResourceKey::Id(_) => {}
            ResourceKey::Record { table, .. } => return self.find(table, reading),
        }
        match &self.archives {
            Some(archives) => archives.lookup(key, tried, reading, &self.loaded),
            None => absent(key, tried, Vec::new()),
        }
    }

    /// The loose file named `path` under the loose roots or the native folder.
    fn find_file(
        &self,
        path: &str,
        key: &ResourceKey,
        mut tried: Vec<String>,
        reading: Mode,
    ) -> Lookup {
        let file = SourceName::Loose(path.replace('\\', "/"));
        self.loose_in_roots(&file, &mut tried, reading)
            .unwrap_or_else(|| absent(key, tried, Vec::new()))
    }

    /// The loose `<path>.<extension>` under the first of the roots or the native folder that holds
    /// it, noting the route in `tried` when none does.
    fn loose(
        &self,
        path: &str,
        type_id: u32,
        tried: &mut Vec<String>,
        reading: Mode,
    ) -> Option<Lookup> {
        let file = SourceName::Loose(loose_name(path, &dti::extension_of(type_id))?);
        self.loose_in_roots(&file, tried, reading)
    }

    /// Looks up `file` under `self.roots` and then `self.native`, noting each route tried.
    fn loose_in_roots(
        &self,
        file: &SourceName,
        tried: &mut Vec<String>,
        reading: Mode,
    ) -> Option<Lookup> {
        for root in &self.roots {
            if root.stamp(file).is_some() {
                return Some(loose_file(root.as_ref(), file, reading));
            }
        }
        if !self.roots.is_empty() {
            tried.push(format!("loose files under {} folders", self.roots.len()));
        }
        if let Some(native) = self.native {
            if native.stamp(file).is_some() {
                return Some(loose_file(native, file, reading));
            }
            let folder = native.shown(&SourceName::Loose(String::new()));
            tried.push(format!("the native folder {folder}"));
        }
        None
    }
}

/// The loose `file` of `source`, read where `reading` asks.
fn loose_file(source: &dyn ByteSource, file: &SourceName, reading: Mode) -> Lookup {
    let shown = source.shown(file);
    Lookup {
        bytes: match reading {
            Mode::Compared | Mode::ComparedEverywhere | Mode::Content => {
                source.read(file).map_err(|error| LookupError::LooseIo {
                    path: shown.clone(),
                    source: error,
                })
            }
            Mode::LocationOnly => not_read(),
        },
        origin: Some(Origin::Loose { file: shown }),
    }
}

impl ClientArchives<'_> {
    fn lookup(
        &self,
        key: &ResourceKey,
        mut tried: Vec<String>,
        reading: Mode,
        loaded: &[String],
    ) -> Lookup {
        if let Some(own) = self.own {
            tried.push(format!("the model's archive {}", shown(own)));
        }
        if !loaded.is_empty() {
            let names: Vec<String> = loaded.iter().map(|name| shown(name)).collect();
            tried.push(format!("the loaded archives {}", names.join(", ")));
        }
        tried.push(format!(
            "the index of {} archives",
            self.index.archives().len()
        ));
        let found = match key {
            ResourceKey::Path { type_id, path } => self.holder_of_path(path, *type_id, loaded),
            ResourceKey::Id(id) => self.holder_of_id(*id),
            ResourceKey::File(_) | ResourceKey::Record { .. } => None,
        };
        let render_target = dti::type_id_of_class("rRenderTargetTexture");
        if let Some(holder) = found {
            if Some(holder.info.type_id) == render_target {
                let archive = shown(self.index.archive_of(holder));
                return run_time_only(&holder.info.path_text(), &archive);
            }
            return self.found(holder, reading);
        }
        let ResourceKey::Path { type_id, path } = key else {
            return absent(key, tried, Vec::new());
        };
        let others = self.index.holders_of_path(path);
        let is_texture = dti::type_id_of_class("rTexture") == Some(*type_id);
        if is_texture
            && let Some(target) = others
                .iter()
                .find(|holder| Some(holder.info.type_id) == render_target)
        {
            return run_time_only(path, &shown(self.index.archive_of(target)));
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
        absent(key, tried, held_as)
    }

    /// The entry of `path` and `type_id`: the own archive's, or else the first archive's of
    /// `loaded` that holds it, or else the first holder's in sorted archive order.
    fn holder_of_path(&self, path: &str, type_id: u32, loaded: &[String]) -> Option<&Holder> {
        let holders = self.index.holders(path, type_id);
        let held_in = |archive: &str| {
            holders
                .iter()
                .find(|holder| same_archive(self.index.archive_of(holder), archive))
        };
        self.own
            .and_then(held_in)
            .or_else(|| loaded.iter().find_map(|archive| held_in(archive)))
            .or_else(|| holders.first())
    }

    /// The entry of the resource key `id`: the own archive's, or else the first holder's.
    fn holder_of_id(&self, id: ResPathId) -> Option<&Holder> {
        let holders = self.index.holders_of_key(id);
        self.own
            .and_then(|own| {
                holders
                    .iter()
                    .find(|holder| same_archive(self.index.archive_of(holder), own))
            })
            .or_else(|| holders.first())
    }

    /// The entry `holder` records, and where it was: the own archive, or another the index
    /// order picked, with the other holders whose content differs where `reading` compares.
    fn found(&self, holder: &Holder, reading: Mode) -> Lookup {
        let archive = self.index.archive_of(holder);
        let bytes = match reading {
            Mode::Compared | Mode::ComparedEverywhere | Mode::Content => self
                .index
                .read_entry(holder, self.source, self.cipher)
                .map_err(LookupError::Entry),
            Mode::LocationOnly => not_read(),
        };
        let is_own = self.own.is_some_and(|own| same_archive(own, archive));
        let differing = match (&bytes, reading) {
            (Ok(content), Mode::ComparedEverywhere) => self.differing(holder, content),
            (Ok(content), Mode::Compared) if !is_own => self.differing(holder, content),
            _ => Vec::new(),
        };
        let origin = if is_own {
            Origin::OwnArchive {
                archive: shown(archive),
                record: holder.record,
                differing,
            }
        } else {
            Origin::Indexed {
                archive: shown(archive),
                record: holder.record,
                differing,
            }
        };
        Lookup {
            origin: Some(origin),
            bytes,
        }
    }

    /// The other archives holding `chosen`'s path and class whose entry is not `content`, or
    /// does not read.
    fn differing(&self, chosen: &Holder, content: &[u8]) -> Vec<String> {
        self.index
            .holders(&chosen.info.path_text(), chosen.info.type_id)
            .iter()
            .filter(|other| other.archive != chosen.archive)
            .filter(|other| {
                self.index
                    .read_entry(other, self.source, self.cipher)
                    .map_or(true, |other| other != content)
            })
            .map(|other| shown(self.index.archive_of(other)))
            .collect()
    }
}

/// The render target at `path`, whose record `holder` (an archive or a loose file) holds: drawn
/// at run time, no file holds its pixels.
fn run_time_only(path: &str, holder: &str) -> Lookup {
    let holder = holder.to_owned();
    Lookup {
        bytes: Err(LookupError::RunTimeOnly {
            path: path.to_owned(),
            holder: holder.clone(),
        }),
        origin: Some(Origin::RunTimeOnly { holder }),
    }
}

/// No route found `key`.
fn absent(key: &ResourceKey, tried: Vec<String>, held_as: Vec<String>) -> Lookup {
    let routes = if tried.is_empty() {
        "no loose folder or client folder".to_owned()
    } else {
        tried.join(", ")
    };
    let held = if held_as.is_empty() {
        String::new()
    } else {
        format!("; the archives hold it as {}", held_as.join(", "))
    };
    Lookup {
        bytes: Err(LookupError::Absent {
            key: key.clone(),
            routes,
            held,
        }),
        origin: Some(Origin::Absent { tried, held_as }),
    }
}

/// Whether the class `key` names has no reader here: its file is found and its content not
/// applied.
fn no_reader(key: &ResourceKey) -> bool {
    key.type_id()
        .and_then(dti::class_of)
        .is_some_and(|class| crate::catalog::by_class(class.name).is_none())
}

/// An archive's name as a node shows it: `/` between folders.
fn shown(archive: &str) -> String {
    archive.replace('\\', "/")
}
