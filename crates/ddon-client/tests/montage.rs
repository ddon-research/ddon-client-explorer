//! rDDOModelMontage: its versions, its header's bit fields and offsets into the data, its field
//! table, and the crossing to the PS4 layout through the PC image.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, RelOffset, Resource, Rest, VersionStatus};
use ddon_client::montage::{ModelMontage, Montage, OtherInfo};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// A montage of `data` bytes whose eight offsets are `offsets`, in the header's order.
fn montage(offsets: [Option<u32>; 8], data: usize) -> ModelMontage {
    let [parts, mindex, montage, color, hide, se, body, expression] = offsets.map(RelOffset);
    ModelMontage::V10(Montage {
        model_type: 5,
        parts_num: 3,
        montage_num: 3,
        montage_max: 3,
        color_num: 16,
        material_num: 2,
        other: OtherInfo {
            swing: true,
            dummy: 0x7fff_ffff,
        },
        parts,
        mindex,
        montage,
        color,
        hide,
        se,
        body,
        expression,
        data: Rest(vec![0x6e; data]),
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

#[rstest]
#[case::no_data(montage([None; 8], 0))]
#[case::one_offset(montage([Some(0), None, None, None, None, None, None, None], 4))]
#[case::every_offset(montage([Some(12); 8], 12))]
#[case::an_offset_at_the_end(montage([None, None, None, None, None, None, None, Some(4)], 4))]
fn a_montage_round_trips_in_the_pc_layout(#[case] model: ModelMontage) {
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(bytes.len(), 0x44 + fields(&model).data.0.len());
    let read = ModelMontage::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(read, model);
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
    assert_eq!(model.version_status(), VersionStatus::Season2);
    let json = serde_json::to_string(&model).expect("serializes");
    assert_eq!(
        serde_json::from_str::<ModelMontage>(&json).expect("and back"),
        model
    );
}

#[test]
fn the_header_packs_other_and_holds_offsets_from_the_file_start() {
    let bytes = montage([Some(0), None, Some(8), None, None, None, None, None], 12)
        .write(Layout::Pc)
        .expect("writes");
    let words = [0, 4, 8, 0x20, 0x24, 0x28, 0x2c].map(|at| word(&bytes, at));
    assert_eq!(words, [0x0054_4d44, 10, 5, 0xffff_ffff, 0x44, 0, 0x4c]);
}

#[rstest]
#[case::an_earlier_version(9)]
#[case::a_later_version(11)]
fn another_version_reads_and_writes_back_as_bytes(#[case] version: u32) {
    let (read, bytes) = with_version(&montage([Some(0); 8], 4), version);
    let read = read.expect("reads");
    let bytes_after = Rest(bytes[8..].to_vec());
    assert_eq!(
        read,
        ModelMontage::Unknown {
            version,
            bytes: bytes_after
        }
    );
    assert_eq!(read.version_status(), VersionStatus::Unknown(version));
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

const OUTSIDE: Error = Error::Invalid {
    what: "parts",
    why: "it does not point into the data after the tables",
};

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rDDOModelMontage", at: 0 })]
#[case::a_short_header(|mut b: Vec<u8>| { b.truncate(0x22); b }, Error::Truncated { what: "rDDOModelMontage", at: 0 })]
#[case::another_magic(
    |b: Vec<u8>| set_word(b, 0, 0x0054_4d43),
    Error::Binary { at: Some(0), why: "the magic is 5524803".to_owned() }
)]
#[case::an_offset_into_the_header(|b: Vec<u8>| set_word(b, 0x24, 0x10), OUTSIDE)]
#[case::an_offset_past_the_file(|b: Vec<u8>| set_word(b, 0x24, 0x49), OUTSIDE)]
fn a_malformed_montage_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let model = montage([Some(0), None, None, None, None, None, None, None], 4);
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(ModelMontage::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::dummy_past_31_bits(
    |m: &mut Montage| m.other.dummy = 1 << 31,
    Error::Overflow { what: "dummy" }
)]
#[case::an_offset_past_the_data(
    |m: &mut Montage| m.mindex = RelOffset(Some(5)),
    Error::Invalid { what: "mindex", why: "it points past the data" }
)]
fn a_montage_the_format_cannot_hold_is_refused(
    #[case] spoil: fn(&mut Montage),
    #[case] expected: Error,
) {
    let mut fields = fields(&montage([None; 8], 4)).clone();
    spoil(&mut fields);
    assert_eq!(ModelMontage::V10(fields).write(Layout::Pc), Err(expected));
}

#[test]
fn the_field_table_is_the_pc_header_with_each_member_s_offset() {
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
    ];
    let expected: Vec<_> = header
        .map(|name| ("HEADER", name))
        .into_iter()
        .chain([("OTHER_INFO", "swing"), ("OTHER_INFO", "dummy")])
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
}

/// A montage laid out as every PC file is: `parts` at the 16-byte boundary after the header,
/// `mindex` and `montage` straight after, the rest from the next 16-byte boundary.
fn shaped(parts: u32, montages: u32, rest: usize) -> ModelMontage {
    let small = |value: u32| usize::try_from(value).expect("small");
    let parts_at = 0x50 - 0x44;
    let mindex_at = parts_at + 12 * parts;
    let montage_at = mindex_at + 4 * montages;
    let rest_at = (0x44 + montage_at + 0x28 * montages).next_multiple_of(16) - 0x44;
    let mut data = vec![0; small(rest_at)];
    for index in 0..small(parts) {
        data[small(parts_at) + 12 * index] = 0x11;
    }
    for index in 0..montages {
        let at = small(mindex_at + 4 * index);
        let entry = 0x44 + montage_at + 0x28 * index;
        data[at..at + 4].copy_from_slice(&entry.to_le_bytes());
    }
    data.extend(std::iter::repeat_n(0x6e, rest));
    // The pointers after `montage` point into the rest, or at its end.
    let rest = RelOffset(Some(rest_at));
    let base = fields(&montage([None; 8], 0)).clone();
    ModelMontage::V10(Montage {
        parts_num: parts,
        montage_num: montages,
        montage_max: montages,
        parts: RelOffset(Some(parts_at)),
        mindex: RelOffset(Some(mindex_at)),
        montage: RelOffset(Some(montage_at)),
        color: rest,
        hide: rest,
        se: rest,
        body: rest,
        expression: rest,
        data: Rest(data),
        ..base
    })
}

#[rstest]
#[case::no_part(shaped(0, 0, 0))]
#[case::one_of_each(shaped(1, 1, 4))]
#[case::many(shaped(3, 2, 40))]
fn a_montage_crosses_to_the_ps4_layout_and_back(#[case] model: ModelMontage) {
    let pc = round_trip(&model);
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert!(ps4.len() > pc.len());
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
    let bytes = shaped(1, 1, 4).write(Layout::Ps4).expect("widens");
    assert_eq!(
        ModelMontage::read(&spoil(bytes), Layout::Ps4),
        Err(expected)
    );
}
