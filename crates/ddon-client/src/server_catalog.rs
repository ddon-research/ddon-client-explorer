//! The server's catalogue of the client's static tables: each table of [`TABLES`] read in place
//! from the archives an [`ArchiveIndex`] lists, its records keyed by the table's own id, with
//! the source of every file it read and the file's SHA-256.
//!
//! A table's records are the list its class's reader gives (`records` for an rTbl2 class, the
//! class's own list otherwise, or an XFS graph's objects of one class), each record as its
//! class's typed schema names its fields, or an object's properties as its file's type table
//! names them. A record's key is [`Key`]: the value of the record's id field, the values of
//! two fields joined with `/` where the id is a pair, or the record's place in its file where the
//! reader gives the records no id: a table read by its place in the list (a level's row of an
//! experience table, a job's row of `rJobBaseParam`). A table of one file is an object of its
//! records by key; a table of many files is an object of the files by path, each an object of
//! its records by key. A class whose reader keeps one record per file holds it under the key
//! `0`.
//!
//! The catalogue reads season 1 ([`SEASON1_BUILDS`], `01010004..=01020003`) and season 2
//! ([`BUILDS`], `02030004..=02030010`) builds: another build's tables are not this catalogue's.

mod tables;

pub use tables::TABLES;

use crate::container::Cipher;
use crate::index::{ArchiveIndex, Holder};
use ddon_client_api::ByteSource;
use ddon_schema::catalog::{Kind, by_extension};
use ddon_schema::core::ReadContext;
use ddon_schema::dti::class_of;
use ddon_schema::{BuildRange, ClientBuild, Layout, SEASON1, SEASON2};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// The default season 2 build whose tables the catalogue reads, as `dlinfo/versionlist` records
/// it: `02030004`.
pub const BUILD: u32 = 2_030_004;

/// The season 1 builds whose tables the catalogue reads: `01010004..=01020003`.
pub const SEASON1_BUILDS: BuildRange = SEASON1;

/// The season 2 builds whose tables the catalogue reads: `02030004..=02030010`.
pub const BUILDS: BuildRange = SEASON2;

/// All build ranges supported by the catalogue.
pub const SUPPORTED_BUILDS: &[BuildRange] = &[SEASON1_BUILDS, BUILDS];

/// One table of the catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Table {
    /// The table's file in the catalogue, without `.json`.
    pub name: &'static str,
    /// The extension of the files it reads.
    pub extension: &'static str,
    /// Where the records are in the version's model.
    pub records: Records,
    /// How a record is keyed.
    pub key: Key,
    /// A table kept for the lead only: the server's code for its season does not read it.
    pub lead_only: bool,
}

/// Where a table's records are in its version's model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Records {
    /// The list under this field.
    List(&'static str),
    /// The model is one record.
    One,
    /// An XFS graph's objects of the type whose class the database names so, in the write
    /// order: each object's properties by the names its type's records give them, a
    /// property of one value holding it bare and one of another count a list.
    Objects(&'static str),
}

/// How a table's record is keyed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// The value of the record's id field.
    Field(&'static str),
    /// The values of two fields, joined with `/`.
    Pair(&'static str, &'static str),
    /// The record's place in its file's list, from 0: the reader gives the records no id.
    Place,
}

/// Why a table or the catalogue was not read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CatalogError {
    /// The client is outside [`SEASON1_BUILDS`] and [`BUILDS`], or records no build number.
    #[error(
        "the client is build {found}; the catalogue reads season 1 (01010004..=01020003) and season 2 (02030004..=02030010) builds only"
    )]
    Build {
        /// The build the client folder records, or `none recorded`.
        found: String,
    },
    /// No archive holds a file of the table.
    #[error("no archive holds a `.{extension}` file")]
    NoFile {
        /// The table's extension.
        extension: &'static str,
    },
    /// A file's entry did not read from its archive.
    #[error("{path}: {why}")]
    Entry {
        /// The entry's path.
        path: String,
        /// Why.
        why: String,
    },
    /// A file did not read as its class.
    #[error("{path}: {why}")]
    Read {
        /// The file's path.
        path: String,
        /// Why.
        why: String,
    },
    /// A file's model is not where the table looks for its records.
    #[error("{path}: {why}")]
    Shape {
        /// The file's path.
        path: String,
        /// Why.
        why: &'static str,
    },
    /// Two records of a file share a key.
    #[error("{path}: two records share the key {key}")]
    SharedKey {
        /// The file's path.
        path: String,
        /// The key.
        key: String,
    },
}

