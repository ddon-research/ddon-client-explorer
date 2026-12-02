//! A montage's colour sets, read from the data [`Montage`] keeps, and the set an item's colour
//! number picks.
//!
//! `COLOR_INFO` comes from `rDDOModelMontage.h`: `MtVector3 specular` at 0, `MtVector3
//! reflective` at 0x10, `MtVector4 colormask1..3` at 0x20, 0x30 and 0x40, `u32 index` at 0x50
//! and `u32 padding[3]` at 0x54, 0x60 bytes. `color` holds `color_num` sets of `material_num`
//! records each, set after set.
//!
//! - `rDDOModelMontage::applyColor(no, compel)` does nothing when `color_num` is 0, or when the
//!   montage's `modelType` is 9 and `compel` is not set. Otherwise it takes the set
//!   `no % color_num` (unsigned): `color[material_num * (no % color_num)]`, the colour number
//!   0-based and wrapping past `color_num`.
//! - `uArmor::setColor(colorPatern)` does nothing when the number is below 0 and otherwise
//!   calls `applyColor(colorPatern, false)`, so a `modelType` 9 montage keeps its own colour.
//! - `rDDOModelMontage::applyParts`, on a `modelType` 9 montage, calls
//!   `applyColor((u32)(s32)modelColor, true)` with the `MONTAGE` it picked: a `modelColor` of
//!   −1 becomes `0xffffffff % color_num`.
//! - `rDDOModelMontage::applyCoreColor` walks the set's `material_num` records. Each record's
//!   `index` is the model's material slot (`uBaseModel::getMaterial`); a slot at or past the
//!   model's material count is skipped. The record's `specular` goes to
//!   `$Globals.fSpecularColor`, `reflective` to `CBMaterial.fReflectiveColor` and
//!   `colormask1..3` to `CBColorMask.fColorMaskColor1..3`.

use super::Montage;
use super::parts::widen;
use crate::Error;

/// `sizeof(COLOR_INFO)`.
const COLOR_INFO_SIZE: usize = 0x60;
/// `MONTAGE::modelColor`'s offset in a `MONTAGE`.
const MODEL_COLOR: usize = 0x24;
/// The `modelType` whose montage applies its own colour.
const OWN_COLOR_TYPE: u32 = 9;

/// `rDDOModelMontage::COLOR_INFO`: one material's colours in a set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorInfo {
    /// `index`: the model's material slot the colours go to.
    pub index: u32,
    /// `specular`'s `x`, `y` and `z`.
    pub specular: [f32; 3],
    /// `reflective`'s `x`, `y` and `z`.
    pub reflective: [f32; 3],
    /// `colormask1`, `colormask2` and `colormask3`.
    pub color_mask: [[f32; 4]; 3],
}

/// A constant-buffer member a colour is written to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ConstantMember {
    /// The constant buffer, by its shader name.
    pub buffer: &'static str,
    /// The member, by its shader name.
    pub member: &'static str,
}

/// Where `specular` goes.
pub const SPECULAR: ConstantMember = ConstantMember {
    buffer: "$Globals",
    member: "fSpecularColor",
};
/// Where `reflective` goes.
pub const REFLECTIVE: ConstantMember = ConstantMember {
    buffer: "CBMaterial",
    member: "fReflectiveColor",
};
/// Where `colormask1..3` go.
pub const COLOR_MASK: [ConstantMember; 3] = [
    ConstantMember {
        buffer: "CBColorMask",
        member: "fColorMaskColor1",
    },
    ConstantMember {
        buffer: "CBColorMask",
        member: "fColorMaskColor2",
    },
    ConstantMember {
        buffer: "CBColorMask",
        member: "fColorMaskColor3",
    },
];

/// One colour and the member it is written to.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorValue {
    pub target: ConstantMember,
    /// The floats written from the member's start.
    pub value: Vec<f32>,
}

/// The colours a set writes to one of the model's materials, in the order `applyCoreColor`
/// writes them: specular, reflective, colormask1..3.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialColor {
    /// The model's material slot.
    pub slot: u32,
    pub values: Vec<ColorValue>,
}

/// The item's numbers that pick a montage and its colour set (`rProtectorParam`'s
/// `mModelParts` and `mColorNo`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemColor {
    /// The `ModelParts` that picks the montage `applyParts` applies.
    pub model_parts: u32,
    /// The colour number `uArmor::setColor` applies; below 0 for none.
    pub color_no: i32,
}

