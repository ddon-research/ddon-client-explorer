//! Where a resource another names is found, and the tree of every resource a file names.
//!
//! A resource is looked up, in order: as a file the caller names for its key; as a loose file
//! under each loose folder in turn (`<folder>/<path>.<extension>`), or for a file of the native
//! folder under that folder; then in the client's archives through their index, the own
//! archive first, then the archives in sorted path order. A render target
//! (`rRenderTargetTexture`), named as one or as a texture the archives hold only as one, is drawn
//! at run time and has no file; the class decides it, never the path.
//!
//! The tree walks each resource's references ([`deps::references`]) from a root: each node
//! records where its resource was found or why not, its children sorted by edge and key. A
//! resource that applies only where there is one and is found nowhere is no node; a resource
//! that names one of its own ancestors is unreadable, `cycle`.

use crate::archives::entry_file;
use crate::index::{ArchiveIndex, Holder, ReadRange};
use ddon_client::container::Cipher;
use ddon_client::deps::{self, Edge, Named, Need, Reading, Reference, ResourceKey};
use ddon_client::dti::{self, ResPathId};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};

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
    },
    /// An entry the client's archive index found in another archive: the first holder in
    /// sorted archive order.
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
    pub bytes: Result<Vec<u8>, String>,
}

impl From<Result<Vec<u8>, String>> for Lookup {
    /// A lookup that says only what it found.
    fn from(bytes: Result<Vec<u8>, String>) -> Self {
        Self {
            origin: None,
            bytes,
        }
    }
}

/// The client's archives a lookup reads: their index, how an archive's bytes are read, the
/// cipher, and the own archive.
pub struct ClientArchives<'a> {
    /// The index of the client's archives.
    pub index: &'a ArchiveIndex,
    /// Reads a range of an archive by its path in the index.
    pub read: &'a ReadRange<'a>,
    /// The ARCC cipher.
    pub cipher: &'a Cipher,
    /// The own archive, as the index names it (relative to `rom`), looked in first.
    pub own: Option<&'a Path>,
}

/// A file named for a key, which every other route gives way to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pinned {
    /// The key.
    pub key: ResourceKey,
    /// The file.
    pub file: PathBuf,
}

/// The routes a resource is looked up through, in order.
#[derive(Default)]
pub struct Resolver<'a> {
    /// The files named for keys.
    pub pinned: Vec<Pinned>,
    /// The folders a loose `<path>.<extension>` is looked for under, in order.
    pub roots: Vec<PathBuf>,
    /// The client's native folder, which holds the files outside the archives.
    pub native: Option<PathBuf>,
    /// The client's archives.
    pub archives: Option<ClientArchives<'a>>,
}

/// Whether a lookup reads the file it finds, and compares an indexed entry with the other
/// holders.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// The file is read, and an indexed entry compared with the other holders.
    Compared,
    /// The file is read.
    Content,
    /// Only where the file is.
    LocationOnly,
}

/// The bytes of a lookup that read nothing.
fn not_read() -> Result<Vec<u8>, String> {
    Err("not read".to_owned())
}

impl Resolver<'_> {
    /// The file of `key` and where it was found, or why it was not: an indexed entry with the
    /// other holders whose content differs.
    pub fn lookup(&self, key: &ResourceKey) -> Lookup {
        self.route(key, Mode::Compared)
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
        ancestors.push(key.clone());
        self.children(&mut root, more, reading, &mut ancestors);
        root.children
            .sort_by(|a, b| (&a.edge, &a.key).cmp(&(&b.edge, &b.key)));
        root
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
        let mode = if walks {
            Mode::Content
        } else {
            Mode::LocationOnly
        };
        let found = self.route(key, mode);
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
                node.unreadable = Some(why);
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
            return loose_file(&pinned.file, reading);
        }
        let mut tried = Vec::new();
        match key {
            ResourceKey::Path { type_id, path } => {
                if let Some(found) = self.loose(path, *type_id, &mut tried, reading) {
                    return found;
                }
            }
            ResourceKey::File(path) => {
                return match &self.native {
                    Some(native) => {
                        let file = native.join(path);
                        if file.is_file() {
                            loose_file(&file, reading)
                        } else {
                            tried.push(format!("the native folder {}", native.display()));
                            absent(key, tried, Vec::new())
                        }
                    }
                    None => absent(key, tried, Vec::new()),
                };
            }
            ResourceKey::Id(_) => {}
            ResourceKey::Record { table, .. } => return self.find(table, reading),
        }
        match &self.archives {
            Some(archives) => archives.lookup(key, tried, reading),
            None => absent(key, tried, Vec::new()),
        }
    }

    /// The loose `<path>.<extension>` under the first of the roots that holds it, noting the
    /// route in `tried` when none does.
    fn loose(
        &self,
        path: &str,
        type_id: u32,
        tried: &mut Vec<String>,
        reading: Mode,
    ) -> Option<Lookup> {
        let relative = entry_file(path, &dti::extension_of(type_id)).ok()?;
        for root in &self.roots {
            let file = root.join(&relative);
            if file.is_file() {
                return Some(loose_file(&file, reading));
            }
        }
        if !self.roots.is_empty() {
            tried.push(format!("loose files under {} folders", self.roots.len()));
        }
        None
    }
}

