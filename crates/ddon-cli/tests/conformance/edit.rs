//! The NPC edit files: rNpcEditData (`.ned`, what an NPC wears) and rCharacterEdit (`.edt`, its
//! look). What the files hold (their versions, sizes, `.ned` counts, and the `.edt` body types,
//! unit types and scar bits), the data checks a look relies on (reported as warnings with their
//! counts), and two NPCs' files read by name.

use crate::support::{FamilyInfo, shown, walked};
use ddon_client::Layout;
use ddon_client::character_edit::{CharacterEdit, EditParam, UnitType};
use ddon_client::core::Resource;
use ddon_client::npc_edit::{EQUIP_SLOTS, EquipSlot, NpcEditData};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

// The edit classes, counted by version status and crossed to the PS4 layout and back.
pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &["rNpcEditData", "rCharacterEdit"],
    same_crossed: &["rNpcEditData", "rCharacterEdit"],
    ..FamilyInfo::NONE
};

/// How many files hold each value.
type Histogram<K> = BTreeMap<K, usize>;

/// The files of `extension`, in path order.
fn files<'a>(paths: &'a [PathBuf], extension: &str) -> Vec<&'a PathBuf> {
    paths
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == extension))
        .collect()
}

/// The version word of a file, `None` for one shorter than its header.
fn version(bytes: &[u8]) -> Option<u32> {
    bytes
        .get(4..8)
        .and_then(|word| word.try_into().ok())
        .map(u32::from_le_bytes)
}

