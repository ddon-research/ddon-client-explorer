//! The parts display: what every montage's `kind` bytes name, the part-list files, the data
//! checks the display relies on (reported as warnings with their counts), and one NPC's look
//! computed from its named files.

use crate::support::{FamilyInfo, shown, walked};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::model::ModelFile;
use ddon_client::montage::parts::Part;
use ddon_client::montage::{ModelMontage, Montage};
use ddon_client::parts_display::{
    Display, DisplayInput, EQUIP_SLOT_LIST, FirstWeapon, Piece, Scars, Slot, display,
};
use ddon_client::parts_info::{EquipPartsInfo, PartsTable, PlPartsInfo};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

// The part-list classes, counted by version status.
pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &["rPlPartsInfo", "rEquipPartsInfo"],
    ..FamilyInfo::NONE
};

/// The body-part lists, under `rom`.
const PL_PARTS: [&str; 2] = [
    "character_edit_common/obj/pl/pl000000/param/etc/pl_parts.psi",
    "game_common/obj/pl/pl000000/param/etc/pl_parts.psi",
];
/// The equipment-part lists, under `rom`.
const EQUIP_PARTS: &str = "character_edit_common/obj/pl/pl000000/param/etc/equip_parts.epi";

/// `sizeof(MONTAGE)`.
const MONTAGE_SIZE: usize = 0x28;
/// The lists after the Pawn scar's, whose parts would overwrite the scars' bits.
const AFTER_SCARS: usize = 11;

/// What the montages' `kind` bytes name.
#[derive(Default)]
struct Kinds {
    /// The version 10 files.
    files: usize,
    /// The `MONTAGE`s, and those whose every byte for a `type` some part has names one of its
    /// parts or is 255.
    montages: usize,
    named: usize,
    /// The bytes for a `type` some part has: those that are 255, name a part, name none, and
    /// are 32 or more.
    bytes: usize,
    hiding: usize,
    naming: usize,
    naming_none: usize,
    wide: usize,
    /// `PARTS` rows whose `type` is past the 32 `kind` bytes.
    types_past_kind: usize,
    /// Files whose `montage_max` exceeds `montage_num`.
    more_entries_than_montages: usize,
    /// Files whose `hide` block, to the `se` offset, holds fewer than `montage_max` words, the
    /// entries `getHideInfo` may read.
    hide_short: Vec<String>,
}

impl Kinds {
    fn add(&mut self, montage: &Montage, path: String) {
        self.files += 1;
        let parts = montage.parts().unwrap_or_default();
        self.types_past_kind += parts.iter().filter(|part| part.part_type >= 32).count();
        self.more_entries_than_montages += usize::from(montage.montage_max > montage.montage_num);
        let room = match (montage.hide.0, montage.se.0) {
            (Some(hide), Some(se)) => se.saturating_sub(hide) / 4,
            _ => 0,
        };
        if room < montage.montage_max {
            self.hide_short.push(path);
        }
        let types: BTreeSet<u16> = parts
            .iter()
            .map(|part| part.part_type)
            .filter(|&part_type| part_type != 0 && part_type < 32)
            .collect();
        let start = montage.montage.0.and_then(|at| usize::try_from(at).ok());
        for index in 0..usize::try_from(montage.montage_num).unwrap_or(0) {
            let Some(kind) = start
                .map(|start| start + MONTAGE_SIZE * index)
                .and_then(|at| montage.data.0.get(at..at + 32))
            else {
                continue;
            };
            self.montages += 1;
            let mut all = true;
            for &part_type in &types {
                let byte = kind[usize::from(part_type)];
                self.bytes += 1;
                if byte >= 32 && byte != 255 {
                    self.wide += 1;
                }
                if byte == 255 {
                    self.hiding += 1;
                } else if names(&parts, part_type, byte) {
                    self.naming += 1;
                } else {
                    self.naming_none += 1;
                    all = false;
                }
            }
            self.named += usize::from(all);
        }
    }
}

