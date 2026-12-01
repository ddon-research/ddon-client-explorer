//! `docs-check`'s comparison over synthetic pages and headers: each disagreement with the
//! side the header supports, the report's counts, and how a page and a header are read.

use ddon_client::FieldRow;
use rstest::rstest;
use xtask::docs_check::pages::{self, Member};
use xtask::docs_check::sources::Header;
use xtask::docs_check::{
    Agreement, Docs, Kind, Provenance, SchemaClass, Side, agree, compare, print_md,
};

/// A resource class's page: its own members, a nested type with a base on a data class's
/// page, a nested type the schema does not read, a type with no members and an enum.
const PAGE: &str = "---
status: reconstructed
---

# rDemo

## At a glance

| | |
| --- | --- |
| [Base chain](../glossary.md) | `rDemo : cResource : MtObject` |
| Header | [`src/rDemo.h`](/src/rDemo.h) |

## Data model

### Fields of `rDemo`

| Offset | Field | Type | Size | Meaning |
| --- | --- | --- | --- | --- |
| 0x70 | `mCount` | `u32` |  | The count. |

### Nested types

#### `rDemo::cItem`

A class of 32 bytes (0x20); bases `cBase`.

| Offset | Field | Type | Size | Meaning |
| --- | --- | --- | --- | --- |
| 0x8 | `mId` | `u32` |  | The id. |
| 0xc | `mKind` | `nDemo::KIND` |  | An enum. |
| 0x10 | `mFlag` | `bool` |  | A flag. |
| 0x10 | `pFlag` | `u8*` |  | The flag's other side of a union. |
| 0x14, bit 0 | `mBits` | `u32 : 4` | 4 bits | A bit-field. |
| 0x14, bit 4 | `mMore` | `u32 : 4` | 4 bits | The next bit-field of its word. |
| 0x18 | `mCurve` | `MtEaseCurve` | 8 | A curve. |

#### `rDemo::cOther`

| Offset | Field | Type | Size | Meaning |
| --- | --- | --- | --- | --- |
| 0x8 | `mWrong` | `s16` |  | Its type is not the header's. |

#### `rDemo::cDerived`

A class of 16 bytes (0x10); bases `cMiddle`.

| Offset | Field | Type | Size | Meaning |
| --- | --- | --- | --- | --- |
| 0x8 | `mOwn` | `u32` |  | Its own, after a base that adds none. |

#### `rDemo::MyDTI`

A class of 56 bytes (0x38); bases `MtDTI`.

No data members.

### Enums

#### `rDemo::KIND`

| Enumerator | Value | Meaning |
| --- | --- | --- |
| `KIND_A` | 0 | The first. |
";

/// A data class's page: a base of `rDemo::cItem`.
const BASE_PAGE: &str = "# `cBase`

## At a glance

| | |
| --- | --- |
| Base chain | `cBase : MtObject` |
| Header | `src/cBase.h` |

## Fields

| Offset | Field | Type | Size | Meaning |
| --- | --- | --- | --- | --- |
| 0x4 | `mBaseNo` | `u16` |  | Inherited. |

## Values

| Field | Offset | Values |
| --- | --- | --- |
| `mBaseNo` | 0x4 | 3 |
";

/// A data class's page that lists no fields: a base of `rDemo::cDerived` between it and
/// `cBase`.
const MIDDLE_PAGE: &str = "# `cMiddle`

It adds no fields.

## At a glance

| | |
| --- | --- |
| Base chain | `cMiddle : cBase : MtObject` |
";

const HEADER: &str = "class rDemo : public cResource
{
public:
    class cItem;
    u32 mCount;  // offset: 0x70
    class cItem : public cBase
    {
        u32 mId;  // offset: 0x8
        nDemo::KIND mKind;  // offset: 0xc
        bool mFlag;  // offset: 0x10
        u32 mBits : 4;  // offset: 0x14
        u32 mMore : 4;  // offset: 0x14
        MtEaseCurve mCurve;  // offset: 0x18
    };
    struct cHidden
    {
        u32 mValue;  // offset: 0x0
    };
    struct cOther
    {
        u16 mWrong;  // offset: 0x8
    };
};
";

const BASE_HEADER: &str = "class cBase : public MtObject
{
    u16 mBaseNo;  // offset: 0x4
};
";

fn row(
    record: &'static str,
    name: &'static str,
    kind: &'static str,
    width: usize,
    member: Option<usize>,
) -> FieldRow {
    FieldRow {
        record,
        name,
        kind,
        offset: None,
        width: Some(width),
        member_offset: member,
    }
}

