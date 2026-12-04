//! `cargo xtask docs-check --docs <dir> [--sources <dir>] [--json]`: each class's field table against the client
//! docs' class pages, both ways. A schema record is matched to the type a page lists (the
//! class's nested type, or a data class's page), and each of its rows to a member by name, or
//! by its offset in memory under another name; then the disagreements: a field on one side
//! only, a different order, name, offset, type or width. With `--sources` (the data
//! repository's root) each is checked against the header the page names, whose declarations
//! carry each member's offset: the side the header supports is right, the other gets the item.
//! Exits 1 when it finds a disagreement or a page it cannot read.

mod diff;
pub mod pages;
pub mod sources;

use anyhow::{Result, anyhow, bail};
use clap::Args;
use ddon_cli::fields;
use ddon_cli::verify::Files;
use ddon_client::catalog::ClassInfo;
use ddon_client::{FieldRow, Layout};
pub use diff::{Agreement, agree};
use diff::{ReadHeader, Tally};
use pages::{Member, Page, TypeTable};
use serde::Serialize;
use sources::Header;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The arguments of `docs-check`.
#[derive(Args, Debug, Clone)]
pub struct DocsCheckArgs {
    /// The classes to compare, by name; without one, every class the schema reads.
    pub classes: Vec<String>,
    /// The client docs' folder (ddon-data-s2's `docs`), walked for its `.md` pages.
    #[arg(long)]
    pub docs: PathBuf,
    /// The data repository's root, under which the headers the pages name are read.
    #[arg(long)]
    pub sources: Option<PathBuf>,
    /// The report as JSON rather than Markdown.
    #[arg(long)]
    pub json: bool,
}

/// The kind of a disagreement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// No page is titled with the class.
    NoPage,
    /// A record the schema cites DWARF offsets in has no member list on any page.
    RecordMissing,
    /// A field with a DWARF offset that the record's member list lacks.
    SchemaOnly,
    /// A member the page lists that the file does not hold.
    PageOnly,
    /// The file reads the shared members in another order than the page lists them.
    Order,
    /// The same member offset under another name.
    Name,
    /// The same member name at another offset.
    Offset,
    /// The same member with another type.
    Type,
    /// A member's size on the page against the field's width, where the types do not compare.
    Width,
}

impl Kind {
    const fn label(self) -> &'static str {
        match self {
            Self::NoPage => "no page",
            Self::RecordMissing => "record missing",
            Self::SchemaOnly => "schema only",
            Self::PageOnly => "page only",
            Self::Order => "order",
            Self::Name => "name",
            Self::Offset => "offset",
            Self::Type => "type",
            Self::Width => "width",
        }
    }
}

/// The side the sources support: that side is right, and the other gets the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// The schema: the docs get the item.
    Schema,
    /// The docs: the schema gets the item.
    Docs,
    /// The sources support neither alone, or were not read.
    Unresolved,
}

/// One disagreement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// The class.
    pub class: &'static str,
    /// The record of the class.
    pub record: String,
    /// What disagrees.
    pub kind: Kind,
    /// What the schema says.
    pub schema: String,
    /// What the page says.
    pub page: String,
    /// The side the declaring header supports.
    pub side: Side,
}

/// The client docs' pages, read, with their types by name and their titles.
#[derive(Debug, Default)]
pub struct Docs {
    /// Each page by its path under the docs folder, in path order.
    pub pages: BTreeMap<String, Page>,
}

impl Docs {
    /// Reads `pages`, each a path under the docs folder and its text.
    pub fn read(pages: impl IntoIterator<Item = (String, String)>) -> Self {
        let pages = pages
            .into_iter()
            .map(|(path, text)| (path, pages::parse(&text)))
            .collect();
        Self { pages }
    }

    /// The pages with a member list or a section that could not be read: the class pages.
    fn class_pages(&self) -> impl Iterator<Item = (&String, &Page)> {
        self.pages
            .iter()
            .filter(|(_, page)| !page.types.is_empty() || !page.unparsed.is_empty())
    }

    /// The class's own page: the first titled with its name.
    pub fn page_of(&self, class: &str) -> Option<(&String, &Page)> {
        self.pages
            .iter()
            .find(|(_, page)| page.title.as_deref() == Some(class))
    }

