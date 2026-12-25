//! Conformance of the resource classes on the real client folder `DDON_CLIENT_DIR` names (its
//! `nativePC/rom`): each class the schema knows has its files, and a file of a class whose PS4
//! layout differs (XFS, rTexture, rGUIMessage…) crosses to it and back, but for the rMotionList
//! files its PS4 writer refuses by name. Each family's own checks are in its module, with what
//! it adds to these (its classes counted by version status, crossed, or read beside `rom`); a
//! family whose rows go through the command line or an export has its rows in that crate's
//! conformance suite, and only what it adds to these here. Without the folder each test reports
//! `unavailable` and checks nothing.
//!
//! A test that walks the folder's files is a milestone row, `#[ignore = "milestone: …"]` with
//! what it walks: it runs only when the whole suite does. The other rows read named files.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

/// What the families share, from the test kit.
mod support {
    pub(crate) use ddon_client_test::conformance::*;
}

use ddon_schema::catalog::{Kind, ResourceId};
use ddon_schema::core::{Family, ReadContext, VersionStatus};
use ddon_schema::{BuildNumber, ClientBuild, Platform};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use support::{FamilyInfo, cross, format_of, shown, walked, widths_differ};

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
    framed,
    gui,
    item,
    model,
    montage_color,
    motion,
    parts,
    season1,
    shader,
    sound,
    stage,
    tables,
    text,
    texture,
    vertex,
);

/// The standalone XFS classes read with their values typed, of a family of their own: counted
/// with the other standalone XFS classes, whose files lie in archives.
const TYPED_XFS: &[&str] = &["rStartPos"];

/// Whether `info` is a standalone XFS class.
fn standalone_xfs(info: &ddon_schema::catalog::ClassInfo) -> bool {
    info.family == Family::Xfs || TYPED_XFS.contains(&info.class)
}

/// Each family's classes the whole folder's checks read through `field`.
fn classes(field: fn(&FamilyInfo) -> &'static [&'static str]) -> Vec<&'static str> {
    FAMILIES
        .iter()
        .flat_map(|family| field(family))
        .copied()
        .collect()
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
    for unread in ddon_schema::tbl2::UNREAD {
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
        .filter(|info| info.family != Family::Tbl2 && !standalone_xfs(info))
        .filter(|info| !beside_rom.contains(&info.class))
        .filter(|info| {
            info.versions.is_empty()
                || info
                    .versions
                    .iter()
                    .any(|version| version.builds.overlaps(ddon_schema::SEASON2))
        });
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
    use ddon_client_test::conformance::rayon::prelude::*;
    let same_crossed = classes(|family| family.same_crossed);
    // The files cross in parallel; the outcomes keep the paths' order, so the first file that
    // does not come back is the first in path order.
    let crossings: Vec<Crossing<'_>> = paths
        .par_iter()
        .filter_map(|path| {
            let format = format_of(path)
                .filter(|format| widths_differ(format) || same_crossed.contains(&format.class))?;
            let pc = crate::support::read(path).expect("the file reads");
            let family = match format.family {
                Family::Class => format.class,
                family => family.name(),
            };
            let crossed = cross(format, &pc);
            // The one named refusal: an rMotionList file whose PS4 image could not say whether
            // four zeros are its data or the PS4's padding.
            if crossed == Err(ddon_schema::motion_list::PS4_AMBIGUOUS) {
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
        crossed: Result<Vec<u8>, ddon_schema::Error>,
        pc: Vec<u8>,
    },
}

/// The rTbl2 files, and those of each XFS class and each family's versioned class, counted by
/// version status.
fn version_statuses(paths: &[PathBuf]) -> BTreeMap<(&'static str, &'static str), usize> {
    use ddon_client_test::conformance::rayon::prelude::*;
    let versioned = classes(|family| family.versioned);
    // The files are read in parallel; the outcomes keep the paths' order, so the first that
    // fails is the first in path order.
    let read: Vec<_> = paths
        .par_iter()
        .filter_map(|path| {
            let info = format_of(path)?;
            let group = if info.family == Family::Tbl2 {
                "rTbl2"
            } else if standalone_xfs(info) || versioned.contains(&info.class) {
                info.class
            } else {
                return None;
            };
            let Kind::Resource(id) = info.kind;
            let s2 = ReadContext::new(ClientBuild {
                platform: Platform::Pc,
                number: BuildNumber::new(2_030_004),
            });
            let status = crate::support::read(path).map(|bytes| {
                id.read(&bytes, s2)
                    .map(|model| match model.version_status(&s2) {
                        VersionStatus::Expected => "expected",
                        VersionStatus::OtherBuild(_) => "other build",
                        VersionStatus::Uncited(_) => "uncited",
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