/// The schema's table that agrees with the page: a file-only magic, the class's own member,
/// an inherited one, an enum's word, a bit-field and a struct.
fn agreeing() -> Vec<FieldRow> {
    vec![
        row("header", "magic", "u32", 4, None),
        row("rDemo", "mCount", "u32", 4, Some(0x70)),
        row("cItem", "mBaseNo", "u16", 2, Some(0x4)),
        row("cItem", "mId", "u32", 4, Some(0x8)),
        row("cItem", "mKind", "u32", 4, Some(0xc)),
        row("cItem", "mFlag", "bool", 1, Some(0x10)),
        row("cItem", "mBits", "u32 : 4", 4, Some(0x14)),
        row("cItem", "mCurve", "MtEaseCurve", 8, Some(0x18)),
    ]
}

fn docs() -> Docs {
    Docs::read([
        (
            "reference/resource-classes/rDemo.md".to_owned(),
            PAGE.to_owned(),
        ),
        (
            "reference/data-classes/cBase.md".to_owned(),
            BASE_PAGE.to_owned(),
        ),
        (
            "reference/data-classes/cMiddle.md".to_owned(),
            MIDDLE_PAGE.to_owned(),
        ),
    ])
}

fn read_header(path: Option<&str>) -> Option<Header> {
    match path? {
        "src/rDemo.h" => Some(Header::parse(HEADER)),
        "src/cBase.h" => Some(Header::parse(BASE_HEADER)),
        _ => None,
    }
}

fn changed(change: fn(&mut Vec<FieldRow>)) -> Vec<FieldRow> {
    let mut rows = agreeing();
    change(&mut rows);
    rows
}

#[rstest]
#[case::agreeing("rDemo", agreeing(), &[])]
#[case::order(
    "rDemo",
    changed(|rows| rows.swap(3, 5)),
    &[(Kind::Order, Side::Schema)]
)]
#[case::name_the_header_gives_the_page(
    "rDemo",
    changed(|rows| rows[3].name = "mIdent"),
    &[(Kind::Name, Side::Docs)]
)]
#[case::offset_the_header_gives_the_page(
    "rDemo",
    changed(|rows| rows[3].member_offset = Some(0x9)),
    &[(Kind::Offset, Side::Docs)]
)]
#[case::type_the_header_gives_the_page(
    "rDemo",
    changed(|rows| rows[5].kind = "u8"),
    &[(Kind::Type, Side::Docs)]
)]
#[case::type_the_header_gives_the_schema(
    "rDemo",
    changed(|rows| rows.push(row("cOther", "mWrong", "u16", 2, Some(0x8)))),
    &[(Kind::Type, Side::Schema)]
)]
#[case::width(
    "rDemo",
    changed(|rows| {
        rows[7].kind = "curve";
        rows[7].width = Some(12);
    }),
    &[(Kind::Width, Side::Unresolved)]
)]
#[case::schema_only(
    "rDemo",
    changed(|rows| rows.push(row("cItem", "mExtra", "u32", 4, Some(0x30)))),
    &[(Kind::SchemaOnly, Side::Docs)]
)]
#[case::page_only(
    "rDemo",
    changed(|rows| { rows.remove(5); }),
    &[(Kind::PageOnly, Side::Schema), (Kind::PageOnly, Side::Schema)]
)]
#[case::record_the_header_declares(
    "rDemo",
    changed(|rows| rows.push(row("cHidden", "mValue", "u32", 4, Some(0)))),
    &[(Kind::RecordMissing, Side::Schema)]
)]
#[case::record_no_source_declares(
    "rDemo",
    changed(|rows| rows.push(row("cGone", "mValue", "u32", 4, Some(0)))),
    &[(Kind::RecordMissing, Side::Docs)]
)]
#[case::an_element_matches_its_member(
    "rDemo",
    changed(|rows| rows[3].name = "mId[0]"),
    &[]
)]
#[case::a_base_through_one_that_adds_no_fields(
    "rDemo",
    changed(|rows| rows.extend([
        row("cDerived", "mBaseNo", "u16", 2, Some(0x4)),
        row("cDerived", "mOwn", "u32", 4, Some(0x8)),
    ])),
    &[]
)]
#[case::a_record_whose_page_lists_no_fields(
    "rDemo",
    changed(|rows| rows.push(row("cMiddle", "mBaseNo", "u16", 2, Some(0x4)))),
    &[]
)]
#[case::a_bit_field_word_matches_its_members(
    "rDemo",
    changed(|rows| rows[6] = row("cItem", "mBits:mMore", "u32", 4, Some(0x14))),
    &[]
)]
#[case::a_bit_field_word_elided(
    "rDemo",
    changed(|rows| rows[6] = row("cItem", "mBits:…:mMore", "u32", 4, Some(0x14))),
    &[]
)]
#[case::one_read_filling_two_members(
    "rDemo",
    changed(|rows| rows[4] = row("cItem", "mKind:mFlag", "u32", 4, None)),
    &[]
)]
#[case::one_read_naming_no_member(
    "rDemo",
    changed(|rows| rows[4] = row("cItem", "mKind:mNone", "u32", 4, None)),
    &[(Kind::PageOnly, Side::Unresolved)]
)]
#[case::a_bit_field_word_naming_no_member(
    "rDemo",
    changed(|rows| rows[6] = row("cItem", "mBits:mNone", "u32", 4, Some(0x14))),
    &[(Kind::SchemaOnly, Side::Docs), (Kind::PageOnly, Side::Schema), (Kind::PageOnly, Side::Schema)]
)]
#[case::no_page(
    "rAbsent",
    vec![row("cLost", "mId", "u32", 4, Some(0))],
    &[(Kind::NoPage, Side::Schema), (Kind::RecordMissing, Side::Unresolved)]
)]
fn each_disagreement_is_found_with_its_side(
    #[case] class: &'static str,
    #[case] rows: Vec<FieldRow>,
    #[case] expected: &[(Kind, Side)],
) {
    let schema = SchemaClass {
        provenance: Provenance::LoadData,
        class,
        rows,
    };
    let report = compare(&[schema], &docs(), &read_header);
    let found: Vec<(Kind, Side)> = report.findings.iter().map(|f| (f.kind, f.side)).collect();
    assert_eq!(found, expected, "{:#?}", report.findings);
}

