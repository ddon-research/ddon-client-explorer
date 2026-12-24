//! rCharacterEdit (`.edt`): a character's look, the values of one `cEditParam`.
//!
//! `rCharacterEdit::load` (`rCharacterEdit.h`) reads, through an `MtDataReader` with no
//! pointer, the magic `EDT\0` and the version (`u32` each), and for version 23 hands the reader
//! to `cEditParam::load` (`cEditParam.h`): `mVersion`, `mUnitType` and `mFlag` (`u32`),
//! `mBodyType` (`u8`), twenty `s32` from `mHair` to `mColorMakeup` in member order, then the 63
//! `cEditValue` members from `mSokutoubu` to `mMotionFilter` in member order, each its `mValue`,
//! `mMin` and `mMax` (`f32`) and `mDiv` (`s16`). `rCharacterEdit::save` and `cEditParam::save`
//! write the same fields in the same order. No value is a pointer, so the PC and PS4 layouts
//! are the same bytes.

pub mod body;
pub mod colors;
pub mod face;
pub mod pose;
pub mod textures;

use crate::core::model;
use crate::core::{FieldTable, FieldType, Ps4Route, ReadContext, Rest, resource};
use crate::parts_display::Scars;
use crate::tbl2::types::F32;
use binrw::binrw;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{self, Deserializer, MapAccess, Visitor};
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

/// The `cEditValue` members of `cEditParam`, in member order.
pub const VALUE_COUNT: usize = 63;

/// The names of the `cEditValue` members, in member order (`cEditParam.h`).
pub const VALUE_NAMES: [&str; VALUE_COUNT] = [
    "mSokutoubu",
    "mHitai",
    "mMimijyouge",
    "mKannkaku",
    "mMabisasijyouge",
    "mHanakuchijyouge",
    "mAgosakihaba",
    "mAgozengo",
    "mAgosakijyouge",
    "mHitomiookisa",
    "mMeookisa",
    "mMekaiten",
    "mMayukaiten",
    "mMimiookisa",
    "mMimimuki",
    "mElfmimi",
    "mMikentakasa",
    "mMikenhaba",
    "mHohoboneryou",
    "mHohobonejyouge",
    "mHohoniku",
    "mErahonejyouge",
    "mErahonehaba",
    "mHanajyouge",
    "mHanahaba",
    "mHanatakasa",
    "mHanakakudo",
    "mKuchihaba",
    "mKuchiatsusa",
    "mEyebrowUVOffsetX",
    "mEyebrowUVOffsetY",
    "mWrinkle",
    "mWrinkleAlbedoBlendRate",
    "mWrinkleDetailNormalPower",
    "mMuscleAlbedoBlendRate",
    "mMuscleDetailNormalPower",
    "mHeight",
    "mHeightScaleArmRateP",
    "mHeightScaleArmRateM",
    "mHeightScaleLegRateP",
    "mHeightScaleLegRateM",
    "mHeightScaleBodyRateP",
    "mHeightScaleBodyRateM",
    "mHeadSize",
    "mHeadRateP",
    "mHeadRateM",
    "mNeckOffset",
    "mNeckScale",
    "mUpperBodyScaleX",
    "mUpperBodyScaleZ",
    "mBellySize",
    "mTeatScale",
    "mTekubiSize",
    "mTekubiOffset",
    "mArmScaleYZ",
    "mKoshiOffset",
    "mKoshiSize",
    "mKoshiScale",
    "mThighScale",
    "mAnkleOffset",
    "mFat",
    "mMuscle",
    "mMotionFilter",
];

/// A character edit file: `EDT\0`, then the version that selects its layout.
#[resource(
    class = "rCharacterEdit",
    ext = "edt",
    magic = 0x0054_4445_u32,
    ps4 = Ps4Route::Same,
)]
#[model]
#[derive(Clone, Debug, PartialEq, FieldTable)]
#[field_table(record = "cEditParam")]
pub enum CharacterEdit {
    /// The version the season 2 build loads.
    #[builds(from = 01010004, to = 02030010)]
    #[brw(magic = 23u32)]
    V23(EditParam),
    /// A version with no layout here, kept as bytes.
    Unknown { version: u32, bytes: Rest },
}

impl CharacterEdit {
    /// The edit's values, `None` for a version with no layout.
    pub const fn param(&self) -> Option<&EditParam> {
        match self {
            Self::V23(param) => Some(param),
            Self::Unknown { .. } => None,
        }
    }
}

