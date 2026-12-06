//! The derives on synthetic classes: a field table from a binrw declaration in each layout, and
//! a version enum made a resource, with a version of its own, another cited one and the raw
//! fallback.

use binrw::binrw;
use ddon_schema_api::core::{
    FieldRows, FieldTable, Ps4Route, ReadContext, Resource, Rest, VersionStatus, Word, Zeros,
    resource,
};
use ddon_schema_api::{Error, FieldRow, Layout, SEASON2};
use rstest::rstest;

/// A record of every kind of field the derive reads.
#[derive(FieldTable)]
#[field_table(record = "ITEM")]
#[binrw]
#[brw(little, import_raw(ctx: ReadContext))]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Item {
    #[field(name = "mId", member_offset = 0x10)]
    id: u32,
    #[brw(args_raw = ctx)]
    pointer: Word,
    #[field(kind = "f32[2]")]
    pair: [f32; 2],
    #[field(kind = "s16")]
    signed: u16,
    pad: Zeros<2>,
    #[br(temp)]
    #[bw(try_calc = ddon_schema_api::core::count(values.len(), "value_num"))]
    value_num: u8,
    #[field(kind = "u8[value_num]")]
    #[br(count = value_num)]
    values: Vec<u8>,
    after: u8,
    #[field(skip)]
    tail: Rest,
}

/// A record of tuple fields, each named by its attribute.
#[derive(FieldTable)]
#[binrw]
#[brw(little)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pair(#[field(name = "first")] u16, #[field(name = "second")] i64);

const fn row(
    record: &'static str,
    name: &'static str,
    kind: &'static str,
    offset: Option<usize>,
    width: Option<usize>,
) -> FieldRow {
    FieldRow {
        record,
        name,
        kind,
        offset,
        width,
        member_offset: None,
    }
}

#[rstest]
#[case::pc(Layout::Pc, "u32", 4)]
#[case::ps4(Layout::Ps4, "u64", 8)]
fn a_struct_lists_its_fields_with_their_offsets(
    #[case] layout: Layout,
    #[case] word: &'static str,
    #[case] width: usize,
) {
    let after_word = 4 + width;
    let rows = vec![
        FieldRow {
            member_offset: Some(0x10),
            ..row("ITEM", "mId", "u32", Some(0), Some(4))
        },
        row("ITEM", "pointer", word, Some(4), Some(width)),
        row("ITEM", "pair", "f32[2]", Some(after_word), Some(8)),
        row("ITEM", "signed", "s16", Some(after_word + 8), Some(2)),
        row("ITEM", "pad", "padding", Some(after_word + 10), Some(2)),
        row("ITEM", "value_num", "u8", Some(after_word + 12), Some(1)),
        row(
            "ITEM",
            "values",
            "u8[value_num]",
            Some(after_word + 13),
            None,
        ),
        row("ITEM", "after", "u8", None, Some(1)),
    ];
    assert_eq!(Item::field_table(layout), rows);
}

#[test]
fn a_tuple_record_names_its_fields_and_takes_its_type_name() {
    assert_eq!(
        Pair::field_table(Layout::Pc),
        vec![
            row("Pair", "first", "u16", Some(0), Some(2)),
            row("Pair", "second", "s64", Some(2), Some(8)),
        ]
    );
}

/// A synthetic class of two cited versions, the second the season 2 build's, and the raw
/// fallback.
#[resource(
    class = "rSynthetic",
    ext = "syn",
    magic = b"SYN\0",
    ps4 = Ps4Route::Direct,
)]
#[derive(Debug, Clone, PartialEq, FieldTable)]
#[field_table(record = "HEADER", version = "mVersion")]
pub(crate) enum Synthetic {
    /// Version 1: one word.
    #[brw(magic = 1u32)]
    V1 {
        /// The word.
        #[brw(args_raw = ctx)]
        word: Word,
    },
    /// Version 2, the season 2 build's: one item.
    #[brw(magic = 2u32)]
    V2(#[brw(args_raw = ctx)] Item),
    /// A version with no layout, kept as bytes.
    Unknown {
        /// The version.
        version: u32,
        /// The bytes after it.
        bytes: Rest,
    },
}

#[test]
fn a_version_enum_lists_each_version_after_its_magic_and_version() {
    let mut rows = vec![
        row("HEADER", "magic", "u8[4]", Some(0), Some(4)),
        row("HEADER", "mVersion", "u32", Some(4), Some(4)),
        row("HEADER", "word", "u32", Some(8), Some(4)),
        row("HEADER", "magic", "u8[4]", Some(0), Some(4)),
        row("HEADER", "mVersion", "u32", Some(4), Some(4)),
    ];
    rows.extend(
        Item::field_table(Layout::Pc)
            .into_iter()
            .map(|row| FieldRow {
                offset: row.offset.map(|offset| offset + 8),
                ..row
            }),
    );
    assert_eq!(Synthetic::field_table(Layout::Pc), rows);
}

fn item() -> Item {
    Item {
        id: 7,
        pointer: Word(0x20),
        pair: [0.5, 2.0],
        signed: 0xffff,
        pad: Zeros,
        values: vec![1, 2, 3],
        after: 9,
        tail: Rest(vec![0xaa]),
    }
}

#[rstest]
#[case::a_cited_version(Synthetic::V2(item()), VersionStatus::Expected)]
#[case::another_cited_version(Synthetic::V1 { word: Word(3) }, VersionStatus::Expected)]
#[case::an_unknown_version(
    Synthetic::Unknown { version: 9, bytes: Rest(vec![1, 2]) },
    VersionStatus::Uncited(9)
)]
fn every_version_reads_and_writes_back(#[case] model: Synthetic, #[case] status: VersionStatus) {
    for layout in Layout::ALL {
        let bytes = model.write(layout).expect("it writes");
        assert_eq!(Synthetic::read(&bytes, layout).as_ref(), Ok(&model));
    }
    assert_eq!(
        model.version_status(&ReadContext::of_layout(Layout::Pc)),
        status
    );
}

#[test]
fn the_class_constants_come_from_the_attribute() {
    assert_eq!(
        (Synthetic::CLASS, Synthetic::EXTENSION, Synthetic::PS4),
        ("rSynthetic", "syn", Ps4Route::Direct)
    );
    let words: Vec<_> = Synthetic::VERSIONS
        .iter()
        .map(|version| (version.word, version.builds, version.source))
        .collect();
    assert_eq!(
        words,
        [(1, SEASON2, "it::derive"), (2, SEASON2, "it::derive")]
    );
}

#[rstest]
#[case::a_cited_version_cut_short(
    |b: Vec<u8>| b[..10].to_vec(),
    Error::Truncated { what: "rSynthetic", at: 0 }
)]
#[case::a_cited_version_with_a_non_zero_pad(
    |mut b: Vec<u8>| { b[26] = 1; b },
    Error::NonZero { what: "padding", at: 26 }
)]
fn a_malformed_cited_version_is_refused_by_its_own_variant(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = Synthetic::V2(item()).write(Layout::Pc).expect("it writes");
    assert_eq!(Synthetic::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[test]
fn a_version_with_its_rows_built_by_hand_matches_the_derived_rows() {
    let mut rows = FieldRows::new(Layout::Pc, "HEADER");
    rows.push("magic", "u8[4]", Some(4), None);
    rows.push("mVersion", "u32", Some(4), None);
    rows.field::<Word>("word", None, None);
    assert_eq!(rows.ctx(), ReadContext::of_layout(Layout::Pc));
    assert_eq!(
        rows.finish(),
        Synthetic::field_table(Layout::Pc)[..3].to_vec()
    );
}
