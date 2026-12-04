//! Conformance on the real client folder `DDON_CLIENT_DIR` names (its `nativePC/rom`): each
//! class the schema knows has its files, and a file of a class whose PS4 layout differs (XFS,
//! rTexture, rGUIMessage…) crosses to it and back, but for the rMotionList files its PS4 writer
//! refuses by name; every loose file imports back from its JSON and YAML export; the classes
//! with files and no reader are exactly those `unread.txt` lists. That every loose
//! file writes back byte for byte is the `verify` command's check, not this suite's. Each family's
//! own checks are in its module, with what it adds to these (its classes counted by version
//! status, crossed, or read beside `rom`). Without the folder each test reports `unavailable`
//! and checks nothing.
//!
//! A test that walks the folder's files is a milestone row, `#[ignore = "milestone: …"]` with
//! what it walks: it runs only when the whole suite does. The other rows read named files.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod archive;
mod modding;
#[path = "../motion_gltf/mod.rs"]
mod motion_gltf;
mod motion_relayout;
mod support;

use ddon_cli::document::{self, TextForm};
use ddon_cli::verify::{self, Files, UnreadTally};
use ddon_client::Layout;
use ddon_client::catalog::{ClassInfo, Kind, ResourceId};
use ddon_client::core::{Family, VersionStatus};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use support::{FamilyInfo, WALKED, cross, format_of, shown, walked, widths_differ};

/// The families, each a module of its own, and what each adds to the whole folder's checks.
macro_rules! families {
    ($($family:ident),* $(,)?) => {
        $(mod $family;)*

        /// What each family adds to the whole folder's checks, in the reports' order.
        const FAMILIES: &[&FamilyInfo] = &[$(&$family::FAMILY),*];
    };
}

families!(
    tbl2,
    xfs,
    edit,
    effect,
    enemy,
    event,
    font_export,
    framed,
    gui,
    item,
    material,
    material_blend,
    model,
    model_gltf,
    montage_color,
    motion,
    parts,
    pose,
    scheduler,
    shader,
    shader_pick,
    sound,
    stage,
    tables,
    text,
    texture,
    texture_paths,
    dependencies,
    stage_deps,
    vertex,
    camera,
    collision,
);

/// Each family's classes the whole folder's checks read through `field`.
fn classes(field: fn(&FamilyInfo) -> &'static [&'static str]) -> Vec<&'static str> {
    FAMILIES
        .iter()
        .flat_map(|family| field(family))
        .copied()
        .collect()
}

/// The classes that have files under `rom` and no reader, one per line: the row fails on a class
/// with files and no reader that the list does not name, and on a line whose class has a reader
/// or no file, so the list holds exactly the classes still unread.
const UNREAD_CLASSES: &str = include_str!("unread.txt");

#[test]
fn the_classes_with_files_and_no_reader_are_the_listed_ones() {
    let Some((rom, _)) = walked() else {
        return;
    };
    let files = Files {
        walk: |_| Ok(WALKED.get().cloned().unwrap_or_default()),
        read: |path| std::fs::read(path),
    };
    let unread = verify::unread(&rom, &files).expect("the folder lists");
    for line in &unread {
        eprintln!(
            "conformance: unread: .{} {}: {} files",
            line.extension,
            line.class.unwrap_or("no class"),
            line.files
        );
    }
    let tally = UnreadTally::of(&unread);
    eprintln!(
        "conformance: classes with files and no reader: {} ({} files); extensions with no \
         class: {} ({} files)",
        tally.classes, tally.class_files, tally.unclassed, tally.unclassed_files
    );
    let listed: BTreeSet<&str> = UNREAD_CLASSES.lines().collect();
    let found: BTreeSet<&str> = unread.iter().filter_map(|line| line.class).collect();
    let read: Vec<&str> = listed.difference(&found).copied().collect();
    let unlisted: Vec<&str> = found.difference(&listed).copied().collect();
    assert!(
        unlisted.is_empty() && read.is_empty(),
        "classes with files and no reader that `unread.txt` does not list: {unlisted:?}; \
         classes it lists that have a reader or no file: {read:?}"
    );
}

