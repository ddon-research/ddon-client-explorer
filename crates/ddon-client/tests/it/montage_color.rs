//! A montage's colour sets: the records `COLOR_INFO` holds, and the set `uArmor::setColor` or a
//! `modelType` 9 montage's `applyParts` applies.

use crate::montage_builder;

use ddon_client::montage::Montage;
use ddon_client::montage::color::{
    ColorChoice, ColorInfo, ColorValue, ConstantMember, ItemColor, MaterialColor,
};
use montage_builder::{kind, montage};
use rstest::rstest;

/// The sets of the synthetic montages.
const SETS: u32 = 3;
/// The records in each set.
const MATERIALS: u32 = 2;

/// What a synthetic montage holds of its colour: its `modelType`, its one `MONTAGE`'s
/// `modelColor`, `color_num`, and `montage_num` (0 for a montage `applyParts` cannot pick).
#[derive(Clone, Copy, Debug)]
struct Colored {
    model_type: u32,
    model_color: i8,
    color_num: u32,
    montage_num: u32,
}

/// An ordinary montage with `color_num` sets.
const fn plain(color_num: u32) -> Colored {
    Colored {
        model_type: 0,
        model_color: 0,
        color_num,
        montage_num: 1,
    }
}

/// A `modelType` 9 montage with `color_num` sets whose `MONTAGE` has `model_color`.
const fn own(model_color: i8, color_num: u32) -> Colored {
    Colored {
        model_type: 9,
        model_color,
        color_num,
        montage_num: 1,
    }
}

/// The item's `ModelParts` and `ColorNo`.
const fn item(model_parts: u32, color_no: i32) -> ItemColor {
    ItemColor {
        model_parts,
        color_no,
    }
}

/// The record for material `k` of set `s`: each colour's floats carry `s` and `k`.
fn record(s: u32, k: u32) -> ColorInfo {
    let index = k;
    let (s, k) = (float(s), float(k));
    ColorInfo::new(
        index,
        [s, k, 0.5],
        [s, k, 0.25],
        [[s, k, 1.0, 0.0], [s, k, 2.0, 0.0], [s, k, 3.0, 0.0]],
    )
}

/// A small count as a float.
fn float(value: u32) -> f32 {
    f32::from(u16::try_from(value).unwrap_or(u16::MAX))
}

/// `color_num` sets of `material_num` records each, set after set.
fn records(color_num: u32, material_num: u32) -> Vec<ColorInfo> {
    (0..color_num)
        .flat_map(|s| (0..material_num).map(move |k| record(s, k)))
        .collect()
}

/// The montage `colored` describes, with [`MATERIALS`] records in each set.
fn colored(colored: Colored) -> Montage {
    let mut montage = montage(colored.model_type, &[], &[kind(&[])], &[Some(0)], &[]);
    montage.montages[0].model_color = colored.model_color;
    if colored.montage_num == 0 {
        montage.montages.clear();
    }
    montage.color = records(colored.color_num, MATERIALS);
    montage.color_num = colored.color_num;
    montage.material_num = MATERIALS;
    montage
}

/// The colours set `s` writes to the slots `slots`, by their constant-buffer members.
fn written(s: u32, slots: &[u32]) -> Vec<MaterialColor> {
    let member = |buffer, member| ConstantMember { buffer, member };
    slots
        .iter()
        .map(|&k| {
            let info = record(s, k);
            let value = |target, value: &[f32]| ColorValue {
                target,
                value: value.to_vec(),
            };
            let [mask1, mask2, mask3] = &info.color_mask();
            MaterialColor {
                slot: k,
                values: vec![
                    value(member("$Globals", "fSpecularColor"), &info.specular),
                    value(member("CBMaterial", "fReflectiveColor"), &info.reflective),
                    value(member("CBColorMask", "fColorMaskColor1"), mask1),
                    value(member("CBColorMask", "fColorMaskColor2"), mask2),
                    value(member("CBColorMask", "fColorMaskColor3"), mask3),
                ],
            }
        })
        .collect()
}

/// Which set a choice names, and as what.
#[derive(Debug, PartialEq)]
enum Picked {
    None,
    Set(u32),
    Own(u32),
}

#[rstest]
#[case::a_negative_number(plain(SETS), item(0, -1), 2, Picked::None, &[])]
#[case::the_first_set(plain(SETS), item(0, 0), 2, Picked::Set(0), &[0, 1])]
#[case::the_last_set(plain(SETS), item(0, 2), 2, Picked::Set(2), &[0, 1])]
#[case::one_past_the_sets_wraps(plain(SETS), item(0, 3), 2, Picked::Set(0), &[0, 1])]
#[case::type_9_ignores_the_number(own(1, SETS), item(0, 2), 2, Picked::Own(1), &[0, 1])]
#[case::type_9_ignores_a_negative_number(own(2, SETS), item(0, -1), 2, Picked::Own(2), &[0, 1])]
#[case::type_9_model_color_minus_1_wraps(own(-1, SETS), item(0, 1), 2, Picked::Own(0), &[0, 1])]
#[case::type_9_model_parts_wrap(own(1, SETS), item(1, 0), 2, Picked::Own(1), &[0, 1])]
#[case::type_9_with_no_montage_picked(
    Colored { montage_num: 0, ..own(1, SETS) },
    item(0, 1),
    2,
    Picked::None,
    &[]
)]
#[case::an_index_past_the_materials(plain(SETS), item(0, 1), 1, Picked::Set(1), &[0])]
#[case::a_model_with_no_materials(plain(SETS), item(0, 1), 0, Picked::Set(1), &[])]
#[case::no_sets(plain(0), item(0, 1), 2, Picked::None, &[])]
#[case::type_9_with_no_sets(own(1, 0), item(0, 1), 2, Picked::None, &[])]
fn the_item_s_number_picks_a_set(
    #[case] sets: Colored,
    #[case] item: ItemColor,
    #[case] material_count: usize,
    #[case] picked: Picked,
    #[case] slots: &[u32],
) {
    let montage = colored(sets);
    let expected = match picked {
        Picked::None => ColorChoice::None,
        Picked::Set(set) => ColorChoice::Set {
            set,
            values: written(set, slots),
        },
        Picked::Own(set) => ColorChoice::Own {
            set,
            values: written(set, slots),
        },
    };
    assert_eq!(montage.color_set(item, material_count), expected);
}

#[rstest]
#[case::its_own(own(5, SETS), Some(5))]
#[case::minus_1(own(-1, SETS), Some(-1))]
#[case::no_montage_picked(Colored { montage_num: 0, ..own(5, SETS) }, None)]
fn the_model_color_is_the_picked_montage_s(#[case] sets: Colored, #[case] expected: Option<i8>) {
    assert_eq!(colored(sets).model_color(0), expected);
}

#[rstest]
#[case::no_sets(0, MATERIALS, 0)]
#[case::no_materials(SETS, 0, 0)]
#[case::one_set(1, MATERIALS, 1)]
#[case::many_sets(SETS, MATERIALS, 3)]
fn the_records_read_by_set(
    #[case] color_num: u32,
    #[case] material_num: u32,
    #[case] expected_sets: u32,
) {
    let mut montage = colored(plain(color_num));
    montage.material_num = material_num;
    montage.color = records(color_num, material_num);
    let expected: Vec<Vec<ColorInfo>> = (0..expected_sets)
        .map(|s| (0..material_num).map(|k| record(s, k)).collect())
        .collect();
    let sets: Vec<Vec<ColorInfo>> = montage.colors().into_iter().map(<[_]>::to_vec).collect();
    assert_eq!(sets, expected);
}
