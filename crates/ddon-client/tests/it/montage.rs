//! rDDOModelMontage: its versions, its header's bit fields, its tables as fields laid out as
//! the files lay them, the refusals of a table of another length or place than the header
//! gives, its field table, and the crossing to the PS4 layout through the PC image.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::montage::color::ColorInfo;
use ddon_client::montage::parts::{MontageRecord, NO_MONTAGE, Part};
use ddon_client::montage::{
    BodyInfo, COLOR_COUNT, ExpressionInfo, ModelMontage, Montage, OtherInfo, SeInfo, per_entry,
};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn small(value: usize) -> u32 {
    u32::try_from(value).expect("small")
}

/// A colour record whose floats are all `value` and whose `index` is `index`.
fn color(value: f32, index: u32) -> ColorInfo {
    ColorInfo::new(index, [value; 3], [value + 1.0; 3], [[value + 2.0; 4]; 3])
}

/// The tables of a synthetic file.
#[derive(Clone, Default)]
struct Shape<'a> {
    /// Each part's `no`, `type` and `group`.
    parts: &'a [(u16, u16, u32)],
    /// Each montage's `kind` bytes and `modelColor`.
    montages: &'a [([u8; 32], i8)],
    /// Each `mindex` entry, by montage number, or `None` for a null pointer.
    mindex: &'a [Option<usize>],
    /// `color_num` sets of `material_num` records.
    colors: &'a [&'a [ColorInfo]],
}

/// The file of `shape`'s tables, with `hide`, `se`, `body` and `expression` set apart for
/// each `mindex` entry.
fn dmt(shape: &Shape<'_>) -> ModelMontage {
    let entries = 0..small(shape.mindex.len());
    ModelMontage::V10(Montage {
        model_type: 5,
        color_num: small(shape.colors.len()),
        material_num: small(shape.colors.first().map_or(0, |set| set.len())),
        other: OtherInfo {
            swing: true,
            dummy: 0x7fff_ffff,
        },
        parts: shape
            .parts
            .iter()
            .map(|&(no, part_type, group)| Part {
                no,
                part_type,
                group,
                flg: 0,
            })
            .collect(),
        mindex: shape.mindex.iter().map(|entry| entry.map(small)).collect(),
        montages: shape
            .montages
            .iter()
            .enumerate()
            .map(|(id, &(kind, model_color))| MontageRecord {
                kind,
                id: small(id),
                model_color,
            })
            .collect(),
        color: shape
            .colors
            .iter()
            .flat_map(|set| set.iter().copied())
            .collect(),
        hide: entries.clone().map(|n| 0x100 + n).collect(),
        se: entries
            .clone()
            .map(|n| SeInfo {
                sound_type: 0x10_u8.wrapping_add(u8::try_from(n).expect("small")),
            })
            .collect(),
        body: entries
            .clone()
            .map(|n| BodyInfo {
                shake_bust: n % 2 == 0,
            })
            .collect(),
        expression: entries
            .clone()
            .map(|n| ExpressionInfo {
                play_expression: n % 2 == 1,
            })
            .collect(),
    })
}

/// The montage's version 10 fields.
fn fields(model: &ModelMontage) -> &Montage {
    match model {
        ModelMontage::V10(fields) => Some(fields),
        ModelMontage::Unknown { .. } => None,
    }
    .expect("a version 10 montage")
}

const A: ([u8; 32], i8) = ([0; 32], -1);
const B: ([u8; 32], i8) = ([1; 32], 0);

/// The colour record of [`one`].
const ONE_COLOR: ColorInfo = ColorInfo::new(0, [0.5; 3], [1.5; 3], [[2.5; 4]; 3]);

/// One part, one montage, one `mindex` entry and one colour record: `parts` at 0x50, `mindex`
/// at 0x5c, the montage at 0x60, `color` at 0x90, `hide` at 0xf0, `se` at 0xf4, `body` at
/// 0xf5, `expression` at 0xf6, the end at 0xf7.
fn one() -> Shape<'static> {
    Shape {
        parts: &[(5, 1, 1)],
        montages: &[A],
        mindex: &[Some(0)],
        colors: &[&[ONE_COLOR]],
    }
}

