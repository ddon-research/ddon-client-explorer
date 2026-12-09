//! Interactive searchable, sortable, filterable, and inline-editable spreadsheet view for
//! message and parameter table resources (`rGUIMessage`, `rMsgSet`, `rQuestTextData`, `rTbl2`,
//! `rTable`, and standalone XFS graphs).

use super::table_extract::{
    extract_generic_table, extract_gmd, extract_msg_set, extract_quest_text, parse_enriched,
};
use super::{ClassLedgerSummary, JumpTarget, SelectionKey, ledger_for_class};
use crate::content::{Records, Selected};
use ddon_client::enrich::{Enricher, ResourceFile, Translation};
use ddon_client::index::ClientBuild;
use ddon_export::document::{self, ClientEnricher, ClientReader, TextForm, Views};
use serde_json::Value;

/// Sort direction for a table column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDir {
    /// Ascending order.
    Asc,
    /// Descending order.
    Desc,
}

/// One cell of an interactive table row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableCell {
    /// Formatted raw value as displayed and copied.
    pub raw: String,
    /// Optional enriched label (JP/EN translation, stage/item/NPC/enemy/enum/resource name).
    pub badge: Option<String>,
    /// Optional clickable `cResPath` or resource jump target.
    pub jump: Option<JumpTarget>,
    /// RFC 6901 JSON pointer into the document's root object for inline scalar/string editing.
    pub pointer: Option<String>,
    /// Whether the underlying JSON value is a number (so edits parse numerically).
    pub kind: CellKind,
}

/// Underlying scalar kind for inline edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellKind {
    /// UTF-8 string value.
    Text,
    /// Signed integer value.
    Signed,
    /// Unsigned integer value.
    Unsigned,
    /// Floating-point value.
    Float,
    /// Boolean value.
    Bool,
    /// Read-only composite or derived column.
    ReadOnly,
}

/// One row of the extracted table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    /// Original row index in the source array.
    pub index: usize,
    /// Cells aligned with [`TableData::columns`].
    pub cells: Vec<TableCell>,
}

/// Extracted spreadsheet model for a message, parameter table, or XFS document.
#[derive(Debug, Clone)]
pub struct TableData {
    /// Resource class name.
    pub class: String,
    /// Column headers.
    pub columns: Vec<String>,
    /// Extracted rows.
    pub rows: Vec<TableRow>,
    /// Underlying JSON document used for inline editing back into the edit buffer.
    pub document: Value,
    /// Edit-ledger classification for this class.
    pub ledger: ClassLedgerSummary,
    /// Summary subtitle (row count, source path in JSON).
    pub subtitle: String,
}

impl TableData {
    /// Filters and sorts row indices according to `query`, per-column `filters`, and `sort`.
    #[must_use]
    pub fn visible_rows(
        &self,
        query: &str,
        filters: &[String],
        sort: Option<(usize, SortDir)>,
    ) -> Vec<usize> {
        let global_terms: Vec<String> = query
            .to_lowercase()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let col_terms: Vec<String> = filters.iter().map(|f| f.trim().to_lowercase()).collect();
        let mut indices: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                let global_ok = global_terms
                    .iter()
                    .all(|term| row.cells.iter().any(|cell| cell_matches(cell, term)));
                if !global_ok {
                    return false;
                }
                col_terms.iter().enumerate().all(|(col, term)| {
                    term.is_empty()
                        || row
                            .cells
                            .get(col)
                            .is_some_and(|cell| cell_matches(cell, term))
                })
            })
            .map(|(idx, _)| idx)
            .collect();
        if let Some((col, dir)) = sort {
            indices.sort_by(|&a, &b| {
                let ca = self.rows[a].cells.get(col);
                let cb = self.rows[b].cells.get(col);
                let ord = compare_cells(ca, cb);
                match dir {
                    SortDir::Asc => ord,
                    SortDir::Desc => ord.reverse(),
                }
            });
        }
        indices
    }

    /// Builds a [`TableData`] directly from a parsed exported document JSON value.
    #[must_use]
    pub fn from_json(
        class: &str,
        slashed_path: &str,
        doc: Value,
        translation: Option<&Translation>,
    ) -> Self {
        let enriched = parse_enriched(&doc);
        let ledger = ledger_for_class(class);
        let (columns, rows, subtitle) = match class {
            "rGUIMessage" => extract_gmd(&doc, &enriched, slashed_path, translation),
            "rMsgSet" => extract_msg_set(&doc, &enriched),
            "rQuestTextData" => extract_quest_text(&doc, &enriched),
            _ => extract_generic_table(&doc, &enriched),
        };
        Self {
            class: class.to_owned(),
            columns,
            rows,
            document: doc,
            ledger,
            subtitle,
        }
    }

    /// Formats the visible rows as RFC 4180 CSV.
    #[must_use]
    pub fn to_csv(&self, visible: &[usize]) -> String {
        format_delimited(self, visible, ',')
    }

    /// Formats the visible rows as tab-separated values (TSV).
    #[must_use]
    pub fn to_tsv(&self, visible: &[usize]) -> String {
        format_delimited(self, visible, '\t')
    }
}

