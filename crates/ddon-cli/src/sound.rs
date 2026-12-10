//! `sound <in…> --to wav|flac --out <dir>`: the client's sound waves as WAV or FLAC;
//! `sound import` writes one back ([`import`]). An input
//! folder is walked for its `.xsew` and `.sngw` files, which keep their relative paths under
//! `<out>`; two inputs whose outputs would be the same file are both refused.
//!
//! `.xsew` (rSoundSourceMSADPCM) is read by [`ddon_client::wave`] and decoded to 16-bit PCM
//! (`ddon_export::sound`). `.sngw` (rSoundSourceOggVorbis, the PC's streams) is read by
//! [`ddon_client::sound_source_ogg`] and its Ogg Vorbis decoded to 16-bit PCM.

mod import;

use crate::inputs::{self, Converted, Job, Naming, Summary, has_extension, with_suffix};
use crate::{Context, Failure};
use clap::{Args, Subcommand, ValueEnum};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::dti::type_id_of_class;
use ddon_client::sound_source_ogg::OggVorbis;
use ddon_client::wave::Wave;
use ddon_export::sound as codec;
use rayon::prelude::*;
use std::io::Write;
use std::path::{Path, PathBuf};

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
    #[arg(short = 'o', long, required = true)]
    out: Option<PathBuf>,
    /// The layout the files are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// Looks an entry path that is not a local file up in the client's archives: the client
    /// folder (its native folder or `rom`), or without a value the one `DDON_CLIENT_DIR` names.
    #[arg(long, num_args = 0..=1)]
    #[expect(
        clippy::option_option,
        reason = "clap's form of a flag with an optional value: absent, bare, or a folder"
    )]
    client: Option<Option<PathBuf>>,
    /// An archive under `rom` to look an entry up in first.
    #[arg(long, alias = "arc")]
    archive: Option<String>,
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

pub(crate) fn run(
    args: &SoundArgs,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    if let Some(SoundCommand::Import(import)) = &args.command {
        return import::run(import, out);
    }
    let (Some(to), Some(folder)) = (args.to, &args.out) else {
        return Err(Failure::Refused(
            "`sound` takes `--to` and `--out`".to_owned(),
        ));
    };
    let (local_inputs, archive_inputs): (Vec<PathBuf>, Vec<PathBuf>) =
        args.inputs.iter().cloned().partition(|path| path.exists());
    let mut results: Vec<(PathBuf, Converted)> = Vec::new();
    let mut refused = Vec::new();
    if archive_inputs.is_empty() {
        let plan = inputs::plan(&local_inputs, folder, &NAMING).map_err(Failure::Input)?;
        refused = plan.refused;
        results.extend(run_local_jobs(plan.jobs, to, args.layout));
    } else if let Some(client) = crate::archive_input::open_client(args.client.as_ref(), context)? {
        if !local_inputs.is_empty() {
            let plan = inputs::plan(&local_inputs, folder, &NAMING).map_err(Failure::Input)?;
            refused = plan.refused;
            results.extend(run_local_jobs(plan.jobs, to, args.layout));
        }
        let cipher = Cipher::pc().map_err(Failure::Container)?;
        let ogg_type = type_id_of_class(OggVorbis::CLASS);
        for input in &archive_inputs {
            let normalized = input.to_string_lossy().replace('\\', "/");
            let file_name = Path::new(&normalized)
                .file_name()
                .unwrap_or(input.as_os_str());
            let output = folder.join(Path::new(file_name).with_extension(""));
            let outcome = match crate::archive_input::read_entry(
                &client,
                &cipher,
                input,
                &[Wave::CLASS, OggVorbis::CLASS],
                args.archive.as_deref(),
            ) {
                Ok(resolved) => {
                    let is_ogg = ogg_type == Some(resolved.type_id);
                    convert_bytes(&resolved.bytes, is_ogg, &output, to, args.layout)
                }
                Err(failure) => Err(failure.to_string()),
            };
            results.push((input.clone(), outcome));
        }
    } else {
        let plan = inputs::plan(&args.inputs, folder, &NAMING).map_err(Failure::Input)?;
        refused = plan.refused;
        results.extend(run_local_jobs(plan.jobs, to, args.layout));
    }
    Summary::of(refused, results).print("encoding", "converted", out)
}

fn run_local_jobs(mut jobs: Vec<Job>, to: Target, layout: Layout) -> Vec<(PathBuf, Converted)> {
    if jobs.len() > 1 {
        jobs.sort_by_cached_key(|job| {
            std::cmp::Reverse(std::fs::metadata(&job.input).map_or(0, |meta| meta.len()))
        });
    }
    if jobs.len() <= 1 {
        jobs.iter()
            .map(|job| (job.input.clone(), convert(job, to, layout)))
            .collect()
    } else {
        jobs.par_iter()
            .map(|job| (job.input.clone(), convert(job, to, layout)))
            .collect()
    }
}

fn convert(job: &Job, to: Target, layout: Layout) -> Converted {
    let bytes = std::fs::read(&job.input).map_err(|error| format!("not read: {error}"))?;
    let is_ogg = has_extension(&job.input, OggVorbis::EXTENSION);
    convert_bytes(&bytes, is_ogg, &job.output, to, layout)
}

fn convert_bytes(
    bytes: &[u8],
    is_ogg: bool,
    output: &Path,
    to: Target,
    layout: Layout,
) -> Converted {
    let pcm = if is_ogg {
        let stream = OggVorbis::read(bytes, layout).map_err(|error| error.to_string())?;
        codec::decode_stream(&stream)
    } else {
        let wave = Wave::read(bytes, layout).map_err(|error| error.to_string())?;
        codec::decode(&wave)
    }
    .map_err(|error| error.to_string())?;
    let encoded = match to {
        Target::Wav => codec::encode_wav(&pcm),
        Target::Flac => codec::encode_flac(&pcm),
    }
    .map_err(|error| error.to_string())?;
    let path = with_suffix(output, to.extension());
    inputs::write(&path, &encoded).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(pcm.encoding)
}