/// `cEditParam`'s members as `cEditParam::load` reads them.
#[derive(FieldTable)]
#[field_table(record = "cEditParam")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, PartialEq)]
pub struct EditParam {
    #[field(name = "mVersion", member_offset = 0x10)]
    pub version: u32,
    /// `mUnitType`: one of [`UnitType`]'s values.
    #[field(name = "mUnitType", member_offset = 0x14)]
    pub unit_type: u32,
    /// `mFlag`: the scar bits, [`ScarFlags`].
    #[field(name = "mFlag", member_offset = 0x18)]
    pub flag: u32,
    #[field(name = "mBodyType", member_offset = 0x1c)]
    pub body_type: u8,
    #[field(name = "mHair", member_offset = 0x20)]
    pub hair: i32,
    #[field(name = "mBeard", member_offset = 0x24)]
    pub beard: i32,
    #[field(name = "mMakeup", member_offset = 0x28)]
    pub makeup: i32,
    #[field(name = "mScar", member_offset = 0x2c)]
    pub scar: i32,
    #[field(name = "mVoice", member_offset = 0x30)]
    pub voice: i32,
    #[field(name = "mVoicePitch", member_offset = 0x34)]
    pub voice_pitch: i32,
    #[field(name = "mRace", member_offset = 0x38)]
    pub race: i32,
    #[field(name = "mPersonality", member_offset = 0x3c)]
    pub personality: i32,
    #[field(name = "mSpeechFreq", member_offset = 0x40)]
    pub speech_freq: i32,
    #[field(name = "mEyePresetNo", member_offset = 0x44)]
    pub eye_preset_no: i32,
    #[field(name = "mNosePresetNo", member_offset = 0x48)]
    pub nose_preset_no: i32,
    #[field(name = "mMouthPresetNo", member_offset = 0x4c)]
    pub mouth_preset_no: i32,
    #[field(name = "mEyebrowTexNo", member_offset = 0x50)]
    pub eyebrow_tex_no: i32,
    #[field(name = "mColorSkin", member_offset = 0x54)]
    pub color_skin: i32,
    #[field(name = "mColorHair", member_offset = 0x58)]
    pub color_hair: i32,
    #[field(name = "mColorBeard", member_offset = 0x5c)]
    pub color_beard: i32,
    #[field(name = "mColorEyebrow", member_offset = 0x60)]
    pub color_eyebrow: i32,
    #[field(name = "mColorREye", member_offset = 0x64)]
    pub color_r_eye: i32,
    #[field(name = "mColorLEye", member_offset = 0x68)]
    pub color_l_eye: i32,
    #[field(name = "mColorMakeup", member_offset = 0x6c)]
    pub color_makeup: i32,
    /// The `cEditValue` members, each 0x20 bytes in memory from `mSokutoubu`.
    #[field(name = "mSokutoubu", member_offset = 0x70, elements = "EditValue")]
    pub values: EditValues,
}

/// `cEditValue`: one slider's value, its range and its step count.
#[derive(FieldTable)]
#[field_table(record = "cEditValue")]
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EditValue {
    #[field(name = "mValue", member_offset = 0x1c)]
    pub value: F32,
    #[field(name = "mMin", member_offset = 0xc)]
    pub min: F32,
    #[field(name = "mMax", member_offset = 0x10)]
    pub max: F32,
    #[field(name = "mDiv", member_offset = 0x18)]
    pub div: i16,
}

/// The 63 `cEditValue` members in member order, on the heap; in a document, an object keyed by each
/// member's name.
#[binrw]
#[brw(little)]
#[derive(Clone, Debug, PartialEq)]
pub struct EditValues(pub Box<[EditValue; VALUE_COUNT]>);

impl Default for EditValues {
    fn default() -> Self {
        Self(Box::new([EditValue::default(); VALUE_COUNT]))
    }
}

impl EditValues {
    /// The member `name`'s value, `None` for a name `cEditParam` has no `cEditValue` for.
    pub fn get(&self, name: &str) -> Option<&EditValue> {
        let index = VALUE_NAMES.iter().position(|member| *member == name)?;
        self.0.get(index)
    }

    /// Each value with its member's name, in member order.
    pub fn named(&self) -> impl Iterator<Item = (&'static str, &EditValue)> {
        VALUE_NAMES.into_iter().zip(self.0.iter())
    }
}

impl FieldType for EditValues {
    fn kind(_: ReadContext) -> &'static str {
        "cEditValue[63]"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(14 * VALUE_COUNT)
    }
}

impl Serialize for EditValues {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(VALUE_COUNT))?;
        for (name, value) in self.named() {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for EditValues {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(Members)
    }
}

/// Reads [`EditValues`]' object: every member once, no other key.
struct Members;

impl<'de> Visitor<'de> for Members {
    type Value = EditValues;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "an object of the {VALUE_COUNT} cEditValue members"
        )
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<EditValues, A::Error> {
        let mut values = [None; VALUE_COUNT];
        while let Some(key) = map.next_key::<Cow<'de, str>>()? {
            let (name, slot) = VALUE_NAMES
                .into_iter()
                .zip(&mut values)
                .find(|(name, _)| *name == key)
                .ok_or_else(|| de::Error::unknown_field(&key, &VALUE_NAMES))?;
            if slot.is_some() {
                return Err(de::Error::duplicate_field(name));
            }
            *slot = Some(map.next_value::<EditValue>()?);
        }
        let mut read = [EditValue::default(); VALUE_COUNT];
        for ((value, name), out) in values.into_iter().zip(VALUE_NAMES).zip(&mut read) {
            *out = value.ok_or_else(|| de::Error::missing_field(name))?;
        }
        Ok(EditValues(Box::new(read)))
    }
}

