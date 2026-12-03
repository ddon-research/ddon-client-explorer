//! The NPC edit files: rNpcEditData (`.ned`, what an NPC wears) and rCharacterEdit (`.edt`, its
//! look). What the files hold (their versions, sizes, `.ned` counts, and the `.edt` body types,
//! unit types and scar bits), the data checks a look relies on (reported as warnings with their
//! counts), and two NPCs' files read by name. The texture palettes' rows resolved through the
//! archive index, and every edit's eyebrow, makeup and scar looked up in them.

use crate::support::{FamilyInfo, shown, walked};
use ddon_client::Layout;
use ddon_client::character_edit::textures::{
    EYEBROW_PALETTE, PaletteSet, TexturePalettes, TextureRow, edit_textures,
};
use ddon_client::character_edit::{CharacterEdit, EditParam, UnitType};
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::dti::ResPathId;
use ddon_client::npc_edit::{EQUIP_SLOTS, EquipSlot, NpcEditData};
use ddon_client::tbl2::CharacterEditTexturePalette;
use ddon_client_fs::{ArchiveIndex, archive_paths, read_range};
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
#[ignore = "milestone: every NPC equipment file"]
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
#[ignore = "milestone: every character edit file"]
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

/// The texture palette at `path` (an entry path, without its extension) of the loose
/// `character_edit_common` folder.
fn texture_palette(rom: &Path, path: &str) -> CharacterEditTexturePalette {
    let file = format!("character_edit_common/{}.edt_tex_pal", path.replace('\\', "/"));
    let bytes = std::fs::read(rom.join(file)).expect("the palette reads");
    CharacterEditTexturePalette::read(&bytes, Layout::Pc).expect("the palette reads")
}

/// The path of the archive entry with resource id `id`.
fn entry_path(index: &ArchiveIndex, id: ResPathId) -> Option<String> {
    let holder = index.holders_of_key(id).first()?;
    Some(holder.info.path_text())
}

#[test]
#[ignore = "milestone: every character edit file, through the index of every archive"]
fn the_edit_textures_resolve_through_the_archive_index() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let archives = archive_paths(&rom).expect("the archives list");
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let read =
        |archive: &Path, offset: u64, len: usize| read_range(&rom.join(archive), offset, len);
    let index = ArchiveIndex::build(&archives, &read, &cipher);
    let eyebrow = texture_palette(&rom, EYEBROW_PALETTE);
    let palettes: Vec<TexturePalettes> = SETS
        .iter()
        .map(|set| {
            let makeup = texture_palette(&rom, set.makeup_palette());
            let scar = texture_palette(&rom, set.scar_palette());
            TexturePalettes::new(&eyebrow, &makeup, &scar).expect("version 34")
        })
        .collect();
    // Each palette's rows, and how many of them name an archive entry by their `mPath`.
    let resolved = |rows: &[TextureRow]| {
        let found = rows
            .iter()
            .filter(|row| entry_path(&index, row.path).is_some())
            .count();
        (rows.len(), found)
    };
    let makeup: Vec<(usize, usize)> = palettes.iter().map(|set| resolved(&set.makeup)).collect();
    let scar: Vec<(usize, usize)> = palettes.iter().map(|set| resolved(&set.scar)).collect();
    let eyebrows = resolved(&palettes[0].eyebrow);
    eprintln!(
        "conformance: rCharacterEditTexturePalette rows (resolved by mPath through the archive \
         index): makeup pl, np, np_one {makeup:?}; scar pl, np, np_one {scar:?}; eyebrow \
         {eyebrows:?}"
    );
    assert_eq!(makeup, [(26, 26), (26, 26), (27, 27)]);
    assert_eq!(scar, [(23, 23), (28, 28), (28, 28)]);
    assert_eq!(eyebrows, (28, 28));
    every_edit_picks_its_textures_by_uid(&rom, paths, &palettes);
    the_named_edits_pick_their_textures(&rom, &index, &palettes[2]);
}

/// The palette sets, in the order the checks hold their palettes.
const SETS: [PaletteSet; 3] = [PaletteSet::Player, PaletteSet::Npc, PaletteSet::OneOffNpc];

