//! Conformance on the real client folder `DDON_CLIENT_DIR` names (its `nativePC/rom`): every
//! loose file of each class the schema knows reads, writes back byte for byte, and an XFS or
//! texture file also crosses to the PS4 layout and back. Without the folder the test reports `unavailable`
//! and checks nothing. The folder is walked once (370,000 files; tens of seconds cold).

use ddon_cli::verify::{self, ClassReport, Files};
use ddon_explorer::ClientFolder;
use ddon_schema::Layout;
use ddon_schema::catalog::Format;
use ddon_schema::texture::Texture;
use ddon_schema::xfs::Xfs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The classes of each family that must round-trip every one of their files (037 E2).
const CLASSES_EACH: usize = 10;

/// The folder's files, walked once for both checks.
static WALKED: OnceLock<Vec<PathBuf>> = OnceLock::new();

#[test]
fn every_loose_file_of_a_known_class_round_trips() {
    let ClientFolder::Available(rom) = ClientFolder::from_env() else {
        eprintln!("conformance: unavailable (DDON_CLIENT_DIR names no folder)");
        return;
    };
    let paths = verify::walk(&rom).expect("the folder lists");
    let paths = WALKED.get_or_init(|| paths);
    let files = Files {
        walk: |_| Ok(WALKED.get().cloned().unwrap_or_default()),
        read: |path| std::fs::read(path),
    };
    let reports = verify::verify(&rom, Layout::Pc, &files).expect("the folder lists");
    let failed: Vec<&ClassReport> = reports
        .iter()
        .filter(|report| report.round_tripped != report.files)
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
    for family in ["rTbl2", "XFS"] {
        let whole = reports
            .iter()
            .filter(|report| report.family == family && report.files > 0)
            .collect::<Vec<_>>();
        let files: usize = whole.iter().map(|report| report.files).sum();
        eprintln!(
            "conformance: {family}: {} classes, {files} files, every one round-tripped",
            whole.len()
        );
        assert!(whole.len() >= CLASSES_EACH, "{family}: {}", whole.len());
    }
    let texture = reports.iter().find(|report| report.class == "rTexture");
    eprintln!(
        "conformance: rTexture: {} files, every one round-tripped",
        texture.map_or(0, |report| report.files)
    );
    let crossed = paths.iter().filter_map(|path| {
        let format = format_of(path).filter(|format| !matches!(format, Format::Tbl2(_)))?;
        let pc = std::fs::read(path).expect("the file reads");
        assert_eq!(cross(format, &pc), Ok(pc), "{}", shown(path, &rom));
        Some(format.family())
    });
    let mut families = std::collections::BTreeMap::<&str, usize>::new();
    for family in crossed {
        *families.entry(family).or_default() += 1;
    }
    for (family, count) in families {
        eprintln!("conformance: {count} {family} files crossed PC to PS4 to PC");
    }
}

fn format_of(path: &Path) -> Option<Format> {
    let extension = path.extension().and_then(|extension| extension.to_str());
    extension.and_then(Format::by_extension)
}

/// A PC file written at the PS4 width, read there and written back at the PC width.
fn cross(format: Format, pc: &[u8]) -> Result<Vec<u8>, ddon_schema::Error> {
    if matches!(format, Format::Texture) {
        let ps4 = Texture::read(pc, Layout::Pc)?.write(Layout::Ps4)?;
        return Texture::read(&ps4, Layout::Ps4)?.write(Layout::Pc);
    }
    let ps4 = Xfs::read(pc, Layout::Pc)?.write(Layout::Ps4)?;
    Xfs::read(&ps4, Layout::Ps4)?.write(Layout::Pc)
}

fn shown(path: &Path, rom: &Path) -> String {
    path.strip_prefix(rom).unwrap_or(path).display().to_string()
}