fn cell_matches(cell: &TableCell, term: &str) -> bool {
    cell.raw.to_lowercase().contains(term)
        || cell
            .badge
            .as_deref()
            .is_some_and(|b| b.to_lowercase().contains(term))
        || cell
            .jump
            .as_ref()
            .is_some_and(|j| j.label.to_lowercase().contains(term))
}

fn compare_cells(a: Option<&TableCell>, b: Option<&TableCell>) -> std::cmp::Ordering {
    let sa = a.map_or("", |c| c.raw.as_str());
    let sb = b.map_or("", |c| c.raw.as_str());
    if let (Ok(na), Ok(nb)) = (sa.parse::<f64>(), sb.parse::<f64>())
        && let Some(ord) = na.partial_cmp(&nb)
    {
        return ord;
    }
    sa.cmp(sb)
}

fn format_delimited(table: &TableData, visible: &[usize], sep: char) -> String {
    let mut out = String::new();
    for (idx, col) in table.columns.iter().enumerate() {
        if idx > 0 {
            out.push(sep);
        }
        push_field(&mut out, col, sep);
    }
    out.push('\n');
    for &row_idx in visible {
        let Some(row) = table.rows.get(row_idx) else {
            continue;
        };
        for (idx, cell) in row.cells.iter().enumerate() {
            if idx > 0 {
                out.push(sep);
            }
            let text = match &cell.badge {
                Some(badge) => format!("{} [{badge}]", cell.raw),
                None => cell.raw.clone(),
            };
            push_field(&mut out, &text, sep);
        }
        out.push('\n');
    }
    out
}

fn push_field(out: &mut String, field: &str, sep: char) {
    if sep == ',' && (field.contains(',') || field.contains('"') || field.contains('\n')) {
        out.push('"');
        for ch in field.chars() {
            if ch == '"' {
                out.push('"');
            }
            out.push(ch);
        }
        out.push('"');
    } else if sep == '\t' {
        for ch in field.chars() {
            match ch {
                '\t' | '\n' | '\r' => out.push(' '),
                _ => out.push(ch),
            }
        }
    } else {
        out.push_str(field);
    }
}

/// Builds a [`TableData`] for `selected` using the open client's `records`, `build`, and
/// optional `translation`.
///
/// # Errors
///
/// Returns an explanation if the record's bytes failed to read, its class has no document export,
/// or JSON parsing failed.
pub fn build(
    selected: &Selected,
    records: &Records,
    build: ClientBuild,
    translation: Option<&Translation>,
) -> Result<TableData, String> {
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let class = selected
        .class()
        .ok_or_else(|| format!("no class {}", selected.entry.class))?;
    let file_records = records.clone();
    let reader: ClientReader = Box::new(move |path| file_records.file(path));
    let res_records = records.clone();
    let resources = Box::new(move |id: ddon_client::dti::ResPathId| {
        let holder = res_records.index.holders_of_key(id).first()?;
        let archive = res_records.index.archive_of(holder);
        let stem = archive.strip_suffix(".arc").unwrap_or(archive);
        let ext = ddon_client::dti::extension_of(holder.info.type_id);
        let raw = &holder.info.path;
        let len = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        let path = String::from_utf8_lossy(&raw[..len]).into_owned();
        let slashed = path.replace('\\', "/");
        Some(ResourceFile {
            path,
            document: format!("{stem}/{slashed}.{ext}.json"),
        })
    });
    let enricher: ClientEnricher =
        Enricher::new(reader, translation.cloned()).with_resources(resources);
    let views = Views {
        effect: None,
        enricher: Some(&enricher),
        file: Some(&selected.entry.slashed()),
    };
    let name = selected.entry.name();
    let exported = document::export_viewed(class, bytes, build, TextForm::Json, &name, &views)
        .map_err(|error| format!("{}: {error}", class.class))?;
    let doc: Value = serde_json::from_slice(&exported.document)
        .map_err(|error| format!("document JSON: {error}"))?;
    Ok(TableData::from_json(
        class.class,
        &selected.entry.slashed(),
        doc,
        translation,
    ))
}

