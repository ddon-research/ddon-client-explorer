//! File-system helpers for the stage sidecar (`st<NNNN>.ddon-stage.json`).

use crate::Failure;
use ddon_client::deps::ResourceKey;
use ddon_client::dti::extension_of;
pub(super) use ddon_export::stage::sidecar::{
    ClientEntry, DrawnFile, PlacedLayout, SIDECAR_SUFFIX, StageSidecar,
};
use std::path::{Path, PathBuf};

/// The sidecar's path beside the scene `<name>.gltf`.
pub(super) fn path_of(scene: &Path) -> PathBuf {
    scene.with_extension(SIDECAR_SUFFIX)
}

/// Builds a [`ClientEntry`] for `key` in `archive` (relative to `rom`), whose content is `bytes`.
pub(super) fn entry_of(
    key: &ResourceKey,
    archive: &Path,
    bytes: &[u8],
) -> Result<ClientEntry, String> {
    let ResourceKey::Path { type_id, path } = key else {
        return Err(format!("{key}: no path names the entry"));
    };
    let entry = ddon_client_fs::entry_file(path, &extension_of(*type_id))
        .map_err(|error| error.to_string())?;
    Ok(ClientEntry::new(
        archive.to_string_lossy().into_owned(),
        entry.to_string_lossy().into_owned(),
        bytes,
    ))
}

/// Reads and parses the stage sidecar beside the scene at `scene`.
pub(super) fn read(scene: &Path) -> Result<StageSidecar, Failure> {
    let path = path_of(scene);
    let bytes = std::fs::read(&path)
        .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))?;
    StageSidecar::from_slice(&bytes)
        .map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))
}
