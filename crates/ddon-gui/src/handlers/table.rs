//! Interactive searchable, sortable, filterable, and inline-editable spreadsheet view for
//! message and parameter table resources (`rGUIMessage`, `rMsgSet`, `rQuestTextData`, `rTbl2`,
//! `rTable`, and standalone XFS graphs).

use super::table_extract::{
    extract_generic_table, extract_gmd, extract_msg_set, extract_quest_text, extract_stage_layout,
    parse_enriched,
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

/// Output/input delimiter format for table export and bulk import.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelimitedFormat {
    /// Comma-separated values (`.csv`).
    Csv,
    /// Tab-separated values (`.tsv`).
    Tsv,
}

impl DelimitedFormat {
    /// Byte delimiter passed to `csv`.
    #[must_use]
    pub const fn delimiter(self) -> u8 {
        match self {
            Self::Csv => b',',
            Self::Tsv => b'\t',
        }
    }

    /// File extension without leading dot.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Tsv => "tsv",
        }
    }

    /// Display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Csv => "CSV",
            Self::Tsv => "TSV",
        }
    }

    /// Infers the delimiter from `file_name` (or input content when extension is absent).
    #[must_use]
    pub fn detect(file_name: &str, bytes: &[u8]) -> Self {
        let ext = std::path::Path::new(file_name).extension();
        if ext.is_some_and(|e| e.eq_ignore_ascii_case("tsv")) {
            return Self::Tsv;
        }
        if ext.is_some_and(|e| e.eq_ignore_ascii_case("csv")) {
            return Self::Csv;
        }
        let first_line = bytes.split(|&b| b == b'\n').next().unwrap_or(bytes);
        if first_line.contains(&b'\t') && !first_line.contains(&b',') {
            Self::Tsv
        } else {
            Self::Csv
        }
    }
}

/// Outcome of parsing and applying a bulk CSV/TSV table import against [`TableData`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelimitedImportOutcome {
    /// Pretty-printed updated JSON document text.
    pub updated_json: String,
    /// Number of editable cells whose values changed.
    pub updated_cells: usize,
    /// Number of rows with at least one changed cell.
    pub updated_rows: usize,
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

fn format_delimited(table: &TableData, visible: &[usize], sep: u8, include_badges: bool) -> String {
    let sep_char = char::from(sep);
    let mut out = String::new();
    for (idx, col) in table.columns.iter().enumerate() {
        if idx > 0 {
            out.push(sep_char);
        }
        push_delimited_field(&mut out, col, sep_char, !include_badges);
    }
    out.push('\n');
    for &row_idx in visible {
        let Some(row) = table.rows.get(row_idx) else {
            continue;
        };
        for (idx, cell) in row.cells.iter().enumerate() {
            if idx > 0 {
                out.push(sep_char);
            }
            let text = match (&cell.badge, include_badges) {
                (Some(badge), true) => format!("{} [{badge}]", cell.raw),
                _ => cell.raw.clone(),
            };
            push_delimited_field(&mut out, &text, sep_char, !include_badges);
        }
        out.push('\n');
    }
    out
}

fn push_delimited_field(out: &mut String, field: &str, sep: char, lossless_tsv: bool) {
    let needs_quote =
        field.contains(sep) || field.contains('"') || field.contains('\n') || field.contains('\r');
    if sep == ',' && needs_quote || (sep == '\t' && lossless_tsv && needs_quote) {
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
    set_cell_value(&mut updated, pointer, kind, draft)?;
    serde_json::to_string_pretty(&updated).map_err(|error| error.to_string())
}

fn set_cell_value(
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

/// Parses CSV/TSV `bytes` and applies all changed editable cells into a copy of `table.document`.
///
/// # Errors
///
/// Returns an explanation if the CSV/TSV fails to parse, has no matching editable columns, names
/// an unknown row key, or contains an unparseable value for a numeric/boolean cell.
pub fn apply_delimited_import(
    table: &TableData,
    file_name: &str,
    bytes: &[u8],
) -> Result<DelimitedImportOutcome, String> {
    let format = DelimitedFormat::detect(file_name, bytes);
    let records = parse_delimited_records(bytes, format.delimiter())
        .map_err(|e| format!("invalid {}: {e}", format.label()))?;
    let Some((headers, data_rows)) = records.split_first() else {
        return Err(format!("{} file is empty", format.label()));
    };
    let col_map: Vec<Option<usize>> = headers
        .iter()
        .map(|h| table.columns.iter().position(|c| c == h))
        .collect();
    if col_map.iter().all(Option::is_none) {
        return Err(format!(
            "{} headers do not match any column of {}",
            format.label(),
            table.class
        ));
    }
    let key_cols = find_key_columns(headers, table);
    let mut updated = table.document.clone();
    let mut updated_cells = 0usize;
    let mut updated_rows = 0usize;
    for (csv_idx, record) in data_rows.iter().enumerate() {
        if record.len() != headers.len() {
            return Err(format!(
                "{} row {}: expected {} columns, got {}",
                format.label(),
                csv_idx + 2,
                headers.len(),
                record.len()
            ));
        }
        let row = resolve_import_row(table, record, &key_cols, csv_idx)?;
        let changed = apply_import_row(table, row, record, &col_map, csv_idx + 2, &mut updated)?;
        if changed > 0 {
            updated_cells += changed;
            updated_rows += 1;
        }
    }
    let updated_json = serde_json::to_string_pretty(&updated).map_err(|e| e.to_string())?;
    Ok(DelimitedImportOutcome {
        updated_json,
        updated_cells,
        updated_rows,
    })
}

fn parse_delimited_records(bytes: &[u8], sep: u8) -> Result<Vec<Vec<String>>, String> {
    let text = std::str::from_utf8(bytes).map_err(|e| format!("invalid UTF-8: {e}"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let sep_char = char::from(sep);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut at_start = true;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
            continue;
        }
        if at_start && ch == '"' {
            in_quotes = true;
            at_start = false;
        } else if ch == sep_char {
            row.push(std::mem::take(&mut field));
            at_start = true;
        } else if ch == '\r' || ch == '\n' {
            if ch == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut field));
            if row.len() == 1 && row[0].is_empty() && rows.is_empty() {
                row.clear();
            } else {
                rows.push(std::mem::take(&mut row));
            }
            at_start = true;
        } else {
            field.push(ch);
            at_start = false;
        }
    }
    if in_quotes {
        return Err("unterminated quoted field".to_owned());
    }
    if !at_start || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    Ok(rows)
}