/// A member no row names is not in the file only where every read is a row and each names a
/// member: a module's table, or a read into a temporary, may fill it.
#[rstest]
#[case::every_read_names_a_member(Provenance::LoadData, None, Side::Schema)]
#[case::a_read_into_a_temporary(
    Provenance::LoadData,
    Some(row("cItem", "nCount", "u32", 4, None)),
    Side::Unresolved
)]
#[case::a_module_table(Provenance::Module, None, Side::Unresolved)]
fn a_member_no_field_fills_sides_with_the_schema_only_for_load_data(
    #[case] provenance: Provenance,
    #[case] extra: Option<FieldRow>,
    #[case] side: Side,
) {
    let mut rows = changed(|rows| {
        rows.remove(7);
    });
    rows.extend(extra);
    let schema = SchemaClass {
        provenance,
        class: "rDemo",
        rows,
    };
    let report = compare(&[schema], &docs(), &read_header);
    let found: Vec<(Kind, Side)> = report.findings.iter().map(|f| (f.kind, f.side)).collect();
    assert_eq!(found, [(Kind::PageOnly, side)], "{:#?}", report.findings);
}

#[test]
fn the_report_counts_classes_fields_and_pages() {
    let classes = [
        SchemaClass {
            provenance: Provenance::Module,
            class: "rDemo",
            rows: changed(|rows| rows[5].kind = "u8"),
        },
        SchemaClass {
            provenance: Provenance::Module,
            class: "rAbsent",
            rows: vec![],
        },
    ];
    let report = compare(&classes, &docs(), &read_header);
    assert_eq!(
        (
            report.classes,
            report.with_page,
            report.matched,
            report.file_only,
            report.pages
        ),
        (2, 1, 7, 1, 2)
    );
    let mut out = Vec::new();
    print_md(&report, &mut out).expect("prints");
    let out = String::from_utf8(out).expect("UTF-8");
    for line in [
        "| Classes compared | 2 |",
        "| Disagreements | 2 |",
        "| The sources side with the schema | 1 |",
        "| The sources side with the docs | 1 |",
        "| type | 0 | 1 | 0 |",
        "### rDemo",
        "| type | `cItem` | `mFlag`: `u8` | `bool` | docs |",
    ] {
        assert!(out.lines().any(|found| found == line), "{line} in {out}");
    }
}

#[test]
fn a_page_lists_its_types_with_their_bases_and_header() {
    let page = pages::parse(PAGE);
    assert_eq!(page.title.as_deref(), Some("rDemo"));
    assert_eq!(page.header.as_deref(), Some("src/rDemo.h"));
    assert_eq!(page.chain, ["rDemo", "cResource", "MtObject"]);
    let types: Vec<(&str, Vec<&str>, usize)> = page
        .types
        .iter()
        .map(|t| {
            (
                t.name.as_str(),
                t.bases.iter().map(String::as_str).collect(),
                t.members.len(),
            )
        })
        .collect();
    assert_eq!(
        types,
        [
            ("rDemo", vec!["cResource"], 1),
            ("rDemo::cItem", vec!["cBase"], 7),
            ("rDemo::cOther", vec![], 1),
            ("rDemo::cDerived", vec!["cMiddle"], 1),
            ("rDemo::MyDTI", vec!["MtDTI"], 0),
        ]
    );
    assert_eq!(
        page.types[1].members[4],
        Member {
            offset: 0x14,
            bit: Some(0),
            name: "mBits".to_owned(),
            kind: "u32 : 4".to_owned(),
            size: Some("4 bits".to_owned()),
            read: pages::Read::Unstated,
        }
    );
    assert!(page.unparsed.is_empty(), "{:?}", page.unparsed);
}