#[rstest]
#[case::no_table(Shape::default())]
#[case::one_of_each(one())]
#[case::many(Shape {
    parts: &[(5, 1, 1), (6, 2, 3), (7, 0, 0)],
    montages: &[A, B],
    mindex: &[Some(0), None, Some(1)],
    colors: &[&[color(0.5, 0), color(0.25, 1)], &[color(1.0, 0), color(2.0, 1)]],
})]
fn a_montage_round_trips_and_crosses_to_the_ps4_layout(#[case] shape: Shape<'_>) {
    let model = dmt(&shape);
    let pc = round_trip(&model);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
    assert_eq!(&pc[..8], b"DMT\0\x0a\0\0\0");
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert!(ps4.len() > pc.len());
}

#[test]
fn the_header_packs_other_and_points_to_each_table_where_the_files_lay_it() {
    let model = dmt(&one());
    let bytes = model.write(Layout::Pc).expect("writes");
    let header = [0, 4, 8, 0xc, 0x10, 0x14, 0x18, 0x1c, 0x20].map(|at| word(&bytes, at));
    assert_eq!(header, [0x0054_4d44, 10, 5, 1, 1, 1, 1, 1, 0xffff_ffff]);
    let offsets = [0x24, 0x28, 0x2c, 0x30, 0x34, 0x38, 0x3c, 0x40].map(|at| word(&bytes, at));
    assert_eq!(offsets, [0x50, 0x5c, 0x60, 0x90, 0xf0, 0xf4, 0xf5, 0xf6]);
    assert_eq!(bytes.len(), 0xf7);
    assert_eq!(word(&bytes, 0x5c), 0x60, "mindex points to the montage");
    assert_eq!(word(&bytes, 0xf0), 0x100, "hide");
    assert_eq!(bytes[0xf4..], [0x10, 1, 0], "se, body and expression");
}

#[rstest]
#[case::an_earlier_version(9)]
#[case::a_later_version(11)]
fn another_version_reads_and_writes_back_as_bytes(#[case] version: u32) {
    let (read, bytes) = with_version(&dmt(&one()), version);
    let read = read.expect("reads");
    assert_eq!(
        read,
        ModelMontage::Unknown {
            version,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        read.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(version)
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

const TRUNCATED: Error = Error::Truncated {
    what: "rDDOModelMontage",
    at: 0,
};

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], TRUNCATED)]
#[case::a_short_header(|mut b: Vec<u8>| { b.truncate(0x22); b }, TRUNCATED)]
#[case::another_magic(
    |b: Vec<u8>| set_word(b, 0, 0x0054_4d43),
    Error::Binary { at: Some(0), why: "the magic is 5524803".to_owned() }
)]
#[case::parts_past_the_file(
    |b: Vec<u8>| set_word(b, 0x24, 0x1000),
    Error::Unexpected { what: "parts", at: 0x24, found: 0x1000, expected: 0x50 }
)]
#[case::mindex_off_its_place(
    |b: Vec<u8>| set_word(b, 0x28, 0x60),
    Error::Unexpected { what: "mindex", at: 0x28, found: 0x60, expected: 0x5c }
)]
#[case::color_off_its_boundary(
    |b: Vec<u8>| set_word(b, 0x30, 0x88),
    Error::Unexpected { what: "color", at: 0x30, found: 0x88, expected: 0x90 }
)]
#[case::hide_off_its_place(
    |b: Vec<u8>| set_word(b, 0x34, 0xf4),
    Error::Unexpected { what: "hide", at: 0x34, found: 0xf4, expected: 0xf0 }
)]
#[case::se_off_its_place(
    |b: Vec<u8>| set_word(b, 0x38, 0xf5),
    Error::Unexpected { what: "se", at: 0x38, found: 0xf5, expected: 0xf4 }
)]
#[case::body_off_its_place(
    |b: Vec<u8>| set_word(b, 0x3c, 0xf6),
    Error::Unexpected { what: "body", at: 0x3c, found: 0xf6, expected: 0xf5 }
)]
#[case::expression_off_its_place(
    |b: Vec<u8>| set_word(b, 0x40, 0xf7),
    Error::Unexpected { what: "expression", at: 0x40, found: 0xf7, expected: 0xf6 }
)]
#[case::more_mindex_entries_than_the_table_holds(
    |b: Vec<u8>| set_word(b, 0x14, 2),
    Error::Unexpected { what: "montage", at: 0x2c, found: 0x60, expected: 0x64 }
)]
#[case::the_padding_before_parts(|b: Vec<u8>| set_word(b, 0x44, 1), Error::NonZero { what: "padding", at: 0x44 })]
#[case::a_mindex_entry_inside_a_montage(|b: Vec<u8>| set_word(b, 0x5c, 0x64), NO_MONTAGE)]
#[case::a_mindex_entry_past_the_montages(|b: Vec<u8>| set_word(b, 0x5c, 0x88), NO_MONTAGE)]
#[case::a_mindex_entry_before_the_montages(|b: Vec<u8>| set_word(b, 0x5c, 0x50), NO_MONTAGE)]
#[case::a_montage_s_dummy(|b: Vec<u8>| set_word(b, 0x84, 0x100), Error::NonZero { what: "padding", at: 0x85 })]
#[case::a_colour_s_specular_w(|b: Vec<u8>| set_word(b, 0x9c, 1), Error::NonZero { what: "padding", at: 0x9c })]
#[case::a_colour_s_padding(|b: Vec<u8>| set_word(b, 0xe4, 1), Error::NonZero { what: "padding", at: 0xe4 })]
#[case::body_s_dummy_bits(|mut b: Vec<u8>| { b[0xf5] = 2; b }, Error::NonZero { what: "BODY_INFO", at: 0xf5 })]
#[case::expression_s_dummy_bits(|mut b: Vec<u8>| { b[0xf6] = 0x81; b }, Error::NonZero { what: "EXPRESSION_INFO", at: 0xf6 })]
#[case::a_colour_set_more(|b: Vec<u8>| set_word(b, 0x18, 2), TRUNCATED)]
#[case::expression_short(|b: Vec<u8>| b[..b.len() - 1].to_vec(), TRUNCATED)]
#[case::a_byte_past_expression(|b: Vec<u8>| [b, vec![0]].concat(), Error::Trailing { at: 0xf7, count: 1 })]
fn a_malformed_montage_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let bytes = dmt(&one()).write(Layout::Pc).expect("writes");
    assert_eq!(ModelMontage::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::dummy_past_31_bits(|m: &mut Montage| m.other.dummy = 1 << 31, Error::Overflow { what: "dummy" })]
