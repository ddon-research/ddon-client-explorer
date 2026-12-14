//! `fields [<class>…] --format json|md`: each class's field table from the schema, both layouts
//! side by side: each field's record, name, type, offset and width per layout, its order in the
//! file and the source it is cited to.

use ddon_export::edit_ledger as ledger;

use crate::Failure;
use clap::{Args, ValueEnum};
use ddon_client::catalog::{self, ClassInfo};
use ddon_client::{FieldRow, Layout};
use ddon_client_fs::verify;
use serde::Serialize;
use std::collections::BTreeSet;
use std::io::Write;
use std::sync::OnceLock;

/// The arguments of `fields`.
#[derive(Args, Debug)]
pub(crate) struct FieldsArgs {
    /// The classes to print, by name; without one, every class the schema reads.
    classes: Vec<String>,
    /// The output's form.
    #[arg(long, default_value = "md")]
    format: TableForm,
    /// Print the edit ledger instead: each class's byte fields from its document schema, each
    /// a payload with its import route, derived or opaque, and last `classes editable N of M`.
    #[arg(long)]
    edits: bool,
}

/// The form `fields` prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum TableForm {
    Json,
    Md,
}

/// A value in each layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
struct PerLayout<T> {
    pc: T,
    ps4: T,
}

/// What a field's place is cited to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    /// The member's offset in the record's class in memory, from its declaring header.
    Dwarf,
    /// The class's reader alone: a field of the file that no member holds as it is (a magic,
    /// a version, a count), or a member the reader's module cites without an offset.
    Reader,
}

/// One field of a class's table, in both layouts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Field {
    /// Its place in the file's order of fields, from 1.
    order: usize,
    record: &'static str,
    name: &'static str,
    /// The type in each layout, `None` in a layout that does not hold the field.
    kind: PerLayout<Option<&'static str>>,
    offset: PerLayout<Option<usize>>,
    width: PerLayout<Option<usize>>,
    /// The member's offset in the class in memory, where the source gives one.
    member_offset: Option<usize>,
    source: Source,
}

/// A class's field table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct ClassFields {
    class: &'static str,
    family: &'static str,
    fields: Vec<Field>,
}

/// `format`'s table: its PC rows in order, each with the PS4 row of the same record, name and
/// occurrence beside it; a row only the PS4 layout has follows the row before it there.
fn class_fields(format: &ClassInfo) -> ClassFields {
    ClassFields {
        class: format.class,
        family: format.family.name(),
        fields: merge(
            format.field_table(Layout::Pc),
            format.field_table(Layout::Ps4),
        ),
    }
}

fn merge(pc: Vec<FieldRow>, ps4: Vec<FieldRow>) -> Vec<Field> {
    let mut ps4: Vec<Option<FieldRow>> = ps4.into_iter().map(Some).collect();
    // Each field with the index of its PS4 row.
    let mut fields: Vec<(Field, Option<usize>)> = Vec::new();
    for row in pc {
        let twin = ps4.iter().position(|other| {
            other
                .as_ref()
                .is_some_and(|other| (other.record, other.name) == (row.record, row.name))
        });
        let twin_row = twin.and_then(|at| ps4[at].take());
        fields.push((field(Some(&row), twin_row.as_ref()), twin));
    }
    for (at, row) in ps4.into_iter().enumerate() {
        let Some(row) = row else { continue };
        let after = fields
            .iter()
            .rposition(|(_, twin)| twin.is_some_and(|twin| twin < at))
            .map_or(0, |index| index + 1);
        fields.insert(after, (field(None, Some(&row)), Some(at)));
    }
    let mut fields: Vec<Field> = fields.into_iter().map(|(field, _)| field).collect();
    for (index, field) in fields.iter_mut().enumerate() {
        field.order = index + 1;
    }
    fields
}

fn field(pc: Option<&FieldRow>, ps4: Option<&FieldRow>) -> Field {
    let either = pc.or(ps4);
    let record = either.map_or("", |row| row.record);
    let name = either.map_or("", |row| row.name);
    let member_offset = either.and_then(|row| row.member_offset);
    let per = |get: fn(&FieldRow) -> Option<usize>| PerLayout {
        pc: pc.and_then(get),
        ps4: ps4.and_then(get),
    };
    Field {
        order: 0,
        record,
        name,
        kind: PerLayout {
            pc: pc.map(|row| row.kind),
            ps4: ps4.map(|row| row.kind),
        },
        offset: per(|row| row.offset),
        width: per(|row| row.width),
        member_offset,
        source: if member_offset.is_some() {
            Source::Dwarf
        } else {
            Source::Reader
        },
    }
}

pub(crate) fn run(args: &FieldsArgs, out: &mut impl Write) -> Result<(), Failure> {
    let selected = catalog::select(&args.classes)
        .map_err(|catalog::UnknownClass(name)| Failure::UnknownClass(name))?;
    if args.edits {
        let classes: Vec<&str> = selected.iter().map(|format| format.class).collect();
        return print_ledger(&classes, args.format, out);
    }
    let tables: Vec<ClassFields> = selected.into_iter().map(class_fields).collect();
    match args.format {
        TableForm::Json => {
            serde_json::to_writer_pretty(&mut *out, &tables)
                .map_err(|error| Failure::Output(error.into()))?;
            writeln!(out)?;
        }
        TableForm::Md => {
            for table in &tables {
                print_md(table, out)?;
            }
        }
    }
    Ok(())
}