const NO_TYPE_COLUMN: &str = "# `cBad`

## Fields

| Offset | Field | Meaning |
| --- | --- | --- |
| 0x8 | `mId` | The id. |
";

const BAD_OFFSET: &str = "# `cBad`

## Fields

| Offset | Field | Type |
| --- | --- | --- |
| 8 | `mId` | `u32` |
";

const NO_NAME: &str = "# `cBad`

## Fields

| Offset | Field | Type |
| --- | --- | --- |
| 0x8 |  | `u32` |
";

const NO_LIST: &str = "# rBad

### Fields of `rBad`

The members are described below.

## References
";

#[rstest]
#[case::no_type_column(
    NO_TYPE_COLUMN,
    "`cBad`: the table's columns are [\"Offset\", \"Field\", \"Meaning\"], not Offset, Field and Type"
)]
#[case::an_offset_not_hexadecimal(BAD_OFFSET, "`cBad`: row 1's offset `8` is not `0x…`")]
#[case::a_row_with_no_name(NO_NAME, "`cBad`: row 1 names no field")]
#[case::no_member_list(NO_LIST, "`rBad`: no member table and no \"No data members.\"")]
fn a_page_whose_list_cannot_be_read_is_unparsed(#[case] text: &str, #[case] reason: &str) {
    let page = pages::parse(text);
    assert_eq!(page.unparsed, [reason]);
    assert_eq!(page.types, []);
    let report = compare(
        &[],
        &Docs::read([("bad.md".to_owned(), text.to_owned())]),
        &read_header,
    );
    assert_eq!(report.unparsed.keys().collect::<Vec<_>>(), ["bad.md"]);
}

#[test]
fn a_header_gives_each_member_its_type_and_offset() {
    let header = Header::parse(
        "class rX : public cResource\n{\n    u32 mA;  // offset: 0x8\n    rTexture* mpT[3];  // offset: 0x10\n    u32 mB : 16;  // offset: 0x28\n    const MtDTI* mpDTI;  // offset: 0x30\n    void f();\n    u32 mNoOffset;\n    class cFwd;\n};\n",
    );
    let members: Vec<(&str, &str, usize)> = header
        .declarations
        .iter()
        .map(|d| (d.kind.as_str(), d.name.as_str(), d.offset))
        .collect();
    assert_eq!(
        members,
        [
            ("u32", "mA", 0x8),
            ("rTexture*", "mpT", 0x10),
            ("u32 : 16", "mB", 0x28),
            ("MtDTI*", "mpDTI", 0x30),
        ]
    );
    assert!(header.member("mA", 0x8).is_some());
    assert!(header.member("mA", 0xc).is_none());
    assert!(header.declares_type("rX"));
    assert!(!header.declares_type("cFwd"));
    assert!(!header.declares_type("cNone"));
}

#[rstest]
#[case::the_same_scalar("u32", "u32", Agreement::Same)]
#[case::a_bool_from_four_bytes("bool32", "bool", Agreement::Same)]
#[case::a_vector("vector3", "MtVector3", Agreement::Same)]
#[case::a_string("string", "MtString", Agreement::Same)]
#[case::a_fixed_string("string", "MT_CHAR[64]", Agreement::Same)]
#[case::a_resource("resource", "rTexture*", Agreement::Same)]
#[case::a_bit_set("words", "cBitSet<64>", Agreement::Same)]
#[case::a_list("list", "MtTypedArray<cX>", Agreement::Same)]
#[case::another_scalar("u8", "bool", Agreement::Differs)]
#[case::a_bool_from_four_bytes_against_a_word("bool32", "u32", Agreement::Differs)]
#[case::a_bit_field_against_a_word("u32 : 4", "u32", Agreement::Differs)]
#[case::a_bool_into_a_one_bit_field("bool32", "u32 : 1", Agreement::Same)]
#[case::a_bool_against_a_wider_bit_field("bool32", "u32 : 2", Agreement::Differs)]
#[case::a_word_against_a_bit_field("u32", "u32 : 4", Agreement::Differs)]
#[case::an_enum("u32", "nDemo::KIND", Agreement::NotComparable)]
#[case::a_form_against_another("vector3", "MtVector4", Agreement::NotComparable)]
fn a_kind_agrees_with_a_member_type(
    #[case] kind: &str,
    #[case] page: &str,
    #[case] expected: Agreement,
) {
    assert_eq!(agree(kind, page), expected);
}