#[test]
#[ignore = "milestone: every loose file of a class that crosses to the PS4"]
fn every_class_has_its_files_and_every_file_that_crosses_comes_back() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    // Each class's files, under its family.
    let mut files = BTreeMap::<(&str, &str), usize>::new();
    for format in paths.iter().filter_map(|path| format_of(path)) {
        *files
            .entry((format.family.name(), format.class))
            .or_default() += 1;
    }
    for (family, least) in FAMILIES.iter().filter_map(|family| family.least) {
        let whole: Vec<usize> = files
            .iter()
            .filter(|((of, _), _)| *of == family)
            .map(|(_, &count)| count)
            .collect();
        eprintln!(
            "conformance: {family}: {} classes, {} files",
            whole.len(),
            whole.iter().sum::<usize>()
        );
        assert!(whole.len() >= least, "{family}: {}", whole.len());
    }
    for unread in ddon_client::tbl2::UNREAD {
        eprintln!(
            "conformance: rTbl2 unread: {} (.{}): {}",
            unread.class, unread.extension, unread.reason
        );
    }
    for ((group, status), count) in version_statuses(paths) {
        eprintln!("conformance: {group} version status: {status} {count}");
    }
    // Every class but the tables, the standalone XFS classes (of which a few have no loose
    // file) and those whose files lie beside `rom` has its files.
    let beside_rom = classes(|family| family.beside_rom);
    let classes_with_files = ResourceId::ALL
        .iter()
        .map(|id| id.info())
        .filter(|info| !matches!(info.family, Family::Tbl2 | Family::Xfs))
        .filter(|info| !beside_rom.contains(&info.class));
    for info in classes_with_files {
        let count = files.get(&(info.family.name(), info.class));
        let count = count.copied().unwrap_or(0);
        eprintln!("conformance: {}: {count} files", info.class);
        assert!(count > 0, "{} has no file", info.class);
    }
    cross_every_file(&rom, paths);
}

/// Every file of a class whose PS4 layout differs, or of a family that crosses its own, crosses
/// to the PS4 and back byte for byte, counted per family.
fn cross_every_file(rom: &Path, paths: &[PathBuf]) {
    use rayon::prelude::*;
    let same_crossed = classes(|family| family.same_crossed);
    // The files cross in parallel; the outcomes keep the paths' order, so the first file that
    // does not come back is the first in path order.
    let crossings: Vec<Crossing<'_>> = paths
        .par_iter()
        .filter_map(|path| {
            let format = format_of(path)
                .filter(|format| widths_differ(format) || same_crossed.contains(&format.class))?;
            let pc = std::fs::read(path).expect("the file reads");
            let family = match format.family {
                Family::Class => format.class,
                family => family.name(),
            };
            let crossed = cross(format, &pc);
            // The one named refusal: an rMotionList file whose PS4 image could not say whether
            // four zeros are its data or the PS4's padding.
            if crossed == Err(ddon_client::motion_list::PS4_AMBIGUOUS) {
                return Some(Crossing::Counted(
                    family,
                    "were refused by the PS4 writer, which could not give them back",
                ));
            }
            if crossed.as_ref() == Ok(&pc) {
                return Some(Crossing::Counted(family, "crossed PC to PS4 to PC"));
            }
            Some(Crossing::Differs { path, crossed, pc })
        })
        .collect();
    let mut families = BTreeMap::<(&str, &str), usize>::new();
    let mut differs = Vec::new();
    for crossing in crossings {
        match crossing {
            Crossing::Counted(family, outcome) => {
                *families.entry((family, outcome)).or_default() += 1;
            }
            Crossing::Differs { path, crossed, pc } => differs.push((path, crossed, pc)),
        }
    }
    for (path, _, _) in &differs {
        eprintln!("conformance: {} did not cross back", shown(path, rom));
    }
    if let Some((path, crossed, pc)) = differs.into_iter().next() {
        assert_eq!(crossed, Ok(pc), "{}", shown(path, rom));
    }
    for ((family, outcome), count) in families {
        eprintln!("conformance: {count} {family} files {outcome}");
    }
}

/// A file crossed to the PS4 and back: counted under its family with what came of it, or the
/// bytes that came back other than the file's.
enum Crossing<'p> {
    Counted(&'static str, &'static str),
    Differs {
        path: &'p PathBuf,
        crossed: Result<Vec<u8>, ddon_client::Error>,
        pc: Vec<u8>,
    },
}

