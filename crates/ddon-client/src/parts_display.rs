//! Which parts of a character's body and equipment the game draws: `cpEquip::applyPrimeFieldParts`
//! over the montages, the hide words and the part lists.
//!
//! Every model starts with all of its 512 part bits (`uBaseModel::mPartsDisp`) set, and
//! cpEquip's `mEquipPartsDisp` too (`uBaseModel::uBaseModel`, `cpEquip::cpEquip`). Then:
//!
//! 1. `cpEquip::setArmor` resets the equipment list of each slot's
//!    [`EQUIP_SLOT_LIST`] entry to shown (`rEquipPartsInfo::setEquipPartsDispFlag`).
//! 2. Each piece's montage writes its part bits to the piece and to `mEquipPartsDisp`
//!    (`uArmor::setParts`, `rDDOModelMontage::applyParts`).
//! 3. The hide word `H` is the OR of every piece's `getHideInfo(ModelParts)`, for the pieces
//!    that have a montage (`cpEquip::setPrimeFieldParts`).
//! 4. For each body-part list `i` from 0 to 20, `flag` is `H`'s bit `i` clear. The body and
//!    each piece set each part `p` of the list to `flag && mEquipPartsDisp[p]`; hair, beard and
//!    make-up set it to `flag` (`rPlPartsInfo::setParts`). After list 8 the body's part 13 is
//!    the Arisen scar, `ARISEN_SCAR_SET && flag && mEquipPartsDisp[13]`; after list 10 its part
//!    14 is the Pawn scar, `PAWN_SCAR_SET && flag && mEquipPartsDisp[14]`
//!    (`rPlPartsInfo::setScar`).
//! 5. When the first weapon is a gun (`nWeapon::GUN`), list 20 is hidden on each piece of
//!    model type 3, list 14 on each piece of model type 4, and list 10 on the body.
//! 6. The trousers (body part 251, `mUnderwear`) are drawn when no piece is of model type 5, 7
//!    or 9 and the body draws parts 8 and 110; the brassiere (body part 250, `mUnderwear2`)
//!    when no piece is of model type 4, 7 or 9 and the body draws parts 5 and 100.

use crate::Error;
use crate::montage::Montage;
pub use crate::parts_info::EQUIP_SLOT_LIST;
use crate::parts_info::PartsTable;
use std::collections::{BTreeMap, BTreeSet};

/// The body-part lists `applyPrimeFieldParts` walks: 0 to 20.
const LISTS: usize = 21;
/// The list after which the Arisen scar is set, and its part.
const ARISEN_SCAR: (usize, u16) = (8, 13);
/// The list after which the Pawn scar is set, and its part.
const PAWN_SCAR: (usize, u16) = (10, 14);
/// The body's trousers and brassiere parts.
const TROUSERS: u16 = 251;
const BRASSIERE: u16 = 250;

/// cpEquip's armour slots, in its enum's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Slot {
    WearBody,
    WearLeg,
    ArmorHelm,
    ArmorBody,
    ArmorArm,
    ArmorLeg,
    ArmorAccessory,
}

impl Slot {
    /// The slot's index in cpEquip's armour array.
    pub const fn index(self) -> usize {
        match self {
            Self::WearBody => 0,
            Self::WearLeg => 1,
            Self::ArmorHelm => 2,
            Self::ArmorBody => 3,
            Self::ArmorArm => 4,
            Self::ArmorLeg => 5,
            Self::ArmorAccessory => 6,
        }
    }
}

/// One equipped piece: its slot, its model type, its montage and the montage index
/// (`ModelParts`) it applies, and its model's part numbers.
#[derive(Clone, Copy, Debug)]
pub struct Piece<'a> {
    pub slot: Slot,
    /// `cEquipInfo::mModelType`: the montage's `modelType`.
    pub model_type: u32,
    pub montage: Option<&'a Montage>,
    pub model_parts: u32,
    /// The part numbers the piece's model holds.
    pub parts: &'a [u16],
}

/// A pair of scar bits of `cEditParam::mFlag`: the `_SET` pair (bits 0 and 1), or the `_DISP`
/// pair (bits 2 and 3) shifted down to them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scars {
    /// `ARISEN_SCAR_SET` (bit 0), or `ARISEN_SCAR_DISP`.
    pub arisen: bool,
    /// `PAWN_SCAR_SET` (bit 1), or `PAWN_SCAR_DISP`.
    pub pawn: bool,
}

impl Scars {
    /// The scar bits of an edit file's `mFlag`.
    pub const fn from_flag(flag: u32) -> Self {
        Self {
            arisen: flag & 1 != 0,
            pawn: flag & 2 != 0,
        }
    }
}

/// The category of the first weapon (`mWeapon[0]`'s `uWeapon::mWepCategory`), as far as the
/// parts display tells them apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FirstWeapon {
    /// `nWeapon::GUN`.
    Gun,
    /// Any other category, or none.
    #[default]
    Other,
}

/// What the display is computed from.
#[derive(Clone, Copy, Debug)]
pub struct DisplayInput<'a> {
    /// The body model's part numbers.
    pub body: &'a [u16],
    /// The equipped pieces, in the order their slots are set.
    pub pieces: &'a [Piece<'a>],
    /// The hair, beard and make-up models' part numbers.
    pub hair: &'a [u16],
    pub beard: &'a [u16],
    pub makeup: &'a [u16],
    /// The body-part lists (`pl_parts.psi`).
    pub pl_parts: &'a PartsTable,
    /// The equipment-part lists (`equip_parts.epi`).
    pub equip_parts: &'a PartsTable,
    pub scars: Scars,
    pub weapon: FirstWeapon,
}