#[case::a_montage_past_the_montages(|m: &mut Montage| m.mindex[0] = Some(1), NO_MONTAGE)]
#[case::a_colour_record_more(|m: &mut Montage| m.color.push(color(1.0, 1)), COLOR_COUNT)]
#[case::a_hide_word_short(|m: &mut Montage| { m.hide.pop(); }, per_entry("hide"))]
#[case::an_se_byte_more(|m: &mut Montage| m.se.push(SeInfo { sound_type: 0 }), per_entry("se"))]
#[case::a_body_byte_short(|m: &mut Montage| { m.body.pop(); }, per_entry("body"))]
#[case::an_expression_byte_more(|m: &mut Montage| m.expression.push(ExpressionInfo { play_expression: false }), per_entry("expression"))]
fn a_table_of_another_length_than_its_count_is_not_written(
    #[case] spoil: fn(&mut Montage),
    #[case] expected: Error,
) {
    let mut fields = fields(&dmt(&one())).clone();
    spoil(&mut fields);
    assert_eq!(ModelMontage::V10(fields).write(Layout::Pc), Err(expected));
}

#[rstest]
#[case::the_header_padding(
    |b: Vec<u8>| set_word(b, 0x24, 1),
    Error::NonZero { what: "a byte the PS4 translation drops", at: 0x24 }
)]
#[case::parts_moved(
    |b: Vec<u8>| set_word(b, 0x28, 0x80),
    Error::Invalid { what: "the PS4 translation", why: "a header offset not where its block's rule puts it" }
)]
#[case::another_magic(
    |b: Vec<u8>| set_word(b, 0, 0),
    Error::Invalid { what: "the PS4 translation", why: "no DMT magic of version 10" }
)]
fn a_malformed_ps4_montage_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = dmt(&one()).write(Layout::Ps4).expect("widens");
    assert_eq!(
        ModelMontage::read(&spoil(bytes), Layout::Ps4),
        Err(expected)
    );
}

