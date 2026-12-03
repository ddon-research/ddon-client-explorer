//! The constants a character edit writes into its models' materials.
//!
//! `cpCharacterEdit::calcMaterial` takes each of the seven colour fields of `cEditParam` as a
//! row of one of the three palettes `character_edit_common` holds (`rCharacterEditColorDef`:
//! skin, hair and makeup). `rTbl2<cCharacterEditColorDef>::getData` gives no row for an index
//! below 0 or at or past the row count, and then nothing is written; `mUse` is not read. The
//! row's `mColor` goes to named constants of each material whose `MATERIAL_INFO.id` matches,
//! by the model the material is in:
//!
//! | Model | `id` | Field (palette) | Constants |
//! |---|---|---|---|
//! | body | 3, 4 | `mColorSkin` (skin) | `$Globals.fAlbedoBlendColor` ← xyzw, `CBBurnCommon.fBAlbedoBlendRate` ← `0.5 · (1 − (x + y + z) / 3)` |
//! | body | 7 | `mColorSkin` (skin) | `$Globals.fAlbedoColor` ← xyz |
//! | body | 5, 6 | `mColorEyebrow` (hair) | `$Globals.fAlbedoColor` ← xyz |
//! | body | 1 | `mColorREye` (makeup) | `$Globals.fAlbedoColor` ← xyz |
//! | body | 2 | `mColorLEye` (makeup) | `$Globals.fAlbedoColor` ← xyz |
//! | hair | 5 | `mColorHair` (hair) | `$Globals.fAlbedoColor` ← xyz |
//! | beard | 5 | `mColorBeard` (hair) | `$Globals.fAlbedoColor` ← xyz |
//! | makeup | 10 | `mColorMakeup` (makeup) | `$Globals.fAlbedoColor` ← xyz |
//! | makeup | 10 | `mColorSkin` (skin) | `$Globals.fAlbedoBlendColor` ← xyzw |
//!
//! The body's id 3 materials also take `CBBurnCommon.fBAlbedoBlendRate2` ←
//! `lerp(mWrinkleAlbedoBlendRate.mMin, mWrinkleAlbedoBlendRate.mMax, mWrinkle.mValue)` and
//! `$Globals.fDetailNormalPower` from `mWrinkleDetailNormalPower` the same way; its id 4
//! materials take the same two from `mMuscleAlbedoBlendRate`, `mMuscleDetailNormalPower` and
//! `mMuscle`. These read no palette.

use super::{EditColors, EditValues};
use crate::Error;
use crate::montage::color::{ColorValue, ConstantMember};
use crate::tbl2::{CCharacterEditColorDef, CharacterEditColorDef};

/// `$Globals.fAlbedoColor`.
pub const ALBEDO_COLOR: ConstantMember = ConstantMember {
    buffer: "$Globals",
    member: "fAlbedoColor",
};
/// `$Globals.fAlbedoBlendColor`.
pub const ALBEDO_BLEND_COLOR: ConstantMember = ConstantMember {
    buffer: "$Globals",
    member: "fAlbedoBlendColor",
};
/// `$Globals.fDetailNormalPower`.
pub const DETAIL_NORMAL_POWER: ConstantMember = ConstantMember {
    buffer: "$Globals",
    member: "fDetailNormalPower",
};
/// `CBBurnCommon.fBAlbedoBlendRate`.
pub const ALBEDO_BLEND_RATE: ConstantMember = ConstantMember {
    buffer: "CBBurnCommon",
    member: "fBAlbedoBlendRate",
};
/// `CBBurnCommon.fBAlbedoBlendRate2`.
pub const ALBEDO_BLEND_RATE2: ConstantMember = ConstantMember {
    buffer: "CBBurnCommon",
    member: "fBAlbedoBlendRate2",
};

/// The refusal of a palette of a version with no layout here.
pub const PALETTE_VERSION: Error = Error::Invalid {
    what: "a colour palette",
    why: "its version has no layout here",
};

/// One of the three edit palettes, `cpCharacterEdit::mpColorDef[0..3]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Palette {
    /// `color_skin.edt_color_def`.
    Skin,
    /// `color_hair.edt_color_def`.
    Hair,
    /// `color_makeup.edt_color_def`.
    Makeup,
}

impl Palette {
    /// The three palettes, in the order `cpCharacterEdit::mpColorDef` holds them.
    pub const ALL: [Self; 3] = [Self::Skin, Self::Hair, Self::Makeup];

