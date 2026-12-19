//! The resource tree: the index's records and loose files whose extension names a class,
//! sorted by path, with the records of every other extension counted; the filters over them;
//! and the rows a window draws, folders collapsed or open.

use ddon_client::catalog;
use ddon_client::dti;
use ddon_client::index::{ArchiveIndex, Held};
use globset::{Glob, GlobMatcher};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Fallback class label assigned to loose or archived files whose extension has no catalog class.
pub const OTHER_CLASS: &str = "Other";

/// One record of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The record's path in its archive (a loose file's under the native folder), `\`
    /// between folders, without the extension.
    pub path: String,
    /// The extension its type names.
    pub extension: String,
    /// The class of that extension.
    pub class: &'static str,
    /// The class's type id.
    pub type_id: u32,
    /// The archive that holds it, by its place in [`Tree::archives`]; `None` for a loose
    /// file beside the archives.
    pub archive: Option<usize>,
    /// The record in the index, or the loose file by its name.
    pub held: Held,
}

impl Entry {
    /// The record's file name: the last part of its path with its extension.
    pub fn name(&self) -> String {
        let last = self.path.rsplit('\\').next().unwrap_or(&self.path);
        format!("{last}.{}", self.extension)
    }

    /// The path with `/` between folders and the extension, as a glob matches it.
    pub fn slashed(&self) -> String {
        format!("{}.{}", self.path.replace('\\', "/"), self.extension)
    }
}

/// The records a tree shows, and those it leaves out.
#[derive(Debug, Clone, Default)]
pub struct Tree {
    /// The records and loose files whose extension names a class, sorted by path, extension
    /// and archive, the loose files first.
    pub entries: Vec<Entry>,
    /// Records and loose files whose extension has no catalog class, sorted by path,
    /// extension and archive.
    pub other_entries: Vec<Entry>,
    /// Every archive of the index, by name.
    pub archives: Vec<String>,
    /// The archive records left out, counted by extension.
    pub skipped: BTreeMap<String, usize>,
    /// Loose non-class files left out by default, counted by extension.
    pub loose_skipped: BTreeMap<String, usize>,
    /// Each record's place in `entries`, by its archive's place in `archives` and its place
    /// in the archive's table.
    records: BTreeMap<(usize, usize), usize>,
}

/// Classification of a resource type id for tree construction, cached per distinct id.
enum TypeClass {
    Kept {
        extension: &'static str,
        class: &'static str,
    },
    Skipped {
        extension: String,
        count: usize,
    },
}

fn sort_entries(entries: &mut [Entry]) {
    entries.sort_by(|a, b| {
        (&a.path, &a.extension, a.archive)
            .cmp(&(&b.path, &b.extension, b.archive))
            .then_with(|| match (&a.held, &b.held) {
                (Held::Record(ha), Held::Record(hb)) => {
                    (ha.archive, ha.record).cmp(&(hb.archive, hb.record))
                }
                _ => std::cmp::Ordering::Equal,
            })
    });
}

fn classify_type(by_type: &mut HashMap<u32, TypeClass>, type_id: u32) -> &mut TypeClass {
    by_type.entry(type_id).or_insert_with(|| {
        if let Some(dti_class) = dti::class_of(type_id)
            && let Some(info) = catalog::by_extension(dti_class.extension)
        {
            return TypeClass::Kept {
                extension: info.extension,
                class: info.class,
            };
        }
        let extension = dti::extension_of(type_id);
        if let Some(info) = catalog::by_extension(&extension) {
            TypeClass::Kept {
                extension: info.extension,
                class: info.class,
            }
        } else {
            TypeClass::Skipped {
                extension,
                count: 0,
            }
        }
    })
}

