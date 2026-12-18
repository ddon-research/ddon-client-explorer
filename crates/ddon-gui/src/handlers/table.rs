//! Interactive searchable, sortable, filterable, and inline-editable spreadsheet view for
//! message and parameter table resources (`rGUIMessage`, `rMsgSet`, `rQuestTextData`, `rTbl2`,
//! `rTable`, and standalone XFS graphs).

use super::table_delimited::format_delimited;
pub use super::table_delimited::{DelimitedFormat, DelimitedImportOutcome, apply_delimited_import};
use super::table_enrich::{client_enricher, parse_enriched};
use super::table_extract::{
    extract_generic_table, extract_gmd, extract_msg_set, extract_quest_text, extract_stage_layout,
};
use super::{ClassLedgerSummary, JumpTarget, SelectionKey, ledger_for_class};
use crate::content::{Records, Selected};
use ddon_client::document::Placement;
use ddon_client::enrich::Translation;
use ddon_client::index::ClientBuild;
use ddon_export::document::{self, TextForm, Views};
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
    /// Precomputed display widths (in points) for each column.
    pub col_widths: Vec<f32>,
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
            "rLayout" | "rStageLayout" => extract_stage_layout(&doc, &enriched),
            _ => extract_generic_table(&doc, &enriched),
        };
        let col_widths = compute_col_widths(&columns, &rows);
        Self {
            class: class.to_owned(),
            columns,
            col_widths,
            rows,
            document: doc,
            ledger,
            subtitle,
        }
    }

    /// Formats the visible rows as RFC 4180 CSV (including enriched badges).
    #[must_use]
    pub fn to_csv(&self, visible: &[usize]) -> String {
        format_delimited(self, visible, b',', true)
    }

    /// Formats the visible rows as tab-separated values (including enriched badges).
    #[must_use]
    pub fn to_tsv(&self, visible: &[usize]) -> String {
        format_delimited(self, visible, b'\t', true)
    }

    /// Formats the visible rows as raw CSV or TSV without enriched badge annotations for
    /// lossless round-trip bulk editing.
    #[must_use]
    pub fn to_delimited_raw(&self, visible: &[usize], format: DelimitedFormat) -> String {
        format_delimited(self, visible, format.delimiter(), false)
    }
}

fn compute_col_widths(columns: &[String], rows: &[TableRow]) -> Vec<f32> {
    columns
        .iter()
        .enumerate()
        .map(|(col_idx, name)| {
            let mut max_chars = name.chars().count().max(4);
            for row in rows.iter().take(128) {
                if let Some(cell) = row.cells.get(col_idx) {
                    let preview_len = cell
                        .raw
                        .lines()
                        .next()
                        .map_or(0, |line| line.chars().count());
                    let badge_len = cell.badge.as_ref().map_or(0, |b| b.chars().count() + 3);
                    max_chars = max_chars.max(preview_len + badge_len);
                }
            }
            #[expect(
                clippy::cast_precision_loss,
                reason = "bounded character width estimate clamped below 360.0"
            )]
            let est = (max_chars.min(44) as f32) * 7.5 + 24.0;
            est.clamp(76.0, 360.0)
        })
        .collect()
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
    let enricher = client_enricher(records, translation, Placement::Keyed);
    let slashed = selected.entry.slashed();
    let views = Views {
        effect: None,
        enricher: Some(&enricher),
        file: Some(&slashed),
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
    set_cell_value(&mut updated, pointer, kind, draft)?;
    serde_json::to_string_pretty(&updated).map_err(|error| error.to_string())
}

pub(super) fn set_cell_value(
    doc: &mut Value,
    pointer: &str,
    kind: CellKind,
    draft: &str,
) -> Result<(), String> {
    let slot = doc
        .pointer_mut(pointer)
        .ok_or_else(|| format!("document path `{pointer}` not found"))?;
    *slot = parse_cell_value(kind, draft)?;
    Ok(())
}

fn parse_cell_value(kind: CellKind, draft: &str) -> Result<Value, String> {
    match kind {
        CellKind::Text => Ok(Value::String(draft.to_owned())),
        CellKind::Unsigned => Ok(Value::Number(
            draft
                .trim()
                .parse::<u64>()
                .map_err(|_| format!("expected unsigned integer, got `{draft}`"))?
                .into(),
        )),
        CellKind::Signed => Ok(Value::Number(
            draft
                .trim()
                .parse::<i64>()
                .map_err(|_| format!("expected signed integer, got `{draft}`"))?
                .into(),
        )),
        CellKind::Float => {
            let parsed = draft
                .trim()
                .parse::<f64>()
                .map_err(|_| format!("expected float, got `{draft}`"))?;
            serde_json::Number::from_f64(parsed)
                .map(Value::Number)
                .ok_or_else(|| format!("non-finite float `{draft}`"))
        }
        CellKind::Bool => {
            Ok(Value::Bool(draft.trim().parse::<bool>().map_err(|_| {
                format!("expected `true` or `false`, got `{draft}`")
            })?))
        }
        CellKind::ReadOnly => Err("cell is read-only".to_owned()),
    }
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
    /// Pending jump `(entry_slashed_path, row_index)` requested from global search.
    pub pending_jump: Option<(String, Option<usize>)>,
    /// Row index to scroll into view once rendered.
    pub scroll_to_row: Option<usize>,
    /// Currently highlighted row index from a search jump.
    pub highlighted_row: Option<usize>,
}

impl TableState {
    /// Schedules scrolling to and highlighting `row_index` once `entry_slashed` is loaded.
    pub fn request_row_jump(&mut self, entry_slashed: String, row_index: Option<usize>) {
        self.pending_jump = Some((entry_slashed, row_index));
        self.scroll_to_row = row_index;
        self.highlighted_row = row_index;
    }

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
            if let Some((path, row)) = self.pending_jump.take()
                && path == selected.entry.slashed()
            {
                self.scroll_to_row = row;
                self.highlighted_row = row;
            }
            return;
        }
        let built = build(selected, records, client_build, translation);
        let col_count = built.as_ref().map_or(0, |t| t.columns.len());
        self.key = Some(key);
        self.column_filters = vec![String::new(); col_count];
        self.sort = None;
        self.editing = None;
        self.notice = None;
        if let Some((path, row)) = self.pending_jump.take() {
            if path == selected.entry.slashed() {
                self.scroll_to_row = row;
                self.highlighted_row = row;
            } else {
                self.scroll_to_row = None;
                self.highlighted_row = None;
            }
        } else {
            self.scroll_to_row = None;
            self.highlighted_row = None;
        }
        self.data = Some(built);
    }

    /// Invalidates the cached table so the next frame rebuilds from overlaid bytes.
    pub fn invalidate(&mut self) {
        self.key = None;
    }
}
