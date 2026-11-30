//! Conformance on the real client folder `DDON_CLIENT_DIR` names (its `nativePC/rom`): every
//! loose file of each class the schema knows reads, writes back byte for byte, and an XFS file
//! also crosses to the PS4 layout and back. Without the folder the test reports `unavailable`
//! and checks nothing. The folder is walked once (370,000 files; tens of seconds cold).

use ddon_cli::verify::{self, ClassReport, Files};
use ddon_explorer::ClientFolder;
use ddon_schema::Layout;
use ddon_schema::catalog::Format;
use ddon_schema::xfs::Xfs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The classes of each family that must round-trip every one of their files: XFS's ten
/// (037 E2), and every rTbl2 class with loose files that the generated table reads (037 E3a).
const CLASSES: [(&str, usize); 2] = [("rTbl2", 141), ("XFS", 10)];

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
    for (family, least) in CLASSES {
        let whole = reports
            .iter()
            .filter(|report| report.family == family && report.files > 0)
            .collect::<Vec<_>>();
        let files: usize = whole.iter().map(|report| report.files).sum();
        eprintln!(
            "conformance: {family}: {} classes, {files} files, every one round-tripped",
            whole.len()
        );
        assert!(whole.len() >= least, "{family}: {}", whole.len());
    }
    for unread in ddon_schema::tbl2::UNREAD {
        eprintln!(
            "conformance: rTbl2 unread: {} (.{}): {}",
            unread.class, unread.extension, unread.reason
        );
    }
    let crossed = paths.iter().filter(|path| is_xfs(path)).map(|path| {
        let pc = std::fs::read(path).expect("the file reads");
        assert_eq!(cross(&pc), Ok(pc), "{}", shown(path, &rom));
    });
    eprintln!(
        "conformance: {} XFS files crossed PC to PS4 to PC",
        crossed.count()
    );
}

fn is_xfs(path: &Path) -> bool {
    let extension = path.extension().and_then(|extension| extension.to_str());
    matches!(
        extension.and_then(Format::by_extension),
        Some(Format::Xfs(_))
    )
}

fn cross(pc: &[u8]) -> Result<Vec<u8>, ddon_schema::Error> {
    let ps4 = Xfs::read(pc, Layout::Pc)?.write(Layout::Ps4)?;
    Xfs::read(&ps4, Layout::Ps4)?.write(Layout::Pc)
}

fn shown(path: &Path, rom: &Path) -> String {
    path.strip_prefix(rom).unwrap_or(path).display().to_string()
}
