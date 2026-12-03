//! The hash `texture --to png` records beside each PNG: SHA-256 over the image's width and
//! height (`u32`, little-endian) and its RGBA bytes, row after row, so it names the decoded
//! pixels whatever the PNG's compression. A PNG that decodes to its recorded hash, and to the
//! pixels its `--like` texture shows, is unchanged, and `--from png` keeps the texture's bytes.
//!
//! The sidecar is `<png>.json` (`fruit.png.json` beside `fruit.png`):
//! `{"pixels_sha256": "<64 hex digits>"}`.

use crate::modding::sha256;
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A decoded image's hash, in lowercase hex.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PixelHash(pub String);

impl PixelHash {
    /// The hash of `image`'s pixels.
    pub fn of(image: &RgbaImage) -> Self {
        let mut bytes = Vec::with_capacity(8 + image.as_raw().len());
        bytes.extend(image.width().to_le_bytes());
        bytes.extend(image.height().to_le_bytes());
        bytes.extend(image.as_raw());
        Self(sha256(&bytes))
    }
}

/// The sidecar of one PNG.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sidecar {
    pub(crate) pixels_sha256: PixelHash,
}

/// The sidecar's path beside `png`.
pub(crate) fn sidecar_path(png: &Path) -> PathBuf {
    let mut name = png.as_os_str().to_owned();
    name.push(".json");
    PathBuf::from(name)
}

/// The sidecar's bytes for `image`.
pub(crate) fn sidecar(image: &RgbaImage) -> Result<Vec<u8>, String> {
    serde_json::to_vec(&Sidecar {
        pixels_sha256: PixelHash::of(image),
    })
    .map_err(|error| error.to_string())
}

/// The hash recorded beside `png`: `None` without a sidecar, a finding for one that does not
/// read.
pub(crate) fn read(png: &Path) -> Result<Option<PixelHash>, String> {
    let path = sidecar_path(png);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{}: not read: {error}", path.display())),
    };
    serde_json::from_slice::<Sidecar>(&bytes)
        .map(|sidecar| Some(sidecar.pixels_sha256))
        .map_err(|error| format!("{}: {error}", path.display()))
}