#[test]
#[ignore = "milestone: every loose file, through JSON and YAML"]
fn every_loose_file_imports_back_from_its_json_and_yaml_export() {
    use rayon::prelude::*;
    let Some((rom, paths)) = walked() else {
        return;
    };
    let files: Vec<(&PathBuf, &ClassInfo)> = paths
        .iter()
        .filter_map(|path| Some((path, format_of(path)?)))
        .collect();
    // Each file is read once and goes through both forms.
    let rom = rom.as_path();
    let failures: Vec<String> = files
        .par_iter()
        .flat_map_iter(|&(path, format)| {
            let bytes = std::fs::read(path).expect("the file reads");
            [TextForm::Json, TextForm::Yaml]
                .into_iter()
                .filter_map(move |form| match through(format, &bytes, form) {
                    Ok(back) if back == bytes => None,
                    Ok(_) => Some(format!("{form:?} {}: differs", shown(path, rom))),
                    Err(error) => Some(format!("{form:?} {}: {error}", shown(path, rom))),
                })
        })
        .collect();
    let mut families = BTreeMap::<&str, (usize, usize)>::new();
    let mut classes = BTreeSet::new();
    for (_, format) in &files {
        let family = families.entry(format.family.name()).or_default();
        family.0 += 1;
        if classes.insert(format.class) {
            family.1 += 1;
        }
    }
    for (family, (count, classes)) in families {
        eprintln!("conformance: export: {family}: {classes} classes, {count} files");
    }
    eprintln!(
        "conformance: export: {} files, each through JSON and YAML: {} failures",
        files.len(),
        failures.len()
    );
    let shown = &failures[..failures.len().min(20)];
    assert!(failures.is_empty(), "{} failed: {shown:#?}", failures.len());
}

/// The rTbl2 files, and those of each XFS class and each family's versioned class, counted by
/// version status.
fn version_statuses(paths: &[PathBuf]) -> BTreeMap<(&'static str, &'static str), usize> {
    use rayon::prelude::*;
    let versioned = classes(|family| family.versioned);
    // The files are read in parallel; the outcomes keep the paths' order, so the first that
    // fails is the first in path order.
    let read: Vec<_> = paths
        .par_iter()
        .filter_map(|path| {
            let info = format_of(path)?;
            let group = if info.family == Family::Tbl2 {
                "rTbl2"
            } else if info.family == Family::Xfs || versioned.contains(&info.class) {
                info.class
            } else {
                return None;
            };
            let Kind::Resource(id) = info.kind;
            let status = std::fs::read(path).map(|bytes| {
                id.read(&bytes, Layout::Pc).map(|model| {
                    match model.version_status(&ddon_client::Layout::Pc.into()) {
                        VersionStatus::Expected => "expected",
                        VersionStatus::OtherBuild(_) => "other build",
                        VersionStatus::Uncited(_) => "uncited",
                    }
                })
            });
            Some((group, status))
        })
        .collect();
    let mut statuses = BTreeMap::new();
    for (group, status) in read {
        let status = status
            .expect("the file reads")
            .expect("the file read once already");
        *statuses.entry((group, status)).or_default() += 1;
    }
    statuses
}

/// Each class's document schema, compiled.
static SCHEMAS: std::sync::LazyLock<BTreeMap<&'static str, jsonschema::Validator>> =
    std::sync::LazyLock::new(|| {
        document::json_schemas()
            .into_iter()
            .map(|(class, schema)| {
                let validator = jsonschema::validator_for(&schema).expect("the schema compiles");
                (class, validator)
            })
            .collect()
    });

/// A file exported as a document, its JSON form checked against its class's schema, and
/// imported back, the texture's pixels through memory.
fn through(format: &ClassInfo, bytes: &[u8], form: TextForm) -> Result<Vec<u8>, String> {
    let exported = document::export(format, bytes, Layout::Pc, form, "t.pixels")
        .map_err(|error| format!("export: {error}"))?;
    if form == TextForm::Json {
        let value: serde_json::Value =
            serde_json::from_slice(&exported.document).map_err(|error| error.to_string())?;
        let schema = SCHEMAS.get(format.class).ok_or("no schema")?;
        schema
            .validate(&value)
            .map_err(|error| format!("schema: {} at {}", error, error.instance_path()))?;
    }
    let pixels = exported.pixels.unwrap_or_default();
    let imported = document::import(&exported.document, form, None, |_| Ok(pixels))
        .map_err(|error| format!("import: {error}"))?;
    Ok(imported.bytes)
}
