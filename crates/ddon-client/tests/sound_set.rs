//! rSoundDirectionalSet and rSoundCurveSet: their lists, curves, references and elements
//! round-trip in both layouts, a list names its curve by index, -1 crosses as a null pointer,
//! elements or curves of another number than their counts are refused, and a malformed file is
//! refused in each layout.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, RelOffset, Resource, Rest, VersionStatus};
use ddon_client::sound_set::{
    CURVE_COUNT, Curve, CurveElement, CurveList, CurveSet, DirectionalCurve, DirectionalElement,
    DirectionalList, DirectionalSet, ELEMENT_COUNT, SoundCurveSet, SoundDirectionalSet,
};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

/// A directional set whose curves each hold one element, with `elements` elements after them.
fn directional(
    lists: &[Option<u32>],
    curves: &[Option<u32>],
    elements: usize,
) -> SoundDirectionalSet {
    SoundDirectionalSet::V2(DirectionalSet {
        lists: lists
            .iter()
            .zip(0..)
            .map(|(curve, id)| DirectionalList {
                id,
                padding: 0,
                curve: *curve,
            })
            .collect(),
        curves: curves
            .iter()
            .map(|elements| DirectionalCurve {
                element_num: 1,
                zero_radian_value: 1.0,
                pi_radian_value: 0.5,
                padding: 0,
                element_data: RelOffset(*elements),
            })
            .collect(),
        elements: (0..elements)
            .map(|at| DirectionalElement {
                angle: 0.25 * f32::from(u8::try_from(at).expect("a few")),
                value: 0.5,
            })
            .collect(),
    })
}

/// A curve set with a curve of `elements[i]` elements for each reference.
fn curve_set(lists: usize, refs: &[Option<u32>], elements: &[usize]) -> SoundCurveSet {
    SoundCurveSet::V2(CurveSet {
        lists: (0..lists)
            .map(|_| CurveList {
                id: -1,
                volume_curve: 0,
                effect_send_curve: -1,
                lfe_curve: 2,
            })
            .collect(),
        curve_refs: refs.iter().copied().map(RelOffset).collect(),
        curves: elements
            .iter()
            .map(|elements| Curve {
                max_distance: 30.0,
                zero_dist_value: 1.0,
                max_dist_value: 0.0,
                elements: vec![
                    CurveElement {
                        distance: 0.5,
                        value: 0.75,
                    };
                    *elements
                ],
            })
            .collect(),
    })
}