#[test]
fn the_field_table_is_the_pc_header_and_its_tables_with_each_member_s_offset() {
    let rows = ModelMontage::field_table(Layout::Pc);
    assert_eq!(rows, ModelMontage::field_table(Layout::Ps4));
    let names: Vec<_> = rows.iter().map(|row| (row.record, row.name)).collect();
    let header = [
        "magic",
        "version",
        "modelType",
        "parts_num",
        "montage_num",
        "montage_max",
        "color_num",
        "material_num",
        "other",
        "parts",
        "mindex",
        "montage",
        "color",
        "hide",
        "se",
        "body",
        "expression",
        "PARTS",
        "mindex",
        "MONTAGE",
        "COLOR_INFO",
        "hide",
        "se",
        "body",
        "expression",
    ];
    let records = [
        ("OTHER_INFO", "swing"),
        ("OTHER_INFO", "dummy"),
        ("PARTS", "no"),
        ("PARTS", "type"),
        ("PARTS", "group"),
        ("PARTS", "flg"),
        ("MONTAGE", "kind"),
        ("MONTAGE", "id"),
        ("MONTAGE", "modelColor"),
        ("MONTAGE", "dummy"),
        ("COLOR_INFO", "specular"),
        ("COLOR_INFO", "reflective"),
        ("COLOR_INFO", "colormask1"),
        ("COLOR_INFO", "colormask2"),
        ("COLOR_INFO", "colormask3"),
        ("COLOR_INFO", "index"),
        ("COLOR_INFO", "padding"),
    ];
    let expected: Vec<_> = header
        .map(|name| ("HEADER", name))
        .into_iter()
        .chain(records)
        .collect();
    assert_eq!(names, expected);
    let at = |record, name| {
        let row = row(&rows, record, name);
        (row.kind, row.offset, row.width, row.member_offset)
    };
    assert_eq!(
        at("HEADER", "other"),
        ("OTHER_INFO", Some(0x20), Some(4), Some(0x20))
    );
    assert_eq!(
        at("HEADER", "parts"),
        ("u32", Some(0x24), Some(4), Some(0x28))
    );
    assert_eq!(
        at("HEADER", "expression"),
        ("u32", Some(0x40), Some(4), Some(0x60))
    );
    assert_eq!(
        at("OTHER_INFO", "dummy"),
        ("u32 : 31", Some(0), Some(4), Some(0))
    );
    assert_eq!(at("COLOR_INFO", "index").3, Some(0x50));
}

#[rstest]
#[case::shown(false, true, 0x0c)]
#[case::shaken(true, false, 0)]
#[case::both(true, true, 0xff)]
fn the_per_entry_records_are_fields_and_write_their_bits(
    #[case] shake_bust: bool,
    #[case] play_expression: bool,
    #[case] sound_type: u8,
) {
    let mut fields = fields(&dmt(&one())).clone();
    fields.se = vec![SeInfo { sound_type }];
    fields.body = vec![BodyInfo { shake_bust }];
    fields.expression = vec![ExpressionInfo { play_expression }];
    let model = ModelMontage::V10(fields);
    let bytes = round_trip(&model);
    assert_eq!(
        bytes[0xf4..],
        [sound_type, u8::from(shake_bust), u8::from(play_expression)]
    );
    let document = serde_json::to_value(&model).expect("serializes");
    let montage = &document["V10"];
    assert_eq!(montage["body"][0]["shake_bust"], shake_bust);
    assert_eq!(montage["se"][0]["sound_type"], sound_type);
}

#[rstest]
#[case::thirty_two_selectors(32, true)]
#[case::thirty_one(31, false)]
#[case::thirty_three(33, false)]
fn a_montage_s_kind_is_32_selectors_in_a_document(#[case] count: usize, #[case] reads: bool) {
    let model = dmt(&one());
    let mut document = serde_json::to_value(&model).expect("serializes");
    let kind = &mut document["V10"]["montages"][0]["kind"];
    assert_eq!(kind.as_array().map(Vec::len), Some(32));
    *kind = serde_json::json!(vec![7; count]);
    let back = serde_json::from_value::<ModelMontage>(document);
    assert_eq!(back.is_ok(), reads);
    if let Ok(ModelMontage::V10(back)) = back {
        assert_eq!(back.montages[0].kind, [7; 32]);
    }
}
