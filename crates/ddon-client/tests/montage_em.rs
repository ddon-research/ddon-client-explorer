//! rDDOModelMontageEm: its versions, the crossing to the PS4 layout, its records, the parts its
//! montages draw and the montage bits a bit table's record gives.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, RelOffset, Resource, Rest, VersionStatus};
use ddon_client::montage::parts::{PartBits, PartsDisp};
use ddon_client::montage_em::{
    ColorInfo, MindexEntry, ModelMontageEm, MontageBits, MontageEm, MontageRecord,
};
use ddon_client::tbl2::{BitTable, CBitTable, Tbl2Body};
use ddon_client::{Error, Layout};
use rstest::rstest;
use std::collections::BTreeMap;
use support::{round_trip, row, set_word, with_version, word};

/// `sizeof(HEADER)` in the PC layout.
const HEADER: usize = 0x2c;

/// A part `(no, type, group)`.
type Part = (u16, u16, u32);

/// `kind` bytes all 0 but those `set` names, `(type, byte)` each.
fn kind(set: &[(usize, u8)]) -> [u8; 32] {
    let mut kind = [0; 32];
    for &(at, byte) in set {
        kind[at] = byte;
    }
    kind
}

fn small(value: usize) -> u32 {
    u32::try_from(value).expect("small")
}

/// A colour record whose floats are all `value` and whose `index` is `index`.
fn color(value: f32, index: u32) -> ColorInfo {
    ColorInfo {
        index,
        specular: [value; 3],
        albedo: [value + 1.0; 3],
    }
}

/// The parts, montages and colours of a synthetic file.
#[derive(Clone, Default)]
struct Shape<'a> {
    parts: &'a [Part],
    /// Each montage's `kind` bytes and `modelColor`.
    montages: &'a [([u8; 32], i8)],
    /// Each `mindex` entry, by montage number, or `None` for a null pointer.
    mindex: &'a [Option<usize>],
    /// `color_num` sets of `material_num` records.
    colors: &'a [&'a [ColorInfo]],
}

/// A file laid out as every PC file is: `parts` at the 16-byte boundary after the header,
/// `mindex` and `montage` straight after, `cindex` at the next 16-byte boundary.
fn em(shape: &Shape<'_>) -> ModelMontageEm {
    let parts_at = HEADER.next_multiple_of(16) - HEADER;
    let mut data = vec![0; parts_at];
    for &(no, part_type, group) in shape.parts {
        data.extend(no.to_le_bytes());
        data.extend(part_type.to_le_bytes());
        data.extend(group.to_le_bytes());
        data.extend(0u32.to_le_bytes());
    }
    let mindex_at = data.len();
    let montage_at = mindex_at + 4 * shape.mindex.len();
    for entry in shape.mindex {
        let pointer = entry.map_or(0, |index| HEADER + montage_at + 0x28 * index);
        data.extend(small(pointer).to_le_bytes());
    }
    for (id, (kind, model_color)) in shape.montages.iter().enumerate() {
        data.extend(kind);
        data.extend(small(id).to_le_bytes());
        data.extend(model_color.to_le_bytes());
        data.extend([0; 3]);
    }
    data.resize((HEADER + data.len()).next_multiple_of(16) - HEADER, 0);
    let cindex_at = data.len();
    for record in shape.colors.iter().flat_map(|set| set.iter()) {
        for vector in [record.specular, record.albedo] {
            data.extend(vector.iter().flat_map(|value| value.to_le_bytes()));
            data.extend([0; 4]);
        }
        data.extend(record.index.to_le_bytes());
        data.extend([0; 12]);
    }
    let at = |offset: usize| RelOffset(Some(small(offset)));
    ModelMontageEm::V2(MontageEm {
        parts_num: small(shape.parts.len()),
        montage_num: small(shape.montages.len()),
        montage_max: small(shape.mindex.len()),
        color_num: small(shape.colors.len()),
        material_num: small(shape.colors.first().map_or(0, |set| set.len())),
        parts: at(parts_at),
        mindex: at(mindex_at),
        montage: at(montage_at),
        cindex: at(cindex_at),
        data: Rest(data),
    })
}

fn fields(model: &ModelMontageEm) -> &MontageEm {
    match model {
        ModelMontageEm::V2(fields) => Some(fields),
        ModelMontageEm::Unknown { .. } => None,
    }
    .expect("a version 2 montage")
}

/// A file read back from its PC bytes.
fn read(shape: &Shape<'_>) -> MontageEm {
    let bytes = em(shape).write(Layout::Pc).expect("writes");
    fields(&ModelMontageEm::read(&bytes, Layout::Pc).expect("reads")).clone()
}