/// The colour set a montage applies to a model.
#[derive(Clone, Debug, PartialEq)]
pub enum ColorChoice {
    /// No set: the colour number is below 0, the montage has no sets, or a `modelType` 9
    /// montage picks no `MONTAGE`.
    None,
    /// The set the item's colour number picks.
    Set {
        set: u32,
        values: Vec<MaterialColor>,
    },
    /// The set a `modelType` 9 montage's `MONTAGE::modelColor` picks, whatever the item's
    /// colour number.
    Own {
        set: u32,
        values: Vec<MaterialColor>,
    },
}

impl ColorInfo {
    /// The colours in the order `applyCoreColor` writes them.
    fn values(&self) -> Vec<ColorValue> {
        let mut values = vec![
            ColorValue {
                target: SPECULAR,
                value: self.specular.to_vec(),
            },
            ColorValue {
                target: REFLECTIVE,
                value: self.reflective.to_vec(),
            },
        ];
        values.extend(
            COLOR_MASK
                .iter()
                .zip(&self.color_mask)
                .map(|(&target, mask)| ColorValue {
                    target,
                    value: mask.to_vec(),
                }),
        );
        values
    }
}

impl Montage {
    /// `COLOR_INFO`, by set: `color_num` sets of `material_num` records from the `color`
    /// offset. Empty when either count is 0.
    pub fn colors(&self) -> Result<Vec<Vec<ColorInfo>>, Error> {
        let sets = widen(self.color_num);
        let per_set = widen(self.material_num);
        if sets == 0 || per_set == 0 {
            return Ok(Vec::new());
        }
        let start = self.color.0.map(widen).ok_or(Error::Invalid {
            what: "color",
            why: "a null pointer with color_num and material_num above 0",
        })?;
        let len = sets
            .checked_mul(per_set)
            .and_then(|count| count.checked_mul(COLOR_INFO_SIZE))
            .ok_or(Error::Overflow { what: "COLOR_INFO" })?;
        let bytes = self.bytes_at(start, len).ok_or(Error::Truncated {
            what: "COLOR_INFO",
            at: start,
        })?;
        let records: Vec<ColorInfo> = bytes
            .as_chunks::<COLOR_INFO_SIZE>()
            .0
            .iter()
            .map(color_info)
            .collect();
        Ok(records.chunks(per_set).map(<[ColorInfo]>::to_vec).collect())
    }

    /// The set `uArmor::setColor` and `applyParts` apply to a model of `material_count`
    /// materials for `item`, with each record whose slot the model has.
    pub fn color_set(&self, item: ItemColor, material_count: usize) -> Result<ColorChoice, Error> {
        if self.color_num == 0 {
            return Ok(ColorChoice::None);
        }
        let own = self.model_type == OWN_COLOR_TYPE;
        let number = if own {
            let Some(model_color) = self.model_color(item.model_parts) else {
                return Ok(ColorChoice::None);
            };
            i32::from(model_color).cast_unsigned()
        } else {
            let Ok(number) = u32::try_from(item.color_no) else {
                return Ok(ColorChoice::None);
            };
            number
        };
        let set = number % self.color_num;
        let values = self.colors()?.get(widen(set)).map_or_default(|records| {
            records
                .iter()
                .filter(|record| widen(record.index) < material_count)
                .map(|record| MaterialColor {
                    slot: record.index,
                    values: record.values(),
                })
                .collect()
        });
        Ok(if own {
            ColorChoice::Own { set, values }
        } else {
            ColorChoice::Set { set, values }
        })
    }

    /// `MONTAGE::modelColor` of the montage `applyParts` picks for `model_parts`, `None` when
    /// it picks none.
    pub fn model_color(&self, model_parts: u32) -> Option<i8> {
        let at = self.montage_at(model_parts)?.checked_add(MODEL_COLOR)?;
        let byte = self.bytes_at(at, 1)?;
        Some(i8::from_le_bytes([byte[0]]))
    }
}

/// A `COLOR_INFO` record's fields.
fn color_info(record: &[u8; COLOR_INFO_SIZE]) -> ColorInfo {
    let float = |at: usize| {
        f32::from_le_bytes([record[at], record[at + 1], record[at + 2], record[at + 3]])
    };
    let vector = |at: usize| [float(at), float(at + 4), float(at + 8), float(at + 12)];
    let three = |at: usize| [float(at), float(at + 4), float(at + 8)];
    ColorInfo {
        index: u32::from_le_bytes([record[0x50], record[0x51], record[0x52], record[0x53]]),
        specular: three(0),
        reflective: three(0x10),
        color_mask: [vector(0x20), vector(0x30), vector(0x40)],
    }
}