#[rstest]
#[case::no_record(directional(&[], &[], 0))]
#[case::one_of_each(directional(&[Some(0)], &[Some(0)], 1))]
#[case::a_curve_without_elements(directional(&[Some(0)], &[None], 0))]
#[case::many(directional(&[Some(1), None, Some(0)], &[Some(8), None, Some(0)], 2))]
fn a_directional_set_round_trips_in_both_layouts(#[case] model: SoundDirectionalSet) {
    let pc = round_trip(&model);
    let fields = match &model {
        SoundDirectionalSet::V2(fields) => Some(fields),
        SoundDirectionalSet::Unknown { .. } => None,
    }
    .expect("version 2");
    let (lists, curves) = (fields.lists.len(), fields.curves.len());
    let rest = 8 * fields.elements.len();
    assert_eq!(pc.len(), 0x10 + 12 * lists + 20 * curves + rest);
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert_eq!(ps4.len(), 0x10 + 16 * lists + 24 * curves + rest);
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[rstest]
#[case::no_record(curve_set(0, &[], &[]))]
#[case::lists_only(curve_set(3, &[], &[]))]
#[case::one_of_each(curve_set(1, &[Some(0)], &[1]))]
#[case::a_curve_without_elements(curve_set(1, &[Some(0)], &[0]))]
#[case::many(curve_set(2, &[Some(0), Some(24), Some(48)], &[1, 1, 3]))]
fn a_curve_set_round_trips_in_both_layouts(#[case] model: SoundCurveSet) {
    let pc = round_trip(&model);
    let fields = match &model {
        SoundCurveSet::V2(fields) => Some(fields),
        SoundCurveSet::Unknown { .. } => None,
    }
    .expect("version 2");
    let (lists, refs) = (fields.lists.len(), fields.curve_refs.len());
    let rest: usize = fields
        .curves
        .iter()
        .map(|c| 16 + 8 * c.elements.len())
        .sum();
    assert_eq!(pc.len(), 0x10 + 8 * lists + 4 * refs + rest);
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert_eq!(ps4.len(), 0x10 + 8 * lists + 8 * refs + rest);
}

#[test]
fn a_list_points_to_its_curve_and_minus_one_is_none() {
    let model = directional(&[Some(1), None], &[None, Some(4)], 1);
    let pc = model.write(Layout::Pc).expect("writes");
    assert_eq!(
        [0x8, 0xc, 0x18, 0x24, 0x38, 0x4c].map(|at| word(&pc, at)),
        [2, 2, 0x3c, 0xffff_ffff, 0xffff_ffff, 0x54]
    );
    let ps4 = model.write(Layout::Ps4).expect("widens");
    assert_eq!(
        [0x18, 0x1c, 0x28, 0x2c, 0x40, 0x44].map(|at| word(&ps4, at)),
        [0x48, 0, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff]
    );
}

#[rstest]
#[case::an_earlier_version(1)]
#[case::a_later_version(3)]
fn another_version_reads_and_writes_back_as_bytes(#[case] version: u32) {
    let (read, bytes) = with_version(&directional(&[None], &[], 0), version);
    let read = read.expect("reads");
    assert_eq!(
        read.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(version)
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
    let (read, bytes) = with_version(&curve_set(1, &[], &[]), version);
    let read = read.expect("reads");
    assert_eq!(
        read,
        SoundCurveSet::Unknown {
            version,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes));
}

const NO_CURVE: Error = Error::Invalid {
    what: "mpCurve",
    why: "it points to no DirectionalCurve",
};

#[rstest]
#[case::a_curve_inside_a_curve(|b: Vec<u8>| set_word(b, 0x18, 0x2a), NO_CURVE)]
#[case::a_curve_past_the_curves(|b: Vec<u8>| set_word(b, 0x18, 0x30), NO_CURVE)]
#[case::a_curve_before_the_curves(|b: Vec<u8>| set_word(b, 0x18, 0), NO_CURVE)]
#[case::elements_outside_the_file(
    |b: Vec<u8>| set_word(b, 0x2c, 0x100),
    Error::Invalid { what: "mpElementData", why: "it does not point into the data after the tables" }
)]
fn a_malformed_pc_directional_set_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = directional(&[Some(0)], &[Some(0)], 1)
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(
        SoundDirectionalSet::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[rstest]
#[case::one_element_short(directional(&[Some(0)], &[Some(0), Some(0)], 1))]
#[case::one_element_over(directional(&[Some(0)], &[Some(0)], 2))]
#[case::an_element_for_a_curve_without_elements(directional(&[Some(0)], &[None], 1))]
fn directional_elements_of_another_number_than_the_curves_give_are_not_written(
    #[case] model: SoundDirectionalSet,
) {
    assert_eq!(model.write(Layout::Pc), Err(ELEMENT_COUNT));
}

#[rstest]
#[case::an_element_short(|b: Vec<u8>| b[..b.len() - 8].to_vec(), Error::Truncated { what: "rSoundDirectionalSet", at: 0 })]
#[case::an_element_over(|b: Vec<u8>| [b, vec![0; 8]].concat(), Error::Trailing { at: 0x38, count: 8 })]
#[case::one_more_element_counted(|b: Vec<u8>| set_word(b, 0x1c, 2), Error::Truncated { what: "rSoundDirectionalSet", at: 0 })]
#[case::a_curve_without_elements(|b: Vec<u8>| set_word(b, 0x2c, u32::MAX), Error::Trailing { at: 0x30, count: 8 })]
fn a_directional_element_region_of_another_length_than_its_counts_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = directional(&[Some(0)], &[Some(0)], 1)
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(
        SoundDirectionalSet::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[rstest]
#[case::a_curve_short(curve_set(0, &[Some(0), Some(24)], &[1]))]
#[case::a_curve_over(curve_set(0, &[Some(0)], &[1, 1]))]
fn curves_of_another_number_than_the_references_are_refused(#[case] model: SoundCurveSet) {
    assert_eq!(model.write(Layout::Pc), Err(CURVE_COUNT));
}

#[rstest]
#[case::an_element_short(|b: Vec<u8>| b[..b.len() - 8].to_vec(), Error::Truncated { what: "rSoundCurveSet", at: 0 })]
#[case::an_element_over(|b: Vec<u8>| [b, vec![0; 8]].concat(), Error::Trailing { at: 0x2c, count: 8 })]
#[case::one_more_element_counted(|b: Vec<u8>| set_word(b, 0x14, 2), Error::Truncated { what: "rSoundCurveSet", at: 0 })]
fn a_curve_region_of_another_length_than_its_counts_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = curve_set(0, &[Some(0)], &[1])
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(
        SoundCurveSet::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[test]
fn a_curve_the_set_does_not_hold_is_refused() {
    let model = directional(&[Some(1)], &[None], 0);
    assert_eq!(model.write(Layout::Pc), Err(NO_CURVE));
}

#[rstest]
#[case::a_reference_outside_the_file(
    |b: Vec<u8>| set_word(b, 0x18, 0x100),
    Error::Invalid { what: "the PS4 translation", why: "an offset to no record and not into the rest" }
)]
#[case::a_reference_s_high_half(
    |b: Vec<u8>| set_word(b, 0x1c, 1),
    Error::Invalid { what: "the PS4 translation", why: "an offset to no record and not into the rest" }
)]
#[case::more_references_than_the_file_holds(
    |b: Vec<u8>| set_word(b, 0xc, 9),
    Error::Invalid { what: "the records", why: "it runs past the image's end" }
)]
#[case::another_magic(
    |b: Vec<u8>| set_word(b, 0, 0),
    Error::Invalid { what: "the PS4 translation", why: "no SCSR magic of version 2" }
)]
fn a_malformed_ps4_curve_set_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = curve_set(1, &[Some(0)], &[1])
        .write(Layout::Ps4)
        .expect("widens");
    assert_eq!(
        SoundCurveSet::read(&spoil(bytes), Layout::Ps4),
        Err(expected)
    );
}