    fn class_header(&self, class: &str) -> Option<&str> {
        self.page_of(class)
            .and_then(|(_, page)| page.header.as_deref())
    }

    /// The type named `name` and the page that lists it.
    fn type_named(&self, name: &str) -> Option<(&TypeTable, &Page)> {
        self.pages.values().find_map(|page| {
            let table = page.types.iter().find(|table| table.name == name)?;
            Some((table, page))
        })
    }

    /// The member list of the schema's `record` in `class`: `class::record`, a base's
    /// `base::record`, `record`, or the one type whose last name is `record`; with its bases'
    /// members before its own. A `record` whose page lists no fields has its bases' members.
    fn resolve(&self, class: &str, record: &str) -> Option<Resolved<'_>> {
        let chain = self
            .page_of(class)
            .map_or_default(|(_, page)| page.chain.as_slice());
        let scopes = std::iter::once(class).chain(chain.iter().skip(1).map(String::as_str));
        let found = scopes
            .map(|scope| format!("{scope}::{record}"))
            .find_map(|name| self.type_named(&name))
            .or_else(|| self.type_named(record))
            .or_else(|| {
                let types = self.pages.values().flat_map(|page| page.types.iter());
                let mut named =
                    types.filter(|table| table.name.rsplit("::").next() == Some(record));
                let first = named.next()?;
                if named.any(|table| table.name != first.name) {
                    return None;
                }
                self.type_named(&first.name)
            });
        let Some(found) = found else {
            // A class whose page lists no fields of its own: its bases' members.
            let (_, page) = self.page_of(record)?;
            let mut entries = Vec::new();
            self.flatten_base(page.chain.get(1)?, 1, &mut entries);
            return Some(Resolved {
                entries,
                header: page.header.as_deref(),
                read_chain: &page.read_chain,
                statements: self.statements(class, page),
            });
        };
        let mut entries = Vec::new();
        self.flatten(found.0, found.1, Origin::Own, 0, &mut entries);
        Some(Resolved {
            entries,
            header: found.1.header.as_deref(),
            read_chain: &found.1.read_chain,
            statements: self.statements(class, found.1),
        })
    }

    /// The statements of the reads' order on the class's page and on the record's.
    fn statements<'a>(&'a self, class: &str, page: &'a Page) -> Vec<&'a [String]> {
        let own = self.page_of(class).map(|(_, own)| own);
        let pages = own
            .into_iter()
            .chain((!own.is_some_and(|own| std::ptr::eq(own, page))).then_some(page));
        pages
            .flat_map(|page| page.statements.iter().map(Vec::as_slice))
            .collect()
    }

    /// `table`'s members after its bases', each with the header its page names.
    fn flatten<'a>(
        &'a self,
        table: &'a TypeTable,
        page: &'a Page,
        origin: Origin,
        depth: usize,
        out: &mut Vec<Entry<'a>>,
    ) {
        for base in &table.bases {
            self.flatten_base(base, depth + 1, out);
        }
        out.extend(table.members.iter().map(|member| Entry {
            member,
            owner: &table.name,
            header: page.header.as_deref(),
            origin,
        }));
    }

    /// The members of the base `name`: its member list's, or, for a base whose page lists
    /// none (a class that adds no fields), those of the next base its page's chain names.
    fn flatten_base<'a>(&'a self, name: &str, depth: usize, out: &mut Vec<Entry<'a>>) {
        if depth > MAX_BASES {
            return;
        }
        if let Some((base, page)) = self.type_named(name) {
            self.flatten(base, page, Origin::Inherited, depth, out);
        } else if let Some(next) = self.page_of(name).and_then(|(_, page)| page.chain.get(1)) {
            self.flatten_base(next, depth + 1, out);
        }
    }
}

/// How deep a base chain is followed.
const MAX_BASES: usize = 8;

/// Whether a member is the record type's own or a base's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    Own,
    Inherited,
}

/// One member a record's type holds, with the header its page names.
struct Entry<'a> {
    member: &'a Member,
    /// The type whose member list holds it.
    owner: &'a str,
    header: Option<&'a str>,
    origin: Origin,
}

/// A record's type as the docs list it.
struct Resolved<'a> {
    entries: Vec<Entry<'a>>,
    /// The header the type's own page names.
    header: Option<&'a str>,
    /// The types whose reads the record is, in the file's order, from its page.
    read_chain: &'a [String],
    /// The class's and the record's statements of the reads' order.
    statements: Vec<&'a [String]>,
}