/// Every edit file's three texture fields, looked up in the set of its unit type: by `mUID`
/// each picks a record; as a row number a scar past 0 is past every palette.
fn every_edit_picks_its_textures_by_uid(rom: &Path, paths: &[PathBuf], palettes: &[TexturePalettes]) {
    let (mut edits, mut by_uid, mut scars, mut scar_rows) = (0, 0, 0, 0);
    let mut unpicked = Vec::new();
    for path in files(paths, "edt") {
        let bytes = std::fs::read(path).expect("the file reads");
        let file = CharacterEdit::read(&bytes, Layout::Pc).expect("the file reads");
        let Some(param) = file.param() else {
            continue;
        };
        edits += 1;
        let set = PaletteSet::of(param.unit_type()).and_then(|set| {
            let at = SETS.iter().position(|held| *held == set)?;
            palettes.get(at)
        });
        let Some(set) = set else {
            unpicked.push(path);
            continue;
        };
        let textures = edit_textures(param, set);
        let picked = [textures.eyebrow, textures.makeup, textures.scar]
            .iter()
            .all(|texture| texture.picked.is_ok());
        if picked {
            by_uid += 1;
        } else {
            unpicked.push(path);
        }
        if param.scar != 0 {
            scars += 1;
            if usize::try_from(param.scar).is_ok_and(|row| row < set.scar.len()) {
                scar_rows += 1;
            }
        }
    }
    eprintln!(
        "conformance: rCharacterEdit textures: {edits} files; {by_uid} pick a record for \
         mEyebrowTexNo, mMakeup and mScar by mUID in their unit type's palettes; {scars} with \
         mScar past 0, {scar_rows} of them a row number of their scar palette"
    );
    warn(
        rom,
        "rCharacterEdit files with a texture field no palette record holds",
        &unpicked,
    );
    assert_eq!((edits, by_uid, scar_rows), (610, 610, 0));
}

/// Two one-off NPCs' textures by their archive entries' paths: one whose three fields are 0,
/// and one with a makeup, a scar and the Arisen scar shown.
fn the_named_edits_pick_their_textures(rom: &Path, index: &ArchiveIndex, one_off: &TexturePalettes) {
    let texture_paths = |edit: &str| {
        let textures = edit_textures(&edit_of(rom, edit), one_off);
        [textures.eyebrow, textures.makeup, textures.scar].map(|texture| {
            let picked = texture.picked.expect("a record");
            entry_path(index, picked.path).expect("an archive entry")
        })
    };
    let leo = edit_of(rom, "npc/n0005/obj/np/np400000/edit/n0005_00.edt");
    let leo_textures = edit_textures(&leo, one_off);
    assert_eq!(
        texture_paths("npc/n0005/obj/np/np400000/edit/n0005_00.edt"),
        [
            "obj\\pl\\pl000000\\model\\pl000000_eyebrow_00_BM",
            "obj\\mk\\mk120000\\model\\mk120000_000_BM",
            "obj\\mk\\mk120000\\model\\mk120000_000_BM",
        ]
    );
    assert_eq!(leo_textures.parts_disp.bits(), 0x1000);
    eprintln!(
        "conformance: n0005_00.edt: eyebrow, makeup and scar row 0; UV offset {:?}; mPartsDisp \
         bits {:#x}",
        leo_textures.uv_offset,
        leo_textures.parts_disp.bits()
    );
    let canary = edit_of(rom, "npc/n0549/obj/np/np400000/edit/n0549_00.edt");
    assert_eq!(
        (canary.unit_type(), canary.makeup, canary.scar, canary.flag),
        (UnitType::OneOffNpc, 16, 101, 5)
    );
    let canary_paths = texture_paths("npc/n0549/obj/np/np400000/edit/n0549_00.edt");
    assert_eq!(
        canary_paths[1..],
        [
            "obj\\mk\\mk120000\\model\\mk120000_016_BM",
            "obj\\mk\\mk120000\\model\\mk120000_101_BM",
        ]
    );
    assert_eq!(
        edit_textures(&canary, one_off).parts_disp.bits(),
        0x3000
    );
}
