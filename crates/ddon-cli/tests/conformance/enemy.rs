//! The enemy montages: what every `.dme` holds (its counts, the groups, bytes and types its
//! parts take), the data checks the montages rely on (reported as warnings with their
//! counts), and two enemies' parts computed from their named files. An enemy's think data and
//! a flying enemy's parameters, each read from its named file and written back; each enemy
//! linkage file, read and written back.

use crate::parts::{has_extension, listed};
use crate::support::{FamilyInfo, rom, shown, walked};
use ddon_client::Layout;
use ddon_client::char_param_enemy::CharParamEnemy;
use ddon_client::core::Resource;
use ddon_client::linkage_enemy::LinkageEnemy;
use ddon_client::model::ModelFile;
use ddon_client::montage::parts::Part;
use ddon_client::montage_em::{MindexEntry, ModelMontageEm, MontageBits, MontageEm};
use ddon_client::tbl2::BitTable;
use ddon_client::think_data::{ThinkData, ThinkTable};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

// The enemy classes, counted by version status; the parameters cross to the PS4 and back.
pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &[
        "rDDOModelMontageEm",
        "rkThinkData",
        "rCharParamEnemy",
        "rLinkageEnemy",
    ],
    same_crossed: &["rCharParamEnemy"],
    ..FamilyInfo::NONE
};

/// The montage numbers the bit data holds.
const MONTAGE_BITS: u32 = 64;

/// What the `.dme` files hold.
#[derive(Default)]
struct Census {
    files: usize,
    bytes: usize,
    versions: BTreeMap<u32, usize>,
    montage_num: BTreeMap<u32, usize>,
    montage_max: BTreeMap<u32, usize>,
    color_num: BTreeMap<u32, usize>,
    /// The parts whose `group` has more than one bit, the bytes of 2 or more for a `type` some
    /// part has, and the type-0 parts, each with the files that hold one.
    multi_bit: usize,
    multi_bit_files: Vec<String>,
    wide_bytes: usize,
    wide_files: Vec<String>,
    type_0: usize,
    type_0_files: Vec<String>,
    /// The data checks: `mindex` entries that are no `MONTAGE`'s start; non-255 bytes for a
    /// `type` some part has that draw no part of that type; montage ids past the bit data;
    /// colour records whose `index` reaches past the `.mod` beside the file.
    outside: usize,
    naming_none: usize,
    naming_none_files: Vec<String>,
    high_ids: usize,
    high_id_files: Vec<String>,
    with_model: usize,
    past_materials: usize,
    past_material_files: Vec<String>,
}

impl Census {
    fn add(&mut self, montage: &MontageEm, path: &Path, shown: String) {
        let parts = montage.parts().expect("PARTS reads");
        let montages = montage.montages().expect("MONTAGE reads");
        *self.montage_num.entry(montage.montage_num).or_default() += 1;
        *self.montage_max.entry(montage.montage_max).or_default() += 1;
        *self.color_num.entry(montage.color_num).or_default() += 1;
        let multi_bit = parts.iter().filter(|p| p.group.count_ones() > 1).count();
        let type_0 = parts.iter().filter(|p| p.part_type == 0).count();
        let types: BTreeSet<u16> = parts
            .iter()
            .map(|part| part.part_type)
            .filter(|&part_type| part_type != 0 && part_type < 32)
            .collect();
        let (mut wide, mut naming_none) = (0, 0);
        for record in &montages {
            for &part_type in &types {
                let byte = record.kind[usize::from(part_type)];
                wide += usize::from(byte >= 2 && byte != 255);
                naming_none += usize::from(byte != 255 && !draws(&parts, part_type, byte));
            }
        }
        let high_ids = montages
            .iter()
            .filter(|record| record.id >= MONTAGE_BITS)
            .count();
        let outside = montage
            .mindex()
            .expect("mindex reads")
            .iter()
            .filter(|entry| matches!(entry, MindexEntry::Outside(_)))
            .count();
        self.outside += outside;
        for (count, total, files) in [
            (multi_bit, &mut self.multi_bit, &mut self.multi_bit_files),
            (wide, &mut self.wide_bytes, &mut self.wide_files),
            (type_0, &mut self.type_0, &mut self.type_0_files),
            (naming_none, &mut self.naming_none, &mut self.naming_none_files),
            (high_ids, &mut self.high_ids, &mut self.high_id_files),
        ] {
            *total += count;
            if count > 0 {
                files.push(format!("{shown} ({count})"));
            }
        }
        let Some(materials) = material_count(&path.with_extension("mod")) else {
            return;
        };
        self.with_model += 1;
        let past = montage
            .colors()
            .expect("COLOR_INFO reads")
            .iter()
            .flatten()
            .filter(|record| usize::try_from(record.index).map_or(true, |at| at >= materials))
            .count();
        self.past_materials += past;
        if past > 0 {
            self.past_material_files.push(shown);
        }
    }
}

