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
use ddon_client::sound_source_ogg::{CAPTURE_PATTERN, OggVorbis};
use ddon_client::wave::Wave;
use ddon_export::sound::{self as codec, Imported};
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
    let at_source = |error: &dyn Display| refused(&args.source, error);
    let at_like = |error: &dyn Display| refused(&args.like, error);
    let (how, bytes) = if has_extension(&args.like, OggVorbis::EXTENSION) {
        let stream = OggVorbis::read(&original, args.layout).map_err(|error| at_like(&error))?;
        let imported = if source.starts_with(&CAPTURE_PATTERN) {
            codec::rewrap_stream(&stream, &source)
        } else {
            let pcm = codec::read_source(&source).map_err(|error| at_source(&error))?;
            codec::import_stream(&stream, &pcm)
        }
        .map_err(|error| at_source(&error))?;
        match imported {
            Imported::Unchanged => ("unchanged", original),
            Imported::Changed(stream) => (
                "rewrapped",
                stream
                    .write(args.layout)
                    .map_err(|error| at_source(&error))?,
            ),
        }
    } else if has_extension(&args.like, Wave::EXTENSION) {
        let wave = Wave::read(&original, args.layout).map_err(|error| at_like(&error))?;
        let pcm = codec::read_source(&source).map_err(|error| at_source(&error))?;
        match codec::import_wave(&wave, &pcm).map_err(|error| at_source(&error))? {
            Imported::Unchanged => ("unchanged", original),
            Imported::Changed(wave) => (
                "encoded",
                wave.write(args.layout).map_err(|error| at_source(&error))?,
            ),
        }
    } else {
        return Err(at_like(&format!(
            "not an .{} or .{} file",
            Wave::EXTENSION,
            OggVorbis::EXTENSION
        )));
    };
    inputs::write(&args.out, &bytes).map_err(Failure::Output)?;
    writeln!(out, "{how}: {} ({} bytes)", args.out.display(), bytes.len()).map_err(Failure::Output)
}
