//! The `rTable` classes: a resource whose `loadData(MtDataReader&)` reads `rTable::mMagic` as a
//! `u32`, a `u16` version it compares with the record class's `DATA_VERSION`, the words it keeps
//! before the count (`u32 dmy = in.readU16();`), a `u32` count, and then each record by
//! `loadData(in, pObj)`, whose reads are a record's as in an `rTbl2` table.

use super::interpret::{Interpreter, Kind, Read, Refusal};
use super::source::{Body, Source};
use super::{Container, Layout, Row, layout, returned};
use regex::Regex;
use std::sync::OnceLock;

/// The patterns of an `rTable` load's own statements.
#[derive(Debug)]
struct Shapes {
    /// `u32 magic = in.readU32();`, `u32 version = in.readU16();`.
    word: Regex,
    /// `if (magic == mMagic && version == cX::DATA_VERSION) {`, or `!=` joined by `||`.
    check: Regex,
    /// `for (u32 i = 0; i < Num; i++) {`.
    records: Regex,
    /// `loadData(in, pObj);`, `if (loadData(in, pObj)) {`: a record's load.
    record: Regex,
}

impl Shapes {
    fn get() -> Result<&'static Self, regex::Error> {
        static SHAPES: OnceLock<Result<Shapes, regex::Error>> = OnceLock::new();
        SHAPES.get_or_init(Self::new).as_ref().map_err(Clone::clone)
    }

    fn new() -> Result<Self, regex::Error> {
        Ok(Self {
            word: Regex::new(r"^u32 (\w+) = \w+\.read(U32|U16)\(\);$")?,
            check: Regex::new(
                r"^if \((\w+) (==|!=) ([\w:]+) (&&|\|\|) (\w+) (==|!=) ([\w:]+)\) \{$",
            )?,
            records: Regex::new(
                r"^for \(u32 (\w+) = 0; (\w+) < (\w+); (?:\+\+(\w+)|(\w+)\+\+)\) \{$",
            )?,
            record: Regex::new(r"(?:^|\()loadData\(\w+, \w+\)\)?(?:;| \{)$")?,
        })
    }
}

/// What an `rTable` load reads around its records: the magic and version it compares, and the
/// words between the version and the count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TableHead {
    pub(crate) magic: u32,
    pub(crate) version: u32,
    pub(crate) head: Vec<Read>,
}

/// Every class derived from `rTable`, by class name; a class `read_elsewhere` names is refused
/// with its module.
pub(crate) fn rows(
    interpreter: &Interpreter<'_>,
    read_elsewhere: &[(&str, &str)],
) -> Result<Vec<Row>, regex::Error> {
    let shapes = Shapes::get()?;
    let source = interpreter.source;
    Ok(source
        .subclasses("rTable")
        .map(|class| {
            let mut row = row(interpreter, shapes, class);
            if let Some((_, module)) = read_elsewhere.iter().find(|(name, _)| *name == class) {
                row.outcome = Err(format!("read by `ddon_client::{module}`"));
            }
            row
        })
        .collect())
}

fn row(interpreter: &Interpreter<'_>, shapes: &Shapes, class: &str) -> Row {
    let source = interpreter.source;
    let bodies = source.bodies(class, "loadData");
    let load = bodies.iter().find(|body| !body.params.contains(','));
    let record = bodies.iter().find(|body| body.params.contains(','));
    // `loadData(MtDataReader& in, cX* pData)`: the record class is the second parameter's.
    let element = record
        .and_then(|body| body.params.split_once(", "))
        .and_then(|(_, param)| param.split_once('*'))
        .map_or_else(String::new, |(ty, _)| ty.trim().to_owned());
    let extension =
        returned(source, class, "getExt").map(|value| value.trim_matches('"').to_owned());
    let version = returned(source, class, "getDataVersion")
        .and_then(|value| value.trim_end_matches('u').parse().ok());
    let mut sources: Vec<String> = load
        .iter()
        .chain(record.iter())
        .map(|body| body.file.clone())
        .collect();
    if let Some((_, decl)) = source.class(&element) {
        sources.push(decl.header.clone());
    }
    sources.sort();
    sources.dedup();
    let outcome = match (load, record, &extension, version) {
        (None, ..) => Err("no loadData(MtDataReader&) body".to_owned()),
        (_, None, ..) => Err("no record loadData body".to_owned()),
        (.., None, _) => Err("no getExt body".to_owned()),
        (.., None) => Err("no getDataVersion body".to_owned()),
        (Some(load), Some(record), Some(_), Some(version)) => {
            table_layout(interpreter, shapes, class, &element, load, record, version)
        }
    };
    let (container, outcome) = match outcome {
        Ok((magic, layout)) => (Container::Table { magic }, Ok(layout)),
        Err(refusal) => (Container::Table { magic: 0 }, Err(refusal)),
    };
    Row {
        class: class.to_owned(),
        element,
        extension,
        version,
        container,
        sources,
        outcome,
    }
}

