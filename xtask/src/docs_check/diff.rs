//! The comparison of one class's field table with the docs' member lists, both ways, and the
//! side the headers support for each disagreement.

use super::pages::{RANGE, Read};
use super::sources::Header;
use super::{Docs, Finding, Kind, Origin, Provenance, Resolved, SchemaClass, Side};
use ddon_client::FieldRow;
use std::collections::BTreeMap;

/// What a class's comparison found, beyond its findings: how many rows were compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Tally {
    /// Rows matched to a page member.
    pub(super) matched: usize,
    /// Rows of the file alone: no member of a listed type holds them (a magic, a count).
    pub(super) file_only: usize,
}

impl std::ops::AddAssign for Tally {
    fn add_assign(&mut self, other: Self) {
        self.matched += other.matched;
        self.file_only += other.file_only;
    }
}

/// The header a page names, read; `None` when it was not (no sources, no file).
pub(super) type ReadHeader<'a> = &'a dyn Fn(Option<&str>) -> Option<Header>;

/// The headers read so far, by path.
struct Headers<'a> {
    read: ReadHeader<'a>,
    cache: BTreeMap<Option<String>, Option<Header>>,
}

impl Headers<'_> {
    fn get(&mut self, path: Option<&str>) -> Option<&Header> {
        let read = self.read;
        self.cache
            .entry(path.map(str::to_owned))
            .or_insert_with(|| read(path))
            .as_ref()
    }
}

/// One record of the class: its name and its rows, in the file's order.
struct Record<'a> {
    name: &'static str,
    rows: Vec<&'a FieldRow>,
}

/// A disagreement about one record, before its class and record are attached.
struct Found {
    kind: Kind,
    schema: String,
    page: String,
    side: Side,
}

/// Compares `rows`, the class's PS4 field table, with `docs`, adding to `findings`.
pub(super) fn compare(
    schema: &SchemaClass,
    docs: &Docs,
    read: ReadHeader<'_>,
    findings: &mut Vec<Finding>,
) -> Tally {
    let (class, rows) = (schema.class, &schema.rows);
    let mut headers = Headers {
        read,
        cache: BTreeMap::new(),
    };
    let mut tally = Tally::default();
    let mut records: Vec<Record<'_>> = Vec::new();
    for row in rows {
        match records.iter_mut().find(|record| record.name == row.record) {
            Some(record) => record.rows.push(row),
            None => records.push(Record {
                name: row.record,
                rows: vec![row],
            }),
        }
    }
    for record in &records {
        let mut found = Vec::new();
        match docs.resolve(class, record.name) {
            Some(resolved) => {
                let compared = compare_record(record, &resolved, &mut headers, &mut found);
                let side = match (schema.provenance, compared.file_only) {
                    (Provenance::LoadData, 0) => Side::Schema,
                    _ => Side::Unresolved,
                };
                for found in found
                    .iter_mut()
                    .filter(|found| found.kind == Kind::PageOnly)
                {
                    found.side = side;
                }
                tally += compared;
            }
            None => tally.file_only += missing(class, record, docs, &mut headers, &mut found),
        }
        findings.extend(found.into_iter().map(|found| Finding {
            class,
            record: record.name.to_owned(),
            kind: found.kind,
            schema: found.schema,
            page: found.page,
            side: found.side,
        }));
    }
    tally
}

/// A record no page lists: a disagreement when the schema cites DWARF offsets in it, else
/// the file's own (a header the class does not keep); the rows of the file alone.
fn missing(
    class: &str,
    record: &Record<'_>,
    docs: &Docs,
    headers: &mut Headers<'_>,
    found: &mut Vec<Found>,
) -> usize {
    let cited: Vec<&str> = record
        .rows
        .iter()
        .filter(|row| row.member_offset.is_some())
        .map(|row| row.name)
        .collect();
    if cited.is_empty() {
        return record.rows.len();
    }
    let side = match headers.get(docs.class_header(class)) {
        Some(header) if header.declares_type(record.name) => Side::Schema,
        Some(_) => Side::Docs,
        None => Side::Unresolved,
    };
    found.push(Found {
        kind: Kind::RecordMissing,
        schema: format!("members {}", cited.join(", ")),
        page: "no member list".to_owned(),
        side,
    });
    0
}

