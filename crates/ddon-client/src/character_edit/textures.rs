//! The textures a character edit gives its models, and the body's part display bits it sets.
//!
//! `cpCharacterEdit::calcMaterial` gives the body's material of `MATERIAL_INFO.id` 6 the
//! eyebrow texture as its `tAlbedoMap` and the base UV offset `(−mEyebrowUVOffsetX.mValue,
//! mEyebrowUVOffsetY.mValue)`, and the makeup model's material of id 10 the makeup texture as
//! its `tAlbedoMap` and the scar texture as its `tAlbedoBlendMap`. In the body's `mPartsDisp` it
//! shows part 12 (bit 0x1000) with an eyebrow texture, and parts 13 and 14 (bits 0x2000 and
//! 0x4000) as `mFlag` holds `FLAG_ARISEN_SCAR_DISP` (4) and `FLAG_PAWN_SCAR_DISP` (8).
//!
//! Each texture is a record of an `rCharacterEditTexturePalette` (`.edt_tex_pal`):
//! `mEyebrowTexNo`, `mMakeup` and `mScar` each name the record whose `mUID` is the value, and
//! the record's `mPath` is the texture's resource id. A value is no row number: the scar
//! palettes' ids run from 100, past their row counts, and the makeup palettes of the players and
//! the NPCs hold no id 15. A value below 0, or one no record holds, picks no texture.
//!
//! The eyebrow palette is one file. The makeup and scar palettes come in three sets, one per
//! kind of unit ([`PaletteSet`]).

use super::{EditParam, UnitType};
use crate::Error;
use crate::dti::ResPathId;
use crate::tbl2::CharacterEditTexturePalette;
use std::fmt;

/// The eyebrow palette's path in `character_edit_common`, without its extension.
pub const EYEBROW_PALETTE: &str = "obj\\pl\\pl000000\\edit\\palette\\common\\eyebrow";

/// The refusal of a texture palette of a version with no layout here.
pub const TEXTURE_PALETTE_VERSION: Error = Error::Invalid {
    what: "a texture palette",
    why: "its version has no layout here",
};

/// One of the three sets of makeup and scar palettes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PaletteSet {
    /// `pl/pl_makeup` and `pl/pl_scar`.
    Player,
    /// `np/npc_makeup` and `np/npc_scar`.
    Npc,
    /// `np_one/npc_one_makeup` and `np_one/npc_one_scar`.
    OneOffNpc,
}

impl PaletteSet {
    /// The set of a unit type: the players' for a player or a pawn, the NPCs' for an NPC, the
    /// one-off NPCs' for a one-off NPC; `None` for a value with no `UNIT_TYPE_*` name.
    pub const fn of(unit_type: UnitType) -> Option<Self> {
        match unit_type {
            UnitType::Player | UnitType::Pawn => Some(Self::Player),
            UnitType::Npc => Some(Self::Npc),
            UnitType::OneOffNpc => Some(Self::OneOffNpc),
            UnitType::Other(_) => None,
        }
    }

    /// The set's folder under the palettes' folder: `pl`, `np` or `np_one`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Player => "pl",
            Self::Npc => "np",
            Self::OneOffNpc => "np_one",
        }
    }

    /// The set's makeup palette's path in `character_edit_common`, without its extension.
    pub const fn makeup_palette(self) -> &'static str {
        match self {
            Self::Player => "obj\\pl\\pl000000\\edit\\palette\\pl\\pl_makeup",
            Self::Npc => "obj\\pl\\pl000000\\edit\\palette\\np\\npc_makeup",
            Self::OneOffNpc => "obj\\pl\\pl000000\\edit\\palette\\np_one\\npc_one_makeup",
        }
    }

    /// The set's scar palette's path in `character_edit_common`, without its extension.
    pub const fn scar_palette(self) -> &'static str {
        match self {
            Self::Player => "obj\\pl\\pl000000\\edit\\palette\\pl\\pl_scar",
            Self::Npc => "obj\\pl\\pl000000\\edit\\palette\\np\\npc_scar",
            Self::OneOffNpc => "obj\\pl\\pl000000\\edit\\palette\\np_one\\npc_one_scar",
        }
    }

    /// The set's hair model palette (`rCharacterEditModelPalette`) in `character_edit_common`,
    /// without its extension: the record whose `mUID` is `mHair` names the hair model by its
    /// `mPath`.
    pub const fn hair_palette(self) -> &'static str {
        match self {
            Self::Player => "obj\\pl\\pl000000\\edit\\palette\\pl\\pl_hair",
            Self::Npc => "obj\\pl\\pl000000\\edit\\palette\\np\\npc_hair",
            Self::OneOffNpc => "obj\\pl\\pl000000\\edit\\palette\\np_one\\npc_one_hair",
        }
    }

    /// The set's beard model palette in `character_edit_common`, without its extension: the
    /// record whose `mUID` is `mBeard` names the beard model by its `mPath`.
    pub const fn beard_palette(self) -> &'static str {
        match self {
            Self::Player => "obj\\pl\\pl000000\\edit\\palette\\pl\\pl_beard",
            Self::Npc => "obj\\pl\\pl000000\\edit\\palette\\np\\npc_beard",
            Self::OneOffNpc => "obj\\pl\\pl000000\\edit\\palette\\np_one\\npc_one_beard",
        }
    }
}

/// A texture palette's record: its `mUID` and the texture `mPath` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureRow {
    /// `mUID`.
    pub uid: u32,
    /// `mPath`, an `rTexture`'s resource id.
    pub path: ResPathId,
}

/// The three texture palettes an edit reads, each its records in row order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TexturePalettes {
    pub eyebrow: Vec<TextureRow>,
    pub makeup: Vec<TextureRow>,
    pub scar: Vec<TextureRow>,
}