impl Tree {
    /// The tree of `index`.
    pub fn of(index: &ArchiveIndex) -> Self {
        let archives: Vec<String> = index.archives().into_iter().map(str::to_owned).collect();
        let archive_count = archives.len();
        let mut entries = Vec::with_capacity(index.records() + index.loose().len());
        let mut other_entries = Vec::new();
        let mut by_type: HashMap<u32, TypeClass> = HashMap::new();
        for holder in index.entries() {
            let type_id = holder.info.type_id;
            let archive = (holder.archive < archive_count).then_some(holder.archive);
            match classify_type(&mut by_type, type_id) {
                TypeClass::Kept { extension, class } => entries.push(Entry {
                    path: holder.info.path_text(),
                    extension: (*extension).to_owned(),
                    class,
                    type_id,
                    archive,
                    held: Held::Record(*holder),
                }),
                TypeClass::Skipped { extension, count } => {
                    *count += 1;
                    other_entries.push(Entry {
                        path: holder.info.path_text(),
                        extension: extension.clone(),
                        class: OTHER_CLASS,
                        type_id,
                        archive,
                        held: Held::Record(*holder),
                    });
                }
            }
        }
        let skipped = collect_skipped_counts(by_type);
        let loose_skipped = collect_loose(index.loose(), &mut entries, &mut other_entries);
        sort_entries(&mut entries);
        sort_entries(&mut other_entries);
        let records = index_records(&entries);
        Self {
            entries,
            other_entries,
            archives,
            skipped,
            loose_skipped,
            records,
        }
    }

    /// Returns the entry at `index`, spanning [`Tree::entries`] followed by [`Tree::other_entries`].
    #[must_use]
    pub fn entry(&self, index: usize) -> Option<&Entry> {
        if index < self.entries.len() {
            self.entries.get(index)
        } else {
            self.other_entries.get(index - self.entries.len())
        }
    }

    /// Total number of entries across class-known and non-class entries.
    #[must_use]
    pub const fn total_entries(&self) -> usize {
        self.entries.len() + self.other_entries.len()
    }

    /// The place in [`Tree::entries`] of record `record` of the archive `archive`, where the
    /// tree shows it.
    pub fn record(&self, archive: &str, record: usize) -> Option<usize> {
        let normalized = archive.replace('\\', "/");
        let archive = self
            .archives
            .iter()
            .position(|name| name.replace('\\', "/").eq_ignore_ascii_case(&normalized))?;
        self.records.get(&(archive, record)).copied()
    }

    /// The place in [`Tree::entries`] of the loose file `file`, where the tree shows it.
    pub fn loose(&self, file: &str) -> Option<usize> {
        let normalized = file.replace('\\', "/");
        self.entries
            .iter()
            .position(|entry| {
                matches!(
                    &entry.held,
                    Held::Loose(name) if name.replace('\\', "/").eq_ignore_ascii_case(&normalized)
                )
            })
            .or_else(|| {
                self.entries.iter().position(|entry| {
                    let Held::Loose(name) = &entry.held else {
                        return false;
                    };
                    let name = name.replace('\\', "/");
                    let tail = normalized.len().saturating_sub(name.len());
                    tail > 0
                        && normalized.as_bytes().get(tail - 1) == Some(&b'/')
                        && normalized
                            .as_bytes()
                            .get(tail..)
                            .is_some_and(|end| end.eq_ignore_ascii_case(name.as_bytes()))
                })
            })
    }