/// The values a histogram holds, as a report shows them.
fn listed<K: std::fmt::Display>(histogram: &Histogram<K>) -> String {
    histogram
        .iter()
        .map(|(value, count)| format!("{value}: {count}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A warning line with its count and the first few files.
fn warn(rom: &Path, what: &str, files: &[&PathBuf]) {
    let first: Vec<String> = files.iter().take(3).map(|path| shown(path, rom)).collect();
    eprintln!(
        "conformance: warning: {} {what}{}",
        files.len(),
        if first.is_empty() {
            String::new()
        } else {
            format!(" (first: {})", first.join(", "))
        }
    );
}

#[test]
fn the_npc_equipment_files_read_with_their_counts() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let ned = files(paths, "ned");
    let (mut versions, mut sizes, mut counts) = (Histogram::new(), Histogram::new(), Histogram::new());
    let mut bytes_total = 0;
    let mut other_count = Vec::new();
    for path in &ned {
        let bytes = std::fs::read(path).expect("the file reads");
        bytes_total += bytes.len();
        *versions.entry(version(&bytes).unwrap_or(0)).or_default() += 1;
        *sizes.entry(bytes.len()).or_default() += 1;
        let file = NpcEditData::read(&bytes, Layout::Pc).expect("the file reads");
        if let Some(edit) = file.edit() {
            *counts.entry(edit.equip.0.len()).or_default() += 1;
            if edit.equip.0.len() != EQUIP_SLOTS {
                other_count.push(*path);
            }
        }
    }
    eprintln!(
        "conformance: rNpcEditData: {} files, {bytes_total} bytes; versions {}; sizes {}; counts {}",
        ned.len(),
        listed(&versions),
        listed(&sizes),
        listed(&counts)
    );
    warn(&rom, "rNpcEditData files hold a count other than 16", &other_count);
    assert_eq!(ned.len(), 585);

    let leo = std::fs::read(rom.join("npc/n0005/obj/np/np400000/edit/n0005_00.ned"))
        .expect("n0005_00.ned reads");
    let leo = NpcEditData::read(&leo, Layout::Pc).expect("n0005_00.ned reads");
    let worn = [
        (EquipSlot::WepMain, 10104),
        (EquipSlot::WepSub, 10107),
        (EquipSlot::ArmorBody, 10120),
        (EquipSlot::WearBody, 10122),
        (EquipSlot::ArmorArm, 10119),
        (EquipSlot::ArmorLeg, 10121),
        (EquipSlot::WearLeg, 10123),
        (EquipSlot::Accessory, 10124),
    ];
    for (slot, item) in worn {
        assert_eq!(leo.equipment(slot), Some(item), "n0005_00.ned {}", slot.name());
    }
    let slots: Vec<String> = EquipSlot::ALL
        .iter()
        .map(|slot| format!("{} {}", slot.name(), leo.equipment(*slot).unwrap_or(0)))
        .collect();
    eprintln!(
        "conformance: n0005_00.ned: {}; mItem {}",
        slots.join(", "),
        leo.item().unwrap_or(0)
    );
}

/// What the `.edt` files hold, counted.
#[derive(Default)]
struct Looks {
    versions: Histogram<u32>,
    sizes: Histogram<usize>,
    body_types: Histogram<u8>,
    unit_types: Histogram<u32>,
    scar_bits: Histogram<u32>,
}

#[test]
fn the_character_edit_files_read_with_their_values() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let edt = files(paths, "edt");
    let mut looks = Looks::default();
    let (mut not_one_off, mut beard_unloaded) = (Vec::new(), Vec::new());
    for path in &edt {
        let bytes = std::fs::read(path).expect("the file reads");
        *looks.versions.entry(version(&bytes).unwrap_or(0)).or_default() += 1;
        *looks.sizes.entry(bytes.len()).or_default() += 1;
        let file = CharacterEdit::read(&bytes, Layout::Pc).expect("the file reads");
        let Some(param) = file.param() else {
            continue;
        };
        *looks.body_types.entry(param.body_type()).or_default() += 1;
        *looks.unit_types.entry(param.unit_type).or_default() += 1;
        *looks.scar_bits.entry(param.flag & 0xf).or_default() += 1;
        if param.unit_type() != UnitType::OneOffNpc {
            not_one_off.push(*path);
        }
        if param.beard != 0 && param.body_type() != 0 {
            beard_unloaded.push(*path);
        }
    }
    eprintln!(
        "conformance: rCharacterEdit: {} files; versions {}; sizes {}; mBodyType {}; \
         mUnitType {}; mFlag & 0xf {}",
        edt.len(),
        listed(&looks.versions),
        listed(&looks.sizes),
        listed(&looks.body_types),
        listed(&looks.unit_types),
        listed(&looks.scar_bits)
    );
    warn(
        &rom,
        "rCharacterEdit files whose mUnitType is not UNIT_TYPE_ONEOFF_NPC (3)",
        &not_one_off,
    );
    warn(
        &rom,
        "rCharacterEdit files with mBeard set and mBodyType not 0, whose beard does not load",
        &beard_unloaded,
    );
    assert_eq!(edt.len(), 610);

    let leo = edit_of(&rom, "npc/n0005/obj/np/np400000/edit/n0005_00.edt");
    let colors = leo.colors();
    assert_eq!(
        (leo.unit_type(), leo.body_type(), leo.flag),
        (UnitType::OneOffNpc, 0, 0),
        "n0005_00.edt"
    );
    assert_eq!(
        (colors.parts.hair, colors.parts.beard),
        (1003, 0),
        "n0005_00.edt"
    );
    assert_eq!(
        [
            colors.skin,
            colors.hair,
            colors.beard,
            colors.eyebrow,
            colors.r_eye,
            colors.l_eye
        ],
        [1, 2, 12, 23, 19, 19],
        "n0005_00.edt"
    );
    eprintln!("conformance: n0005_00.edt: {colors:?}");
    let other = edit_of(&rom, "npc/n1013/obj/np/np400000/edit/n1013_00.edt");
    assert_eq!(
        (other.unit_type(), other.body_type()),
        (UnitType::OneOffNpc, 1),
        "n1013_00.edt"
    );
    eprintln!(
        "conformance: n1013_00.edt: mUnitType 3, mBodyType 1, {:?}",
        other.colors()
    );
}

/// The edit of the version 23 file at `path` under `rom`.
fn edit_of(rom: &Path, path: &str) -> EditParam {
    let bytes = std::fs::read(rom.join(path)).expect("the file reads");
    CharacterEdit::read(&bytes, Layout::Pc)
        .expect("the file reads")
        .param()
        .cloned()
        .expect("version 23")
}