/// Cached edit ledgers across all classes (schemas + route availability are process-constant).
fn cached_ledgers() -> &'static [ledger::ClassLedger] {
    static LEDGERS: OnceLock<Vec<ledger::ClassLedger>> = OnceLock::new();
    LEDGERS.get_or_init(|| ledger::ledger(&ddon_export::document::json_schemas(), &crate::serves))
}

/// `classes editable N of M` over the classes `report` found files or entries of. A class
/// editable by files counts as editable where the entries census found its entries and none
/// of their documents keeps a raw value or its model's form; without that census it does
/// not.
pub(crate) fn print_editable_with_files(
    report: &verify::Report,
    out: &mut impl Write,
) -> std::io::Result<()> {
    let entries = report.entries.iter().flat_map(|census| &census.classes);
    let with_files: BTreeSet<&str> = report
        .classes
        .iter()
        .chain(entries)
        .filter(|row| row.files > 0)
        .map(|row| row.class)
        .collect();
    if with_files.is_empty() {
        return writeln!(out, "{}", ledger::count_line(&[]));
    }
    let confirmed: BTreeSet<&str> = report
        .entries
        .iter()
        .flat_map(|census| &census.readable)
        .filter(|line| line.editable())
        .map(|line| line.class)
        .collect();
    let judged: Vec<ledger::ClassLedger> = cached_ledgers()
        .iter()
        .filter(|entry| with_files.contains(entry.class.as_str()))
        .cloned()
        .map(|mut entry| {
            if entry.by_files && confirmed.contains(entry.class.as_str()) {
                entry.editable = true;
                entry.by_files = false;
            }
            entry
        })
        .collect();
    let chosen: Vec<&ledger::ClassLedger> = judged.iter().collect();
    writeln!(out, "{}", ledger::count_line(&chosen))
}

/// The ledger of `classes` (each with a document schema) in `form`, then its count.
fn print_ledger(classes: &[&str], form: TableForm, out: &mut impl Write) -> Result<(), Failure> {
    let chosen: Vec<&ledger::ClassLedger> = cached_ledgers()
        .iter()
        .filter(|entry| classes.contains(&entry.class.as_str()))
        .collect();
    let count = ledger::count_line(&chosen);
    match form {
        TableForm::Json => {
            serde_json::to_writer_pretty(&mut *out, &chosen)
                .map_err(|error| Failure::Output(error.into()))?;
            writeln!(out)?;
        }
        TableForm::Md => {
            writeln!(out, "| Class | Editable | Field | Kind | Route |")?;
            writeln!(out, "| --- | --- | --- | --- | --- |")?;
            for entry in &chosen {
                let editable = match (entry.editable, entry.by_files) {
                    (true, _) => "yes",
                    (false, true) => "by-files",
                    (false, false) => "no",
                };
                if entry.fields.is_empty() {
                    writeln!(out, "| {} | {editable} | | | |", entry.class)?;
                }
                for field in &entry.fields {
                    let (kind, route) = match &field.edit {
                        ledger::Edit::Payload { route } => ("payload", route.as_str()),
                        ledger::Edit::Derived => ("derived", ""),
                        ledger::Edit::ByFiles => ("by-files", ""),
                        ledger::Edit::Opaque => ("opaque", ""),
                    };
                    writeln!(
                        out,
                        "| {} | {editable} | `{}` | {kind} | {route} |",
                        entry.class, field.path
                    )?;
                }
            }
        }
    }
    writeln!(out, "{count}")?;
    Ok(())
}

fn print_md(table: &ClassFields, out: &mut impl Write) -> std::io::Result<()> {
    writeln!(out, "## {} ({})", table.class, table.family)?;
    writeln!(out)?;
    writeln!(
        out,
        "| # | Record | Field | Type | Offset (PC / PS4) | Width (PC / PS4) | Member | Source |"
    )?;
    writeln!(out, "| --- | --- | --- | --- | --- | --- | --- | --- |")?;
    for field in &table.fields {
        let kind = match (field.kind.pc, field.kind.ps4) {
            (Some(pc), Some(ps4)) if pc == ps4 => format!("`{pc}`"),
            (pc, ps4) => format!("`{}` / `{}`", pc.unwrap_or("-"), ps4.unwrap_or("-")),
        };
        let member = field
            .member_offset
            .map_or_else(String::new, |offset| format!("0x{offset:x}"));
        let source = match field.source {
            Source::Dwarf => "DWARF",
            Source::Reader => "reader",
        };
        writeln!(
            out,
            "| {} | `{}` | `{}` | {kind} | {} | {} | {member} | {source} |",
            field.order,
            field.record,
            field.name,
            pair(field.offset, |offset| format!("0x{offset:x}")),
            pair(field.width, |width| width.to_string()),
        )?;
    }
    writeln!(out)
}

/// `a`, or `a / b` when the layouts differ; `-` for an absent value.
fn pair(values: PerLayout<Option<usize>>, show: fn(usize) -> String) -> String {
    let one = |value: Option<usize>| value.map_or_else(|| "-".to_owned(), show);
    if values.pc == values.ps4 {
        one(values.pc)
    } else {
        format!("{} / {}", one(values.pc), one(values.ps4))
    }
}
