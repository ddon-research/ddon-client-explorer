//! The client docs' class pages, read by their structure: a resource class's page lists its own
//! members under `### Fields of `T``, each nested type's under `#### `T``, and a data class's
//! page (titled `` # `T` ``) under `## Fields`; each list is a table with `Offset`, `Field` and
//! `Type` columns (and `Size`), or the line "No data members.". The page's "Header" row names
//! the header the types are declared in. A section whose list cannot be read
//! makes the page unparsed, with the reason; no field is ever taken from prose.
//!
//! What the page says of the file: a member whose `Meaning` begins "*Not in the file:*" (or
//! whose `Read` is "not read") is not in it; a `Read` cell `3: …` is the member's place among
//! its type's own reads; an "In the file" paragraph "its own reads → \[`cBase`\]'s reads" orders
//! the types' reads; and each table and paragraph of the "Inner workings" section is a
//! statement of the reads' order, the members it names in turn.

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// One member a page lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// Its offset in the type in memory.
    pub offset: usize,
    /// A bit-field's first bit, from `0x74, bit 0`.
    pub bit: Option<u32>,
    /// The member's name.
    pub name: String,
    /// The member's type, as the page spells it.
    pub kind: String,
    /// The `Size` column, as written: `32`, `24 bits`, or `None` when empty.
    pub size: Option<String>,
    /// What the page says of the member in the file.
    pub read: Read,
}

/// What a page says of a member in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Read {
    /// Nothing.
    Unstated,
    /// Its place among its type's own reads, from the `Read` column (`3: 3 × f32`).
    Place(u32),
    /// Not in it: a `Meaning` beginning "Not in the file", or a `Read` of "not read".
    NotInFile,
}

/// One type's member list on a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeTable {
    /// The type's name as the page spells it: `rMsgSet::cMsgGroup`, `cAchievementData`.
    pub name: String,
    /// Its direct bases, from the page's base chain or the nested type's "bases" line.
    pub bases: Vec<String>,
    /// Its members, in the table's order.
    pub members: Vec<Member>,
}

/// One page, read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Page {
    /// The page's title: its first-level heading's code, or its text.
    pub title: Option<String>,
    /// The header its "Header" row names, relative to the data repository's root.
    pub header: Option<String>,
    /// The title type's base chain, from the "Base chain" row: the type, its base, …
    pub chain: Vec<String>,
    /// The member tables of the page's types.
    pub types: Vec<TypeTable>,
    /// Why a section's member list could not be read, one reason per section.
    pub unparsed: Vec<String>,
    /// The types whose reads a record is, in the file's order, from the "In the file"
    /// paragraph ("its own reads → `cBase`'s reads"); "its own" is the title's type.
    pub read_chain: Vec<String>,
    /// Each table and paragraph of "Inner workings": the code it names, in turn (a table's
    /// `Field` or `Member` column, a paragraph's code spans).
    pub statements: Vec<Vec<String>>,
}

/// A table cell's content: its text with code spans' text in place, the code spans alone and
/// the first link's destination.
#[derive(Debug, Default)]
struct Cell {
    text: String,
    code: Vec<String>,
    link: Option<String>,
    spans: Spans,
}

/// The code spans of a stretch of text in turn, with [`RANGE`] between two that "to" joins
/// (`` `mFireResist_pri` to `mDarkResist_pri` ``).
#[derive(Debug, Default)]
struct Spans {
    code: Vec<String>,
    /// The text since the last code span.
    between: String,
}

/// The mark of a range between two code spans: every member read between them.
pub const RANGE: &str = "…";

impl Spans {
    fn push(&mut self, text: &str, code: bool) {
        if !code {
            self.between.push_str(text);
            return;
        }
        if !self.code.is_empty() && self.between.trim() == "to" {
            self.code.push(RANGE.to_owned());
        }
        self.code.push(text.to_owned());
        self.between.clear();
    }
}

impl Cell {
    /// The cell's code when it has one, else its text, trimmed.
    fn value(&self) -> &str {
        self.code
            .first()
            .map_or(self.text.trim(), |code| code.trim())
    }
}

/// The section a table belongs to: a type's member list, or another.
struct Section {
    name: String,
    /// The section had a table, or said "No data members.".
    listed: bool,
    bases: Vec<String>,
}

#[derive(Default)]
struct Reader {
    page: Page,
    section: Option<Section>,
    heading: Option<(HeadingLevel, Cell)>,
    /// The current second-level heading's text.
    part: String,
    rows: Vec<Vec<Cell>>,
    cell: Option<Cell>,
    paragraph: Option<Cell>,
    /// The outermost list's code spans, and how deep the lists open now are.
    list: Option<(usize, Spans)>,
}

/// Reads a page's text.
pub fn parse(text: &str) -> Page {
    let options = Options::ENABLE_TABLES | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let mut reader = Reader::default();
    for event in Parser::new_ext(text, options) {
        reader.event(event);
    }
    reader.close_section();
    reader.page
}

