//! What the pages say of the file by hand: a member not in it, the `Read` column's places, the
//! "In the file" chain of a record's reads and the "Inner workings" statements of the order.

use ddon_client::FieldRow;
use rstest::rstest;
use xtask::docs_check::{Docs, Kind, Provenance, SchemaClass, Side, compare};

/// A layout record: its own reads first, by the `Read` column, then its base's.
const LADDER: &str = "# cLadder

## At a glance

| | |
| --- | --- |
| Base chain | `cLadder : cCoord : MtObject` |

## Fields

| Offset | Field | Type | Size | Read | Meaning |
| --- | --- | --- | --- | --- | --- |
| 0x20 | `mHeight` | `u32` | 4 | 2: u32 |  |
| 0x24 | `mWidth` | `u32` | 4 | 1: u32 |  |
| 0x28 | `mSpare` | `u32` | 4 | not read | Not in the file: unused. |
| 0x2c | `mCache` | `u32` | 4 |  | *Not in the file:* set at run time. |

## In the file

A record is its own reads → [cCoord](cCoord.md)'s reads. It has no length.
";

const COORD: &str = "# cCoord

## At a glance

| | |
| --- | --- |
| Base chain | `cCoord : MtObject` |

## Fields

| Offset | Field | Type | Size | Read | Meaning |
| --- | --- | --- | --- | --- | --- |
| 0x8 | `mName` | `MtString` | 8 | 1: string |  |
| 0x10 | `mUnitID` | `s32` | 4 | 3: s32 |  |
| 0x14 | `mPosition` | `MtFloat3` | 12 | 2: 3 × f32 |  |
";

/// The same record with its base's reads first.
const BASE_FIRST: &str = "A record is [cCoord](cCoord.md)'s reads → its own reads.";

fn row(record: &'static str, name: &'static str, kind: &'static str) -> FieldRow {
    FieldRow {
        record,
        name,
        kind,
        offset: None,
        width: None,
        member_offset: None,
    }
}

fn found(class: &'static str, rows: Vec<FieldRow>, pages: &[(&str, String)]) -> Vec<(Kind, Side)> {
    let docs = Docs::read(
        pages
            .iter()
            .map(|(path, text)| ((*path).to_owned(), text.clone())),
    );
    let schema = SchemaClass {
        provenance: Provenance::LoadData,
        class,
        rows,
    };
    let report = compare(&[schema], &docs, &|_| None);
    report.findings.iter().map(|f| (f.kind, f.side)).collect()
}

fn ladder_rows(names: &[&'static str]) -> Vec<FieldRow> {
    let kind = |name: &str| match name {
        "mName" => "string",
        "mPosition" => "vector3",
        "mUnitID" => "s32",
        _ => "u32",
    };
    names
        .iter()
        .map(|name| row("cLadder", name, kind(name)))
        .collect()
}

#[rstest]
#[case::own_reads_then_the_base_s(
    LADDER.to_owned(),
    &["mWidth", "mHeight", "mName", "mPosition", "mUnitID"],
    &[]
)]
#[case::the_member_order_against_the_read_column(
    LADDER.to_owned(),
    &["mName", "mUnitID", "mPosition", "mHeight", "mWidth"],
    &[(Kind::Order, Side::Schema)]
)]
#[case::the_base_s_reads_first(
    LADDER.replace("A record is its own reads → [cCoord](cCoord.md)'s reads.", BASE_FIRST),
    &["mName", "mPosition", "mUnitID", "mWidth", "mHeight"],
    &[]
)]
#[case::a_member_with_no_place(
    LADDER.replace("| 2: u32 |", "|  |"),
    &["mWidth", "mHeight", "mName", "mPosition", "mUnitID"],
    &[(Kind::Order, Side::Schema)]
)]
#[case::a_member_the_page_says_is_in_the_file(
    LADDER.replace("| not read | Not in the file: unused. |", "|  | Unused. |"),
    &["mWidth", "mHeight", "mName", "mPosition", "mUnitID"],
    &[(Kind::PageOnly, Side::Schema)]
)]
fn the_read_column_orders_a_layout_record(
    #[case] ladder: String,
    #[case] names: &[&'static str],
    #[case] expected: &[(Kind, Side)],
) {
    let pages = [
        ("rLayout.md", "# rLayout\n\nThe layouts.\n".to_owned()),
        ("cLadder.md", ladder),
        ("cCoord.md", COORD.to_owned()),
    ];
    assert_eq!(found("rLayout", ladder_rows(names), &pages), expected);
}

const ROW: &str = "# `cRow`

## Fields

| Offset | Field | Type | Size | Meaning |
| --- | --- | --- | --- | --- |
| 0x8 | `mA` | `u32` |  |  |
| 0xc | `mB` | `u32` |  |  |
| 0x10 | `mC` | `u32` |  |  |
| 0x14 | `mD` | `u32` |  |  |
";

fn table_page(inner: &str) -> String {
    format!("# rTable\n\n## Inner workings\n\n{inner}\n\n## Data model\n\nRecords.\n")
}

#[rstest]
#[case::a_table(
    "| Order | Field | Type |\n| --- | --- | --- |\n| 1 | `mA` | `u32` |\n| 2 | `mC`, `mB` | `u32` |\n| 3 | `mD` | `u32` |",
    &["mA", "mC", "mB", "mD"],
    &[]
)]
#[case::a_paragraph(
    "`loadData` reads `mA`, `mC[0]`, `mB` and `mD`, then checks `mA` again.",
    &["mA", "mC", "mB", "mD"],
    &[]
)]
#[case::a_list("1. `mA`, `mC`;\n2. `mB`;\n   - each `mB`\n3. `mD`.", &["mA", "mC", "mB", "mD"], &[])]
#[case::a_range("It reads `mD`, then `mA` to `mC`.", &["mD", "mA", "mB", "mC"], &[])]
#[case::a_range_out_of_turn(
    "It reads `mA` to `mC`, then `mD`.",
    &["mD", "mA", "mB", "mC"],
    &[(Kind::Order, Side::Schema)]
)]
#[case::the_member_order(
    "It reads `mA`, `mB`, `mC` and `mD`.",
    &["mA", "mC", "mB", "mD"],
    &[(Kind::Order, Side::Schema)]
)]
#[case::a_statement_that_leaves_one_out(
    "It reads `mA`, `mC` and `mB`.",
    &["mA", "mC", "mB", "mD"],
    &[(Kind::Order, Side::Schema)]
)]
#[case::no_statement("Records.", &["mA", "mC", "mB", "mD"], &[(Kind::Order, Side::Schema)])]
fn an_inner_workings_statement_states_the_read_order(
    #[case] inner: &str,
    #[case] names: &[&'static str],
    #[case] expected: &[(Kind, Side)],
) {
    let rows = names.iter().map(|name| row("cRow", name, "u32")).collect();
    let pages = [
        ("rTable.md", table_page(inner)),
        ("cRow.md", ROW.to_owned()),
    ];
    assert_eq!(found("rTable", rows, &pages), expected);
}
