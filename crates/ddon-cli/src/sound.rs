//! `sound <in…> --to wav|flac --out <dir>`: the client's sound waves as WAV or FLAC;
//! `sound import` writes one back ([`import`]). An input
//! folder is walked for its `.xsew` and `.sngw` files, which keep their relative paths under
//! `<out>`; two inputs whose outputs would be the same file are both refused.
//!
//! `.xsew` (rSoundSourceMSADPCM) is read by [`ddon_client::wave`] and decoded to 16-bit PCM
//! (`ddon_export::sound`). `.sngw` (rSoundSourceOggVorbis, the PC's streams) is read by
//! [`ddon_client::sound_source_ogg`] and its Ogg Vorbis decoded to 16-bit PCM.

mod import;

use crate::Failure;
use crate::inputs::{self, Converted, Job, Naming, Summary, has_extension, with_suffix};
use clap::{Args, Subcommand, ValueEnum};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::sound_source_ogg::OggVorbis;
use ddon_client::wave::Wave;
use ddon_export::sound as codec;
use rayon::prelude::*;
use std::io::Write;
use std::path::PathBuf;

/// The file `sound` writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Target {
    /// 16-bit PCM in a RIFF WAVE file.
    Wav,
    /// 16-bit FLAC.
    Flac,
}

impl Target {
    const fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
        }
    }
}

/// The arguments of `sound`.
#[derive(Args, Debug)]
#[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
pub(crate) struct SoundArgs {
    #[command(subcommand)]
    command: Option<SoundCommand>,
    /// `.xsew` or `.sngw` files, or folders to walk for them.
    #[arg(required = true)]
    inputs: Vec<PathBuf>,
    /// The output's format.
    #[arg(long, required = true)]
    to: Option<Target>,
    /// Where the files go: `<name>.wav` or `<name>.flac`; a folder's files keep their path
    /// under it.
    #[arg(long, required = true)]
    out: Option<PathBuf>,
    /// The layout the files are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

/// `sound`'s commands beside the conversion.
#[derive(Subcommand, Debug)]
enum SoundCommand {
    /// Write a WAV, FLAC or Ogg file back into a sound's class with the original file as its
    /// template: the original's bytes where the samples are its own, else the samples encoded
    /// in its format (Microsoft ADPCM) or the Ogg stream under its key.
    Import(import::ImportArgs),
}

/// `sound`'s files: the sources under a folder, each output named without its extension.
const NAMING: Naming = Naming {
    wanted: |path| {
        has_extension(path, Wave::EXTENSION) || has_extension(path, OggVorbis::EXTENSION)
    },
    output: |relative| relative.with_extension(""),
};

pub(crate) fn run(args: &SoundArgs, out: &mut impl Write) -> Result<(), Failure> {
    if let Some(SoundCommand::Import(import)) = &args.command {
        return import::run(import, out);
    }
    let (Some(to), Some(folder)) = (args.to, &args.out) else {
        return Err(Failure::Refused(
            "`sound` takes `--to` and `--out`".to_owned(),
        ));
    };
    let plan = inputs::plan(&args.inputs, folder, &NAMING).map_err(Failure::Input)?;
    let mut jobs = plan.jobs;
    if jobs.len() > 1 {
        jobs.sort_by_cached_key(|job| {
            std::cmp::Reverse(std::fs::metadata(&job.input).map_or(0, |meta| meta.len()))
        });
    }
    let results: Vec<(PathBuf, Converted)> = if jobs.len() <= 1 {
        jobs.iter()
            .map(|job| (job.input.clone(), convert(job, to, args.layout)))
            .collect()
    } else {
        jobs.par_iter()
            .map(|job| (job.input.clone(), convert(job, to, args.layout)))
            .collect()
    };
    Summary::of(plan.refused, results).print("encoding", "converted", out)
}

fn convert(job: &Job, to: Target, layout: Layout) -> Converted {
    let bytes = std::fs::read(&job.input).map_err(|error| format!("not read: {error}"))?;
    let pcm = if has_extension(&job.input, OggVorbis::EXTENSION) {
        let stream = OggVorbis::read(&bytes, layout).map_err(|error| error.to_string())?;
        codec::decode_stream(&stream)
    } else {
        let wave = Wave::read(&bytes, layout).map_err(|error| error.to_string())?;
        codec::decode(&wave)
    }
    .map_err(|error| error.to_string())?;
    let encoded = match to {
        Target::Wav => codec::encode_wav(&pcm),
        Target::Flac => codec::encode_flac(&pcm),
    }
    .map_err(|error| error.to_string())?;
    let path = with_suffix(&job.output, to.extension());
    inputs::write(&path, &encoded).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(pcm.encoding)
}
