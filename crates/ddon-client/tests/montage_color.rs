//! A montage's colour sets: the records `COLOR_INFO` holds, and the set `uArmor::setColor` or a
//! `modelType` 9 montage's `applyParts` applies.

mod montage_builder;

use ddon_client::Error;
use ddon_client::core::RelOffset;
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
/// Where the synthetic montage's one `MONTAGE` starts in the data: after one `mindex` entry.
const MONTAGE_AT: usize = 4;
/// Where its colour sets start: after the `MONTAGE`.
const COLOR_AT: u32 = 0x2c;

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
    ColorInfo {
        index,
        specular: [s, k, 0.5],
        reflective: [s, k, 0.25],
        color_mask: [[s, k, 1.0, 0.0], [s, k, 2.0, 0.0], [s, k, 3.0, 0.0]],
    }
}

/// A small count as a float.
fn float(value: u32) -> f32 {
    f32::from(u16::try_from(value).unwrap_or(u16::MAX))
}

/// A record's bytes as the PC files lay out `COLOR_INFO`.
fn record_bytes(info: &ColorInfo) -> Vec<u8> {
    let mut bytes = Vec::new();
    for (vector, w) in [(info.specular, 0.0_f32), (info.reflective, 0.0)] {
        bytes.extend(vector.iter().chain([&w]).flat_map(|x| x.to_le_bytes()));
    }
    for mask in &info.color_mask {
        bytes.extend(mask.iter().flat_map(|x| x.to_le_bytes()));
    }
    bytes.extend(info.index.to_le_bytes());
    bytes.extend([0xcd; 12]);
    bytes
}

/// The montage `colored` describes, with [`MATERIALS`] records in each set.
fn colored(colored: Colored) -> Montage {
    let mut montage = montage(colored.model_type, &[], &[kind(&[])], &[Some(0)], &[]);
    montage.data.0[MONTAGE_AT + 0x24] = colored.model_color.to_le_bytes()[0];
    for s in 0..colored.color_num {
        for k in 0..MATERIALS {
            montage.data.0.extend(record_bytes(&record(s, k)));
        }
    }
    montage.color = RelOffset(Some(COLOR_AT));
    montage.color_num = colored.color_num;
    montage.material_num = MATERIALS;
    montage.montage_num = colored.montage_num;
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
            let [mask1, mask2, mask3] = &info.color_mask;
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
    assert_eq!(montage.color_set(item, material_count), Ok(expected));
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
    let expected: Vec<Vec<ColorInfo>> = (0..expected_sets)
        .map(|s| (0..MATERIALS).map(|k| record(s, k)).collect())
        .collect();
    assert_eq!(montage.colors(), Ok(expected));
}

#[rstest]
#[case::a_null_color_pointer(
    |m: &mut Montage| m.color = RelOffset(None),
    Error::Invalid { what: "color", why: "a null pointer with color_num and material_num above 0" }
)]
#[case::sets_past_the_data(
    |m: &mut Montage| m.color_num = 1000,
    Error::Truncated { what: "COLOR_INFO", at: 0x2c }
)]
fn a_color_table_past_the_data_is_refused(
    #[case] spoil: fn(&mut Montage),
    #[case] expected: Error,
) {
    let mut montage = colored(plain(SETS));
    spoil(&mut montage);
    assert_eq!(montage.colors(), Err(expected.clone()));
    assert_eq!(montage.color_set(item(0, 0), 2), Err(expected));
}