    /// The classes of the tree's records, sorted.
    pub fn classes(&self) -> Vec<&'static str> {
        let classes: BTreeSet<&'static str> =
            self.entries.iter().map(|entry| entry.class).collect();
        classes.into_iter().collect()
    }

    /// The records `filter` keeps, by their place in [`Tree::entries`].
    ///
    /// # Errors
    ///
    /// The filter's glob does not parse.
    pub fn matching(&self, filter: &Filter) -> Result<Vec<usize>, globset::Error> {
        self.matching_with(filter, false)
    }

    /// The records `filter` keeps, optionally including non-class entries from
    /// [`Tree::other_entries`] (sorted into unified path order).
    ///
    /// # Errors
    ///
    /// The filter's glob does not parse.
    pub fn matching_with(
        &self,
        filter: &Filter,
        include_other: bool,
    ) -> Result<Vec<usize>, globset::Error> {
        let matcher = Matcher::of(filter, &self.archives)?;
        let mut kept: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| matcher.keeps(entry))
            .map(|(at, _)| at)
            .collect();
        if include_other {
            let offset = self.entries.len();
            kept.extend(
                self.other_entries
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| matcher.keeps(entry))
                    .map(|(at, _)| offset + at),
            );
            kept.sort_by(|&a, &b| {
                let ea = self.entry(a);
                let eb = self.entry(b);
                ea.map(|e| (&e.path, &e.extension, e.archive))
                    .cmp(&eb.map(|e| (&e.path, &e.extension, e.archive)))
            });
        }
        Ok(kept)
    }

    /// All entry indices in `matching` located inside `folder` (backslash-delimited path prefix).
    #[must_use]
    pub fn entries_under_folder(&self, matching: &[usize], folder: &str) -> Vec<usize> {
        let prefix = format!("{folder}\\");
        matching
            .iter()
            .copied()
            .filter(|&at| {
                self.entry(at)
                    .is_some_and(|entry| entry.path.starts_with(&prefix))
            })
            .collect()
    }

    /// The rows of the records `matching` keeps: each folder once, before its contents, and a
    /// record only where every folder above it is open. Every folder is open where `open` is
    /// [`Folders::AllOpen`].
    pub fn rows(&self, matching: &[usize], open: &Folders) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut stack: Vec<(&str, usize)> = Vec::new();
        let mut path_buf = String::new();
        let mut open_depth = 0usize;
        for &at in matching {
            let Some(entry) = self.entry(at) else {
                continue;
            };
            let Some((dir, _)) = entry.path.rsplit_once('\\') else {
                stack.clear();
                path_buf.clear();
                open_depth = 0;
                rows.push(Row::Entry {
                    entry: at,
                    depth: 0,
                });
                continue;
            };
            let mut iter = dir.split('\\');
            let mut common = 0usize;
            let mut first_new = None;
            for part in &mut iter {
                if let Some(&(seg, _)) = stack.get(common)
                    && seg == part
                {
                    common += 1;
                } else {
                    first_new = Some(part);
                    break;
                }
            }
            stack.truncate(common);
            let kept_len = stack.last().map_or(0, |&(_, end)| end);
            path_buf.truncate(kept_len);
            open_depth = open_depth.min(common);
            for folder in first_new.into_iter().chain(iter) {
                let depth = stack.len();
                if depth > 0 {
                    path_buf.push('\\');
                }
                path_buf.push_str(folder);
                stack.push((folder, path_buf.len()));
                if depth <= open_depth {
                    let is_open = open.is_open(&path_buf);
                    if is_open && open_depth == depth {
                        open_depth = depth + 1;
                    }
                    rows.push(Row::Folder {
                        path: path_buf.clone(),
                        depth,
                        open: is_open,
                    });
                }
            }
            if stack.len() <= open_depth {
                rows.push(Row::Entry {
                    entry: at,
                    depth: stack.len(),
                });
            }
        }
        rows
    }
}

/// The tree's entry of the loose file `name` (`/` between folders), where its extension
/// names a class.
fn loose(name: &str) -> Option<Entry> {
    let (stem, extension) = name.rsplit_once('.')?;
    let class = catalog::by_extension(extension)?.class;
    Some(Entry {
        path: stem.replace('/', "\\"),
        extension: extension.to_owned(),
        class,
        // A class the build's table leaves out (rSoundSourceOggVorbis is the PC's alone) has
        // the id every class has of its name.
        type_id: dti::class_id(class),
        archive: None,
        held: Held::Loose(name.to_owned()),
    })
}

fn loose_other(name: &str) -> Entry {
    let (stem, extension) = name
        .rsplit_once('.')
        .map_or((name, ""), |(stem, ext)| (stem, ext));
    Entry {
        path: stem.replace('/', "\\"),
        extension: extension.to_owned(),
        class: OTHER_CLASS,
        type_id: 0,
        archive: None,
        held: Held::Loose(name.to_owned()),
    }
}

fn collect_skipped_counts(by_type: HashMap<u32, TypeClass>) -> BTreeMap<String, usize> {
    let mut skipped = BTreeMap::new();
    for kind in by_type.into_values() {
        if let TypeClass::Skipped { extension, count } = kind
            && count > 0
        {
            *skipped.entry(extension).or_default() += count;
        }
    }
    skipped
}

fn collect_loose(
    loose_names: &[String],
    entries: &mut Vec<Entry>,
    other_entries: &mut Vec<Entry>,
) -> BTreeMap<String, usize> {
    let mut loose_skipped = BTreeMap::new();
    for name in loose_names {
        if let Some(entry) = loose(name) {
            entries.push(entry);
        } else {
            let entry = loose_other(name);
            let ext = if entry.extension.is_empty() {
                "(none)".to_owned()
            } else {
                entry.extension.clone()
            };
            *loose_skipped.entry(ext).or_default() += 1;
            other_entries.push(entry);
        }
    }
    loose_skipped
}

