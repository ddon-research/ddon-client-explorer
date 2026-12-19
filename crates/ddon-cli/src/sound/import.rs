//! `sound import <source> --like <original> --out <file>`: a WAV, FLAC or Ogg file written back
//! into a sound's class with the original file as its template (`ddon_export::sound`'s import).
//! A source that holds the original's samples writes the original's bytes as they were; changed
//! samples into an `.xsew` are encoded in its format, and an `.ogg` into an `.sngw` is stored
//! under its key. Prints how the file was written.

use crate::Failure;
use crate::inputs::{self, has_extension};
use clap::Args;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::sound_source_ogg::OggVorbis;
use ddon_client::wave::Wave;
use ddon_export::sound::{self as codec, SoundResourceKind};
use std::fmt::Display;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The arguments of `sound import`.
#[derive(Args, Debug)]
pub(crate) struct ImportArgs {
    /// The `.wav` or `.flac` file, or for an `.sngw` original an `.ogg` file.
    source: PathBuf,
    /// The `.xsew` or `.sngw` file the source replaces, whose format, chunks and key it keeps.
    #[arg(long)]
    like: PathBuf,
    /// The file to write.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// The layout the files are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

/// A refusal naming the file it is about.
fn refused(path: &Path, error: &dyn Display) -> Failure {
    Failure::Refused(format!("{}: {error}", path.display()))
}

pub(crate) fn run(args: &ImportArgs, out: &mut impl Write) -> Result<(), Failure> {
    let read = |path: &Path| std::fs::read(path).map_err(|error| refused(path, &error));
    let original = read(&args.like)?;
    let source = read(&args.source)?;
    let kind = if has_extension(&args.like, OggVorbis::EXTENSION) {
        SoundResourceKind::Stream
    } else if has_extension(&args.like, Wave::EXTENSION) {
        SoundResourceKind::Wave
    } else {
        return Err(refused(
            &args.like,
            &format!(
                "not an .{} or .{} file",
                Wave::EXTENSION,
                OggVorbis::EXTENSION
            ),
        ));
    };
    let output =
        codec::import_resource(&original, &source, args.layout, kind).map_err(|error| {
            let path = match error {
                codec::ImportError::Original(_) => &args.like,
                _ => &args.source,
            };
            refused(path, &error)
        })?;
    inputs::write(&args.out, &output.bytes).map_err(Failure::Output)?;
    writeln!(
        out,
        "{}: {} ({} bytes)",
        output.kind.as_str(),
        args.out.display(),
        output.bytes.len()
    )
    .map_err(Failure::Output)
}
