//! The montages' colour sets: their counts, the data checks the sets rely on (reported as
//! warnings with their counts), and the set each of Leo's pieces applies.

use crate::parts::{LEO, has_extension, listed, montage_of, piece_file};
use crate::support::{FamilyInfo, shown, walked};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::material::{Material, Materials, name_hash};
use ddon_client::model::{Model, ModelFile};
use ddon_client::montage::Montage;
use ddon_client::montage::color::{ColorChoice, ItemColor, MaterialColor};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo::NONE;

/// `sizeof(MONTAGE)` and `MONTAGE::modelColor`'s offset in it.
const MONTAGE_SIZE: usize = 0x28;
const MODEL_COLOR: usize = 0x24;

/// What the montages' colour sets hold.
#[derive(Default)]
struct Colors {
    files: usize,
    color_num: BTreeMap<u32, usize>,
    material_num: BTreeMap<u32, usize>,
    /// Files whose `COLOR_INFO` table does not read.
    unread: Vec<String>,
    /// Files whose `index` words are not `0..material_num` in order in every set.
    out_of_order: Vec<String>,
    /// The `modelType` 9 files, their `MONTAGE`s, those whose `modelColor` is −1, and the
    /// files with one.
    own: usize,
    own_montages: usize,
    own_minus_one: usize,
    own_minus_one_files: Vec<String>,
    /// Files with a `.mod` beside them, and those with a `.mrl` too.
    with_model: usize,
    with_materials: usize,
    /// Files whose model's material names are, in order, the `.mrl`'s materials; those whose
    /// names the `.mrl` all holds in another order or count; those it lacks one of.
    same_order: usize,
    other_order: Vec<String>,
    missing: Vec<String>,
    /// `COLOR_INFO` records whose `index` is at or past the model's material count, and the
    /// files with one.
    past_records: usize,
    past_files: Vec<String>,
}

impl Colors {
    fn add(&mut self, montage: &Montage, path: &Path, rom: &Path) {
        let shown = shown(path, rom);
        self.files += 1;
        *self.color_num.entry(montage.color_num).or_default() += 1;
        *self.material_num.entry(montage.material_num).or_default() += 1;
        let Ok(sets) = montage.colors() else {
            self.unread.push(shown);
            return;
        };
        let in_order = sets.iter().all(|set| {
            set.iter()
                .enumerate()
                .all(|(k, record)| usize::try_from(record.index).ok() == Some(k))
        });
        if !in_order {
            self.out_of_order.push(shown.clone());
        }
        if montage.model_type == 9 {
            self.add_own(montage, &shown);
        }
        let Some(model) = read_model(&path.with_extension("mod")) else {
            return;
        };
        self.with_model += 1;
        let count = model.materials.len();
        let past = sets
            .iter()
            .flatten()
            .filter(|record| usize::try_from(record.index).map_or(true, |index| index >= count))
            .count();
        self.past_records += past;
        if past > 0 {
            self.past_files.push(shown.clone());
        }
        let Some(materials) = read_materials(&path.with_extension("mrl")) else {
            return;
        };
        self.with_materials += 1;
        self.add_order(&model, &materials, shown);
    }

    /// The `modelType` 9 file's `MONTAGE`s and their `modelColor`.
    fn add_own(&mut self, montage: &Montage, shown: &str) {
        self.own += 1;
        let start = montage.montage.0.and_then(|at| usize::try_from(at).ok());
        let mut minus_one = 0;
        for index in 0..usize::try_from(montage.montage_num).unwrap_or(0) {
            let Some(&byte) = start
                .map(|start| start + MONTAGE_SIZE * index + MODEL_COLOR)
                .and_then(|at| montage.data.0.get(at))
            else {
                continue;
            };
            self.own_montages += 1;
            minus_one += usize::from(byte == 0xff);
        }
        self.own_minus_one += minus_one;
        if minus_one > 0 {
            self.own_minus_one_files.push(shown.to_owned());
        }
    }

    /// Whether the model's material names are the `.mrl`'s materials in order.
    fn add_order(&mut self, model: &Model, materials: &Materials, shown: String) {
        let hashes: Vec<u32> = model
            .materials
            .iter()
            .map(|name| name_hash(name.0.as_bytes()))
            .collect();
        let listed: Vec<u32> = materials.materials.iter().map(|info| info.name).collect();
        if hashes == listed {
            self.same_order += 1;
        } else if hashes.iter().all(|hash| listed.contains(hash)) {
            self.other_order.push(shown);
        } else {
            self.missing.push(shown);
        }
    }
}

/// A version 210 model, `None` without the file or for another version.
fn read_model(path: &Path) -> Option<Model> {
    let bytes = std::fs::read(path).ok()?;
    match ModelFile::read(&bytes, Layout::Pc).ok()? {
        ModelFile::V210(model) => Some(model),
        ModelFile::Unknown { .. } => None,
    }
}

/// A version 34 material file, `None` without the file or for another version.
fn read_materials(path: &Path) -> Option<Materials> {
    let bytes = std::fs::read(path).ok()?;
    match Material::read(&bytes, Layout::Pc).ok()? {
        Material::V34(materials) => Some(materials),
        Material::Unknown { .. } => None,
    }
}

/// A histogram as `value×count` pairs.
fn histogram(counts: &BTreeMap<u32, usize>) -> String {
    counts.iter().fold(String::new(), |mut text, (value, count)| {
        let gap = if text.is_empty() { "" } else { ", " };
        let _ = write!(text, "{gap}{value}×{count}");
        text
    })
}