/// The whole report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    /// The classes compared, and those of them with a page of their own.
    pub classes: usize,
    /// The classes with a page of their own.
    pub with_page: usize,
    /// The XFS classes left out: their table is the container's, and each file carries its
    /// own classes' layouts.
    pub xfs: usize,
    /// The schema's rows matched to a page member, and those of the file alone.
    pub matched: usize,
    /// The schema's rows of the file alone.
    pub file_only: usize,
    /// The class pages (pages with a member list), and those of them with a section that
    /// could not be read, by path, with the reasons.
    pub pages: usize,
    /// The pages with a section that could not be read, by path, with the reasons.
    pub unparsed: BTreeMap<String, Vec<String>>,
    /// The disagreements.
    pub findings: Vec<Finding>,
}

/// Where a class's field table comes from, which says whether a member no row fills is one
/// the file does not hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance {
    /// Generated from `loadData`'s reads (rTbl2): every read is a row, so where every row
    /// names a member, a member no row names is not in the file.
    LoadData,
    /// A module's own table: a field of one record may fill a member of another (a header's
    /// value copied into the class), so the load body decides.
    Module,
}

/// One class's PS4 field table, the layout the docs' DWARF describes.
pub struct SchemaClass {
    /// Where its field table comes from.
    pub provenance: Provenance,
    /// The class.
    pub class: &'static str,
    /// Its field table's rows.
    pub rows: Vec<FieldRow>,
}

/// Compares `classes` with `docs`, reading the headers the pages name through `header`.
pub fn compare(classes: &[SchemaClass], docs: &Docs, header: ReadHeader<'_>) -> Report {
    let mut findings = Vec::new();
    let mut tally = Tally::default();
    let mut with_page = 0;
    for class in classes {
        if docs.page_of(class.class).is_some() {
            with_page += 1;
        } else {
            findings.push(Finding {
                class: class.class,
                record: class.class.to_owned(),
                kind: Kind::NoPage,
                schema: "reads its files".to_owned(),
                page: "absent".to_owned(),
                side: Side::Schema,
            });
        }
        tally += diff::compare(class, docs, header, &mut findings);
    }
    findings.sort_by(|a, b| (a.class, a.kind, &a.record).cmp(&(b.class, b.kind, &b.record)));
    let unparsed = docs
        .class_pages()
        .filter(|(_, page)| !page.unparsed.is_empty())
        .map(|(path, page)| (path.clone(), page.unparsed.clone()))
        .collect();
    Report {
        classes: classes.len(),
        with_page,
        xfs: 0,
        matched: tally.matched,
        file_only: tally.file_only,
        pages: docs.class_pages().count(),
        unparsed,
        findings,
    }
}

/// Runs the check `args` names over the files `files` reads, writing the report to `out`;
/// fails naming the count of disagreements and unparsed pages when there is one.
pub fn run(args: &DocsCheckArgs, files: &Files, out: &mut impl Write) -> Result<()> {
    // An XFS class's field table is the container's: each file carries its own classes.
    let (xfs, formats): (Vec<&ClassInfo>, Vec<&ClassInfo>) = fields::select(&args.classes)
        .map_err(|failure| anyhow!("{failure}"))?
        .into_iter()
        .partition(|format| format.family == ddon_client::core::Family::Xfs);
    let mut classes = Vec::new();
    for format in formats {
        let rows = format.field_table(Layout::Ps4);
        let provenance = if format.family == ddon_client::core::Family::Tbl2 {
            Provenance::LoadData
        } else {
            Provenance::Module
        };
        classes.push(SchemaClass {
            provenance,
            class: format.class,
            rows,
        });
    }
    let mut texts = Vec::new();
    let walked =
        (files.walk)(&args.docs).map_err(|error| anyhow!("reading the input failed: {error}"))?;
    for path in walked {
        if path.extension().is_none_or(|extension| extension != "md") {
            continue;
        }
        let bytes =
            (files.read)(&path).map_err(|error| anyhow!("reading the input failed: {error}"))?;
        let name = path.strip_prefix(&args.docs).unwrap_or(&path);
        let name = name.to_string_lossy().replace('\\', "/");
        texts.push((name, String::from_utf8_lossy(&bytes).into_owned()));
    }
    let docs = Docs::read(texts);
    let header = |path: Option<&str>| {
        let root: &Path = args.sources.as_deref()?;
        let bytes = (files.read)(&root.join(path?)).ok()?;
        Some(Header::parse(&String::from_utf8_lossy(&bytes)))
    };
    let report = Report {
        xfs: xfs.len(),
        ..compare(&classes, &docs, &header)
    };
    if args.json {
        serde_json::to_writer_pretty(&mut *out, &report)?;
        writeln!(out)?;
    } else {
        print_md(&report, out)?;
    }
    match report.findings.len() + report.unparsed.len() {
        0 => Ok(()),
        count => bail!("{count} findings, listed in the output"),
    }
}