/// The member a row fills: its name up to a `.` or `[` (`mPos.x`, `mHp[3]`).
fn base(name: &str) -> &str {
    name.find(['.', '[']).map_or(name, |at| &name[..at])
}

fn compare_record(
    record: &Record<'_>,
    resolved: &Resolved<'_>,
    headers: &mut Headers<'_>,
    found: &mut Vec<Found>,
) -> Tally {
    let entries = resolved.entries.as_slice();
    let mut tally = Tally::default();
    let mut used = vec![false; entries.len()];
    // The entry of each whole-member row, in the file's order.
    let mut order: Vec<usize> = Vec::new();
    let named = |name: &str| entries.iter().position(|entry| entry.member.name == name);
    for row in &record.rows {
        let member = base(row.name);
        let word = bit_fields(row, entries);
        if let Some(&first) = word.first() {
            for &index in &word {
                used[index] = true;
            }
            order.push(first);
            tally.matched += 1;
        } else if let Some(index) = named(member) {
            used[index] = true;
            tally.matched += 1;
            if member == row.name {
                order.push(index);
                let header = headers.get(entries[index].header);
                compare_member(row, &entries[index], header, found);
            }
        } else if let Some(index) = by_offset(row, entries, &used, record) {
            used[index] = true;
            order.push(index);
            tally.matched += 1;
            let page = entries[index].member;
            let side = sides(
                headers.get(entries[index].header),
                |h| h.member(row.name, page.offset).is_some(),
                |h| h.member(&page.name, page.offset).is_some(),
            );
            found.push(Found {
                kind: Kind::Name,
                schema: format!("`{}` at 0x{:x}", row.name, page.offset),
                page: format!("`{}`", page.name),
                side,
            });
        } else if let Some(offset) = row.member_offset {
            let side = match headers.get(resolved.header) {
                Some(h) if h.member(member, offset).is_some() => Side::Schema,
                Some(_) => Side::Docs,
                None => Side::Unresolved,
            };
            found.push(Found {
                kind: Kind::SchemaOnly,
                schema: format!("`{}` at 0x{offset:x}", row.name),
                page: "absent".to_owned(),
                side,
            });
        } else {
            tally.file_only += 1;
        }
    }
    let page_order = read_places(&order, resolved).unwrap_or_else(|| {
        let mut member_order = order.clone();
        member_order.sort_unstable();
        member_order
    });
    let names = |indices: &[usize]| -> Vec<&str> {
        indices
            .iter()
            .map(|&i| entries[i].member.name.as_str())
            .collect()
    };
    let read = names(&order);
    if order != page_order && !resolved.statements.iter().any(|said| states(said, &read)) {
        found.push(Found {
            kind: Kind::Order,
            schema: read.join(", "),
            page: names(&page_order).join(", "),
            side: Side::Schema,
        });
    }
    page_only(entries, &used, found);
    tally
}

/// The page's order of the entries `order` holds, by its `Read` column: each type's reads in
/// the order its "In the file" paragraph chains them (the record's own alone without one), and
/// each type's members by their place. `None` when an entry has no place there.
fn read_places(order: &[usize], resolved: &Resolved<'_>) -> Option<Vec<usize>> {
    let entries = &resolved.entries;
    let first = entries.get(*order.first()?)?;
    let alone = [first.owner.to_owned()];
    let chain = match resolved.read_chain {
        [] => &alone[..],
        chain => chain,
    };
    let mut keyed = order
        .iter()
        .map(|&index| {
            let entry = &entries[index];
            let Read::Place(place) = entry.member.read else {
                return None;
            };
            let at = chain.iter().position(|name| name == entry.owner)?;
            Some(((at, place), index))
        })
        .collect::<Option<Vec<_>>>()?;
    keyed.sort_unstable();
    Some(keyed.into_iter().map(|(_, index)| index).collect())
}