/// A file a table read: its archive, its path in the archive and its SHA-256 in hex.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Source {
    /// The archive's name under `rom`.
    pub archive: String,
    /// The entry's path, with its extension.
    pub path: String,
    /// The content's SHA-256, in lowercase hex.
    pub sha256: String,
}

/// A table read: its records by key, how many, and the files it read.
#[derive(Debug, Clone, PartialEq)]
pub struct Read {
    /// The table.
    pub table: &'static Table,
    /// Its records by key, or its files by path and their records by key.
    pub value: Value,
    /// How many records.
    pub records: usize,
    /// The files it read, by path.
    pub sources: Vec<Source>,
    /// The copies of a path in other archives, which the table does not read: where one
    /// differs from the copy read, its path.
    pub differing_copies: Vec<String>,
}

/// One file of a table: its source and its content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// Where it was read.
    pub source: Source,
    /// Its content.
    pub bytes: Vec<u8>,
}

/// The build `build`, refused where it is outside [`SUPPORTED_BUILDS`].
///
/// # Errors
///
/// [`CatalogError::Build`], naming the build found.
pub fn require_build(build: ClientBuild) -> Result<(), CatalogError> {
    match build.number {
        Some(number) if SUPPORTED_BUILDS.iter().any(|range| range.contains(number)) => Ok(()),
        Some(number) => Err(CatalogError::Build {
            found: number.to_string(),
        }),
        None => Err(CatalogError::Build {
            found: "none recorded".to_owned(),
        }),
    }
}

/// `bytes`' SHA-256 in lowercase hex.
#[must_use]
pub fn sha256(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(&Sha256::digest(bytes))
}

/// The table `table` of `files`, sorted by path, assuming [`Layout::Pc`]; a file of another
/// class is refused.
///
/// # Errors
///
/// [`CatalogError`] where a file does not read, its model holds no records where the table
/// looks, or two of its records share a key.
pub fn read_table(table: &'static Table, files: &[File]) -> Result<Read, CatalogError> {
    read_table_in(table, files, Layout::Pc)
}

/// Like [`read_table`], reading each file under `ctx` (a [`ReadContext`] or [`Layout`]).
///
/// # Errors
///
/// [`CatalogError`] where a file does not read, its model holds no records where the table
/// looks, or two of its records share a key.
pub fn read_table_in(
    table: &'static Table,
    files: &[File],
    ctx: impl Into<ReadContext>,
) -> Result<Read, CatalogError> {
    let ctx = ctx.into();
    let Some(info) = by_extension(table.extension) else {
        return Err(CatalogError::NoFile {
            extension: table.extension,
        });
    };
    let Kind::Resource(id) = info.kind;
    let mut by_file = Map::new();
    let mut records = 0;
    for file in files {
        let path = &file.source.path;
        let model = id
            .read(&file.bytes, ctx)
            .map_err(|error| CatalogError::Read {
                path: path.clone(),
                why: error.to_string(),
            })?;
        let value = serde_json::to_value(&model).map_err(|error| CatalogError::Read {
            path: path.clone(),
            why: error.to_string(),
        })?;
        let keyed = keyed(table, value).map_err(|error| match error {
            Keyed::Shape(why) => CatalogError::Shape {
                path: path.clone(),
                why,
            },
            Keyed::SharedKey(key) => CatalogError::SharedKey {
                path: path.clone(),
                key,
            },
        })?;
        records += keyed.len();
        by_file.insert(path.clone(), Value::Object(keyed));
    }
    let value = match by_file.len() {
        1 => by_file
            .into_iter()
            .next()
            .map_or(Value::Null, |(_, records)| records),
        _ => Value::Object(by_file),
    };
    Ok(Read {
        table,
        value,
        records,
        sources: files.iter().map(|file| file.source.clone()).collect(),
        differing_copies: Vec::new(),
    })
}

