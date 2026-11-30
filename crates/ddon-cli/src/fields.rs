//! `fields [<class>…] --format json|md`: each class's field table from the schema, both layouts
//! side by side: each field's record, name, type, offset and width per layout, its order in the
//! file and the source it is cited to.

use crate::Failure;
use clap::{Args, ValueEnum};
use ddon_schema::catalog::Format;
use ddon_schema::{FieldRow, Layout};
use serde::Serialize;
use std::io::Write;

/// The arguments of `fields`.
#[derive(Args, Debug)]
pub(crate) struct FieldsArgs {
    /// The classes to print, by name; without one, every class the schema reads.
    classes: Vec<String>,
    /// The output's form.
    #[arg(long, default_value = "md")]
    format: TableForm,
}

/// The form `fields` prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum TableForm {
    Json,
    Md,
}

/// A value in each layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PerLayout<T> {
    pub pc: T,
    pub ps4: T,
}

/// What a field's place is cited to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// The member's offset in the record's class in memory, from its declaring header.
    Dwarf,
    /// The class's reader alone: a field of the file that no member holds as it is (a magic,
    /// a version, a count), or a member the reader's module cites without an offset.
    Reader,
}

/// One field of a class's table, in both layouts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Field {
    /// Its place in the file's order of fields, from 1.
    pub order: usize,
    pub record: &'static str,
    pub name: &'static str,
    /// The type in each layout, `None` in a layout that does not hold the field.
    pub kind: PerLayout<Option<&'static str>>,
    pub offset: PerLayout<Option<usize>>,
    pub width: PerLayout<Option<usize>>,
    /// The member's offset in the class in memory, where the source gives one.
    pub member_offset: Option<usize>,
    pub source: Source,
}

/// A class's field table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClassFields {
    pub class: &'static str,
    pub family: &'static str,
    /// `None` for a class whose module has no field table yet.
    pub fields: Option<Vec<Field>>,
}

/// The classes `names` names, or every class the schema reads; a name no class has is refused.
pub fn select(names: &[String]) -> Result<Vec<Format>, Failure> {
    if names.is_empty() {
        return Ok(Format::all().collect());
    }
    names
        .iter()
        .map(|name| {
            Format::all()
                .find(|format| format.class() == name)
                .ok_or_else(|| Failure::UnknownClass(name.clone()))
        })
        .collect()
}

/// `format`'s table: its PC rows in order, each with the PS4 row of the same record, name and
/// occurrence beside it; a row only the PS4 layout has follows the row before it there.
pub fn class_fields(format: Format) -> ClassFields {
    let tables = format
        .field_table(Layout::Pc)
        .zip(format.field_table(Layout::Ps4));
    ClassFields {
        class: format.class(),
        family: format.family(),
        fields: tables.map(|(pc, ps4)| merge(pc, ps4)),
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
    let tables: Vec<ClassFields> = select(&args.classes)?
        .into_iter()
        .map(class_fields)
        .collect();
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

fn print_md(table: &ClassFields, out: &mut impl Write) -> std::io::Result<()> {
    writeln!(out, "## {} ({})", table.class, table.family)?;
    writeln!(out)?;
    let Some(fields) = &table.fields else {
        writeln!(out, "No field table in the schema yet.")?;
        return writeln!(out);
    };
    writeln!(
        out,
        "| # | Record | Field | Type | Offset (PC / PS4) | Width (PC / PS4) | Member | Source |"
    )?;
    writeln!(out, "| --- | --- | --- | --- | --- | --- | --- | --- |")?;
    for field in fields {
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