/// The loose `file`, read where `reading` asks.
fn loose_file(file: &Path, reading: Mode) -> Lookup {
    Lookup {
        bytes: match reading {
            Mode::Compared | Mode::Content => {
                std::fs::read(file).map_err(|error| format!("{}: {error}", file.display()))
            }
            Mode::LocationOnly => not_read(),
        },
        origin: Some(Origin::Loose {
            file: file.display().to_string(),
        }),
    }
}

impl ClientArchives<'_> {
    fn lookup(&self, key: &ResourceKey, mut tried: Vec<String>, reading: Mode) -> Lookup {
        if let Some(own) = self.own {
            tried.push(format!("the model's archive {}", shown(own)));
        }
        tried.push(format!(
            "the index of {} archives",
            self.index.archives().len()
        ));
        let found = match key {
            ResourceKey::Path { type_id, path } => self.index.resolve(path, *type_id, self.own),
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
            Mode::Compared | Mode::Content => self
                .index
                .read_entry(holder, self.read, self.cipher)
                .map_err(|error| error.to_string()),
            Mode::LocationOnly => not_read(),
        };
        let is_own = self.own.is_some_and(|own| same_archive(own, archive));
        let origin = if is_own {
            Origin::OwnArchive {
                archive: shown(archive),
                record: holder.record,
            }
        } else {
            let differing = match (&bytes, reading) {
                (Ok(content), Mode::Compared) => self.differing(holder, content),
                _ => Vec::new(),
            };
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
                    .read_entry(other, self.read, self.cipher)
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
        bytes: Err(format!(
            "{path} is a render target in {holder}, drawn at run time: no file holds it"
        )),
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
        bytes: Err(format!("no {key} in {routes}{held}")),
        origin: Some(Origin::Absent { tried, held_as }),
    }
}

/// Whether the class `key` names has no reader here: its file is found and its content not
/// applied.
fn no_reader(key: &ResourceKey) -> bool {
    key.type_id()
        .and_then(dti::class_of)
        .is_some_and(|class| ddon_client::catalog::by_class(class.name).is_none())
}

/// An archive's path as a node shows it: `/` between folders.
fn shown(archive: &Path) -> String {
    archive.to_string_lossy().replace('\\', "/")
}

/// Whether two archive paths name the same archive: without ASCII case, either separator.
fn same_archive(a: &Path, b: &Path) -> bool {
    shown(a).eq_ignore_ascii_case(&shown(b))
}

/// A resource of a dependency tree: how its parent names it, its key, where it was found or
/// why not, and the resources it names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    /// How the parent names it; `None` for the root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge: Option<Edge>,
    /// The resource.
    pub key: ResourceKey,
    /// Where its file was found, or why it was not.
    pub origin: Origin,
    /// Why the file found does not read, where it does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<String>,
    /// What of the resource a reader read and did not use, each with why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_applied: Vec<String>,
    /// The resources it names, sorted by edge and key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

/// A node's status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Status {
    /// Found, read where it names others, and wholly used.
    Resolved,
    /// Missing: drawn at run time, no file holds it.
    RunTimeOnly,
    /// Missing: no route found it.
    Absent,
    /// Missing: found, and its file does not read.
    Unreadable,
    /// Found and read, with parts a reader did not use.
    NotApplied,
}

