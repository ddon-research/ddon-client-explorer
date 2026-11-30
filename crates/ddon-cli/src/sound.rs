//! `sound <in…> --to wav|flac --out <dir>`: the client's sound waves as WAV or FLAC. An input
//! folder is walked for its `.xsew` and `.sngw` files, which keep their relative paths under
//! `<out>`; two inputs whose outputs would be the same file are both refused.
//!
//! `.xsew` (rSoundSourceMSADPCM) is read by [`ddon_schema::wave`] and decoded to 16-bit PCM
//! ([`decode`]). `.sngw` (rSoundSourceOggVorbis, the PC's streams) is refused: no source this
//! repository has states its container (the PS4 ELF has no such class, and the files are not
//! an Ogg stream as stored).

mod decode;

use crate::Failure;
use crate::inputs::{self, Converted, Job, Naming, Summary, has_extension, with_suffix};
use clap::{Args, ValueEnum};
use ddon_schema::Layout;
use ddon_schema::catalog::Single;
use ddon_schema::wave::Wave;
use decode::Pcm;
use rayon::prelude::*;
use std::io::Write;
use std::path::PathBuf;

/// rSoundSourceOggVorbis's extension.
const STREAM_EXTENSION: &str = "sngw";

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
pub(crate) struct SoundArgs {
    /// `.xsew` or `.sngw` files, or folders to walk for them.
    #[arg(required = true)]
    inputs: Vec<PathBuf>,
    /// The output's format.
    #[arg(long)]
    to: Target,
    /// Where the files go: `<name>.wav` or `<name>.flac`; a folder's files keep their path
    /// under it.
    #[arg(long)]
    out: PathBuf,
    /// The layout the files are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

/// `sound`'s files: the sources under a folder, each output named without its extension.
const NAMING: Naming = Naming {
    wanted: |path| {
        has_extension(path, Single::Wave.extension()) || has_extension(path, STREAM_EXTENSION)
    },
    output: |relative| relative.with_extension(""),
};

pub(crate) fn run(args: &SoundArgs, out: &mut impl Write) -> Result<(), Failure> {
    let plan = inputs::plan(&args.inputs, &args.out, &NAMING).map_err(Failure::Input)?;
    let results: Vec<(PathBuf, Converted)> = plan
        .jobs
        .par_iter()
        .map(|job| (job.input.clone(), convert(job, args)))
        .collect();
    Summary::of(plan.refused, results).print("encoding", "converted", out)
}

fn convert(job: &Job, args: &SoundArgs) -> Converted {
    if has_extension(&job.input, STREAM_EXTENSION) {
        return Err(
            "rSoundSourceOggVorbis (.sngw): refused, since no source states its \
                    container and its bytes are not an Ogg stream as stored"
                .to_owned(),
        );
    }
    let bytes = std::fs::read(&job.input).map_err(|error| format!("not read: {error}"))?;
    let wave = Wave::read(&bytes, args.layout).map_err(|error| error.to_string())?;
    let pcm = decode::decode(&wave).map_err(|error| error.to_string())?;
    let encoded = match args.to {
        Target::Wav => wav(&pcm),
        Target::Flac => flac(&pcm),
    }?;
    let path = with_suffix(&job.output, args.to.extension());
    inputs::write(&path, &encoded).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(pcm.encoding)
}

/// The samples as a 16-bit PCM WAV file.
fn wav(pcm: &Pcm) -> Result<Vec<u8>, String> {
    let spec = hound::WavSpec {
        channels: pcm.channels,
        sample_rate: pcm.sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut bytes = std::io::Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut bytes, spec).map_err(|error| error.to_string())?;
    let mut samples = writer.get_i16_writer(u32::try_from(pcm.samples.len()).unwrap_or(u32::MAX));
    for sample in &pcm.samples {
        samples.write_sample(*sample);
    }
    samples.flush().map_err(|error| error.to_string())?;
    writer.finalize().map_err(|error| error.to_string())?;
    Ok(bytes.into_inner())
}

/// The samples as a 16-bit FLAC file.
fn flac(pcm: &Pcm) -> Result<Vec<u8>, String> {
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;
    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|(_, error)| format!("{error:?}"))?;
    let samples: Vec<i32> = pcm
        .samples
        .iter()
        .map(|sample| i32::from(*sample))
        .collect();
    let rate = usize::try_from(pcm.sample_rate).map_err(|error| error.to_string())?;
    let source =
        flacenc::source::MemSource::from_samples(&samples, usize::from(pcm.channels), 16, rate);
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|error| format!("FLAC: {error:?}"))?;
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream
        .write(&mut sink)
        .map_err(|error| format!("FLAC: {error:?}"))?;
    Ok(sink.as_slice().to_vec())
}
