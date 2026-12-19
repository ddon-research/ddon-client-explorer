//! Pure CSV/TSV delimited formatting, parsing, and bulk import for [`super::table::TableData`].

use super::table::{CellKind, TableData, TableRow, set_cell_value};
use serde_json::Value;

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

pub(super) fn format_delimited(
    table: &TableData,
    visible: &[usize],
    sep: u8,
    include_badges: bool,
) -> String {
    if sep == b'\t' && include_badges {
        return format_lossy_tsv(table, visible);
    }
    let mut writer = csv::WriterBuilder::new()
        .delimiter(sep)
        .quote_style(csv::QuoteStyle::Necessary)
        .from_writer(Vec::new());
    if writer.write_record(&table.columns).is_err() {
        return String::new();
    }
    let mut fields = Vec::with_capacity(table.columns.len());
    for &row_idx in visible {
        let Some(row) = table.rows.get(row_idx) else {
            continue;
        };
        fields.clear();
        for cell in &row.cells {
            let text = match (&cell.badge, include_badges) {
                (Some(badge), true) => format!("{} [{badge}]", cell.raw),
                _ => cell.raw.clone(),
            };
            fields.push(text);
        }
        if writer.write_record(&fields).is_err() {
            return String::new();
        }
    }
    match writer.into_inner() {
        Ok(bytes) => String::from_utf8(bytes)
            .unwrap_or_else(|e| String::from_utf8_lossy(&e.into_bytes()).into_owned()),
        Err(_) => String::new(),
    }
}

fn format_lossy_tsv(table: &TableData, visible: &[usize]) -> String {
    let mut out = String::new();
    for (idx, col) in table.columns.iter().enumerate() {
        if idx > 0 {
            out.push('\t');
        }
        push_sanitized_tsv_field(&mut out, col);
    }
    out.push('\n');
    for &row_idx in visible {
        let Some(row) = table.rows.get(row_idx) else {
            continue;
        };
        for (idx, cell) in row.cells.iter().enumerate() {
            if idx > 0 {
                out.push('\t');
            }
            push_sanitized_tsv_field(&mut out, &cell.raw);
            if let Some(badge) = &cell.badge {
                out.push_str(" [");
                push_sanitized_tsv_field(&mut out, badge);
                out.push(']');
            }
        }
        out.push('\n');
    }
    out
}

fn push_sanitized_tsv_field(out: &mut String, field: &str) {
    for ch in field.chars() {
        if matches!(ch, '\t' | '\n' | '\r') {
            out.push(' ');
        } else {
            out.push(ch);
        }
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
    if has_unterminated_quote(text.as_bytes(), sep) {
        return Err("unterminated quoted field".to_owned());
    }
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(sep)
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    let mut rows = Vec::new();
    for result in reader.records() {
        let record = result.map_err(|e| e.to_string())?;
        rows.push(record.iter().map(str::to_owned).collect());
    }
    Ok(rows)
}

fn has_unterminated_quote(bytes: &[u8], sep: u8) -> bool {
    let mut in_quotes = false;
    let mut at_start = true;
    let mut i = 0usize;
    while let Some(&b) = bytes.get(i) {
        if in_quotes {
            if b == b'"' {
                if bytes.get(i + 1) == Some(&b'"') {
                    i += 1;
                } else {
                    in_quotes = false;
                }
            }
        } else if at_start && b == b'"' {
            in_quotes = true;
            at_start = false;
        } else {
            at_start = b == sep || b == b'\r' || b == b'\n';
        }
        i += 1;
    }
    in_quotes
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