/// Why a model's records were not keyed.
enum Keyed {
    Shape(&'static str),
    SharedKey(String),
}

/// The records of a model's value (`{class: {version: model}}`) by key.
fn keyed(table: &Table, value: Value) -> Result<Map<String, Value>, Keyed> {
    let Value::Object(classes) = value else {
        return Err(Keyed::Shape("the model holds no version"));
    };
    let Some(Value::Object(versions)) = classes.into_values().next() else {
        return Err(Keyed::Shape("the model holds no version"));
    };
    let Some((version, mut model)) = versions.into_iter().next() else {
        return Err(Keyed::Shape("the model holds no version"));
    };
    if version == "unknown" {
        return Err(Keyed::Shape("the file is of a version with no layout"));
    }
    let list = match table.records {
        Records::One => vec![model],
        Records::Objects(class) => graph_objects(&model, class).ok_or(Keyed::Shape(
            "the model holds no XFS graph whose database names the table's class",
        ))?,
        Records::List(field) => match model.as_object_mut().and_then(|map| map.remove(field)) {
            Some(Value::Array(items)) => items,
            _ => {
                return Err(Keyed::Shape(
                    "the model holds no list where the table reads its records",
                ));
            }
        },
    };
    let mut keyed = Map::new();
    for (place, record) in list.into_iter().enumerate() {
        let key = match table.key {
            Key::Field(field) => text(record.get(field))?,
            Key::Pair(first, second) => {
                format!("{}/{}", text(record.get(first))?, text(record.get(second))?)
            }
            Key::Place => place.to_string(),
        };
        if keyed.contains_key(&key) {
            return Err(Keyed::SharedKey(key));
        }
        keyed.insert(key, record);
    }
    Ok(keyed)
}

/// A key field's value as text.
fn text(value: Option<&Value>) -> Result<String, Keyed> {
    match value {
        Some(Value::Number(number)) => Ok(number.to_string()),
        Some(Value::String(text)) => Ok(text.clone()),
        Some(Value::Bool(value)) => Ok(value.to_string()),
        _ => Err(Keyed::Shape(
            "a record has no key field of a number or text",
        )),
    }
}

/// Each table of [`TABLES`] read from the archives `index` lists through `source`, assuming
/// [`Layout::Pc`]: a table's files are the entries of its extension, one per path, the first
/// archive in the index's order that holds it.
pub fn read_all(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
) -> Vec<Result<Read, (&'static Table, CatalogError)>> {
    read_all_in(index, source, cipher, Layout::Pc)
}

/// Like [`read_all`], reading each file under `ctx` (a [`ReadContext`] or [`Layout`]).
pub fn read_all_in(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    ctx: impl Into<ReadContext>,
) -> Vec<Result<Read, (&'static Table, CatalogError)>> {
    let ctx = ctx.into();
    TABLES
        .iter()
        .map(|table| read_from(table, index, source, cipher, ctx).map_err(|error| (table, error)))
        .collect()
}

/// `table` read from the archives `index` lists.
fn read_from(
    table: &'static Table,
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    ctx: ReadContext,
) -> Result<Read, CatalogError> {
    let mut by_path: BTreeMap<String, Vec<&Holder>> = BTreeMap::new();
    for holder in index.entries() {
        if class_of(holder.info.type_id).is_none_or(|class| class.extension != table.extension) {
            continue;
        }
        let path = holder.info.path_text();
        by_path
            .entry(format!("{path}.{}", table.extension))
            .or_default()
            .push(holder);
    }
    if by_path.is_empty() {
        return Err(CatalogError::NoFile {
            extension: table.extension,
        });
    }
    let mut files = Vec::new();
    let mut differing_copies = Vec::new();
    for (path, holders) in by_path {
        let mut first: Option<File> = None;
        for holder in holders {
            let bytes =
                index
                    .read_entry(holder, source, cipher)
                    .map_err(|error| CatalogError::Entry {
                        path: path.clone(),
                        why: error.to_string(),
                    })?;
            match &first {
                None => {
                    first = Some(File {
                        source: Source {
                            archive: index.archive_of(holder).to_owned(),
                            path: path.clone(),
                            sha256: sha256(&bytes),
                        },
                        bytes,
                    });
                }
                Some(read) if read.bytes != bytes && !differing_copies.contains(&path) => {
                    differing_copies.push(path.clone());
                }
                Some(_) => {}
            }
        }
        files.extend(first);
    }
    let mut read = read_table_in(table, &files, ctx)?;
    read.differing_copies = differing_copies;
    Ok(read)
}

/// The catalogue's manifest: the build, and each table's class, extension, key, record count,
/// files with their SHA-256, and whether it is kept for the lead only; each table not read,
/// with why.
#[must_use]
pub fn manifest(
    build: ClientBuild,
    reads: &[Result<Read, (&'static Table, CatalogError)>],
) -> Value {
    let mut tables = Map::new();
    let mut refused = Map::new();
    for read in reads {
        match read {
            Ok(read) => {
                let table = read.table;
                let mut entry = json!({
                    "class": by_extension(table.extension).map_or("", |info| info.class),
                    "extension": table.extension,
                    "key": key_name(table.key),
                    "records": read.records,
                    "files": read.sources.len(),
                    "sources": read.sources.iter().map(|source| json!({
                        "archive": source.archive,
                        "path": source.path,
                        "sha256": source.sha256,
                    })).collect::<Vec<_>>(),
                });
                if let Some(entry) = entry.as_object_mut() {
                    if table.lead_only {
                        entry.insert("lead_only".to_owned(), Value::Bool(true));
                    }
                    if !read.differing_copies.is_empty() {
                        entry.insert("differing_copies".to_owned(), json!(read.differing_copies));
                    }
                }
                tables.insert(table.name.to_owned(), entry);
            }
            Err((table, error)) => {
                refused.insert(table.name.to_owned(), Value::String(error.to_string()));
            }
        }
    }
    let build = build
        .number
        .map_or_else(|| "none recorded".to_owned(), |number| number.to_string());
    json!({ "build": build, "tables": tables, "refused": refused })
}

/// A key's name in the manifest.
fn key_name(key: Key) -> Value {
    match key {
        Key::Field(field) => json!([field]),
        Key::Pair(first, second) => json!([first, second]),
        Key::Place => Value::String("place".to_owned()),
    }
}

/// Where `found` differs from `expected`, each place a JSON pointer: a value that differs, a
/// key one holds and the other does not.
#[must_use]
pub fn differences(expected: &Value, found: &Value) -> Vec<String> {
    let mut places = Vec::new();
    differ(expected, found, &mut String::new(), &mut places);
    places
}

fn differ(expected: &Value, found: &Value, place: &mut String, places: &mut Vec<String>) {
    match (expected, found) {
        (Value::Object(expected), Value::Object(found)) => {
            for (key, value) in expected {
                let length = place.len();
                place.push('/');
                place.push_str(&key.replace('~', "~0").replace('/', "~1"));
                match found.get(key) {
                    Some(other) => differ(value, other, place, places),
                    None => places.push(format!("{place}: absent")),
                }
                place.truncate(length);
            }
            for key in found.keys().filter(|key| !expected.contains_key(*key)) {
                let key = key.replace('~', "~0").replace('/', "~1");
                places.push(format!("{place}/{key}: not expected"));
            }
        }
        (Value::Array(expected), Value::Array(found)) if expected.len() == found.len() => {
            for (at, (value, other)) in expected.iter().zip(found).enumerate() {
                let length = place.len();
                let _ = write!(place, "/{at}");
                differ(value, other, place, places);
                place.truncate(length);
            }
        }
        _ if expected == found => {}
        _ => places.push(format!("{place}: {expected} became {found}")),
    }
}

/// The objects of `class` in a typed XFS graph's value (`{objects, root}`), in the write order,
/// each its properties by name; `None` where the value is not such a graph or its database
/// names no type `class`.
fn graph_objects(model: &Value, class: &str) -> Option<Vec<Value>> {
    let types = model.get("objects")?.as_array()?;
    let wanted: Vec<usize> = types
        .iter()
        .enumerate()
        .filter(|(_, object)| {
            object
                .get("dti")
                .and_then(Value::as_u64)
                .and_then(|dti| u32::try_from(dti).ok())
                .and_then(ddon_schema::dti::name_of)
                == Some(class)
        })
        .map(|(place, _)| place)
        .collect();
    if wanted.is_empty() {
        return None;
    }
    let names: Vec<Vec<String>> = types
        .iter()
        .map(|object| {
            object
                .get("properties")
                .and_then(Value::as_array)
                .map(|properties| {
                    properties
                        .iter()
                        .map(|property| {
                            property
                                .get("name")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_owned()
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();
    let mut found = Vec::new();
    visit(model.get("root")?, &wanted, &names, &mut found);
    Some(found)
}

/// Each object under `node` of a type of `wanted`, its properties by `names`, into `found`.
fn visit(node: &Value, wanted: &[usize], names: &[Vec<String>], found: &mut Vec<Value>) {
    let Some(instance) = node.get("instance") else {
        return;
    };
    let object = instance
        .get("object")
        .and_then(Value::as_u64)
        .and_then(|object| usize::try_from(object).ok());
    let properties = instance
        .get("properties")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    // Each property's values: `{type: [values]}`.
    let values: Vec<&[Value]> = properties
        .iter()
        .map(|property| {
            property
                .as_object()
                .and_then(|typed| typed.values().next())
                .and_then(Value::as_array)
                .map_or(&[][..], Vec::as_slice)
        })
        .collect();
    if let Some(object) = object.filter(|object| wanted.contains(object)) {
        let mut record = Map::new();
        let keys = names.get(object).map_or(&[][..], Vec::as_slice);
        for (name, values) in keys.iter().zip(&values) {
            let value = match values {
                [one] => one.clone(),
                many => Value::Array(many.to_vec()),
            };
            record.insert(name.clone(), value);
        }
        found.push(Value::Object(record));
    }
    for (property, values) in properties.iter().zip(&values) {
        if property.get("classes").is_some() {
            for child in *values {
                visit(child, wanted, names, found);
            }
        }
    }
}
