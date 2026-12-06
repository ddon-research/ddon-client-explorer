//! The constants a character edit writes into a material, by the model's part and the
//! material's id: each colour field's palette row, the skin's blend rate, the wrinkle and
//! muscle values; no row for an index below 0 or past the palette; a palette of another version
//! refused.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::Error;
use ddon_client::character_edit::colors::{
    EditPalettes, EditPart, PALETTE_VERSION, Palette, PaletteRow, edit_constants,
};
use ddon_client::character_edit::{EditColors, EditValue, EditValues, VALUE_NAMES};
use ddon_client::core::Rest;
use ddon_client::tbl2::types::{Bool, F32, Tbl2Body};
use ddon_client::tbl2::{CCharacterEditColorDef, CharacterEditColorDef};
use rstest::rstest;

/// A palette record of colour `color`.
fn record(color: [f32; 4]) -> CCharacterEditColorDef {
    CCharacterEditColorDef {
        icon_no: 0,
        release_version: 0,
        flag: 0,
        use_: Bool(false),
        color_x: F32(color[0]),
        color_y: F32(color[1]),
        color_z: F32(color[2]),
        color_w: F32(color[3]),
        r32: 0,
        g32: 0,
        b32: 0,
        a32: 0,
    }
}

/// A palette of rows `base + 0`, `base + 1`, `base + 2` in every channel but `w`, which is 1.
fn palette(base: f32) -> CharacterEditColorDef {
    CharacterEditColorDef::V34(Tbl2Body {
        head: (),
        records: (0u8..3)
            .map(|row| {
                let value = base + f32::from(row);
                record([value, value, value, 1.0])
            })
            .collect(),
    })
}

/// Skin rows 10-12, hair rows 20-22, makeup rows 30-32.
fn palettes() -> EditPalettes {
    EditPalettes::new(&palette(10.0), &palette(20.0), &palette(30.0)).expect("the palettes read")
}

/// Colours that pick row 0 of skin, 1 of hair, 2 of beard, 0 of eyebrow, 1 of the right eye,
/// 2 of the left eye and 0 of makeup.
fn colors() -> EditColors {
    EditColors {
        skin: 0,
        hair: 1,
        beard: 2,
        eyebrow: 0,
        r_eye: 1,
        l_eye: 2,
        makeup: 0,
        ..EditColors::default()
    }
}

/// Every slider at 0 to 0 but `mWrinkle` and `mMuscle` at 0.5 and their two ranges 0 to 2.
fn values() -> EditValues {
    let mut values = EditValues::default();
    for (name, value) in VALUE_NAMES.iter().zip(values.0.iter_mut()) {
        *value = match *name {
            "mWrinkle" | "mMuscle" => EditValue {
                value: F32(0.5),
                ..EditValue::default()
            },
            "mWrinkleAlbedoBlendRate"
            | "mWrinkleDetailNormalPower"
            | "mMuscleAlbedoBlendRate"
            | "mMuscleDetailNormalPower" => EditValue {
                min: F32(0.0),
                max: F32(2.0),
                ..EditValue::default()
            },
            _ => EditValue::default(),
        };
    }
    values
}

/// Each constant as `<buffer>.<member>`, its field and its values.
fn written(colors: &EditColors, part: EditPart, id: u16) -> Vec<(String, &'static str, Vec<f32>)> {
    edit_constants(colors, &values(), &palettes(), part, id)
        .into_iter()
        .map(|constant| {
            let target = constant.value.target;
            (
                format!("{}.{}", target.buffer, target.member),
                constant.field,
                constant.value.value,
            )
        })
        .collect()
}