fn index_records(entries: &[Entry]) -> BTreeMap<(usize, usize), usize> {
    entries
        .iter()
        .enumerate()
        .filter_map(|(at, entry)| match &entry.held {
            Held::Record(holder) => Some(((holder.archive, holder.record), at)),
            Held::Loose(_) => None,
        })
        .collect()
}

/// Which folders are open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Folders {
    /// Every folder, as a filter shows its matches.
    AllOpen,
    /// Only these, by path.
    Open(BTreeSet<String>),
}

impl Folders {
    fn is_open(&self, path: &str) -> bool {
        match self {
            Self::AllOpen => true,
            Self::Open(open) => open.contains(path),
        }
    }
}

/// One row of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// A folder: its path, how deep it is and whether it is open.
    Folder {
        /// The folder's path, `\` between folders.
        path: String,
        /// The folders above it.
        depth: usize,
        /// Whether its contents are shown.
        open: bool,
    },
    /// A record, by its place in [`Tree::entries`].
    Entry {
        /// The record's place.
        entry: usize,
        /// The folders above it.
        depth: usize,
    },
}

impl Row {
    /// The nesting depth of this row.
    pub const fn depth(&self) -> usize {
        match self {
            Self::Folder { depth, .. } | Self::Entry { depth, .. } => *depth,
        }
    }
}

/// The index in `rows` of the immediate parent folder of `rows[at]`, if any.
pub fn parent_row(rows: &[Row], at: usize) -> Option<usize> {
    let depth = rows.get(at)?.depth();
    if depth == 0 {
        return None;
    }
    rows[..at]
        .iter()
        .rposition(|row| matches!(row, Row::Folder { depth: d, .. } if *d < depth))
}

/// What the tree keeps: every part that is set must match.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    /// The class, by name.
    pub class: Option<String>,
    /// The archive, by name.
    pub archive: Option<String>,
    /// A glob over the path with `/` between folders and the extension (`obj/**/*.tex`).
    pub glob: String,
    /// A part of the path, in any case.
    pub text: String,
}

impl Filter {
    /// Whether the filter keeps every record.
    pub fn is_empty(&self) -> bool {
        self.class.is_none()
            && self.archive.is_none()
            && self.glob.is_empty()
            && self.text.is_empty()
    }
}

/// A filter made ready to test records.
struct Matcher {
    class: Option<String>,
    archive: Wanted,
    glob: Option<GlobMatcher>,
    text: Vec<u8>,
}

/// The archive a filter keeps.
#[derive(Clone, Copy)]
enum Wanted {
    /// Every archive.
    Any,
    /// The archive at this place.
    Only(usize),
    /// None: the filter names an archive the tree does not hold.
    Nothing,
}

impl Matcher {
    fn of(filter: &Filter, archives: &[String]) -> Result<Self, globset::Error> {
        let glob = if filter.glob.is_empty() {
            None
        } else {
            Some(Glob::new(&filter.glob)?.compile_matcher())
        };
        Ok(Self {
            class: filter.class.clone(),
            archive: filter.archive.as_ref().map_or(Wanted::Any, |name| {
                let normalized = name.replace('\\', "/");
                archives
                    .iter()
                    .position(|archive| {
                        archive.replace('\\', "/").eq_ignore_ascii_case(&normalized)
                    })
                    .map_or(Wanted::Nothing, Wanted::Only)
            }),
            glob,
            text: filter.text.as_bytes().to_vec(),
        })
    }

    fn keeps(&self, entry: &Entry) -> bool {
        self.class.as_ref().is_none_or(|class| class == entry.class)
            && match self.archive {
                Wanted::Any => true,
                Wanted::Only(archive) => Some(archive) == entry.archive,
                Wanted::Nothing => false,
            }
            && self
                .glob
                .as_ref()
                .is_none_or(|glob| glob.is_match(entry.slashed()))
            && (self.text.is_empty() || contains_ignoring_case(&entry.path, &self.text))
    }
}

/// Whether `text` holds `part`, ASCII letters in either case.
fn contains_ignoring_case(text: &str, part: &[u8]) -> bool {
    text.as_bytes()
        .windows(part.len())
        .any(|window| window.eq_ignore_ascii_case(part))
}
