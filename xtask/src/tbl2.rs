//! `cargo xtask tbl2 --source <ddon-data-s2> [--check]`: writes `ddon-client`'s rTbl2 class table
//! from a C++ source tree's headers and `loadData` bodies, or checks that the committed one is
//! what it writes.
//!
//! Each `rTbl2<T>` subclass in `recompilation/src` gives its row: `getExt()`, `getDataVersion()`,
//! the reads of its `loadData` in order (each typed by its read call or by the member's
//! declaration in the header), and the head a `loadCore` override reads before the records. A
//! class whose bodies hold a read the generator does not recognize is listed as unread, with
//! the statement; the table is never edited by hand.
//!
//! The same run writes the framed classes' table (`framed`): each resource class whose own
//! `load(MtStream&)` compares a magic and a version and then reads its members, or reads only
//! values it compares none of.

mod emit;
pub(crate) mod framed;
mod interpret;
mod source;
mod table;

use anyhow::{Context as _, Result};
use interpret::{Frame, Interpreter, Read, Shapes};
use source::Source;
use std::path::Path;
use xtask::generated::{self, Mode, Target};

/// Where the table goes, under the workspace root.
pub(crate) const TABLE: &str = "crates/ddon-client/src/tbl2/classes.rs";

/// One class's row: what the schema reads, or why it cannot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) class: String,
    pub(crate) element: String,
    pub(crate) extension: Option<String>,
    pub(crate) version: Option<u32>,
    /// What the file holds around the records.
    pub(crate) container: Container,
    /// The files the row comes from, from `recompilation/src`.
    pub(crate) sources: Vec<String>,
    pub(crate) outcome: Result<Layout, String>,
}

/// What a table's file holds around its records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Container {
    /// `rTbl2<T>`: a `u32` version, the head a `loadCore` override reads, a `u32` count.
    Tbl2,
    /// `rTable`: the magic, a `u16` version, the words before a `u32` count.
    Table { magic: u32 },
}

/// A readable class's layout: the head `loadCore` reads, then each record's reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Layout {
    pub(crate) head: Vec<Read>,
    pub(crate) fields: Vec<Read>,
}

/// Code the generator reads beside the sources, as the binary that holds it reads: `file`
/// names that binary and the functions' addresses, and the rows cite it.
struct Supplied {
    file: &'static str,
    text: &'static str,
}

/// What the sources lack: a load the PS4 ELF inlines into its one caller; two classes the
/// client's files hold, from the PC build 03040008; and that build's loads of two classes whose
/// loads the sources stub. Each method a text defines replaces the sources' bodies of it.
const SUPPLIED: [Supplied; 4] = [
    Supplied {
        file: "nDDOIO::readMtArray<cPawnAIActInter> (0x1AAB3F0 in the PS4 ELF)",
        text: "\
// Per element, mNameID, then the command interface behind its class's DTI id, none for
// MtObject's.
void cPawnAIActInter::load(MtDataReader& r) {
    mNameID = r.readU32();
    nDDOIO::readData(r, mpCmdInter);
}
",
    },
    Supplied {
        file: concat!(
            "2022_01_29_DDO_DUMP_FIX.exe (PC build 03040008): cPrioThkCmdIsPhotoAct registered ",
            "at 0x1A66F70, its load cPrioThkCmdIsBase's at 0xAE7780"
        ),
        text: "\
// No members of its own; its load is its base's, the one bool mIs.
class cPrioThkCmdIsPhotoAct : public cPrioThkCmdIsBase
{
};

const MtDTI& cPrioThkCmdIsPhotoAct::getDTI() const {
    return cPrioThkCmdIsPhotoAct::DTI;
}
",
    },
    Supplied {
        file: concat!(
            "2022_01_29_DDO_DUMP_FIX.exe (PC build 03040008): cPrioThkCmdAddEnemyHp::load at ",
            "0xAE6D90, cPrioThkCmdAddEnemyRange::load at 0xAE6E10"
        ),
        text: "\
// Each reads its base's mFilter, then its own bool.
void cPrioThkCmdAddEnemyHp::load(MtDataReader& r) {
    nDDOIO::readData(r, mFilter);
    nDDOIO::readData(r, mIsMax);
}

void cPrioThkCmdAddEnemyRange::load(MtDataReader& r) {
    nDDOIO::readData(r, mFilter);
    nDDOIO::readData(r, mIsFar);
}
",
    },
    Supplied {
        file: concat!(
            "2022_01_29_DDO_DUMP_FIX.exe (PC build 03040008): cPawnActInterPhotoAction ",
            "registered at 0x1A3B9C0, load at 0x8D0180, save at 0x8D32F0"
        ),
        text: "\
// No members of its own: its load reads an f32 into the object's first member and a u32 into
// its second, its base's mLifeFrame and mDisableNotice; its save writes the same two.
class cPawnActInterPhotoAction : public cPawnActInterBase
{
};

const MtDTI& cPawnActInterPhotoAction::getDTI() const {
    return cPawnActInterPhotoAction::DTI;
}

void cPawnActInterPhotoAction::load(MtDataReader& r) {
    mLifeFrame = r.readF32();
    mDisableNotice = r.readU32();
}
",
    },
];