/// The counts: the classes, the fields, the pages, the disagreements by kind and side.
fn print_counts(report: &Report, out: &mut impl Write) -> std::io::Result<()> {
    let mut by_kind: BTreeMap<Kind, BTreeMap<Side, usize>> = BTreeMap::new();
    for finding in &report.findings {
        *by_kind
            .entry(finding.kind)
            .or_default()
            .entry(finding.side)
            .or_default() += 1;
    }
    let side_total = |side: Side| report.findings.iter().filter(|f| f.side == side).count();
    writeln!(out, "## Counts")?;
    writeln!(out)?;
    writeln!(out, "| | |")?;
    writeln!(out, "| --- | --- |")?;
    writeln!(out, "| Classes compared | {} |", report.classes)?;
    writeln!(
        out,
        "| Of them with a page of their own | {} |",
        report.with_page
    )?;
    writeln!(
        out,
        "| XFS classes left out (each file carries its classes) | {} |",
        report.xfs
    )?;
    writeln!(
        out,
        "| Fields matched to a page member | {} |",
        report.matched
    )?;
    writeln!(out, "| Fields of the file alone | {} |", report.file_only)?;
    let parsed = report.pages - report.unparsed.len();
    writeln!(out, "| Class pages parsed | {parsed} |")?;
    writeln!(out, "| Class pages unparsed | {} |", report.unparsed.len())?;
    writeln!(out, "| Disagreements | {} |", report.findings.len())?;
    writeln!(
        out,
        "| The sources side with the schema | {} |",
        side_total(Side::Schema)
    )?;
    writeln!(
        out,
        "| The sources side with the docs | {} |",
        side_total(Side::Docs)
    )?;
    writeln!(out, "| Unresolved | {} |", side_total(Side::Unresolved))?;
    writeln!(out)?;
    writeln!(out, "| Kind | Schema | Docs | Unresolved |")?;
    writeln!(out, "| --- | --- | --- | --- |")?;
    for (kind, sides) in &by_kind {
        let count = |side| sides.get(&side).copied().unwrap_or(0);
        let (schema, docs) = (count(Side::Schema), count(Side::Docs));
        let unresolved = count(Side::Unresolved);
        writeln!(
            out,
            "| {} | {schema} | {docs} | {unresolved} |",
            kind.label()
        )?;
    }
    writeln!(out)?;
    Ok(())
}

/// The counts, then the disagreements by class and kind, then the unparsed pages.
pub fn print_md(report: &Report, out: &mut impl Write) -> std::io::Result<()> {
    print_counts(report, out)?;
    writeln!(out, "## Disagreements")?;
    let mut class = "";
    for finding in &report.findings {
        if finding.class != class {
            class = finding.class;
            writeln!(out)?;
            writeln!(out, "### {class}")?;
            writeln!(out)?;
            writeln!(out, "| Kind | Record | Schema | Page | Sources side with |")?;
            writeln!(out, "| --- | --- | --- | --- | --- |")?;
        }
        let side = match finding.side {
            Side::Schema => "schema",
            Side::Docs => "docs",
            Side::Unresolved => "unresolved",
        };
        writeln!(
            out,
            "| {} | `{}` | {} | {} | {side} |",
            finding.kind.label(),
            finding.record,
            finding.schema,
            finding.page
        )?;
    }
    writeln!(out)?;
    writeln!(out, "## Unparsed pages")?;
    writeln!(out)?;
    for (path, reasons) in &report.unparsed {
        writeln!(out, "- `{path}`: {}", reasons.join("; "))?;
    }
    Ok(())
}