#[rstest]
#[case::an_empty_offset_s_high_half(
    |b: Vec<u8>| set_word(b, 0x1c, 0),
    Error::Invalid { what: "the PS4 translation", why: "an offset to no record and not into the rest" }
)]
#[case::a_curve_inside_a_curve(
    |b: Vec<u8>| set_word(set_word(b, 0x18, 0x24), 0x1c, 0),
    Error::Invalid { what: "the PS4 translation", why: "an offset to no record and not into the rest" }
)]
fn a_malformed_ps4_directional_set_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = directional(&[None], &[None], 0)
        .write(Layout::Ps4)
        .expect("widens");
    assert_eq!(
        SoundDirectionalSet::read(&spoil(bytes), Layout::Ps4),
        Err(expected)
    );
}

#[test]
fn the_field_tables_are_the_pc_layouts_with_each_member_s_offset() {
    let rows = SoundDirectionalSet::field_table(Layout::Pc);
    let at = |record, name| {
        let row = row(&rows, record, name);
        (row.kind, row.offset, row.width, row.member_offset)
    };
    assert_eq!(at("NATIVE_FILE_HEADER", "CurveNum").1, Some(0xc));
    assert_eq!(
        at("DirectionalCurve", "mpElementData"),
        ("u32", Some(0x10), Some(4), Some(0x10))
    );
    let rows = SoundCurveSet::field_table(Layout::Pc);
    assert_eq!(row(&rows, "List", "mLFECurve").offset, Some(6));
}