const A: ([u8; 32], i8) = ([0; 32], -1);
const B: ([u8; 32], i8) = ([1; 32], 0);

#[rstest]
#[case::no_montage(Shape::default())]
#[case::one(Shape { parts: &[(5, 1, 1)], montages: &[A], mindex: &[Some(0)], ..Shape::default() })]
#[case::many_with_colours(Shape {
    parts: &[(5, 1, 1), (6, 2, 3)],
    montages: &[A, B],
    mindex: &[Some(0), None, Some(1)],
    colors: &[&[color(0.5, 0), color(0.25, 1)], &[color(1.0, 0), color(2.0, 1)]],
})]
fn a_montage_round_trips_and_crosses_to_the_ps4_layout(#[case] shape: Shape<'_>) {
    let model = em(&shape);
    let pc = round_trip(&model);
    assert_eq!(model.version_status(), VersionStatus::Season2);
    assert_eq!(&pc[..8], b"DME\0\x02\0\0\0");
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert_eq!(word(&ps4, 0x20), 0x40, "parts after the PS4 header");
}

#[rstest]
#[case::an_earlier_version(1)]
#[case::a_later_version(3)]
fn another_version_reads_and_writes_back_as_bytes(#[case] version: u32) {
    let (read, bytes) = with_version(&em(&Shape::default()), version);
    let read = read.expect("reads");
    assert_eq!(
        read,
        ModelMontageEm::Unknown {
            version,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(read.version_status(), VersionStatus::Unknown(version));
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rDDOModelMontageEm", at: 0 })]
#[case::a_truncated_header(
    |mut b: Vec<u8>| { b.truncate(0x1e); b },
    Error::Truncated { what: "rDDOModelMontageEm", at: 0 }
)]
#[case::an_offset_past_the_file(
    |b: Vec<u8>| set_word(b, 0x1c, 0x1000),
    Error::Invalid { what: "parts", why: "it does not point into the data after the tables" }
)]
fn a_malformed_montage_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let shape = Shape {
        parts: &[(5, 1, 1)],
        montages: &[A],
        mindex: &[Some(0)],
        ..Shape::default()
    };
    let bytes = em(&shape).write(Layout::Pc).expect("writes");
    assert_eq!(
        ModelMontageEm::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[rstest]
#[case::the_header_padding(
    |b: Vec<u8>| set_word(b, 0x1c, 1),
    Error::NonZero { what: "a byte the PS4 translation drops", at: 0x1c }
)]
#[case::another_magic(
    |b: Vec<u8>| set_word(b, 0, 0x0054_4d44),
    Error::Invalid { what: "the PS4 translation", why: "no DME magic of version 2" }
)]
fn a_malformed_ps4_montage_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let shape = Shape {
        parts: &[(5, 1, 1)],
        montages: &[A],
        mindex: &[Some(0)],
        ..Shape::default()
    };
    let bytes = em(&shape).write(Layout::Ps4).expect("widens");
    assert_eq!(
        ModelMontageEm::read(&spoil(bytes), Layout::Ps4),
        Err(expected)
    );
}

#[test]
fn the_field_table_is_the_pc_header_with_each_member_s_offset() {
    let rows = ModelMontageEm::field_table(Layout::Pc);
    let names: Vec<_> = rows.iter().map(|row| row.name).collect();
    assert_eq!(
        names,
        [
            "magic",
            "version",
            "parts_num",
            "montage_num",
            "montage_max",
            "color_num",
            "material_num",
            "parts",
            "mindex",
            "montage",
            "cindex",
        ]
    );
    let at = |name| {
        let row = row(&rows, "HEADER", name);
        (row.offset, row.member_offset)
    };
    assert_eq!(at("material_num"), (Some(0x18), Some(0x18)));
    assert_eq!(at("parts"), (Some(0x1c), Some(0x20)));
    assert_eq!(at("cindex"), (Some(0x28), Some(0x38)));
}