/// Applies an inline cell edit to `doc` at `pointer`, returning the updated JSON text.
///
/// # Errors
///
/// Returns a message if the pointer does not exist or `draft` cannot be parsed as `kind`.
pub fn apply_cell_edit(
    doc: &Value,
    pointer: &str,
    kind: CellKind,
    draft: &str,
) -> Result<String, String> {
    let mut updated = doc.clone();
    let slot = updated
        .pointer_mut(pointer)
        .ok_or_else(|| format!("document path `{pointer}` not found"))?;
    let replacement = match kind {
        CellKind::Text => Value::String(draft.to_owned()),
        CellKind::Unsigned => Value::Number(
            draft
                .trim()
                .parse::<u64>()
                .map_err(|_| format!("expected unsigned integer, got `{draft}`"))?
                .into(),
        ),
        CellKind::Signed => Value::Number(
            draft
                .trim()
                .parse::<i64>()
                .map_err(|_| format!("expected signed integer, got `{draft}`"))?
                .into(),
        ),
        CellKind::Float => {
            let parsed = draft
                .trim()
                .parse::<f64>()
                .map_err(|_| format!("expected float, got `{draft}`"))?;
            serde_json::Number::from_f64(parsed)
                .map(Value::Number)
                .ok_or_else(|| format!("non-finite float `{draft}`"))?
        }
        CellKind::Bool => Value::Bool(
            draft
                .trim()
                .parse::<bool>()
                .map_err(|_| format!("expected `true` or `false`, got `{draft}`"))?,
        ),
        CellKind::ReadOnly => return Err("cell is read-only".to_owned()),
    };
    *slot = replacement;
    serde_json::to_string_pretty(&updated).map_err(|error| error.to_string())
}

/// Active inline cell editor state.
#[derive(Debug, Clone)]
pub struct EditingCell {
    /// Row index in `TableData::rows`.
    pub row: usize,
    /// Column index in `TableData::columns`.
    pub col: usize,
    /// Current draft text.
    pub draft: String,
    /// Document JSON pointer.
    pub pointer: String,
    /// Target value kind.
    pub kind: CellKind,
}

/// Interactive state for the Table pane.
#[derive(Default)]
pub struct TableState {
    key: Option<SelectionKey>,
    /// Loaded table data or refusal message.
    pub data: Option<Result<TableData, String>>,
    /// Global search query across all columns.
    pub query: String,
    /// Per-column filter strings.
    pub column_filters: Vec<String>,
    /// Active sort column and direction.
    pub sort: Option<(usize, SortDir)>,
    /// Active inline cell editor.
    pub editing: Option<EditingCell>,
    /// Last inline-edit notice or error.
    pub notice: Option<(bool, String)>,
}

impl TableState {
    /// Ensures the cached table matches `selected`, rebuilding when selection or edit buffer
    /// changes.
    pub fn ensure(
        &mut self,
        selected: &Selected,
        records: &Records,
        client_build: ClientBuild,
        translation: Option<&Translation>,
    ) {
        let key = SelectionKey::of(selected);
        if self.key.as_ref() == Some(&key) && self.data.is_some() {
            return;
        }
        let built = build(selected, records, client_build, translation);
        let col_count = built.as_ref().map_or(0, |t| t.columns.len());
        self.key = Some(key);
        self.column_filters = vec![String::new(); col_count];
        self.sort = None;
        self.editing = None;
        self.notice = None;
        self.data = Some(built);
    }

    /// Invalidates the cached table so the next frame rebuilds from overlaid bytes.
    pub fn invalidate(&mut self) {
        self.key = None;
    }
}