/// Whether the two underwear models are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Underwear {
    /// `mUnderwear`.
    pub trousers: bool,
    /// `mUnderwear2`.
    pub brassiere: bool,
}

/// The parts each model draws.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Display {
    pub body: BTreeSet<u16>,
    /// One set per piece, in the input's order.
    pub pieces: Vec<BTreeSet<u16>>,
    pub hair: BTreeSet<u16>,
    pub beard: BTreeSet<u16>,
    pub makeup: BTreeSet<u16>,
    pub underwear: Underwear,
    /// The hide word `H`: bit `i` hides list `i`.
    pub hide: u32,
}

/// A model's part bits: every part drawn but those set here.
#[derive(Clone, Debug, Default)]
struct Bits(BTreeMap<u16, bool>);

impl Bits {
    fn get(&self, no: u16) -> bool {
        self.0.get(&no).copied().unwrap_or(true)
    }

    fn set(&mut self, no: u16, drawn: bool) {
        self.0.insert(no, drawn);
    }

    /// The model's `parts` this draws.
    fn drawn(&self, parts: &[u16]) -> BTreeSet<u16> {
        parts.iter().copied().filter(|&no| self.get(no)).collect()
    }
}

/// The part numbers of list `index`, none past the lists.
fn list(lists: &PartsTable, index: usize) -> impl Iterator<Item = u16> {
    lists
        .list(index)
        .unwrap_or_default()
        .iter()
        .filter_map(|&part| u16::try_from(part).ok())
}

/// Which parts each model of `input` draws. A montage whose part table runs past its data is
/// refused.
pub fn display(input: &DisplayInput<'_>) -> Result<Display, Error> {
    let mut equip = Bits::default();
    for piece in input.pieces {
        let Some(&index) = EQUIP_SLOT_LIST.get(piece.slot.index()) else {
            continue;
        };
        for part in list(input.equip_parts, index) {
            equip.set(part, true);
        }
    }
    let mut pieces = vec![Bits::default(); input.pieces.len()];
    let mut hide = 0;
    for (piece, bits) in input.pieces.iter().zip(&mut pieces) {
        let Some(montage) = piece.montage else {
            continue;
        };
        for (&no, &drawn) in &montage.visible(piece.model_parts)?.0 {
            bits.set(no, drawn);
            equip.set(no, drawn);
        }
        hide |= montage.hide(piece.model_parts).unwrap_or(0);
    }
    let mut body = Bits::default();
    let mut alone = [Bits::default(), Bits::default(), Bits::default()];
    for index in 0..LISTS {
        let flag = hide >> index & 1 == 0;
        for part in list(input.pl_parts, index) {
            let shown = flag && equip.get(part);
            body.set(part, shown);
            for bits in &mut pieces {
                bits.set(part, shown);
            }
            for bits in &mut alone {
                bits.set(part, flag);
            }
        }
        if index == ARISEN_SCAR.0 {
            let part = ARISEN_SCAR.1;
            body.set(part, input.scars.arisen && flag && equip.get(part));
        }
        if index == PAWN_SCAR.0 {
            let part = PAWN_SCAR.1;
            body.set(part, input.scars.pawn && flag && equip.get(part));
        }
    }
    if input.weapon == FirstWeapon::Gun {
        hide_for_gun(input, &mut body, &mut pieces);
    }
    let underwear = underwear(input, &mut body);
    let [hair, beard, makeup] = alone;
    Ok(Display {
        body: body.drawn(input.body),
        pieces: input
            .pieces
            .iter()
            .zip(&pieces)
            .map(|(piece, bits)| bits.drawn(piece.parts))
            .collect(),
        hair: hair.drawn(input.hair),
        beard: beard.drawn(input.beard),
        makeup: makeup.drawn(input.makeup),
        underwear,
        hide,
    })
}

/// The gun rule: list 20 hidden on each piece of model type 3, list 14 on each of model type
/// 4, and list 10 on the body.
fn hide_for_gun(input: &DisplayInput<'_>, body: &mut Bits, pieces: &mut [Bits]) {
    let hidden = |bits: &mut Bits, index| {
        for part in list(input.pl_parts, index) {
            bits.set(part, false);
        }
    };
    for (piece, bits) in input.pieces.iter().zip(pieces) {
        match piece.model_type {
            3 => hidden(bits, 20),
            4 => hidden(bits, 14),
            _ => {}
        }
    }
    hidden(body, 10);
}

/// The underwear the pieces and the body's parts allow, set on the body's parts 250 and 251.
fn underwear(input: &DisplayInput<'_>, body: &mut Bits) -> Underwear {
    let worn = |types: &[u32]| {
        input
            .pieces
            .iter()
            .any(|piece| types.contains(&piece.model_type))
    };
    let underwear = Underwear {
        trousers: !worn(&[5, 7, 9]) && body.get(8) && body.get(110),
        brassiere: !worn(&[4, 7, 9]) && body.get(5) && body.get(100),
    };
    body.set(TROUSERS, underwear.trousers);
    body.set(BRASSIERE, underwear.brassiere);
    underwear
}