impl Status {
    /// Whether the status is a missing one.
    pub fn missing(self) -> bool {
        matches!(self, Self::RunTimeOnly | Self::Absent | Self::Unreadable)
    }
}

/// A node with the edges from the root to it.
#[derive(Clone, Debug)]
pub struct Placed<'a> {
    /// The edges from the root, joined by `/`; empty for the root.
    pub path: String,
    /// The node.
    pub node: &'a Node,
}

/// How many of a tree's nodes have each status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Completeness {
    /// Found, read where they name others, and wholly used.
    pub resolved: usize,
    /// Missing, whatever the reason.
    pub missing: usize,
    /// Of the missing, those drawn at run time.
    pub run_time_only: usize,
    /// Found and read, with parts a reader did not use.
    pub not_applied: usize,
}

impl fmt::Display for Completeness {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} resolved, {} missing ({} run-time only), {} not applied",
            self.resolved, self.missing, self.run_time_only, self.not_applied
        )
    }
}

/// How strictly an export judges its tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strictness {
    /// Nothing missing or not applied is a finding.
    Lenient,
    /// Each missing node but one drawn at run time is a finding.
    Missing,
    /// Each missing node but one drawn at run time, and each node not applied, is a finding.
    MissingAndNotApplied,
}

impl Completeness {
    /// How many findings the tree holds as `strictness` judges it.
    pub fn findings(&self, strictness: Strictness) -> usize {
        let missing = self.missing - self.run_time_only;
        match strictness {
            Strictness::Lenient => 0,
            Strictness::Missing => missing,
            Strictness::MissingAndNotApplied => missing + self.not_applied,
        }
    }
}

impl Node {
    /// The node's status: missing first, then not applied.
    pub fn status(&self) -> Status {
        match (&self.origin, &self.unreadable) {
            (Origin::RunTimeOnly { .. }, _) => Status::RunTimeOnly,
            (Origin::Absent { .. }, _) => Status::Absent,
            (_, Some(_)) => Status::Unreadable,
            _ if !self.not_applied.is_empty() => Status::NotApplied,
            _ => Status::Resolved,
        }
    }

    /// Why the node is missing, where it is.
    pub fn why(&self) -> Option<String> {
        match (&self.origin, &self.unreadable) {
            (Origin::RunTimeOnly { holder }, _) => {
                Some(format!("run-time only: a render target in {holder}"))
            }
            (Origin::Absent { tried, held_as }, _) => {
                let routes = if tried.is_empty() {
                    "no route".to_owned()
                } else {
                    tried.join(", ")
                };
                let held = if held_as.is_empty() {
                    String::new()
                } else {
                    format!("; the archives hold it as {}", held_as.join(", "))
                };
                Some(format!("absent from {routes}{held}"))
            }
            (_, Some(why)) => Some(format!("unreadable: {why}")),
            _ => None,
        }
    }

    /// The nodes of the tree, the root first and each before its children.
    pub fn walk(&self) -> Vec<Placed<'_>> {
        let mut nodes = vec![Placed {
            path: String::new(),
            node: self,
        }];
        self.collect("", &mut nodes);
        nodes
    }

    fn collect<'a>(&'a self, path: &str, nodes: &mut Vec<Placed<'a>>) {
        for child in &self.children {
            let edge = child
                .edge
                .as_ref()
                .map_or_else(String::new, ToString::to_string);
            let child_path = if path.is_empty() {
                edge
            } else {
                format!("{path}/{edge}")
            };
            nodes.push(Placed {
                path: child_path.clone(),
                node: child,
            });
            child.collect(&child_path, nodes);
        }
    }

    /// Calls `visit` on every node of the tree, the root first and each before its children.
    pub fn visit_mut(&mut self, visit: &mut impl FnMut(&mut Self)) {
        visit(self);
        for child in &mut self.children {
            child.visit_mut(visit);
        }
    }

    /// How many of the tree's nodes have each status.
    pub fn completeness(&self) -> Completeness {
        let mut completeness = Completeness::default();
        for placed in self.walk() {
            match placed.node.status() {
                Status::Resolved => completeness.resolved += 1,
                Status::NotApplied => completeness.not_applied += 1,
                Status::RunTimeOnly => {
                    completeness.missing += 1;
                    completeness.run_time_only += 1;
                }
                Status::Absent | Status::Unreadable => completeness.missing += 1,
            }
        }
        completeness
    }
}