/// Whether `byte` draws a part of `part_type`.
fn names(parts: &[Part], part_type: u16, byte: u8) -> bool {
    parts
        .iter()
        .any(|part| part.part_type == part_type && (part.group >> (byte & 31)) & 1 == 1)
}

/// A version 10 montage, `None` for another version or a file that does not read.
pub(crate) fn montage_of(bytes: &[u8]) -> Option<Montage> {
    match ModelMontage::read(bytes, Layout::Pc).ok()? {
        ModelMontage::V10(montage) => Some(montage),
        ModelMontage::Unknown { .. } => None,
    }
}

#[test]
#[ignore = "milestone: every montage"]
fn every_montage_s_kind_bytes_are_counted() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let mut kinds = Kinds::default();
    for path in paths.iter().filter(|path| has_extension(path, "dmt")) {
        let bytes = std::fs::read(path).expect("the montage reads");
        if let Some(montage) = montage_of(&bytes) {
            kinds.add(&montage, shown(path, &rom));
        }
    }
    eprintln!(
        "conformance: parts: {} montage files, {} MONTAGEs (MONTAGE::kind), {} whose every byte \
         for a PARTS::type names a PARTS row of that type (PARTS::group bit) or is 255",
        kinds.files, kinds.montages, kinds.named
    );
    eprintln!(
        "conformance: parts: {} kind bytes for a PARTS::type: {} are 255, {} name a row, {} \
         name none, {} are 32 or more; {} PARTS rows have a type past the 32 kind bytes",
        kinds.bytes,
        kinds.hiding,
        kinds.naming,
        kinds.naming_none,
        kinds.wide,
        kinds.types_past_kind
    );
    eprintln!(
        "conformance: parts: {} montage files have more mindex entries than MONTAGEs \
         (HEADER::montage_max above HEADER::montage_num)",
        kinds.more_entries_than_montages
    );
    eprintln!(
        "conformance: parts: warning: {} montage files whose hide block (HEADER::hide to \
         HEADER::se) holds fewer than montage_max words{}",
        kinds.hide_short.len(),
        listed(&kinds.hide_short)
    );
    eprintln!(
        "conformance: parts: warning: {} kind bytes name no PARTS row",
        kinds.naming_none
    );
    assert!(kinds.files > 0, "no montage file");
}

/// Up to five of `paths`, after a colon.
pub(crate) fn listed(paths: &[String]) -> String {
    if paths.is_empty() {
        return String::new();
    }
    let more = paths.len().saturating_sub(5);
    let first = paths[..paths.len().min(5)].join(", ");
    if more > 0 {
        format!(": {first} and {more} more")
    } else {
        format!(": {first}")
    }
}

pub(crate) fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension().is_some_and(|ext| ext == extension)
}

/// The body-part lists of `rom`'s `path`.
fn pl_parts(rom: &Path, path: &str) -> (Vec<u8>, PartsTable) {
    let bytes = std::fs::read(rom.join(path)).expect("the body-part lists read");
    let read = PlPartsInfo::read(&bytes, Layout::Pc).expect("version 1 reads");
    let table = read.table().expect("version 1").clone();
    (bytes, table)
}

/// The equipment-part lists.
fn equip_parts(rom: &Path) -> PartsTable {
    let bytes = std::fs::read(rom.join(EQUIP_PARTS)).expect("the equipment-part lists read");
    let read = EquipPartsInfo::read(&bytes, Layout::Pc).expect("version 1 reads");
    assert_eq!(read.write(Layout::Pc).as_ref(), Ok(&bytes));
    read.table().expect("version 1").clone()
}

