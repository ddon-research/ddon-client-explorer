//! What every conformance family's checks share, whichever crate's tests hold it: the client
//! folder `DDON_CLIENT_DIR` names, walked once, a file's class, the crossing to the PS4 layout
//! and back, the derived-fields check, and what a family adds to the whole folder's checks.
//! Without the folder each helper reports `unavailable` and gives `None`.

use ddon_client::catalog::{self, ClassInfo};
use ddon_client::index::{ByteSource, SourceName};
use ddon_client::{ClientBuild, Platform};
use ddon_client_fs::{ClientDirs, ClientFolder, FsSource};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The file at `path`, whole: the reads of a row in a crate whose own code reads no file.
pub fn read(path: impl AsRef<Path>) -> std::io::Result<Vec<u8>> {
    std::fs::read(path)
}

/// MtDTI's id of a class: jamcrc of its name, the top bit clear.
pub fn dti_id(class: &str) -> u32 {
    crc::Crc::<u32>::new(&crc::CRC_32_JAMCRC).checksum(class.as_bytes()) & 0x7fff_ffff
}

/// The thread pool the rows read the folder's files with.
pub use rayon;

/// The client folder's adapter, for the rows of a crate that does not depend on it.
pub use ddon_client_fs;

/// What a family adds to the whole folder's checks.
pub struct FamilyInfo {
    /// The family's name in reports and the number of its classes that must round-trip every
    /// one of their files, for a family whose classes the catalog lists by family.
    pub least: Option<(&'static str, usize)>,
    /// Its classes, besides the rTbl2 tables and the standalone XFS classes, whose files are
    /// counted by version status.
    pub versioned: &'static [&'static str],
    /// Its classes whose PS4 layout is the PC's that also cross to it and back.
    pub same_crossed: &'static [&'static str],
    /// Its classes whose files lie beside `rom` rather than in it, which its own tests read.
    pub beside_rom: &'static [&'static str],
}

impl FamilyInfo {
    /// A family that adds nothing; each family names what it adds over this.
    pub const NONE: Self = Self {
        least: None,
        versioned: &[],
        same_crossed: &[],
        beside_rom: &[],
    };
}

/// The build of the client folder's files: the Windows client's, its number left out, as the
/// rows read every file in the PC layout.
pub const PC: ClientBuild = ClientBuild {
    platform: Platform::Pc,
    number: None,
};

/// Every archive under `rom`, by its name under it.
pub fn archive_names(rom: &Path) -> Vec<SourceName> {
    FsSource::archives(rom).names().expect("the archives list")
}

/// The folder's files, walked once for every check.
pub static WALKED: OnceLock<Vec<PathBuf>> = OnceLock::new();

/// The environment variable naming the season 1 client folder.
pub const CLIENT_S1_VAR: &str = "DDON_CLIENT_S1_DIR";

/// The client's `rom` folder, or `None` (reported `unavailable`) without it: what a row over
/// named files takes, reading them by their paths under it.
pub fn rom() -> Option<PathBuf> {
    let ClientFolder::Available(ClientDirs { rom, .. }) = ClientFolder::from_env() else {
        eprintln!("conformance: unavailable (DDON_CLIENT_DIR names no folder)");
        return None;
    };
    Some(rom)
}

/// The `nativePC` root named by environment variable `var` (accepting either `nativePC` or
/// `nativePC/rom`), or `None` (reported `unavailable`) when unset or invalid.
pub fn native_from_env(var: &str) -> Option<PathBuf> {
    let raw = std::env::var_os(var);
    let ClientFolder::Available(ClientDirs { native, .. }) =
        ClientFolder::resolve(raw, Path::is_dir)
    else {
        eprintln!("conformance: unavailable ({var} names no folder)");
        return None;
    };
    Some(native)
}

/// The client's `rom` folder and every file under it, walked once for the milestone rows, or
/// `None` (reported `unavailable`) without the folder.
pub fn walked() -> Option<(PathBuf, &'static [PathBuf])> {
    let rom = rom()?;
    let paths = WALKED.get_or_init(|| {
        let mut paths = ddon_client_fs::walk(&rom).expect("the folder lists");
        paths.sort();
        paths
    });
    Some((rom, paths))
}

/// The class of a file, by its extension.
pub fn format_of(path: &Path) -> Option<&'static ClassInfo> {
    let extension = path.extension().and_then(|extension| extension.to_str());
    extension.and_then(catalog::by_file_extension)
}

/// Whether the class's PS4 layout differs from the PC's, so its files cross between them.
pub fn widths_differ(format: &ClassInfo) -> bool {
    format.ps4.differs()
}

/// A PC file written at the PS4 width, read there and written back at the PC width.
pub fn cross(format: &ClassInfo, pc: &[u8]) -> Result<Vec<u8>, ddon_client::Error> {
    let pc_s2 = ddon_client::core::ReadContext::new(ddon_client::ClientBuild {
        platform: ddon_client::Platform::Pc,
        number: ddon_client::BuildNumber::new(2_030_004),
    });
    let ps4_s2 = ddon_client::core::ReadContext::new(ddon_client::ClientBuild {
        platform: ddon_client::Platform::Ps4,
        number: ddon_client::BuildNumber::new(2_030_004),
    });
    let ps4 = format.convert_in(pc, pc_s2, ps4_s2)?;
    format.convert_in(&ps4, ps4_s2, pc_s2)
}

/// A file's path under `rom`, as a report shows it.
pub fn shown(path: &Path, rom: &Path) -> String {
    path.strip_prefix(rom).unwrap_or(path).display().to_string()
}

/// A file's model with its derived ranges and totals left out, written: `None` for another
/// version.
pub type Stripped = fn(&[u8]) -> Option<Result<Vec<u8>, ddon_client::Error>>;

/// Every file of each class, its model written with its derived ranges and totals left out
/// for the writer to compute, writes back byte for byte.
pub fn every_file_writes_back_stripped(classes: &[(&'static str, Stripped)]) {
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

/// Up to five of `paths`, after a colon.
pub fn listed(paths: &[String]) -> String {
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

/// Whether `path` has the extension `extension`.
pub fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension().is_some_and(|ext| ext == extension)
}