pub(crate) fn run(root: &Path, data: &Path, mode: Mode) -> Result<()> {
    let src = data.join("recompilation/src");
    let mut source = Source::load(&src).with_context(|| format!("indexing {}", src.display()))?;
    for supplied in &SUPPLIED {
        source.supply(supplied.file, supplied.text);
    }
    let rows = rows(&source)?;
    let text = emit::table(&rows);
    let read = rows.iter().filter(|row| row.outcome.is_ok()).count();
    let target = Target {
        path: TABLE,
        task: "tbl2",
    };
    generated::emit(root, target, &text, mode)?;
    let done = match mode {
        Mode::Write => "written",
        Mode::Check => "current",
    };
    eprintln!(
        "tbl2: {read} of {} classes read, {TABLE} {done}",
        rows.len()
    );
    let shapes = Shapes::new()?;
    let interpreter = Interpreter {
        source: &source,
        shapes: &shapes,
    };
    let framed_rows = framed::rows(&source, &interpreter);
    let text = framed::table(&framed_rows);
    let read = framed_rows.iter().filter(|row| row.outcome.is_ok()).count();
    let target = Target {
        path: framed::TABLE,
        task: "tbl2",
    };
    generated::emit(root, target, &text, mode)?;
    eprintln!(
        "tbl2: {read} of {} framed classes read, {} {done}",
        framed_rows.len(),
        framed::TABLE
    );
    Ok(())
}

/// Every table class's row, by class name.
pub(crate) fn rows(source: &Source) -> Result<Vec<Row>> {
    let shapes = Shapes::new()?;
    let interpreter = Interpreter {
        source,
        shapes: &shapes,
    };
    let mut rows: Vec<Row> = source
        .tables
        .iter()
        .map(|(class, element)| row(&interpreter, class, element))
        .collect();
    rows.extend(table::rows(&interpreter, framed::READ_ELSEWHERE)?);
    rows.sort_by(|a, b| a.class.cmp(&b.class));
    // A class that embeds a table reads only when that table's class does: refuse each one
    // whose embedded class is refused, until none changes.
    loop {
        let read: std::collections::BTreeSet<String> = rows
            .iter()
            .filter(|row| row.outcome.is_ok())
            .map(|row| row.class.clone())
            .collect();
        let mut changed = false;
        for row in &mut rows {
            let Ok(layout) = &row.outcome else { continue };
            let mut embedded = Vec::new();
            embedded_classes(&layout.head, &mut embedded);
            embedded_classes(&layout.fields, &mut embedded);
            if let Some(class) = embedded.into_iter().find(|class| !read.contains(class)) {
                row.outcome = Err(format!("embeds `{class}`, which the schema does not read"));
                changed = true;
            }
        }
        if !changed {
            return Ok(rows);
        }
    }
}

/// The classes of the tables the reads embed, lists' fields included.
fn embedded_classes(reads: &[Read], out: &mut Vec<String>) {
    for read in reads {
        match &read.kind {
            interpret::Kind::Table { class } => out.push(class.clone()),
            interpret::Kind::List { fields, .. } => embedded_classes(fields, out),
            interpret::Kind::Classes { variants, .. }
            | interpret::Kind::Object { variants, .. } => {
                for variant in variants {
                    embedded_classes(&variant.fields, out);
                }
            }
            _ => {}
        }
    }
}

fn row(interpreter: &Interpreter<'_>, class: &str, element: &str) -> Row {
    let source = interpreter.source;
    let extension =
        returned(source, class, "getExt").map(|value| value.trim_matches('"').to_owned());
    let version = returned(source, class, "getDataVersion")
        .and_then(|value| value.trim_end_matches('u').parse().ok());
    let load = source
        .bodies(class, "loadData")
        .iter()
        .find(|body| body.params.contains(','));
    let mut sources: Vec<String> = load.iter().map(|body| body.file.clone()).collect();
    if let Some((_, decl)) = source.class(element) {
        sources.push(decl.header.clone());
    }
    let core = source.bodies(class, "loadCore").first();
    sources.extend(core.map(|body| body.file.clone()));
    sources.dedup();
    let outcome = match (load, &extension, version) {
        (None, ..) => Err("no loadData body".to_owned()),
        (_, None, _) => Err("no getExt body".to_owned()),
        (_, _, None) => Err("no getDataVersion body".to_owned()),
        (Some(load), Some(_), Some(_)) => layout(interpreter, class, element, load, core),
    };
    Row {
        class: class.to_owned(),
        element: element.to_owned(),
        extension,
        version,
        container: Container::Tbl2,
        sources,
        outcome,
    }
}

/// The value the first body of `Class::method` returns, as written.
fn returned(source: &Source, class: &str, method: &str) -> Option<String> {
    source
        .bodies(class, method)
        .first()
        .and_then(|body| {
            body.lines
                .iter()
                .find_map(|line| line.trim().strip_prefix("return "))
        })
        .map(|value| value.trim_end_matches(';').to_owned())
}

fn layout(
    interpreter: &Interpreter<'_>,
    class: &str,
    element: &str,
    load: &source::Body,
    core: Option<&source::Body>,
) -> Result<Layout, String> {
    // `loadData(MtDataReader& in, cT* pData)`: the record is the second parameter.
    let record = load
        .params
        .rsplit([' ', '*'])
        .next()
        .unwrap_or_default()
        .to_owned();
    let frame = Frame {
        class: element.to_owned(),
        receivers: vec![record],
        bare_members: false,
        prefix: String::new(),
        offset: Some(0),
        resource: class.to_owned(),
    };
    let fields = interpreter.body(&frame, &load.lines)?;
    let head = match core {
        Some(core) => {
            let frame = Frame {
                class: class.to_owned(),
                receivers: vec!["this".to_owned()],
                bare_members: true,
                ..frame
            };
            interpreter.core(&frame, &core.lines)?.head
        }
        None => Vec::new(),
    };
    Ok(Layout { head, fields })
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_embedded;
#[cfg(test)]
mod tests_framed;
#[cfg(test)]
mod tests_table;