    /// The palette's name, `skin`, `hair` or `makeup`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Skin => "skin",
            Self::Hair => "hair",
            Self::Makeup => "makeup",
        }
    }
}

/// The three palettes' rows, each row's `mColor` as `[x, y, z, w]`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditPalettes {
    pub skin: Vec<[f32; 4]>,
    pub hair: Vec<[f32; 4]>,
    pub makeup: Vec<[f32; 4]>,
}

impl EditPalettes {
    /// The palettes of the three files; refused where one is a version with no layout here.
    pub fn new(
        skin: &CharacterEditColorDef,
        hair: &CharacterEditColorDef,
        makeup: &CharacterEditColorDef,
    ) -> Result<Self, Error> {
        Ok(Self {
            skin: rows(skin)?,
            hair: rows(hair)?,
            makeup: rows(makeup)?,
        })
    }

    /// The rows of `palette`.
    pub fn rows(&self, palette: Palette) -> &[[f32; 4]] {
        match palette {
            Palette::Skin => &self.skin,
            Palette::Hair => &self.hair,
            Palette::Makeup => &self.makeup,
        }
    }

    /// The `mColor` of row `index` of `palette`; `None` below 0 or at or past the row count.
    pub fn row(&self, palette: Palette, index: i32) -> Option<[f32; 4]> {
        self.rows(palette)
            .get(usize::try_from(index).ok()?)
            .copied()
    }
}

impl EditColors {
    /// These indices with every colour field that indexes `palette` at `row`: the skin's one
    /// field; the hair's, the beard's and the eyebrow's; both eyes' and the makeup's.
    #[must_use]
    pub const fn with_row(self, palette: Palette, row: i32) -> Self {
        match palette {
            Palette::Skin => Self { skin: row, ..self },
            Palette::Hair => Self {
                hair: row,
                beard: row,
                eyebrow: row,
                ..self
            },
            Palette::Makeup => Self {
                r_eye: row,
                l_eye: row,
                makeup: row,
                ..self
            },
        }
    }
}

/// Each record's `mColor`.
fn rows(palette: &CharacterEditColorDef) -> Result<Vec<[f32; 4]>, Error> {
    match palette {
        CharacterEditColorDef::V34(body) => Ok(body.records.iter().map(color).collect()),
        CharacterEditColorDef::Unknown { .. } => Err(PALETTE_VERSION),
    }
}

/// A record's `mColor`.
const fn color(record: &CCharacterEditColorDef) -> [f32; 4] {
    [
        record.color_x.0,
        record.color_y.0,
        record.color_z.0,
        record.color_w.0,
    ]
}

/// The model whose materials an edit colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditPart {
    /// The body model (`pl000000`): skin, eyes, eyebrows.
    Body,
    /// The hair model (`mpEquip->mHair`).
    Hair,
    /// The beard model.
    Beard,
    /// The makeup model (`mpEquip->mMakeup`).
    Makeup,
}

/// The palette row a constant was taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaletteRow {
    pub palette: Palette,
    /// The row, the field's value.
    pub row: usize,
}

/// One constant an edit writes, and the field it comes from.
#[derive(Clone, Debug, PartialEq)]
pub struct EditConstant {
    /// The `cEditParam` member the value is worked out from (`mColorSkin`, `mWrinkle`).
    pub field: &'static str,
    /// The palette row, for a colour field.
    pub row: Option<PaletteRow>,
    pub value: ColorValue,
}

/// A colour field: its member name, its value and the palette it indexes.
#[derive(Clone, Copy)]
struct ColorField {
    name: &'static str,
    index: i32,
    palette: Palette,
}

/// What of a palette row a constant takes.
#[derive(Clone, Copy)]
enum Take {
    /// `mColor.xyz`.
    Xyz,
    /// `mColor.xyzw`.
    Xyzw,
    /// `0.5 · (1 − (x + y + z) / 3)`.
    BlendRate,
}

impl Take {
    fn of(self, color: [f32; 4]) -> Vec<f32> {
        match self {
            Self::Xyz => color[..3].to_vec(),
            Self::Xyzw => color.to_vec(),
            Self::BlendRate => vec![0.5 * (1.0 - (color[0] + color[1] + color[2]) / 3.0)],
        }
    }
}

