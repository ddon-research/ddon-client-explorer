//! What every family's checks share: the folder walked once, a file's class, the crossing to
//! the PS4 layout and back, the CLI over the real file system, the derived-fields check, and
//! what a family adds to the whole folder's checks.

use ddon_cli::verify::{self, Files};
use ddon_cli::{Context, Failure, run};
use ddon_client::catalog::{self, ClassInfo};
use ddon_client::index::{ByteSource, SourceName};
use ddon_client::{ClientBuild, Layout, Platform};
use ddon_client_fs::{ClientDirs, ClientFolder, FsSource, Unavailable};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// What a family adds to the whole folder's checks.
pub(crate) struct FamilyInfo {
    /// The family's name in reports and the number of its classes that must round-trip every
    /// one of their files, for a family whose classes the catalog lists by family.
    pub(crate) least: Option<(&'static str, usize)>,
    /// Its classes, besides the rTbl2 tables and the standalone XFS classes, whose files are
    /// counted by version status.
    pub(crate) versioned: &'static [&'static str],
    /// Its classes whose PS4 layout is the PC's that also cross to it and back.
    pub(crate) same_crossed: &'static [&'static str],
    /// Its classes whose files lie beside `rom` rather than in it, which its own tests read.
    pub(crate) beside_rom: &'static [&'static str],
}

impl FamilyInfo {
    /// A family that adds nothing; each family names what it adds over this.
    pub(crate) const NONE: Self = Self {
        least: None,
        versioned: &[],
        same_crossed: &[],
        beside_rom: &[],
    };
}

/// The build of the client folder's files: the Windows client's, its number left out, as the
/// rows read every file in the PC layout.
pub(crate) const PC: ClientBuild = ClientBuild {
    platform: Platform::Pc,
    number: None,
};

/// Every archive under `rom`, by its name under it.
pub(crate) fn archive_names(rom: &Path) -> Vec<SourceName> {
    FsSource::archives(rom)
        .names()
        .expect("the archives list")
}

/// The folder's files, walked once for every check.
pub(crate) static WALKED: OnceLock<Vec<PathBuf>> = OnceLock::new();

/// The client's `rom` folder, or `None` (reported `unavailable`) without it: what a row over
/// named files takes, reading them by their paths under it.
pub(crate) fn rom() -> Option<PathBuf> {
    let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: unavailable (DDON_CLIENT_DIR names no folder)");
        return None;
    };
    Some(rom)
}

/// The client's `rom` folder and every file under it, walked once for the milestone rows, or
/// `None` (reported `unavailable`) without the folder.
pub(crate) fn walked() -> Option<(PathBuf, &'static [PathBuf])> {
    let rom = rom()?;
    let paths = WALKED.get_or_init(|| {
        let mut paths = verify::walk(&rom).expect("the folder lists");
        paths.sort();
        paths
    });
    Some((rom, paths))
}

/// The class of a file, by its extension.
pub(crate) fn format_of(path: &Path) -> Option<&'static ClassInfo> {
    let extension = path.extension().and_then(|extension| extension.to_str());
    extension.and_then(catalog::by_file_extension)
}

/// Whether the class's PS4 layout differs from the PC's, so its files cross between them.
pub(crate) fn widths_differ(format: &ClassInfo) -> bool {
    format.ps4.differs()
}

/// A PC file written at the PS4 width, read there and written back at the PC width.
pub(crate) fn cross(format: &ClassInfo, pc: &[u8]) -> Result<Vec<u8>, ddon_client::Error> {
    let ps4 = format.convert(pc, Layout::Pc, Layout::Ps4)?;
    format.convert(&ps4, Layout::Ps4, Layout::Pc)
}

/// A file's path under `rom`, as a report shows it.
pub(crate) fn shown(path: &Path, rom: &Path) -> String {
    path.strip_prefix(rom).unwrap_or(path).display().to_string()
}

/// The CLI's context over the real file system.
pub(crate) fn context() -> Context {
    Context {
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: verify::walk,
            read: |path| std::fs::read(path),
        },
    }
}

/// The CLI run over the real file system.
pub(crate) fn run_cli(args: &[&str]) -> (Result<(), Failure>, String) {
    let mut output = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, &context(), &mut output);
    (result, String::from_utf8(output).expect("UTF-8"))
}

/// A file's model with its derived ranges and totals left out, written: `None` for another
/// version.
pub(crate) type Stripped = fn(&[u8]) -> Option<Result<Vec<u8>, ddon_client::Error>>;

/// Every file of each class, its model written with its derived ranges and totals left out
/// for the writer to compute, writes back byte for byte.
pub(crate) fn every_file_writes_back_stripped(classes: &[(&'static str, Stripped)]) {
    use rayon::prelude::*;
    let Some((rom, paths)) = walked() else {
        return;
    };
    for &(class, stripped) in classes {
        let files: Vec<&PathBuf> = paths
            .iter()
            .filter(|path| format_of(path).is_some_and(|format| format.class == class))
            .collect();
        let differ: Vec<String> = files
            .par_iter()
            .filter_map(|path| {
                let bytes = std::fs::read(path).expect("the file reads");
                match stripped(&bytes)? {
                    Ok(written) if written == bytes => None,
                    Ok(_) => Some(format!("{}: differs", shown(path, &rom))),
                    Err(error) => Some(format!("{}: {error}", shown(path, &rom))),
                }
            })
            .collect();
        eprintln!(
            "conformance: {class} without its derived fields: {} files, {} byte for byte",
            files.len(),
            files.len() - differ.len()
        );
        let shown = &differ[..differ.len().min(20)];
        assert!(differ.is_empty(), "{class}: {shown:#?}");
    }
}
