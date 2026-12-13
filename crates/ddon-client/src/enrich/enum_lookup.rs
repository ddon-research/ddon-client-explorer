//! Enum and flag lookups against [`super::enums::ENUMS`] and [`super::elf_enums::ENUMS`].

use super::rules::Bits;
use super::{NameKind, Named, elf_enums, enums, game_enums, pawn_enums};
use crate::Text;

fn find_enum(enumeration: &str) -> Option<&'static [(i64, &'static str)]> {
    enums::ENUMS
        .iter()
        .chain(elf_enums::ENUMS.iter())
        .chain(pawn_enums::ENUMS.iter())
        .chain(game_enums::ENUMS.iter())
        .find(|(name, _)| *name == enumeration)
        .map(|&(_, enumerators)| enumerators)
}

fn enum_named(kind: NameKind, enumeration: &str, names: &[&str]) -> Option<Named> {
    if names.is_empty() {
        return None;
    }
    Some(Named {
        kind,
        name: Text::Utf8(names.join(" / ")),
        gmd: None,
        message: None,
        enumeration: Some(enumeration.to_owned()),
        class: None,
        document: None,
        key: None,
        description: None,
        description_japanese: None,
        description_english: None,
        japanese: None,
        english: None,
        derived: None,
    })
}

/// The first enumerator name matching `value` in `enumeration`.
pub(super) fn enumerator_name(enumeration: &str, value: i128) -> Option<&'static str> {
    find_enum(enumeration)?
        .iter()
        .find(|(number, _)| i128::from(*number) == value)
        .map(|&(_, name)| name)
}

/// The enumerator of `value` in the enum named `enumeration`; where several enumerators have
/// the value, each of them in their declaration's order, joined by ` / `.
pub(super) fn enumerator(enumeration: &str, value: i128) -> Option<Named> {
    let enumerators = find_enum(enumeration)?;
    let names: Vec<&str> = enumerators
        .iter()
        .filter(|(number, _)| i128::from(*number) == value)
        .map(|&(_, name)| name)
        .collect();
    enum_named(NameKind::Enum, enumeration, &names)
}

/// Each set bit of `value` named by `enumeration` (`Bits::Mask` tests the enumerator's value
/// as a bitmask; `Bits::Position` tests bit `number`, offset by `word_index * 32` for multi-word
/// bitsets), joined by ` / `; `None` when any set bit has no enumerator or no bit matches.
pub(super) fn flags(enumeration: &str, bits: Bits, value: i128, word_index: u32) -> Option<Named> {
    let raw = u64::try_from(value).ok()?;
    let enumerators = find_enum(enumeration)?;
    let mut names = Vec::new();
    let mut covered = 0u64;
    if raw == 0 {
        if word_index == 0 && matches!(bits, Bits::Mask) {
            for &(number, name) in enumerators {
                if number == 0 {
                    names.push(name);
                }
            }
        }
    } else {
        let word_offset = word_index.checked_mul(32)?;
        for &(number, name) in enumerators {
            let mask = match bits {
                Bits::Mask => u64::try_from(number).ok().filter(|&mask| mask != 0),
                Bits::Position => u32::try_from(number)
                    .ok()
                    .and_then(|bit| bit.checked_sub(word_offset))
                    .filter(|&bit| {
                        let width = if word_index == 0 { u64::BITS } else { 32 };
                        bit < width
                    })
                    .map(|bit| 1u64 << bit),
            };
            let Some(mask) = mask else { continue };
            if (raw & mask) == mask {
                names.push(name);
                covered |= mask;
            }
        }
        if covered != raw {
            return None;
        }
    }
    enum_named(NameKind::Flags, enumeration, &names)
}