enum KeyCols {
    IndexCol(usize),
    PathCol(usize),
    MsgSet(usize, usize),
    Positional,
}

fn find_key_columns(headers: &[String], table: &TableData) -> KeyCols {
    for candidate in ["#", "Index", "Row"] {
        if let Some(col) = headers.iter().position(|h| h == candidate)
            && table.columns.first().is_some_and(|c| c == candidate)
        {
            return KeyCols::IndexCol(col);
        }
    }
    if let Some(col) = headers.iter().position(|h| h == "Path")
        && table.columns.first().is_some_and(|c| c == "Path")
    {
        return KeyCols::PathCol(col);
    }
    if table.class == "rMsgSet"
        && let (Some(g), Some(m)) = (
            headers.iter().position(|h| h == "Group"),
            headers.iter().position(|h| h == "MsgIdx"),
        )
    {
        return KeyCols::MsgSet(g, m);
    }
    KeyCols::Positional
}

fn resolve_import_row<'a>(
    table: &'a TableData,
    record: &[String],
    keys: &KeyCols,
    csv_idx: usize,
) -> Result<&'a TableRow, String> {
    let line = csv_idx + 2;
    match keys {
        KeyCols::IndexCol(col) => {
            let raw = record.get(*col).map_or("", String::as_str).trim();
            let row_id: usize = raw
                .parse()
                .map_err(|_| format!("row {line}: invalid row index `{raw}`"))?;
            table
                .rows
                .iter()
                .find(|r| r.index == row_id)
                .ok_or_else(|| format!("row {line}: row index {row_id} does not exist"))
        }
        KeyCols::PathCol(col) => {
            let path = record.get(*col).map_or("", String::as_str);
            table
                .rows
                .iter()
                .find(|r| r.cells.first().is_some_and(|c| c.raw == path))
                .ok_or_else(|| format!("row {line}: path `{path}` does not exist"))
        }
        KeyCols::MsgSet(g_col, m_col) => {
            let g = record.get(*g_col).map_or("", String::as_str).trim();
            let m = record.get(*m_col).map_or("", String::as_str).trim();
            table
                .rows
                .iter()
                .find(|r| {
                    r.cells.first().is_some_and(|c| c.raw == g)
                        && r.cells.get(3).is_some_and(|c| c.raw == m)
                })
                .ok_or_else(|| format!("row {line}: group {g} msg {m} does not exist"))
        }
        KeyCols::Positional => table
            .rows
            .get(csv_idx)
            .ok_or_else(|| format!("row {line}: row {csv_idx} out of range")),
    }
}

fn apply_import_row(
    table: &TableData,
    row: &TableRow,
    record: &[String],
    col_map: &[Option<usize>],
    line: usize,
    updated: &mut Value,
) -> Result<usize, String> {
    let mut changed = 0usize;
    for (csv_col, table_col_opt) in col_map.iter().enumerate() {
        let Some(table_col) = *table_col_opt else {
            continue;
        };
        let Some(cell) = row.cells.get(table_col) else {
            continue;
        };
        let Some(pointer) = &cell.pointer else {
            continue;
        };
        if cell.kind == CellKind::ReadOnly {
            continue;
        }
        let raw_in = record.get(csv_col).map_or("", String::as_str);
        let stripped = match &cell.badge {
            Some(badge) => raw_in
                .strip_suffix(&format!(" [{badge}]"))
                .unwrap_or(raw_in),
            None => raw_in,
        };
        if stripped == cell.raw {
            continue;
        }
        let col_name = table.columns.get(table_col).map_or("", String::as_str);
        set_cell_value(updated, pointer, cell.kind, stripped)
            .map_err(|why| format!("row {line}, column `{col_name}`: {why}"))?;
        changed += 1;
    }
    Ok(changed)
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