impl Reader {
    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                self.close_section();
                self.heading = Some((level, Cell::default()));
            }
            Event::End(TagEnd::Heading(_)) => self.heading_end(),
            Event::Start(Tag::Table(_)) => self.rows.clear(),
            Event::Start(Tag::TableHead | Tag::TableRow) => self.rows.push(Vec::new()),
            Event::Start(Tag::TableCell) => self.cell = Some(Cell::default()),
            Event::End(TagEnd::TableCell) => {
                if let (Some(cell), Some(row)) = (self.cell.take(), self.rows.last_mut()) {
                    row.push(cell);
                }
            }
            Event::End(TagEnd::Table) => self.table_end(),
            Event::Start(Tag::Paragraph) => self.paragraph = Some(Cell::default()),
            Event::End(TagEnd::Paragraph) => self.paragraph_end(),
            Event::Start(Tag::List(_)) => match &mut self.list {
                Some((depth, _)) => *depth += 1,
                None => self.list = Some((1, Spans::default())),
            },
            Event::End(TagEnd::List(_)) => self.list_end(),
            Event::Start(Tag::Link { dest_url, .. }) => {
                if let Some(cell) = self.target() {
                    cell.link.get_or_insert_with(|| dest_url.to_string());
                }
            }
            Event::Text(text) => self.text(&text, false),
            Event::Code(code) => self.text(&code, true),
            Event::SoftBreak | Event::HardBreak => self.text(" ", false),
            _ => {}
        }
    }

    /// The cell text goes to: the heading's or the table cell's.
    fn target(&mut self) -> Option<&mut Cell> {
        match (&mut self.heading, &mut self.cell) {
            (Some((_, cell)), _) | (None, Some(cell)) => Some(cell),
            (None, None) => None,
        }
    }

    fn text(&mut self, text: &str, code: bool) {
        if let Some((_, list)) = &mut self.list {
            list.push(text, code);
        }
        if let Some(paragraph) = &mut self.paragraph {
            paragraph.spans.push(text, code);
            paragraph.text.push_str(text);
            if code {
                paragraph.code.push(text.to_owned());
            }
        }
        if let Some(cell) = self.target() {
            cell.spans.push(text, code);
            cell.text.push_str(text);
            if code {
                cell.code.push(text.to_owned());
            }
        }
    }

    fn heading_end(&mut self) {
        let Some((level, cell)) = self.heading.take() else {
            return;
        };
        let text = cell.text.trim();
        match level {
            HeadingLevel::H1 => self.part.clear(),
            HeadingLevel::H2 => text.clone_into(&mut self.part),
            _ => {}
        }
        let only_code = cell.code.len() == 1 && cell.code[0].trim() == text;
        let name = match level {
            HeadingLevel::H1 => {
                self.page
                    .title
                    .get_or_insert_with(|| cell.value().to_owned());
                None
            }
            _ if text.starts_with("Fields of ") && !cell.code.is_empty() => {
                Some(cell.code[0].clone())
            }
            HeadingLevel::H4 if only_code => Some(cell.code[0].clone()),
            HeadingLevel::H2 if text == "Fields" => self.page.title.clone(),
            _ => None,
        };
        let bases = match name.as_deref() {
            Some(name) if self.page.chain.first().is_some_and(|first| first == name) => {
                self.page.chain.iter().skip(1).take(1).cloned().collect()
            }
            _ => Vec::new(),
        };
        self.section = name.map(|name| Section {
            name,
            listed: false,
            bases,
        });
    }

    /// A whole list of "Inner workings", its items in turn, is one statement of the order.
    fn list_end(&mut self) {
        match &mut self.list {
            Some((depth, _)) if *depth > 1 => *depth -= 1,
            Some(_) => {
                if let Some((_, spans)) = self.list.take()
                    && self.part == INNER_WORKINGS
                {
                    self.page.statements.push(spans.code);
                }
            }
            None => {}
        }
    }

    fn paragraph_end(&mut self) {
        let Some(paragraph) = self.paragraph.take() else {
            return;
        };
        match self.part.as_str() {
            INNER_WORKINGS => self.page.statements.push(paragraph.spans.code.clone()),
            "In the file" if self.page.read_chain.is_empty() => {
                self.page.read_chain = read_chain(&paragraph.text, self.page.title.as_deref());
            }
            _ => {}
        }
        let Some(section) = &mut self.section else {
            return;
        };
        if paragraph.text.contains("; bases ") {
            section.bases.clone_from(&paragraph.code);
        }
        if paragraph.text.trim() == "No data members." && !section.listed {
            section.listed = true;
            self.page.types.push(TypeTable {
                name: section.name.clone(),
                bases: section.bases.clone(),
                members: Vec::new(),
            });
        }
    }

    fn table_end(&mut self) {
        let rows = std::mem::take(&mut self.rows);
        let Some((head, body)) = rows.split_first() else {
            return;
        };
        if self.part == INNER_WORKINGS
            && let Some(at) = head
                .iter()
                .position(|cell| matches!(cell.text.trim(), "Field" | "Member"))
        {
            let named = body
                .iter()
                .filter_map(|row| row.get(at))
                .flat_map(|cell| cell.spans.code.iter().cloned());
            self.page.statements.push(named.collect());
        }
        if let [first, second, ..] = head.as_slice()
            && first.value().is_empty()
            && second.value().is_empty()
        {
            self.glance(body);
            return;
        }
        let Some(section) = &mut self.section else {
            return;
        };
        if section.listed {
            return;
        }
        section.listed = true;
        if head.iter().any(|cell| cell.text.trim() == "Enumerator") {
            // An enum's values, not a member list.
            return;
        }
        let name = section.name.clone();
        let bases = section.bases.clone();
        match members(head, body) {
            Ok(members) => self.page.types.push(TypeTable {
                name,
                bases,
                members,
            }),
            Err(reason) => self.page.unparsed.push(format!("`{name}`: {reason}")),
        }
    }

    /// The "At a glance" table's header and base chain.
    fn glance(&mut self, body: &[Vec<Cell>]) {
        let row = |name: &str| {
            body.iter()
                .find(|row| row.first().is_some_and(|cell| cell.text.trim() == name))
                .and_then(|row| row.get(1))
        };
        if let Some(cell) = row("Header") {
            let path = cell.link.as_deref().unwrap_or(cell.value());
            self.page.header = Some(path.trim_start_matches('/').to_owned());
        }
        if let Some(cell) = row("Base chain") {
            let chain = cell.value().split(" : ").map(|name| name.trim().to_owned());
            self.page.chain = chain.collect();
        }
    }

    fn close_section(&mut self) {
        if let Some(section) = self.section.take()
            && !section.listed
        {
            let reason = "no member table and no \"No data members.\"";
            self.page
                .unparsed
                .push(format!("`{}`: {reason}", section.name));
        }
    }
}