/// Whether a statement of the reads' order names `read` in turn: the members it names first,
/// in its order (`mRate[3]` names `mRate`), are `read` exactly, where a range (`` `mA` to
/// `mD` ``) stands for every member read between its ends.
fn states(said: &[String], read: &[&str]) -> bool {
    let mut at = 0;
    let mut range = false;
    for code in said {
        if code == RANGE {
            range = true;
            continue;
        }
        let member = base(code.trim());
        let Some(place) = read.iter().position(|name| *name == member) else {
            range = false;
            continue;
        };
        if place < at {
            // Named again after its first mention.
            range = false;
            continue;
        }
        if place > at && !range {
            return false;
        }
        at = place + 1;
        range = false;
    }
    at == read.len()
}

/// The record type's own members the file does not hold. A member at the offset of one the
/// file holds is the other side of a union over the same bytes, not a member the file lacks.
fn page_only(entries: &[super::Entry<'_>], used: &[bool], found: &mut Vec<Found>) {
    let held: Vec<usize> = entries
        .iter()
        .zip(used)
        .filter(|(_, used)| **used)
        .map(|(entry, _)| entry.member.offset)
        .collect();
    // A member the page itself says is not in the file agrees with the schema.
    let unread = entries.iter().zip(used).filter(|(entry, used)| {
        !**used
            && entry.origin == Origin::Own
            && entry.member.read != Read::NotInFile
            && !held.contains(&entry.member.offset)
    });
    for (entry, _) in unread {
        let member = entry.member;
        found.push(Found {
            kind: Kind::PageOnly,
            schema: "no field fills it".to_owned(),
            page: format!(
                "`{}` at 0x{:x} (`{}`)",
                member.name, member.offset, member.kind
            ),
            side: Side::Schema,
        });
    }
}

/// The bit-field members a row reads as one word, the row named by them joined with `:`
/// (`frame:mode`; `disp:…:bridge` for every bit-field between): the members at the row's
/// DWARF offset whose type is a bit-field, each part the row names among them. Empty for a
/// row of one member, or when a part names no bit-field there. A row with no DWARF offset so
/// named is one read that fills each member it names (`mpElement:mElementNum`, a list and its
/// count; `mHp:mHpCheck`, a value and its copy): those members, when each part names one.
fn bit_fields(row: &FieldRow, entries: &[super::Entry<'_>]) -> Vec<usize> {
    if !row.name.contains(':') {
        return Vec::new();
    }
    let Some(offset) = row.member_offset else {
        let parts: Option<Vec<usize>> = row
            .name
            .split(':')
            .map(|part| {
                entries
                    .iter()
                    .position(|entry| entry.member.name == base(part))
            })
            .collect();
        return parts.unwrap_or_default();
    };
    let at: Vec<usize> = (0..entries.len())
        .filter(|&index| {
            let member = entries[index].member;
            member.offset == offset && member.kind.contains(" : ")
        })
        .collect();
    let named = |part: &str| at.iter().any(|&index| entries[index].member.name == part);
    if row.name.split(':').filter(|part| *part != "…").all(named) {
        at
    } else {
        Vec::new()
    }
}

/// The one member at the row's DWARF offset that no row names and none matched yet.
fn by_offset(
    row: &FieldRow,
    entries: &[super::Entry<'_>],
    used: &[bool],
    record: &Record<'_>,
) -> Option<usize> {
    let offset = row.member_offset?;
    let mut at = entries.iter().enumerate().filter(|(index, entry)| {
        entry.member.offset == offset
            && !used[*index]
            && !record
                .rows
                .iter()
                .any(|other| base(other.name) == entry.member.name)
    });
    match (at.next(), at.next()) {
        (Some((index, _)), None) => Some(index),
        _ => None,
    }
}

/// The side the header supports: the schema's claim, the page's, or neither alone.
fn sides(
    header: Option<&Header>,
    schema: impl Fn(&Header) -> bool,
    page: impl Fn(&Header) -> bool,
) -> Side {
    match header.map(|header| (schema(header), page(header))) {
        Some((true, false)) => Side::Schema,
        Some((false, true)) => Side::Docs,
        _ => Side::Unresolved,
    }
}

fn compare_member(
    row: &FieldRow,
    entry: &super::Entry<'_>,
    header: Option<&Header>,
    found: &mut Vec<Found>,
) {
    let page = entry.member;
    if let Some(offset) = row.member_offset.filter(|&offset| offset != page.offset) {
        let side = sides(
            header,
            |h| h.member(row.name, offset).is_some(),
            |h| h.member(row.name, page.offset).is_some(),
        );
        found.push(Found {
            kind: Kind::Offset,
            schema: format!("`{}` at 0x{offset:x}", row.name),
            page: format!("at 0x{:x}", page.offset),
            side,
        });
    }
    match agree(row.kind, &page.kind) {
        Agreement::Same => {}
        Agreement::Differs => {
            let declared = header.and_then(|h| h.member(row.name, page.offset));
            let side = declared.map_or(Side::Unresolved, |declared| {
                let schema = agree(row.kind, &declared.kind) == Agreement::Same;
                match (schema, declared.kind == page.kind) {
                    (true, false) => Side::Schema,
                    (false, true) => Side::Docs,
                    _ => Side::Unresolved,
                }
            });
            found.push(Found {
                kind: Kind::Type,
                schema: format!("`{}`: `{}`", row.name, row.kind),
                page: format!("`{}`", page.kind),
                side,
            });
        }
        Agreement::NotComparable => {
            let size = page
                .size
                .as_deref()
                .and_then(|size| size.parse::<usize>().ok());
            if let (Some(width), Some(size)) = (row.width, size)
                && width != size
            {
                found.push(Found {
                    kind: Kind::Width,
                    schema: format!("`{}`: {width} bytes (`{}`)", row.name, row.kind),
                    page: format!("{size} bytes (`{}`)", page.kind),
                    side: Side::Unresolved,
                });
            }
        }
    }
}

/// Whether a field's type and a member's agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agreement {
    /// The types agree.
    Same,
    /// The types differ.
    Differs,
    /// The page's type is one the schema's kind does not name (an enum, a typedef).
    NotComparable,
}

const SCALARS: [&str; 11] = [
    "u8", "s8", "u16", "s16", "u32", "s32", "u64", "s64", "f32", "f64", "bool",
];

/// Whether the schema's `kind` agrees with a member's declared `page` type: the same scalar,
/// or a read the schema names by its form (`vector3` for an `MtVector3`, `string` for an
/// `MtString`, `bool32` for a `bool` read from four bytes, a bool for a one-bit field).
pub fn agree(kind: &str, page: &str) -> Agreement {
    let (kind, page) = (kind.trim(), page.trim());
    if kind == page || (matches!(kind, "bool" | "bool32") && page.ends_with(" : 1")) {
        return Agreement::Same;
    }
    let bits = |text: &str| text.contains(" : ");
    if bits(kind) || bits(page) {
        return Agreement::Differs;
    }
    let same = match kind {
        "bool32" => page == "bool",
        "vector3" => matches!(page, "MtVector3" | "MtFloat3"),
        "string" => matches!(page, "MtString" | "MT_CTSTR") || page.starts_with("MT_CHAR["),
        "resource" => {
            page.ends_with('*') || page.contains("cResPath") || page.starts_with("res_ptr")
        }
        "words" => page.starts_with("cBitSet"),
        "list" => {
            page.starts_with("MtTypedArray") || page.starts_with("MtArray") || page.ends_with('*')
        }
        _ => false,
    };
    if same {
        Agreement::Same
    } else if SCALARS.contains(&page) && (SCALARS.contains(&kind) || kind == "bool32") {
        Agreement::Differs
    } else {
        Agreement::NotComparable
    }
}