impl JsonSchema for EditValues {
    fn schema_name() -> Cow<'static, str> {
        "EditValues".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let value = generator.subschema_for::<EditValue>();
        let properties: BTreeMap<&str, Schema> = VALUE_NAMES
            .into_iter()
            .map(|name| (name, value.clone()))
            .collect();
        json_schema!({
            "description": "The cEditValue members, keyed by each member's name",
            "type": "object",
            "properties": properties,
            "required": VALUE_NAMES.as_slice(),
            "additionalProperties": false
        })
    }
}

/// `cEditParam`'s unit types (`UNIT_TYPE_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitType {
    /// `UNIT_TYPE_PL`, 0.
    Player,
    /// `UNIT_TYPE_PAWN`, 1.
    Pawn,
    /// `UNIT_TYPE_NPC`, 2.
    Npc,
    /// `UNIT_TYPE_ONEOFF_NPC`, 3.
    OneOffNpc,
    /// A value with no `UNIT_TYPE_*` name.
    Other(u32),
}

impl UnitType {
    /// The unit type `value` names.
    pub const fn from_value(value: u32) -> Self {
        match value {
            0 => Self::Player,
            1 => Self::Pawn,
            2 => Self::Npc,
            3 => Self::OneOffNpc,
            other => Self::Other(other),
        }
    }
}

/// The scar bits of `mFlag`: which scars are set (`FLAG_ARISEN_SCAR_SET` 1,
/// `FLAG_PAWN_SCAR_SET` 2) and which are shown (`FLAG_ARISEN_SCAR_DISP` 4,
/// `FLAG_PAWN_SCAR_DISP` 8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScarFlags {
    /// The `_SET` bits, what the parts display reads.
    pub set: Scars,
    /// The `_DISP` bits.
    pub disp: Scars,
}

/// The parts an edit names, each an index the edit palettes resolve.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditParts {
    /// `mHair`.
    pub hair: i32,
    /// `mBeard`.
    pub beard: i32,
    /// `mMakeup`.
    pub makeup: i32,
    /// `mScar`.
    pub scar: i32,
    /// `mEyebrowTexNo`.
    pub eyebrow_tex: i32,
}

/// The face presets an edit names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FacePresets {
    /// `mEyePresetNo`.
    pub eye: i32,
    /// `mNosePresetNo`.
    pub nose: i32,
    /// `mMouthPresetNo`.
    pub mouth: i32,
}

/// The colour indices an edit holds, as the file holds them, with the parts and presets they
/// colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditColors {
    /// `mColorSkin`.
    pub skin: i32,
    /// `mColorHair`.
    pub hair: i32,
    /// `mColorBeard`.
    pub beard: i32,
    /// `mColorEyebrow`.
    pub eyebrow: i32,
    /// `mColorREye`.
    pub r_eye: i32,
    /// `mColorLEye`.
    pub l_eye: i32,
    /// `mColorMakeup`.
    pub makeup: i32,
    pub parts: EditParts,
    pub presets: FacePresets,
}

impl EditParam {
    /// `mUnitType` by its name.
    pub const fn unit_type(&self) -> UnitType {
        UnitType::from_value(self.unit_type)
    }

    /// `mBodyType`.
    pub const fn body_type(&self) -> u8 {
        self.body_type
    }

    /// The scar bits of `mFlag`.
    pub const fn scars(&self) -> ScarFlags {
        ScarFlags {
            set: Scars::from_flag(self.flag),
            disp: Scars::from_flag(self.flag >> 2),
        }
    }

    /// The colour indices, parts and presets.
    pub const fn colors(&self) -> EditColors {
        EditColors {
            skin: self.color_skin,
            hair: self.color_hair,
            beard: self.color_beard,
            eyebrow: self.color_eyebrow,
            r_eye: self.color_r_eye,
            l_eye: self.color_l_eye,
            makeup: self.color_makeup,
            parts: EditParts {
                hair: self.hair,
                beard: self.beard,
                makeup: self.makeup,
                scar: self.scar,
                eyebrow_tex: self.eyebrow_tex_no,
            },
            presets: FacePresets {
                eye: self.eye_preset_no,
                nose: self.nose_preset_no,
                mouth: self.mouth_preset_no,
            },
        }
    }

    /// The 63 `cEditValue` members in member order ([`VALUE_NAMES`] names each).
    pub fn values(&self) -> &[EditValue; VALUE_COUNT] {
        &self.values.0
    }
}