/// `(constant, field, values)` rows.
fn rows(rows: Vec<(&str, &'static str, Vec<f32>)>) -> Vec<(String, &'static str, Vec<f32>)> {
    rows.into_iter()
        .map(|(name, field, value)| (name.to_owned(), field, value))
        .collect()
}

/// The skin blend rate of row `value`: `0.5 · (1 − value)`.
const fn rate(value: f32) -> f32 {
    0.5 * (1.0 - value)
}

#[rstest]
#[case::body_3_skin_and_wrinkle(EditPart::Body, 3, vec![
    ("$Globals.fAlbedoBlendColor", "mColorSkin", vec![10.0, 10.0, 10.0, 1.0]),
    ("CBBurnCommon.fBAlbedoBlendRate", "mColorSkin", vec![rate(10.0)]),
    ("CBBurnCommon.fBAlbedoBlendRate2", "mWrinkle", vec![1.0]),
    ("$Globals.fDetailNormalPower", "mWrinkle", vec![1.0]),
])]
#[case::body_4_skin_and_muscle(EditPart::Body, 4, vec![
    ("$Globals.fAlbedoBlendColor", "mColorSkin", vec![10.0, 10.0, 10.0, 1.0]),
    ("CBBurnCommon.fBAlbedoBlendRate", "mColorSkin", vec![rate(10.0)]),
    ("CBBurnCommon.fBAlbedoBlendRate2", "mMuscle", vec![1.0]),
    ("$Globals.fDetailNormalPower", "mMuscle", vec![1.0]),
])]
#[case::body_7_skin(EditPart::Body, 7, vec![("$Globals.fAlbedoColor", "mColorSkin", vec![10.0, 10.0, 10.0])])]
#[case::body_5_eyebrow(EditPart::Body, 5, vec![("$Globals.fAlbedoColor", "mColorEyebrow", vec![20.0, 20.0, 20.0])])]
#[case::body_6_eyebrow(EditPart::Body, 6, vec![("$Globals.fAlbedoColor", "mColorEyebrow", vec![20.0, 20.0, 20.0])])]
#[case::body_1_right_eye(EditPart::Body, 1, vec![("$Globals.fAlbedoColor", "mColorREye", vec![31.0, 31.0, 31.0])])]
#[case::body_2_left_eye(EditPart::Body, 2, vec![("$Globals.fAlbedoColor", "mColorLEye", vec![32.0, 32.0, 32.0])])]
#[case::hair_5(EditPart::Hair, 5, vec![("$Globals.fAlbedoColor", "mColorHair", vec![21.0, 21.0, 21.0])])]
#[case::beard_5(EditPart::Beard, 5, vec![("$Globals.fAlbedoColor", "mColorBeard", vec![22.0, 22.0, 22.0])])]
#[case::makeup_10(EditPart::Makeup, 10, vec![
    ("$Globals.fAlbedoColor", "mColorMakeup", vec![30.0, 30.0, 30.0]),
    ("$Globals.fAlbedoBlendColor", "mColorSkin", vec![10.0, 10.0, 10.0, 1.0]),
])]
#[case::body_0_takes_none(EditPart::Body, 0, vec![])]
#[case::hair_3_takes_none(EditPart::Hair, 3, vec![])]
#[case::makeup_5_takes_none(EditPart::Makeup, 5, vec![])]
fn each_part_and_id_takes_its_fields_constants(
    #[case] part: EditPart,
    #[case] id: u16,
    #[case] expected: Vec<(&str, &'static str, Vec<f32>)>,
) {
    assert_eq!(written(&colors(), part, id), rows(expected));
}

#[rstest]
#[case::skin(Palette::Skin, [2, 1, 2, 0, 1, 2, 0])]
#[case::hair(Palette::Hair, [0, 2, 2, 2, 1, 2, 0])]
#[case::makeup(Palette::Makeup, [0, 1, 2, 0, 2, 2, 2])]
fn a_palette_s_row_moves_the_fields_that_index_it(
    #[case] palette: Palette,
    #[case] fields: [i32; 7],
) {
    let moved = colors().with_row(palette, 2);
    let found = [
        moved.skin,
        moved.hair,
        moved.beard,
        moved.eyebrow,
        moved.r_eye,
        moved.l_eye,
        moved.makeup,
    ];
    assert_eq!(found, fields);
    assert_eq!(palettes().rows(palette).len(), 3);
    assert!(Palette::ALL.contains(&palette));
}

#[rstest]
#[case::below_0(-1, None)]
#[case::the_first(0, Some(10.0))]
#[case::the_last(2, Some(12.0))]
#[case::one_past(3, None)]
fn an_index_picks_its_row_or_none(#[case] index: i32, #[case] value: Option<f32>) {
    let colors = EditColors {
        skin: index,
        ..colors()
    };
    let constants = edit_constants(&colors, &values(), &palettes(), EditPart::Body, 7);
    let found: Vec<(Option<PaletteRow>, Vec<f32>)> = constants
        .into_iter()
        .map(|constant| (constant.row, constant.value.value))
        .collect();
    let expected: Vec<(Option<PaletteRow>, Vec<f32>)> = value
        .into_iter()
        .map(|value| {
            let row = usize::try_from(index).expect("a row");
            (
                Some(PaletteRow {
                    palette: Palette::Skin,
                    row,
                }),
                vec![value; 3],
            )
        })
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn the_wrinkle_values_are_written_without_a_skin_row() {
    let colors = EditColors {
        skin: -1,
        ..colors()
    };
    assert_eq!(
        written(&colors, EditPart::Body, 3),
        rows(vec![
            ("CBBurnCommon.fBAlbedoBlendRate2", "mWrinkle", vec![1.0]),
            ("$Globals.fDetailNormalPower", "mWrinkle", vec![1.0]),
        ])
    );
}

/// A palette of a version with no layout here.
fn unknown() -> CharacterEditColorDef {
    CharacterEditColorDef::Unknown {
        version: 33,
        bytes: Rest(Vec::new()),
    }
}

#[rstest]
#[case::skin(0)]
#[case::hair(1)]
#[case::makeup(2)]
fn a_palette_of_another_version_is_refused(#[case] which: usize) {
    let mut three = [palette(0.0), palette(0.0), palette(0.0)];
    three[which] = unknown();
    let [skin, hair, makeup] = &three;
    let refused: Result<EditPalettes, Error> = EditPalettes::new(skin, hair, makeup);
    assert_eq!(refused, Err(PALETTE_VERSION));
}