/// Whether `byte` draws a part of `part_type` (bit `byte & 31` of its `group`).
fn draws(parts: &[Part], part_type: u16, byte: u8) -> bool {
    parts
        .iter()
        .any(|part| part.part_type == part_type && (part.group >> (byte & 31)) & 1 == 1)
}

/// The material count of the version 210 model at `path`, `None` without one.
fn material_count(path: &Path) -> Option<usize> {
    let bytes = std::fs::read(path).ok()?;
    match ModelFile::read(&bytes, Layout::Pc).ok()? {
        ModelFile::V210(model) => Some(model.materials.len()),
        ModelFile::Unknown { .. } => None,
    }
}

/// A count map as `value×count` pairs.
fn histogram(map: &BTreeMap<u32, usize>) -> String {
    map.iter()
        .map(|(value, count)| format!("{value}×{count}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A version 2 montage, `None` for another version.
fn montage_em(bytes: &[u8]) -> Option<MontageEm> {
    match ModelMontageEm::read(bytes, Layout::Pc).expect("the montage reads") {
        ModelMontageEm::V2(montage) => Some(montage),
        ModelMontageEm::Unknown { .. } => None,
    }
}

#[test]
#[ignore = "milestone: every enemy montage"]
fn every_enemy_montage_is_counted() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let mut census = Census::default();
    for path in paths.iter().filter(|path| has_extension(path, "dme")) {
        let bytes = std::fs::read(path).expect("the montage reads");
        census.files += 1;
        census.bytes += bytes.len();
        let version = bytes.get(4..8).map_or(0, |word| {
            u32::from_le_bytes(word.try_into().expect("four bytes"))
        });
        *census.versions.entry(version).or_default() += 1;
        if let Some(montage) = montage_em(&bytes) {
            census.add(&montage, path, shown(path, &rom));
        }
    }
    eprintln!(
        "conformance: enemy: {} .dme files, {} bytes; versions {}",
        census.files,
        census.bytes,
        histogram(&census.versions)
    );
    eprintln!(
        "conformance: enemy: montage_num {}",
        histogram(&census.montage_num)
    );
    eprintln!(
        "conformance: enemy: montage_max {}",
        histogram(&census.montage_max)
    );
    eprintln!(
        "conformance: enemy: color_num {}",
        histogram(&census.color_num)
    );
    let lines = [
        (
            "parts whose PARTS::group has more than one bit",
            census.multi_bit,
            &census.multi_bit_files,
        ),
        (
            "kind bytes of 2 or more (not 255) for a PARTS::type",
            census.wide_bytes,
            &census.wide_files,
        ),
        (
            "parts of PARTS::type 0, which no montage draws",
            census.type_0,
            &census.type_0_files,
        ),
    ];
    for (what, count, files) in lines {
        eprintln!(
            "conformance: enemy: {count} {what}, in {} files{}",
            files.len(),
            listed(files)
        );
    }
    eprintln!(
        "conformance: enemy: warning: {} mindex entries outside montage",
        census.outside
    );
    eprintln!(
        "conformance: enemy: warning: {} kind bytes name no PARTS row of their type, in {} \
         files{}",
        census.naming_none,
        census.naming_none_files.len(),
        listed(&census.naming_none_files)
    );
    eprintln!(
        "conformance: enemy: warning: {} MONTAGE::id values of 64 or more, outside the bit \
         data, in {} files{}",
        census.high_ids,
        census.high_id_files.len(),
        listed(&census.high_id_files)
    );
    eprintln!(
        "conformance: enemy: warning: of {} files with a .mod beside them, {} COLOR_INFO \
         records in {} files have an index at or past the model's material count{}",
        census.with_model,
        census.past_materials,
        census.past_material_files.len(),
        listed(&census.past_material_files)
    );
    assert!(census.files > 0, "no .dme file");
}

/// An enemy's named files: its montage, its bit table and the montages the canary applies.
struct Enemy {
    montage: &'static str,
    bits: &'static str,
    /// The montage the enemy is spawned with and the bit table's record and command its status
    /// change applies on its first frame.
    spawn: u32,
    record: usize,
    command: i32,
    /// The montage numbers set after the command.
    expected_bits: &'static [u32],
}

const EM010160: Enemy = Enemy {
    montage: "EM/EM010160/obj/em/em010160/model/em010160.dme",
    bits: "EM/EM010160/obj/em/em010160/params/montageBit.btb",
    spawn: 0,
    record: 0,
    command: 4,
    expected_bits: &[0],
};

const EM010161: Enemy = Enemy {
    montage: "EM/EM010161/obj/em/em010161/model/em010161.dme",
    bits: "EM/EM010161/obj/em/em010161/params/montageBit.btb",
    spawn: 0,
    record: 0,
    command: 4,
    expected_bits: &[0, 10],
};

/// The parts each montage alone draws, and the parts the set draws.
fn drawn_parts(rom: &Path, enemy: &Enemy) -> (Vec<(u32, BTreeSet<u16>)>, BTreeSet<u16>) {
    let bytes = std::fs::read(rom.join(enemy.montage)).expect("the montage reads");
    let montage = montage_em(&bytes).expect("version 2");
    let table = std::fs::read(rom.join(enemy.bits)).expect("the bit table reads");
    let table = BitTable::read(&table, Layout::Pc).expect("the bit table reads");
    let bits = MontageBits(1 << enemy.spawn)
        .command(&table, enemy.record, enemy.command)
        .expect("the record");
    assert_eq!(
        bits.montages().collect::<Vec<_>>(),
        enemy.expected_bits,
        "{}",
        enemy.montage
    );
    let alone = bits
        .montages()
        .map(|no| {
            let drawn = montage
                .visible(MontageBits(1 << no))
                .expect("the montage applies")
                .drawn();
            (no, drawn)
        })
        .collect();
    let all = montage.visible(bits).expect("the montages apply").drawn();
    (alone, all)
}

#[test]
fn two_enemies_draw_the_parts_their_montage_bits_choose() {
    let Some(rom) = rom() else {
        return;
    };
    // The lists read with a group bit of the byte plus one, for montages 0 and 10.
    let byte_plus_one: BTreeMap<u32, BTreeSet<u16>> = BTreeMap::from([
        (
            0,
            BTreeSet::from([
                0, 1, 4, 5, 6, 7, 9, 10, 16, 21, 22, 25, 26, 29, 30, 31, 32,
            ]),
        ),
        (10, BTreeSet::from([100])),
    ]);
    for enemy in [EM010160, EM010161] {
        let (alone, all) = drawn_parts(&rom, &enemy);
        for (no, drawn) in &alone {
            let other = byte_plus_one.get(no);
            let differs = other.is_some_and(|other| other != drawn);
            eprintln!(
                "conformance: enemy: {} montage {no} draws {drawn:?}{}",
                enemy.montage,
                if differs {
                    format!(
                        "; a group bit of the byte plus one would draw {:?}",
                        other.cloned().unwrap_or_default()
                    )
                } else {
                    String::new()
                }
            );
        }
        eprintln!(
            "conformance: enemy: {} with montages {:?} draws {all:?}",
            enemy.montage, enemy.expected_bits
        );
        assert!(!all.is_empty(), "{}", enemy.montage);
    }
}

#[test]
fn an_enemys_think_data_gives_its_tables_and_writes_back() {
    let Some(rom) = rom() else {
        return;
    };
    let file = "EM/EM010206/obj/em/emParams/think010200.pen";
    let bytes = std::fs::read(rom.join(file)).expect("reads");
    let model = ThinkData::read(&bytes, Layout::Pc).expect("reads");
    let tables = match &model {
        ThinkData::V20(think) => Some(&think.tables.0),
        ThinkData::Unknown { .. } => None,
    };
    let rows = |tables: &Vec<ThinkTable>| tables.iter().map(|table| table.0.len()).sum();
    // 38 tables, the first of 11 rows, 495 rows in all.
    assert_eq!(tables.map(Vec::len), Some(38));
    let first = tables.and_then(|tables| tables.first());
    assert_eq!(first.map(|table| table.0.len()), Some(11));
    assert_eq!(tables.map(rows), Some(495_usize));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn a_flying_enemys_parameters_give_its_values_and_write_back() {
    let Some(rom) = rom() else {
        return;
    };
    let file = "EM/EM100105/obj/em/em015300/params/em015300.cpe";
    let bytes = std::fs::read(rom.join(file)).expect("reads");
    let model = CharParamEnemy::read(&bytes, Layout::Pc).expect("reads");
    let values = match &model {
        CharParamEnemy::V10(param) => Some((
            param.enemy.attack_base_phys.0,
            param.enemy.evaluation_pl_jobs.0.len(),
            param.fly.as_ref().map(|fly| fly.hover_altitude.0.len()),
        )),
        CharParamEnemy::Unknown { .. } => None,
    };
    // A physical attack base of 170, a weight for each of ten jobs, four hover altitudes.
    assert_eq!(values, Some((170.0, 10, Some(4))));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest::rstest]
#[case::six_enemies("EM/EM022000/obj/em/em022000/le/em022000.lae", 6, 5)]
#[case::nine_enemies("EM/EM080400/obj/em/em080400/le/em080400.lae", 9, 10)]
#[case::no_enemy("EM/EM080500/obj/em/em080500/le/em080500.lae", 0, 3)]
fn an_enemys_linkage_gives_its_lists_and_writes_back(
    #[case] file: &str,
    #[case] enemies: usize,
    #[case] params: u8,
) {
    let Some(rom) = rom() else {
        return;
    };
    let bytes = std::fs::read(rom.join(file)).expect("reads");
    let model = LinkageEnemy::read(&bytes, Layout::Pc).expect("reads");
    let lists = match &model {
        LinkageEnemy::V1(lists) => Some((
            lists.infos.0.len(),
            lists.params.0.iter().map(|param| param.param_id).collect(),
        )),
        LinkageEnemy::Unknown { .. } => None,
    };
    // The parameter ids run from 1 up.
    assert_eq!(lists, Some((enemies, (1..=params).collect::<Vec<u8>>())));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}
