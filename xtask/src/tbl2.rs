//! `cargo xtask tbl2 --source <ddon-data-s2> [--check]`: writes `ddon-schema`'s rTbl2 class table
//! from the reconstruction's sources, or checks that the committed one is what it writes.
//!
//! Each `rTbl2<T>` subclass in `recompilation/src` gives its row: `getExt()`, `getDataVersion()`,
//! the reads of its `loadData` in order (each typed by its read call or by DWARF's member
//! declaration in the header), and the head a `loadCore` override reads before the records. A
//! class whose bodies hold a read the generator does not recognize is listed as unread, with
//! the statement; the table is never edited by hand.

mod emit;
mod interpret;
mod source;

use anyhow::{Context as _, Result, bail};
use interpret::{Frame, Interpreter, Read, Shapes};
use source::Source;
use std::path::Path;

/// Where the table goes, under the workspace root.
pub(crate) const TABLE: &str = "crates/ddon-schema/src/tbl2/classes.rs";

/// Whether to write the table or to check the committed one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Write,
    Check,
}

/// One class's row: what the schema reads, or why it cannot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) class: String,
    pub(crate) element: String,
    pub(crate) extension: Option<String>,
    pub(crate) version: Option<u32>,
    /// The files the row comes from, from `recompilation/src`.
    pub(crate) sources: Vec<String>,
    pub(crate) outcome: Result<Layout, String>,
}

/// A readable class's layout: the head `loadCore` reads, then each record's reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Layout {
    pub(crate) head: Vec<Read>,
    pub(crate) fields: Vec<Read>,
}

pub(crate) fn run(root: &Path, data: &Path, mode: Mode) -> Result<()> {
    let src = data.join("recompilation/src");
    let source = Source::load(&src).with_context(|| format!("indexing {}", src.display()))?;
    let rows = rows(&source)?;
    let text = emit::table(&rows);
    let path = root.join(TABLE);
    let read = rows.iter().filter(|row| row.outcome.is_ok()).count();
    match mode {
        Mode::Write => {
            std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
            eprintln!(
                "tbl2: {read} of {} classes read -> {}",
                rows.len(),
                path.display()
            );
        }
        Mode::Check => {
            let committed = std::fs::read_to_string(&path)
                .with_context(|| format!("reading {}", path.display()))?;
            if committed.replace("\r\n", "\n") != text {
                bail!("{TABLE} is not what `cargo xtask tbl2` writes: regenerate it");
            }
            eprintln!(
                "tbl2: {TABLE} is current ({read} of {} classes)",
                rows.len()
            );
        }
    }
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
            _ => {}
        }
    }
}

fn row(interpreter: &Interpreter<'_>, class: &str, element: &str) -> Row {
    let source = interpreter.source;
    let returned = |method: &str| {
        source
            .bodies(class, method)
            .first()
            .and_then(|body| {
                body.lines
                    .iter()
                    .find_map(|line| line.trim().strip_prefix("return "))
            })
            .map(|value| value.trim_end_matches(';').to_owned())
    };
    let extension = returned("getExt").map(|value| value.trim_matches('"').to_owned());
    let version =
        returned("getDataVersion").and_then(|value| value.trim_end_matches('u').parse().ok());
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
        sources,
        outcome,
    }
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