/// The members of a table with `Offset`, `Field` and `Type` columns.
fn members(head: &[Cell], body: &[Vec<Cell>]) -> Result<Vec<Member>, String> {
    let column = |name: &str| head.iter().position(|cell| cell.text.trim() == name);
    let (Some(offset), Some(field), Some(kind)) =
        (column("Offset"), column("Field"), column("Type"))
    else {
        let names: Vec<&str> = head.iter().map(|cell| cell.text.trim()).collect();
        return Err(format!(
            "the table's columns are {names:?}, not Offset, Field and Type"
        ));
    };
    let (size, read, meaning) = (column("Size"), column("Read"), column("Meaning"));
    body.iter()
        .enumerate()
        .map(|(index, row)| {
            let cell = |at: usize| row.get(at).map_or("", Cell::value);
            let text =
                |at: Option<usize>| at.and_then(|at| row.get(at)).map_or("", |c| c.text.trim());
            let (at, bit) = parse_offset(cell(offset)).ok_or_else(|| {
                format!("row {}'s offset `{}` is not `0x…`", index + 1, cell(offset))
            })?;
            let name = cell(field);
            if name.is_empty() {
                return Err(format!("row {} names no field", index + 1));
            }
            let size = size.map(cell).filter(|size| !size.is_empty());
            Ok(Member {
                offset: at,
                bit,
                name: name.to_owned(),
                kind: cell(kind).to_owned(),
                size: size.map(str::to_owned),
                read: parse_read(text(read), text(meaning)),
            })
        })
        .collect()
}

/// The section whose tables and paragraphs state the reads' order.
const INNER_WORKINGS: &str = "Inner workings";

/// What a row's `Read` and `Meaning` cells say of the member in the file.
fn parse_read(read: &str, meaning: &str) -> Read {
    if read == "not read" || meaning.starts_with("Not in the file") {
        return Read::NotInFile;
    }
    read.split_once(':')
        .and_then(|(place, _)| place.trim().parse().ok())
        .map_or(Read::Unstated, Read::Place)
}

/// The types an "In the file" paragraph reads in turn, split at its arrows: "its own reads"
/// is `title`'s, "`cBase`'s reads" is `cBase`'s. Empty when the paragraph has no arrow.
fn read_chain(text: &str, title: Option<&str>) -> Vec<String> {
    if !text.contains('→') {
        return Vec::new();
    }
    text.split('→')
        .filter_map(|part| {
            if part.contains("its own reads") {
                return title.map(str::to_owned);
            }
            let (before, _) = part.split_once("'s reads")?;
            let name = before.split_whitespace().next_back()?;
            Some(name.trim_matches('`').to_owned())
        })
        .collect()
}

/// `0x74` or `0x74, bit 3`.
fn parse_offset(text: &str) -> Option<(usize, Option<u32>)> {
    let (offset, bit) = match text.split_once(',') {
        Some((offset, bit)) => (offset, Some(bit.trim().strip_prefix("bit ")?.parse().ok()?)),
        None => (text, None),
    };
    let offset = usize::from_str_radix(offset.trim().strip_prefix("0x")?, 16).ok()?;
    Some((offset, bit))
}