#[test]
#[ignore = "milestone: every montage"]
fn every_montage_s_colour_sets_are_counted() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let mut colors = Colors::default();
    for path in paths.iter().filter(|path| has_extension(path, "dmt")) {
        let bytes = std::fs::read(path).expect("the montage reads");
        if let Some(montage) = montage_of(&bytes) {
            colors.add(&montage, path, &rom);
        }
    }
    eprintln!(
        "conformance: montage colour: {} montage files; color_num {}",
        colors.files,
        histogram(&colors.color_num)
    );
    eprintln!(
        "conformance: montage colour: material_num {}",
        histogram(&colors.material_num)
    );
    eprintln!(
        "conformance: montage colour: {} files whose COLOR_INFO table does not read{}",
        colors.unread.len(),
        listed(&colors.unread)
    );
    eprintln!(
        "conformance: montage colour: {} files whose COLOR_INFO::index words are not \
         0..material_num in order in every set{}",
        colors.out_of_order.len(),
        listed(&colors.out_of_order)
    );
    eprintln!(
        "conformance: montage colour: {} modelType 9 files, {} MONTAGEs",
        colors.own, colors.own_montages
    );
    eprintln!(
        "conformance: montage colour: warning: {} modelType 9 MONTAGEs in {} files carry \
         modelColor -1, which wraps to set 0xffffffff % color_num{}",
        colors.own_minus_one,
        colors.own_minus_one_files.len(),
        listed(&colors.own_minus_one_files)
    );
    eprintln!(
        "conformance: montage colour: {} files have a .mod beside them, {} a .mrl too",
        colors.with_model, colors.with_materials
    );
    eprintln!(
        "conformance: montage colour: warning: of those, {} models list their material names \
         in the .mrl's order, {} hold them in another order or count{}, {} name a material \
         the .mrl lacks{}",
        colors.same_order,
        colors.other_order.len(),
        listed(&colors.other_order),
        colors.missing.len(),
        listed(&colors.missing)
    );
    eprintln!(
        "conformance: montage colour: warning: {} COLOR_INFO records in {} files have an index \
         at or past their model's material count{}",
        colors.past_records,
        colors.past_files.len(),
        listed(&colors.past_files)
    );
    assert!(colors.files > 0, "no montage file");
    assert!(colors.unread.is_empty(), "{:?}", colors.unread);
}

/// Whether each of `actual`'s first `expected.len()` floats is within `within` of it.
fn near(actual: &[f32], expected: &[f32], within: f32) -> bool {
    actual.len() >= expected.len()
        && actual
            .iter()
            .zip(expected)
            .all(|(actual, expected)| (actual - expected).abs() <= within)
}

/// The value a set writes to `member` of slot 0.
fn slot_0<'a>(values: &'a [MaterialColor], member: &str) -> &'a [f32] {
    let slot = values.iter().find(|color| color.slot == 0).expect("slot 0");
    let value = slot.values.iter().find(|value| value.target.member == member);
    &value.expect("the member").value
}

#[test]
fn leo_s_pieces_resolve_their_colour_sets() {
    let Some((rom, _)) = walked() else {
        return;
    };
    for piece in &LEO {
        let bytes = std::fs::read(piece_file(&rom, piece.name, "dmt")).expect("reads");
        let montage = montage_of(&bytes).expect("a version 10 montage");
        let model = read_model(&piece_file(&rom, piece.name, "mod")).expect("a model");
        let item = ItemColor {
            model_parts: piece.model_parts,
            color_no: piece.color_no,
        };
        let choice = montage
            .color_set(item, model.materials.len())
            .expect("the sets read");
        let (kind, set, slots) = match &choice {
            ColorChoice::None => ("none", None, Vec::new()),
            ColorChoice::Set { set, values } => ("set", Some(set), slots(values)),
            ColorChoice::Own { set, values } => ("own set", Some(set), slots(values)),
        };
        eprintln!(
            "conformance: montage colour: Leo {} (modelType {}, color_num {}, material_num {}, \
             {} materials): ColorNo {} gives {kind} {set:?}, slots {slots:?}",
            piece.name,
            montage.model_type,
            montage.color_num,
            montage.material_num,
            model.materials.len(),
            piece.color_no
        );
        if piece.name == "ab210000" {
            check_ab210000(&montage, &choice);
        }
    }
}

/// The slots a set writes to.
fn slots(values: &[MaterialColor]) -> Vec<u32> {
    values.iter().map(|color| color.slot).collect()
}

/// ab210000's set 20, material 0, as the montage file holds it.
fn check_ab210000(montage: &Montage, choice: &ColorChoice) {
    assert_eq!((montage.color_num, montage.material_num), (21, 4));
    let (set, values) = match choice {
        ColorChoice::Set { set, values } => (Some(*set), values.as_slice()),
        ColorChoice::None | ColorChoice::Own { .. } => (None, [].as_slice()),
    };
    assert_eq!(set, Some(20), "{choice:?}");
    assert!(near(
        slot_0(values, "fColorMaskColor1"),
        &[0.458, 0.550, 0.450],
        0.0005
    ));
    assert!(near(
        slot_0(values, "fColorMaskColor2"),
        &[0.0, 0.0, 0.0],
        0.0
    ));
    assert!(near(
        slot_0(values, "fColorMaskColor3"),
        &[0.283, 0.257, 0.117],
        0.0005
    ));
    assert!(near(
        slot_0(values, "fSpecularColor"),
        &[0.94, 0.57, 0.46],
        0.005
    ));
}