#[test]
fn the_part_lists_read_and_hold_no_scar_after_their_list() {
    let Some((rom, _)) = walked() else {
        return;
    };
    let tables: Vec<_> = PL_PARTS.iter().map(|path| pl_parts(&rom, path)).collect();
    for (bytes, table) in &tables {
        let written = PlPartsInfo::V1(table.clone()).write(Layout::Pc);
        assert_eq!(written.as_ref(), Ok(bytes));
    }
    let equip = equip_parts(&rom);
    eprintln!(
        "conformance: parts: rPlPartsInfo {} files and rEquipPartsInfo 1 file, {} lists and {} \
         lists, each written back byte for byte",
        tables.len(),
        tables[0].1.lists.len(),
        equip.lists.len()
    );
    let late_scars = tables
        .iter()
        .flat_map(|(_, table)| table.lists.iter().skip(AFTER_SCARS))
        .flat_map(|list| &list.parts)
        .filter(|part| matches!(part, 13 | 14))
        .count();
    eprintln!(
        "conformance: parts: warning: {late_scars} scar parts (13, 14) in a body-part list \
         after list 10"
    );
    let same = tables[0].0 == tables[1].0;
    eprintln!(
        "conformance: parts: warning: the two pl_parts.psi files (character_edit_common, \
         game_common) are {}",
        if same { "equal" } else { "different" }
    );
}

/// One of Leo's pieces: its slot, folder under `rom/armor`, model name, `ModelParts`, the hide
/// word it gives and `ColorNo`.
pub(crate) struct LeoPiece {
    slot: Slot,
    pub(crate) name: &'static str,
    pub(crate) model_parts: u32,
    hide: u32,
    pub(crate) color_no: i32,
}

/// Leo's (n0005) look 00, with the `ModelParts` and `ColorNo` of its items and the hide word
/// each gives.
pub(crate) const LEO: [LeoPiece; 6] = [
    LeoPiece {
        slot: Slot::ArmorBody,
        name: "ab210000",
        model_parts: 2,
        hide: 0x1000,
        color_no: 20,
    },
    LeoPiece {
        slot: Slot::ArmorArm,
        name: "aa200000",
        model_parts: 2,
        hide: 0x4400,
        color_no: 20,
    },
    LeoPiece {
        slot: Slot::ArmorLeg,
        name: "al230000",
        model_parts: 1,
        hide: 0xa_0000,
        color_no: 20,
    },
    LeoPiece {
        slot: Slot::WearBody,
        name: "wb240000",
        model_parts: 0,
        hide: 0x200,
        color_no: 20,
    },
    LeoPiece {
        slot: Slot::WearLeg,
        name: "wl250000",
        model_parts: 0,
        hide: 0x3_8000,
        color_no: 20,
    },
    LeoPiece {
        slot: Slot::ArmorAccessory,
        name: "ac260000",
        model_parts: 0,
        hide: 0,
        color_no: 20,
    },
];

/// A model's part numbers, each once.
fn model_parts(path: &Path) -> Vec<u16> {
    let bytes = std::fs::read(path).expect("the model reads");
    let ModelFile::V210(model) = ModelFile::read(&bytes, Layout::Pc).expect("the model reads")
    else {
        return Vec::new();
    };
    let parts: BTreeSet<u16> = model
        .primitives
        .iter()
        .map(|primitive| primitive.parts_no)
        .collect();
    parts.into_iter().collect()
}

/// A piece's file of `extension` under `rom/armor/<name>_00`.
pub(crate) fn piece_file(rom: &Path, name: &str, extension: &str) -> PathBuf {
    let kind = &name[..2];
    rom.join(format!(
        "armor/{name}_00/obj/{kind}/{name}/model/{name}_00.{extension}"
    ))
}

/// Leo's pieces' montages and model part numbers, each montage's hide word checked and each
/// model's parts reported against its slot's equipment list.
fn leo_pieces(rom: &Path, equip_parts: &PartsTable) -> (Vec<Montage>, Vec<Vec<u16>>) {
    let montages: Vec<Montage> = LEO
        .iter()
        .map(|piece| {
            let bytes = std::fs::read(piece_file(rom, piece.name, "dmt")).expect("reads");
            montage_of(&bytes).expect("a version 10 montage")
        })
        .collect();
    let parts: Vec<Vec<u16>> = LEO
        .iter()
        .map(|piece| model_parts(&piece_file(rom, piece.name, "mod")))
        .collect();
    for ((piece, montage), parts) in LEO.iter().zip(&montages).zip(&parts) {
        assert_eq!(
            montage.hide(piece.model_parts),
            Some(piece.hide),
            "{}",
            piece.name
        );
        let list = equip_parts
            .list(EQUIP_SLOT_LIST[piece.slot.index()])
            .unwrap_or_default();
        let outside: Vec<u16> = parts
            .iter()
            .copied()
            .filter(|&part| !list.contains(&i16::try_from(part).unwrap_or(-1)))
            .collect();
        eprintln!(
            "conformance: parts: Leo {} (modelType {}): parts {parts:?}, {} outside its slot's \
             equipment list {outside:?}",
            piece.name,
            montage.model_type,
            outside.len()
        );
    }
    (montages, parts)
}