#[test]
fn the_records_read_in_file_order() {
    let shape = Shape {
        parts: &[(130, 1, 2), (7, 0, 1)],
        montages: &[A, B],
        mindex: &[Some(1), None, Some(0)],
        colors: &[&[color(0.5, 3)], &[color(1.5, 4)]],
    };
    let montage = read(&shape);
    let parts: Vec<_> = montage
        .parts()
        .expect("reads")
        .iter()
        .map(|part| (part.no, part.part_type, part.group))
        .collect();
    assert_eq!(parts, [(130, 1, 2), (7, 0, 1)]);
    assert_eq!(
        montage.montages(),
        Ok(vec![
            MontageRecord {
                kind: A.0,
                id: 0,
                model_color: -1
            },
            MontageRecord {
                kind: B.0,
                id: 1,
                model_color: 0
            },
        ])
    );
    assert_eq!(
        montage.mindex(),
        Ok(vec![
            MindexEntry::Montage(1),
            MindexEntry::Null,
            MindexEntry::Montage(0)
        ])
    );
    assert_eq!(
        montage.colors(),
        Ok(vec![vec![color(0.5, 3)], vec![color(1.5, 4)]])
    );
}

#[rstest]
#[case::below_0(-1, None)]
#[case::the_first(0, Some(vec![color(0.5, 3), color(0.75, 5)]))]
#[case::the_last(1, Some(vec![color(1.5, 4), color(1.75, 6)]))]
#[case::past_color_num(2, None)]
fn the_colour_set_is_the_model_colour_s(
    #[case] model_color: i8,
    #[case] expected: Option<Vec<ColorInfo>>,
) {
    let shape = Shape {
        colors: &[
            &[color(0.5, 3), color(0.75, 5)],
            &[color(1.5, 4), color(1.75, 6)],
        ],
        ..Shape::default()
    };
    assert_eq!(read(&shape).color_set(model_color), Ok(expected));
}

#[test]
fn a_mindex_entry_off_a_montage_is_outside() {
    let mut montage = read(&Shape {
        montages: &[A],
        mindex: &[Some(0), Some(0)],
        ..Shape::default()
    });
    let second = montage.mindex.0.map(|at| at + 4).expect("a mindex");
    montage.data.0[usize::try_from(second).expect("small")..][..4]
        .copy_from_slice(&0x29u32.to_le_bytes());
    assert_eq!(
        montage.mindex(),
        Ok(vec![MindexEntry::Montage(0), MindexEntry::Outside(0x29)])
    );
}

const K: [u8; 32] = [3; 32];

#[rstest]
#[case::no_montage(&[], &[], 0, None)]
#[case::its_own(&[A, B], &[Some(0), Some(1)], 1, Some([1; 32]))]
#[case::wrapped_by_montage_max(&[A, B], &[Some(0), Some(1)], 3, Some([1; 32]))]
#[case::a_null_entry_falls_back_to_the_first(&[A, B], &[Some(1), None], 1, Some([1; 32]))]
#[case::a_null_entry_and_a_null_first(&[A], &[None, None], 1, None)]
#[case::montage_70(&[A, B, (K, 0)], &[Some(0), Some(1), Some(2), None], 70, Some(K))]
fn the_montage_is_picked_through_mindex(
    #[case] montages: &[([u8; 32], i8)],
    #[case] mindex: &[Option<usize>],
    #[case] no: u32,
    #[case] expected: Option<[u8; 32]>,
) {
    let montage = read(&Shape {
        montages,
        mindex,
        ..Shape::default()
    });
    assert_eq!(montage.montage(no).copied(), expected);
}

/// Part 5 of type 1 and part 6 of type 2, for the visible rows.
const TWO_PARTS: &[Part] = &[(5, 1, 0b01), (6, 2, 0b110)];

#[rstest]
#[case::no_montage_set(TWO_PARTS, &[kind(&[])], 0, &[(5, false), (6, false)])]
#[case::one_montage(TWO_PARTS, &[kind(&[(1, 0), (2, 0)])], 1, &[(5, true), (6, false)])]
#[case::a_group_with_one_bit(&[(5, 1, 0b100)], &[kind(&[(1, 2)])], 1, &[(5, true)])]
#[case::a_group_with_several_bits(TWO_PARTS, &[kind(&[(2, 1)])], 1, &[(5, true), (6, true)])]
#[case::a_byte_past_31_wraps(&[(5, 1, 0b10)], &[kind(&[(1, 33)])], 1, &[(5, true)])]
#[case::a_kind_byte_255(&[(5, 1, u32::MAX)], &[kind(&[(1, 255)])], 1, &[(5, false)])]
#[case::a_type_0_part(&[(5, 0, u32::MAX)], &[kind(&[])], 1, &[(5, false)])]
#[case::two_montages_in_union(
    TWO_PARTS,
    &[kind(&[(1, 0), (2, 0)]), kind(&[(1, 1), (2, 1)])],
    0b11,
    &[(5, true), (6, true)]
)]
#[case::a_later_montage_never_clears(
    TWO_PARTS,
    &[kind(&[(1, 0), (2, 1)]), kind(&[(1, 255), (2, 0)])],
    0b11,
    &[(5, true), (6, true)]
)]
fn the_montages_set_draw_their_parts(
    #[case] parts: &[Part],
    #[case] kinds: &[[u8; 32]],
    #[case] bits: u64,
    #[case] expected: &[(u16, bool)],
) {
    let montages: Vec<_> = kinds.iter().map(|kind| (*kind, -1)).collect();
    let mindex: Vec<_> = (0..kinds.len()).map(Some).collect();
    let montage = read(&Shape {
        parts,
        montages: &montages,
        mindex: &mindex,
        ..Shape::default()
    });
    let expected = PartBits(expected.iter().copied().collect::<BTreeMap<_, _>>());
    assert_eq!(montage.visible(MontageBits(bits)), Ok(expected));
}

