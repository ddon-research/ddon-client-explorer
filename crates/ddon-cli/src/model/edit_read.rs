//! The character edit `--edit` names, read with the palettes of `--palettes` or of the client
//! folder's `rom` ([`PALETTE_ARCHIVE`]).

use super::{EditRead, ExportArgs, PALETTE_ARCHIVE, PaletteVariants, ReadEdit, read_edit};
use crate::Failure;
use clap::ValueEnum;
use ddon_client::character_edit::colors::EditPart;
use ddon_client::index::SourceName;
use ddon_client_fs::{ClientFolder, FsSource};
use std::path::{Path, PathBuf};

/// `--edit-part`: the model the edit colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PartArg {
    Body,
    Hair,
    Beard,
    Makeup,
}

impl From<PartArg> for EditPart {
    fn from(part: PartArg) -> Self {
        match part {
            PartArg::Body => Self::Body,
            PartArg::Hair => Self::Hair,
            PartArg::Beard => Self::Beard,
            PartArg::Makeup => Self::Makeup,
        }
    }
}

/// The edit `--edit` names with the palettes of `--palettes` (or the client folder's), `None`
/// without `--edit`.
pub(super) fn read(
    args: &ExportArgs,
    context: &crate::Context,
) -> Result<Option<ReadEdit>, Failure> {
    let Some(path) = &args.edit else {
        return Ok(None);
    };
    let refused = |what: String| Failure::Refused(format!("{}: {what}", path.display()));
    let bytes = std::fs::read(path).map_err(|error| refused(error.to_string()))?;
    let client = args
        .client_folder(context)
        .unwrap_or_else(|| context.client_from_env.clone());
    let archive = match (&args.palettes, &client) {
        (Some(path), _) => path.clone(),
        (None, ClientFolder::Available(dirs)) => palette_archive(&dirs.rom),
        (None, ClientFolder::Unavailable(reason)) => {
            return Err(Failure::Refused(format!(
                "no edit palettes: name their archive with --palettes, or a client folder \
                 ({reason})"
            )));
        }
    };
    let variants = if args.palette_variants {
        PaletteVariants::EachRow
    } else {
        PaletteVariants::Off
    };
    read_with_palettes(
        &bytes,
        &path.display().to_string(),
        &archive,
        args.edit_part.unwrap_or(PartArg::Body),
        variants,
        args.layout,
    )
    .map(Some)
}

/// The archive in a client's `rom` folder that holds the edit palettes.
pub(crate) fn palette_archive(rom: &Path) -> PathBuf {
    rom.join(PALETTE_ARCHIVE)
}

/// The edit file `bytes`, named `shown` in refusals, with the palettes of the archive at
/// `palettes`, colouring `part`.
pub(crate) fn read_with_palettes(
    bytes: &[u8],
    shown: &str,
    palettes: &Path,
    part: PartArg,
    variants: PaletteVariants,
    layout: ddon_client::Layout,
) -> Result<ReadEdit, Failure> {
    let folder = palettes.parent().unwrap_or_else(|| Path::new(""));
    let file = palettes
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let source = FsSource::archives(folder);
    let read = EditRead {
        shown,
        palettes: &source,
        archive: &SourceName::Archive(file),
        part: part.into(),
        variants,
        layout,
    };
    read_edit(bytes, &read).map_err(|error| Failure::Refused(error.to_string()))
}