impl TexturePalettes {
    /// The palettes of the three files; refused where one is a version with no layout here.
    pub fn new(
        eyebrow: &CharacterEditTexturePalette,
        makeup: &CharacterEditTexturePalette,
        scar: &CharacterEditTexturePalette,
    ) -> Result<Self, Error> {
        Ok(Self {
            eyebrow: rows(eyebrow)?,
            makeup: rows(makeup)?,
            scar: rows(scar)?,
        })
    }
}

/// Each record's `mUID` and `mPath`.
fn rows(palette: &CharacterEditTexturePalette) -> Result<Vec<TextureRow>, Error> {
    match palette {
        CharacterEditTexturePalette::V34(body) => Ok(body
            .records
            .iter()
            .map(|record| TextureRow {
                uid: record.uid,
                path: ResPathId(record.path),
            })
            .collect()),
        CharacterEditTexturePalette::Unknown { .. } => Err(TEXTURE_PALETTE_VERSION),
    }
}

/// Why a field's value picks no texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoTexture {
    /// The value is below 0.
    Negative,
    /// No record of the palette has the value as its `mUID`.
    NoRecord,
    /// The record's `mPath` names no resource.
    NoPath {
        /// The record's row.
        row: usize,
    },
}

impl fmt::Display for NoTexture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Negative => f.write_str("the value is below 0"),
            Self::NoRecord => f.write_str("no record of the palette has the value as its mUID"),
            Self::NoPath { row } => write!(f, "row {row}'s mPath names no resource"),
        }
    }
}

/// The record a field's value picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picked {
    /// The record's row in its palette.
    pub row: usize,
    /// The texture's resource id.
    pub path: ResPathId,
}

/// One texture of an edit: the field that names it, and the record it picks or why none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditTexture {
    /// The `cEditParam` member (`mEyebrowTexNo`, `mMakeup`, `mScar`).
    pub field: &'static str,
    /// The member's value, a record's `mUID`.
    pub value: i32,
    pub picked: Result<Picked, NoTexture>,
}

impl EditTexture {
    /// The texture of `field`'s `value` in `palette`.
    fn of(field: &'static str, value: i32, palette: &[TextureRow]) -> Self {
        let picked = u32::try_from(value)
            .map_err(|_| NoTexture::Negative)
            .and_then(|uid| {
                let row = palette
                    .iter()
                    .position(|row| row.uid == uid)
                    .ok_or(NoTexture::NoRecord)?;
                match palette.get(row) {
                    Some(record) if !record.path.is_none() => Ok(Picked {
                        row,
                        path: record.path,
                    }),
                    _ => Err(NoTexture::NoPath { row }),
                }
            });
        Self {
            field,
            value,
            picked,
        }
    }
}

/// The parts of the body's `mPartsDisp` an edit shows or hides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartsDisp {
    /// Part 12, shown with an eyebrow texture.
    pub eyebrow: bool,
    /// Part 13, shown with `FLAG_ARISEN_SCAR_DISP`.
    pub arisen_scar: bool,
    /// Part 14, shown with `FLAG_PAWN_SCAR_DISP`.
    pub pawn_scar: bool,
}

impl PartsDisp {
    /// The eyebrow part's bit.
    pub const EYEBROW: u32 = 0x1000;
    /// The Arisen scar part's bit.
    pub const ARISEN_SCAR: u32 = 0x2000;
    /// The Pawn scar part's bit.
    pub const PAWN_SCAR: u32 = 0x4000;
    /// The three bits.
    pub const MASK: u32 = Self::EYEBROW | Self::ARISEN_SCAR | Self::PAWN_SCAR;

    /// The shown parts' bits of the first word of `mPartsDisp`.
    pub const fn bits(self) -> u32 {
        let mut bits = 0;
        if self.eyebrow {
            bits |= Self::EYEBROW;
        }
        if self.arisen_scar {
            bits |= Self::ARISEN_SCAR;
        }
        if self.pawn_scar {
            bits |= Self::PAWN_SCAR;
        }
        bits
    }
}

/// What `cpCharacterEdit::calcMaterial` takes from an edit besides its colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditTextures {
    /// The body's id 6 `tAlbedoMap`.
    pub eyebrow: EditTexture,
    /// The makeup model's id 10 `tAlbedoMap`.
    pub makeup: EditTexture,
    /// The makeup model's id 10 `tAlbedoBlendMap`.
    pub scar: EditTexture,
    /// The body's id 6 base UV offset, `(−mEyebrowUVOffsetX, mEyebrowUVOffsetY)`.
    pub uv_offset: [f32; 2],
    pub parts_disp: PartsDisp,
}

/// The textures, the eyebrow's UV offset and the part display bits `param` gives, its three
/// texture fields looked up in `palettes`.
pub fn edit_textures(param: &EditParam, palettes: &TexturePalettes) -> EditTextures {
    let value = |name: &str| param.values.get(name).map_or(0.0, |value| value.value.0);
    let eyebrow = EditTexture::of("mEyebrowTexNo", param.eyebrow_tex_no, &palettes.eyebrow);
    let shown = param.scars().disp;
    EditTextures {
        eyebrow,
        makeup: EditTexture::of("mMakeup", param.makeup, &palettes.makeup),
        scar: EditTexture::of("mScar", param.scar, &palettes.scar),
        uv_offset: [-value("mEyebrowUVOffsetX"), value("mEyebrowUVOffsetY")],
        parts_disp: PartsDisp {
            eyebrow: eyebrow.picked.is_ok(),
            arisen_scar: shown.arisen,
            pawn_scar: shown.pawn,
        },
    }
}