#[test]
fn a_type_of_32_is_refused() {
    let montage = read(&Shape {
        parts: &[(5, 32, 1)],
        montages: &[A],
        mindex: &[Some(0)],
        ..Shape::default()
    });
    assert_eq!(
        montage.visible(MontageBits(1)),
        Err(Error::Invalid {
            what: "PARTS",
            why: "a type of 32 or more, past the kind bytes"
        })
    );
}

#[rstest]
#[case::set_hides_and_holds(PartsDisp::Set, &[(5, false), (6, true), (7, true)])]
#[case::on_sets_what_it_draws(PartsDisp::On, &[(5, true), (6, true), (7, true)])]
#[case::off_clears_what_it_draws(PartsDisp::Off, &[(5, false), (6, false), (7, false)])]
fn a_montage_writes_the_bits_its_disp_says(
    #[case] disp: PartsDisp,
    #[case] expected: &[(u16, bool)],
) {
    // Part 5's first row has a 255 byte, which only PARTS_SET keeps from its second row; 6 is
    // drawn; 7 is not drawn by its first row and drawn by its second.
    let montage = read(&Shape {
        parts: &[(5, 1, 1), (5, 2, 1), (6, 2, 1), (7, 3, 2), (7, 2, 1)],
        montages: &[(kind(&[(1, 255)]), -1)],
        mindex: &[Some(0)],
        ..Shape::default()
    });
    let mut bits = PartBits::default();
    montage.apply_montage(0, disp, &mut bits).expect("applies");
    assert_eq!(bits.0, expected.iter().copied().collect::<BTreeMap<_, _>>());
}

/// A bit table whose records are `(bits, command)`.
fn table(records: &[(u64, u32)]) -> BitTable {
    BitTable::V2(Tbl2Body {
        head: (),
        records: records
            .iter()
            .map(|&(bit_data, command_type)| CBitTable {
                bit_data,
                command_type,
            })
            .collect(),
    })
}

#[rstest]
#[case::set(0b1100, 0, 0, Ok(0b1010))]
#[case::or(0b1100, 0, 1, Ok(0b1110))]
#[case::cut(0b1100, 0, 2, Ok(0b0100))]
#[case::and(0b1100, 0, 3, Ok(0b1000))]
#[case::another_command(0b1100, 0, 5, Ok(0b1100))]
#[case::the_record_s_command_for_4(0b1100, 1, 4, Ok(0b1110))]
#[case::the_record_s_command_for_minus_1(0b1100, 1, -1, Ok(0b1110))]
#[case::an_index_past_the_table(
    0b1100,
    2,
    1,
    Err(Error::Invalid { what: "rBitTable", why: "an index past the table's records" })
)]
fn a_bit_command_changes_the_montage_bits(
    #[case] start: u64,
    #[case] index: usize,
    #[case] command: i32,
    #[case] expected: Result<u64, Error>,
) {
    let table = table(&[(0b1010, 4), (0b1010, 1)]);
    let changed = MontageBits(start).command(&table, index, command);
    assert_eq!(changed.map(|bits| bits.0), expected);
}

#[test]
fn the_bits_of_a_record_start_from_none() {
    let table = table(&[(1 << 10, 1)]);
    let bits = MontageBits::of(&table, 0, 4).expect("one record");
    assert_eq!(bits.montages().collect::<Vec<_>>(), [10]);
    let unknown = BitTable::Unknown {
        version: 1,
        bytes: Rest(Vec::new()),
    };
    assert_eq!(
        MontageBits::of(&unknown, 0, 4),
        Err(Error::Invalid {
            what: "rBitTable",
            why: "a version with no layout"
        })
    );
}
