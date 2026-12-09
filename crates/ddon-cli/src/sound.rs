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
use ddon_export::sound::{self as decode, Pcm};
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
        decode::decode_stream(&stream)
    } else {
        let wave = Wave::read(&bytes, layout).map_err(|error| error.to_string())?;
        decode::decode(&wave)
    }
    .map_err(|error| error.to_string())?;
    let encoded = match to {
        Target::Wav => wav(&pcm),
        Target::Flac => flac(&pcm),
    }?;
    let path = with_suffix(&job.output, to.extension());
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
    let mut bytes = std::io::Cursor::new(Vec::with_capacity(
        pcm.samples.len().saturating_mul(2).saturating_add(44),
    ));
    let mut writer = hound::WavWriter::new(&mut bytes, spec).map_err(|error| error.to_string())?;
    let mut samples = writer.get_i16_writer(u32::try_from(pcm.samples.len()).unwrap_or(u32::MAX));
    for sample in &pcm.samples {
        samples.write_sample(*sample);
    }
    samples.flush().map_err(|error| error.to_string())?;
    writer.finalize().map_err(|error| error.to_string())?;
    Ok(bytes.into_inner())
}

/// Streaming `flacenc` source over borrowed interleaved 16-bit PCM samples.
struct PcmSource<'a> {
    samples: &'a [i16],
    channels: usize,
    sample_rate: usize,
    offset: usize,
    scratch: Vec<i32>,
}

impl flacenc::source::Source for PcmSource<'_> {
    fn channels(&self) -> usize {
        self.channels
    }

    fn bits_per_sample(&self) -> usize {
        16
    }

    fn sample_rate(&self) -> usize {
        self.sample_rate
    }

    fn read_samples<F: flacenc::source::Fill>(
        &mut self,
        block_size: usize,
        dest: &mut F,
    ) -> Result<usize, flacenc::error::SourceError> {
        let start = self.offset * self.channels;
        let available = self.samples.len().saturating_sub(start);
        let frames = (available / self.channels).min(block_size);
        let count = frames * self.channels;
        self.scratch.clear();
        self.scratch.extend(
            self.samples[start..start + count]
                .iter()
                .map(|&sample| i32::from(sample)),
        );
        dest.fill_interleaved(&self.scratch)?;
        self.offset += frames;
        Ok(frames)
    }

    fn len_hint(&self) -> Option<usize> {
        Some(self.samples.len() / self.channels)
    }
}

/// The samples as a 16-bit FLAC file.
fn flac(pcm: &Pcm) -> Result<Vec<u8>, String> {
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;
    let channels = usize::from(pcm.channels);
    if channels == 0 {
        return Err("FLAC: sound has no channels".to_owned());
    }
    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|(_, error)| format!("{error:?}"))?;
    let rate = usize::try_from(pcm.sample_rate).map_err(|error| error.to_string())?;
    let source = PcmSource {
        samples: &pcm.samples,
        channels,
        sample_rate: rate,
        offset: 0,
        scratch: Vec::with_capacity(config.block_size * channels),
    };
    let mut stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|error| format!("FLAC: {error:?}"))?;
    // STREAMINFO's block sizes leave out the last block, which may be shorter (RFC 9639,
    // section 8.2): every block but the last is the fixed size. flacenc counts the last one in
    // the minimum, which a reader refuses when it is under 16 samples.
    stream
        .stream_info_mut()
        .set_block_sizes(config.block_size, config.block_size)
        .map_err(|error| format!("FLAC: {error:?}"))?;
    let mut sink = flacenc::bitsink::ByteSink::with_capacity(stream.count_bits());
    stream
        .write(&mut sink)
        .map_err(|error| format!("FLAC: {error:?}"))?;
    Ok(sink.into_inner())
}