/// The colour fields a material of `part` with `MATERIAL_INFO.id` `material_id` takes, each
/// with the constant it goes to, in the order `calcMaterial` writes them.
fn color_targets(
    colors: &EditColors,
    part: EditPart,
    material_id: u16,
) -> Vec<(ColorField, ConstantMember, Take)> {
    let field = |name, index, palette| ColorField {
        name,
        index,
        palette,
    };
    let skin = field("mColorSkin", colors.skin, Palette::Skin);
    match (part, material_id) {
        (EditPart::Body, 3 | 4) => vec![
            (skin, ALBEDO_BLEND_COLOR, Take::Xyzw),
            (skin, ALBEDO_BLEND_RATE, Take::BlendRate),
        ],
        (EditPart::Body, 7) => vec![(skin, ALBEDO_COLOR, Take::Xyz)],
        (EditPart::Body, 5 | 6) => vec![(
            field("mColorEyebrow", colors.eyebrow, Palette::Hair),
            ALBEDO_COLOR,
            Take::Xyz,
        )],
        (EditPart::Body, 1) => vec![(
            field("mColorREye", colors.r_eye, Palette::Makeup),
            ALBEDO_COLOR,
            Take::Xyz,
        )],
        (EditPart::Body, 2) => vec![(
            field("mColorLEye", colors.l_eye, Palette::Makeup),
            ALBEDO_COLOR,
            Take::Xyz,
        )],
        (EditPart::Hair, 5) => vec![(
            field("mColorHair", colors.hair, Palette::Hair),
            ALBEDO_COLOR,
            Take::Xyz,
        )],
        (EditPart::Beard, 5) => vec![(
            field("mColorBeard", colors.beard, Palette::Hair),
            ALBEDO_COLOR,
            Take::Xyz,
        )],
        (EditPart::Makeup, 10) => vec![
            (
                field("mColorMakeup", colors.makeup, Palette::Makeup),
                ALBEDO_COLOR,
                Take::Xyz,
            ),
            (skin, ALBEDO_BLEND_COLOR, Take::Xyzw),
        ],
        _ => Vec::new(),
    }
}

/// The `cEditValue` members a body material with `MATERIAL_INFO.id` `material_id` takes its
/// albedo blend rate and detail normal power from: the amount, then the two ranges.
const fn value_targets(part: EditPart, material_id: u16) -> Option<[&'static str; 3]> {
    match (part, material_id) {
        (EditPart::Body, 3) => Some([
            "mWrinkle",
            "mWrinkleAlbedoBlendRate",
            "mWrinkleDetailNormalPower",
        ]),
        (EditPart::Body, 4) => Some([
            "mMuscle",
            "mMuscleAlbedoBlendRate",
            "mMuscleDetailNormalPower",
        ]),
        _ => None,
    }
}

/// The constants `cpCharacterEdit::calcMaterial` writes into a material of `part` whose
/// `MATERIAL_INFO.id` is `material_id`, in the order it writes them; none where the id takes
/// none or a field's index picks no row.
pub fn edit_constants(
    colors: &EditColors,
    values: &EditValues,
    palettes: &EditPalettes,
    part: EditPart,
    material_id: u16,
) -> Vec<EditConstant> {
    let mut out: Vec<EditConstant> = color_targets(colors, part, material_id)
        .into_iter()
        .filter_map(|(field, target, take)| {
            let row = usize::try_from(field.index).ok()?;
            let color = palettes.row(field.palette, field.index)?;
            Some(EditConstant {
                field: field.name,
                row: Some(PaletteRow {
                    palette: field.palette,
                    row,
                }),
                value: ColorValue {
                    target,
                    value: take.of(color),
                },
            })
        })
        .collect();
    if let Some([amount, rate, power]) = value_targets(part, material_id) {
        for (range, target) in [(rate, ALBEDO_BLEND_RATE2), (power, DETAIL_NORMAL_POWER)] {
            if let Some(value) = between(values, range, amount) {
                out.push(EditConstant {
                    field: amount,
                    row: None,
                    value: ColorValue {
                        target,
                        value: vec![value],
                    },
                });
            }
        }
    }
    out
}
/// `lerp(range.mMin, range.mMax, amount.mValue)`; `None` for a name with no `cEditValue`.
fn between(values: &EditValues, range: &str, amount: &str) -> Option<f32> {
    let range = values.get(range)?;
    let amount = values.get(amount)?;
    Some(range.min.0 + (range.max.0 - range.min.0) * amount.value.0)
}