fn table_layout(
    interpreter: &Interpreter<'_>,
    shapes: &Shapes,
    class: &str,
    element: &str,
    load: &Body,
    record: &Body,
    version: u32,
) -> Result<(u32, Layout), Refusal> {
    let head = head(interpreter.source, shapes, class, &load.lines)?;
    if head.version != version {
        return Err(format!(
            "loadData compares version {}, getDataVersion() returns {version}",
            head.version
        ));
    }
    let fields = layout(interpreter, class, element, record, None)?.fields;
    Ok((
        head.magic,
        Layout {
            head: head.head,
            fields,
        },
    ))
}

/// The magic, version and head words of an `rTable` load's `lines`, provided it reads nothing
/// else but the records, in a loop counted by the last word it reads.
fn head(
    source: &Source,
    shapes: &Shapes,
    class: &str,
    lines: &[String],
) -> Result<TableHead, Refusal> {
    let mut words: Vec<(String, Kind)> = Vec::new();
    let mut check = None;
    let mut bound = None;
    let mut records = false;
    for line in lines.iter().map(|line| line.trim()) {
        if let Some(found) = shapes.word.captures(line) {
            if bound.is_some() {
                return Err(format!("`{line}`: a read among the records"));
            }
            let kind = if &found[2] == "U16" {
                Kind::U16
            } else {
                Kind::U32
            };
            words.push((found[1].to_owned(), kind));
        } else if let Some(found) = shapes.check.captures(line) {
            let equal = (&found[2], &found[4], &found[6]) == ("==", "&&", "==");
            let unequal = (&found[2], &found[4], &found[6]) == ("!=", "||", "!=");
            if !(equal || unequal) || check.is_some() {
                return Err(format!(
                    "`{line}`: a check the generator does not recognize"
                ));
            }
            check = Some([
                (found[1].to_owned(), found[3].to_owned()),
                (found[5].to_owned(), found[7].to_owned()),
            ]);
        } else if let Some(found) = shapes.records.captures(line) {
            let counter = found
                .get(4)
                .or_else(|| found.get(5))
                .map(|counter| counter.as_str());
            if found[1] != found[2] || counter != Some(&found[1]) || bound.is_some() {
                return Err(format!("`{line}`: a loop the generator does not recognize"));
            }
            bound = Some(found[3].to_owned());
        } else if shapes.record.is_match(line) && bound.is_some() {
            records = true;
        } else if ["read", "load", "Read", "Load"]
            .iter()
            .any(|word| line.contains(word))
        {
            return Err(format!("`{line}`: a read the generator does not recognize"));
        }
    }
    let Some([(magic_name, magic), (version_name, version)]) = check else {
        return Err("loadData compares no magic and version".to_owned());
    };
    if !records {
        return Err("loadData reads no records".to_owned());
    }
    let [
        (first, Kind::U32),
        (second, Kind::U16),
        between @ ..,
        (count, Kind::U32),
    ] = words.as_slice()
    else {
        return Err("loadData reads no u32 magic, u16 version and u32 count".to_owned());
    };
    if *first != magic_name || *second != version_name || bound.as_ref() != Some(count) {
        return Err("loadData's checks and loop name other words than it reads".to_owned());
    }
    let constant = |name: &str| {
        let (owner, constant) = name.rsplit_once("::").unwrap_or((class, name));
        source
            .constant(owner, constant)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| format!("a constant `{name}` the sources do not give"))
    };
    Ok(TableHead {
        magic: constant(&magic)?,
        version: constant(&version)?,
        head: between
            .iter()
            .map(|(name, kind)| Read {
                name: name.clone(),
                kind: kind.clone(),
                offset: None,
            })
            .collect(),
    })
}
