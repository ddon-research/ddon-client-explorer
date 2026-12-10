//! Sibling sector archives (`<stage>_<digits>.arc`) alongside a stage's own archive.

use ddon_client::index::ArchiveIndex;

/// A sibling sector archive discovered in the archive index for a stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageSector {
    /// Archive path relative to `rom` (for example `"stage/st0100/st0100_00.arc"`).
    pub archive: String,
    /// Numeric sector index parsed from the archive suffix.
    pub index: u32,
}

/// Lists sibling sector archives (`<stem>_<digits>.arc`) in the same folder as `own`, sorted by
/// sector index.
#[must_use]
pub fn stage_sectors(index: &ArchiveIndex, own: &str) -> Vec<StageSector> {
    let split = |archive: &str| -> (String, String) {
        let norm = archive.replace('\\', "/");
        let (folder, file) = norm.rsplit_once('/').unwrap_or(("", &norm));
        let stem = file
            .strip_suffix(".arc")
            .or_else(|| file.strip_suffix(".ARC"))
            .unwrap_or(file);
        (folder.to_ascii_lowercase(), stem.to_owned())
    };
    let (own_folder, own_stem) = split(own);
    let prefix = format!("{}_", own_stem.to_ascii_lowercase());
    let mut sectors: Vec<StageSector> = index
        .archives()
        .iter()
        .filter_map(|archive| {
            let (folder, stem) = split(archive);
            if folder != own_folder {
                return None;
            }
            let lower_stem = stem.to_ascii_lowercase();
            let suffix = lower_stem.strip_prefix(&prefix)?;
            if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let sector_index = suffix.parse::<u32>().ok()?;
            Some(StageSector {
                archive: (*archive).to_owned(),
                index: sector_index,
            })
        })
        .collect();
    sectors.sort_by(|a, b| (a.index, &a.archive).cmp(&(b.index, &b.archive)));
    sectors
}