#[test]
fn leo_s_look_draws_the_parts_the_game_draws() {
    let Some((rom, _)) = walked() else {
        return;
    };
    let (_, pl_parts) = pl_parts(&rom, PL_PARTS[0]);
    let equip_parts = equip_parts(&rom);
    let (montages, parts) = leo_pieces(&rom, &equip_parts);
    let pieces: Vec<Piece<'_>> = LEO
        .iter()
        .zip(&montages)
        .zip(&parts)
        .map(|((piece, montage), parts)| Piece {
            slot: piece.slot,
            model_type: montage.model_type,
            montage: Some(montage),
            model_parts: piece.model_parts,
            parts,
        })
        .collect();
    let body = model_parts(&rom.join("Human/obj/pl/pl000000/model/pl000000_00.mod"));
    let hair = model_parts(&rom.join("edit/hr101003_mod/obj/hr/hr101003/model/hr101003.mod"));
    // n0005_00.edt's mFlag is 0: neither scar is set. Leo holds a sword and a shield.
    let input = DisplayInput {
        body: &body,
        pieces: &pieces,
        hair: &hair,
        beard: &[],
        makeup: &[],
        pl_parts: &pl_parts,
        equip_parts: &equip_parts,
        scars: Scars::from_flag(0),
        weapon: FirstWeapon::Other,
    };
    let display = display(&input).expect("the montages read");
    eprintln!(
        "conformance: parts: Leo look 00: hide word 0x{:x}; body {:?} of {body:?}; hair {:?}; \
         underwear {:?}",
        display.hide, display.body, display.hair, display.underwear
    );
    for (piece, drawn) in LEO.iter().zip(&display.pieces) {
        eprintln!(
            "conformance: parts: Leo look 00: {} draws {drawn:?}",
            piece.name
        );
    }
    check_leo(&display);
}

/// Leo's look 00 as the game draws it: each piece's parts, the body's, and the body armour's
/// coat flap (parts 132-136).
fn check_leo(display: &Display) {
    let set = |parts: &[u16]| parts.iter().copied().collect::<BTreeSet<u16>>();
    let expected = [
        set(&[130, 131, 132, 133, 134, 135, 137, 140]),
        set(&[150, 151, 152, 153]),
        set(&[160, 161, 162]),
        set(&[100, 101]),
        set(&[110]),
        set(&[170, 171]),
    ];
    for ((piece, drawn), expected) in LEO.iter().zip(&display.pieces).zip(&expected) {
        assert_eq!(drawn, expected, "{}", piece.name);
    }
    for part in [1, 2, 3, 4, 5] {
        assert!(display.body.contains(&part), "body part {part} drawn");
    }
    for part in [6, 7, 8, 9, 10, 13, 14] {
        assert!(!display.body.contains(&part), "body part {part} hidden");
    }
    let flap: Vec<String> = (132..=136)
        .map(|part| {
            let drawn = display.pieces[0].contains(&part);
            format!("{part} {}", if drawn { "drawn" } else { "hidden" })
        })
        .collect();
    eprintln!(
        "conformance: parts: Leo look 00: armor-body ab210000_00 parts 132-136: {}",
        flap.join(", ")
    );
    assert_eq!(
        (132..=136)
            .filter(|part| display.pieces[0].contains(part))
            .count(),
        4,
        "132-135 drawn, 136 hidden"
    );
}
