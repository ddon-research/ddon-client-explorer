//! A sound written back into its class with the original file as its template: a WAV or FLAC
//! file's samples into an rSoundSourceMSADPCM wave ([`import_wave`]), and an Ogg Vorbis file
//! into an rSoundSourceOggVorbis stream ([`rewrap_stream`]).
//!
//! Samples equal to the original's decoded samples, with its channels and rate, give the
//! original back unchanged ([`Imported::Unchanged`]), so its bytes are written as they were.
//! Changed samples into a wave are encoded in the original's format: Microsoft ADPCM with the
//! `fmt ` chunk's block size, samples per block and coefficient pairs (nanoaudio-adpcm's
//! encoder, which keeps each block's coefficient pair with the smallest error), or 16-bit PCM
//! as stored; every chunk but `data` is kept from the original, the `smpl` chunk's loops each
//! moved to the last frame where they lie past it. A stream is never re-encoded:
//! an Ogg file's stream is stored under the original's key, and changed samples from a WAV or
//! FLAC file are refused.

use super::{AdpcmShape, DecodeError, FORMAT_ADPCM, FORMAT_PCM, Format, Pcm, StreamBlocks};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::sound_source_ogg::{CAPTURE_PATTERN, OggVorbis};
use ddon_client::wave::{Chunk, SampleLoop, Wave};
use nanoaudio_adpcm::{MsAdpcm, MsAdpcmCoefficients};
use nanoaudio_core::codec::Encoder;

/// A FLAC stream's marker, its first four bytes.
const FLAC_MARKER: [u8; 4] = *b"fLaC";
/// A RIFF file's first four bytes.
const RIFF_MARKER: [u8; 4] = *b"RIFF";

/// What an import gives: the original as it was, or the file written anew.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Imported<T> {
    /// The source holds the original's samples: the original's bytes are the file.
    Unchanged,
    /// The file with the source's samples.
    Changed(T),
}

/// Why a source is not written into its class.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImportError {
    /// The original does not decode, so there is nothing to compare the source with.
    #[error("the original: {0}")]
    Original(DecodeError),
    /// The source does not decode.
    #[error("the source: {0}")]
    Source(DecodeError),
    /// The source has another channel count than the original.
    #[error("the source has {given} channels and the original {original}")]
    Channels {
        /// The source's channels.
        given: u16,
        /// The original's channels.
        original: u16,
    },
    /// The source has another sample rate than the original, which its format keeps.
    #[error("the source's rate is {given} Hz and the original's {original} Hz")]
    SampleRate {
        /// The source's frames per second.
        given: u32,
        /// The original's frames per second.
        original: u32,
    },
    /// Changed samples for a stream, which is not re-encoded.
    #[error(
        "the samples differ from the stream's, and Ogg Vorbis is not re-encoded: give an `.ogg` file"
    )]
    Reencode,
    /// The source given for a stream is not an Ogg stream.
    #[error("the source does not start with an Ogg page's capture pattern `OggS`")]
    NotOgg,
    /// The source stream's pages do not check.
    #[error("the source's pages: {0}")]
    Pages(String),
    /// The encoder refused the original's format.
    #[error("Microsoft ADPCM encoder: {0}")]
    Encoder(String),
    /// Writing the updated sound resource failed.
    #[error("writing the sound: {0}")]
    Write(String),
}

/// Target sound resource class for [`import_resource`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundResourceKind {
    /// `rSoundSourceMSADPCM` (`.xsew`).
    Wave,
    /// `rSoundSourceOggVorbis` (`.sngw`).
    Stream,
}

impl SoundResourceKind {
    /// File extension without leading dot (`"xsew"` or `"sngw"`).
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Wave => Wave::EXTENSION,
            Self::Stream => OggVorbis::EXTENSION,
        }
    }
}

/// How [`import_resource`] produced the output resource bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundImportKind {
    /// The source matched the original's samples or stream; original bytes were returned unchanged.
    Unchanged,
    /// Changed WAV/FLAC samples were encoded into the original `.xsew` format.
    Encoded,
    /// An Ogg Vorbis file was rewrapped under the original `.sngw` key.
    Rewrapped,
}

impl SoundImportKind {
    /// Short lowercase status label (`"unchanged"`, `"encoded"`, or `"rewrapped"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unchanged => "unchanged",
            Self::Encoded => "encoded",
            Self::Rewrapped => "rewrapped",
        }
    }
}

/// Output of [`import_resource`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundImportOutput {
    /// How the output bytes were produced.
    pub kind: SoundImportKind,
    /// Target file extension (`"xsew"` or `"sngw"`).
    pub extension: &'static str,
    /// Compiled resource bytes.
    pub bytes: Vec<u8>,
}

/// Imports a WAV, FLAC, or (for streams) Ogg Vorbis `source` into an `.xsew` or `.sngw`
/// resource using `original` as its template.
///
/// # Errors
///
/// [`ImportError`] where the original or source does not decode, their channel count or sample
/// rate differ, changed non-Ogg samples are given for a stream, or writing the updated resource
/// fails.
pub fn import_resource(
    original: &[u8],
    source: &[u8],
    layout: Layout,
    kind: SoundResourceKind,
) -> Result<SoundImportOutput, ImportError> {
    let extension = kind.extension();
    let (import_kind, bytes) = match kind {
        SoundResourceKind::Stream => {
            let stream = OggVorbis::read(original, layout)
                .map_err(|error| ImportError::Original(DecodeError::Read(error.to_string())))?;
            let imported = if source.starts_with(&CAPTURE_PATTERN) {
                rewrap_stream(&stream, source)?
            } else {
                let pcm = read_source(source).map_err(ImportError::Source)?;
                import_stream(&stream, &pcm)?
            };
            match imported {
                Imported::Unchanged => (SoundImportKind::Unchanged, original.to_vec()),
                Imported::Changed(updated) => (
                    SoundImportKind::Rewrapped,
                    updated
                        .write(layout)
                        .map_err(|error| ImportError::Write(error.to_string()))?,
                ),
            }
        }
        SoundResourceKind::Wave => {
            let wave = Wave::read(original, layout)
                .map_err(|error| ImportError::Original(DecodeError::Read(error.to_string())))?;
            let pcm = read_source(source).map_err(ImportError::Source)?;
            match import_wave(&wave, &pcm)? {
                Imported::Unchanged => (SoundImportKind::Unchanged, original.to_vec()),
                Imported::Changed(updated) => (
                    SoundImportKind::Encoded,
                    updated
                        .write(layout)
                        .map_err(|error| ImportError::Write(error.to_string()))?,
                ),
            }
        }
    };
    Ok(SoundImportOutput {
        kind: import_kind,
        extension,
        bytes,
    })
}

/// The samples of a WAV file (any encoding [`super::decode`] takes) or a FLAC file.
///
/// # Errors
///
/// [`DecodeError`] where the bytes are neither, or do not decode.
pub fn read_source(bytes: &[u8]) -> Result<Pcm, DecodeError> {
    match bytes.first_chunk::<4>() {
        Some(&RIFF_MARKER) => {
            let wave = Wave::read(bytes, Layout::Pc)
                .map_err(|error| DecodeError::Read(error.to_string()))?;
            super::decode(&wave)
        }
        Some(&FLAC_MARKER) => flac(bytes),
        _ => Err(DecodeError::Shape("neither a RIFF WAVE nor a FLAC file")),
    }
}

/// A FLAC file's samples, interleaved, each scaled to 16 bits.
fn flac(bytes: &[u8]) -> Result<Pcm, DecodeError> {
    let read = |error: claxon::Error| DecodeError::Read(format!("FLAC: {error}"));
    let mut reader = claxon::FlacReader::new(bytes).map_err(read)?;
    let info = reader.streaminfo();
    let channels = u16::try_from(info.channels)
        .map_err(|_| DecodeError::Shape("more channels than a WAV file holds"))?;
    let bits = info.bits_per_sample;
    let samples = reader
        .samples()
        .map(|sample| {
            let sample = sample.map_err(read)?;
            let wide = if bits >= 16 {
                sample >> (bits - 16)
            } else {
                sample << (16 - bits)
            };
            i16::try_from(wide).map_err(|_| DecodeError::Shape("a FLAC sample past its width"))
        })
        .collect::<Result<Vec<i16>, DecodeError>>()?;
    Ok(Pcm {
        encoding: "FLAC",
        channels,
        sample_rate: info.sample_rate,
        samples,
    })
}

/// Refused where `source` has another channel count or rate than `original`.
fn same_shape(source: &Pcm, original: &Pcm) -> Result<(), ImportError> {
    if source.channels != original.channels {
        return Err(ImportError::Channels {
            given: source.channels,
            original: original.channels,
        });
    }
    if source.sample_rate != original.sample_rate {
        return Err(ImportError::SampleRate {
            given: source.sample_rate,
            original: original.sample_rate,
        });
    }
    Ok(())
}

/// `original` with `source`'s samples in its `data` chunk, encoded in its format; unchanged
/// where they are its own.
///
/// # Errors
///
/// [`ImportError`] where the original does not decode, the source has another channel count
/// or rate, or the encoder refuses the original's format.
pub fn import_wave(original: &Wave, source: &Pcm) -> Result<Imported<Wave>, ImportError> {
    let decoded = super::decode(original).map_err(ImportError::Original)?;
    same_shape(source, &decoded)?;
    if source.samples == decoded.samples {
        return Ok(Imported::Unchanged);
    }
    let format = Format::of(original).map_err(ImportError::Original)?;
    let data = match format.tag {
        FORMAT_ADPCM => adpcm(&format, &source.samples)?,
        FORMAT_PCM => source
            .samples
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect(),
        tag => return Err(ImportError::Original(DecodeError::Tag(tag))),
    };
    let frames = source.samples.len() / usize::from(source.channels.max(1));
    let mut wave = original.clone();
    let mut data = Some(data);
    for chunk in &mut wave.chunks {
        match chunk {
            Chunk::Data { bytes } => {
                if let Some(data) = data.take() {
                    *bytes = data;
                }
            }
            Chunk::Sampler(sampler) => within(&mut sampler.loops, frames),
            _ => {}
        }
    }
    if data.is_some() {
        return Err(ImportError::Original(DecodeError::Missing("data")));
    }
    Ok(Imported::Changed(wave))
}

/// `loops` with each start and end past the last of `frames` moved to it.
fn within(loops: &mut [SampleLoop], frames: usize) {
    let last = u32::try_from(frames.saturating_sub(1)).unwrap_or(u32::MAX);
    for sample_loop in loops {
        sample_loop.start = sample_loop.start.min(last);
        sample_loop.end = sample_loop.end.min(last);
    }
}

/// `samples` as Microsoft ADPCM blocks of `format`'s size, samples per block and coefficients:
/// whole blocks, then a last block cut after the bytes its frames take, as a decoder reads it.
fn adpcm(format: &Format, samples: &[i16]) -> Result<Vec<u8>, ImportError> {
    let shape = AdpcmShape::of(format).map_err(ImportError::Original)?;
    let coefficients = format
        .adpcm
        .as_ref()
        .map(|(_, pairs)| pairs.as_slice())
        .unwrap_or_default();
    let refused = |error: nanoaudio_core::Error| ImportError::Encoder(format!("{error:?}"));
    let narrow = |what: &'static str| ImportError::Encoder(format!("{what} out of range"));
    let mut encoder = MsAdpcm::with_coefficients(
        shape.sample_rate,
        u8::try_from(shape.channels).map_err(|_| narrow("channels"))?,
        u16::try_from(shape.align).map_err(|_| narrow("block align"))?,
        u16::try_from(shape.frames).map_err(|_| narrow("samples per block"))?,
        MsAdpcmCoefficients::new(coefficients).map_err(refused)?,
    )
    .map_err(refused)?;
    if !samples.len().is_multiple_of(shape.channels) {
        return Err(ImportError::Source(DecodeError::Shape(
            "samples that are not whole frames",
        )));
    }
    let frames = samples.len() / shape.channels;
    let blocks = frames.div_ceil(shape.frames);
    // The last block is filled out by holding its last frame, so the encoder's choice of
    // coefficient pair, made over the whole block, follows the stored frames.
    let mut padded = samples.to_vec();
    let last_frame = samples.len().saturating_sub(shape.channels);
    let hold = samples.get(last_frame..).unwrap_or_default().to_vec();
    while padded.len() < blocks * shape.frames * shape.channels {
        padded.extend_from_slice(&hold);
    }
    let mut data = vec![0; blocks * shape.align];
    encoder.encode(&padded, &mut data).map_err(refused)?;
    let last = frames % shape.frames;
    if last != 0 {
        // A block's first two frames are in its preamble; each further frame takes a nibble
        // per channel.
        let nibbles = last.saturating_sub(2) * shape.channels;
        data.truncate((blocks - 1) * shape.align + shape.preamble() + nibbles.div_ceil(2));
    }
    Ok(data)
}

/// `original` unchanged where `source` holds its decoded samples.
///
/// # Errors
///
/// [`ImportError::Reencode`] where the samples differ, since a stream is not re-encoded;
/// [`ImportError`] where the original does not decode or the source has another channel count
/// or rate.
pub fn import_stream(
    original: &OggVorbis,
    source: &Pcm,
) -> Result<Imported<OggVorbis>, ImportError> {
    let decoded = super::decode_stream(original).map_err(ImportError::Original)?;
    same_shape(source, &decoded)?;
    if source.samples == decoded.samples {
        Ok(Imported::Unchanged)
    } else {
        Err(ImportError::Reencode)
    }
}

/// The Ogg Vorbis file `ogg` as `original`'s class: its stream after the first capture pattern
/// under `original`'s key; unchanged where it is the original's own stream.
///
/// # Errors
///
/// [`ImportError`] where `ogg` is not an Ogg stream, a page's CRC does not check, its headers
/// do not decode, or it has another channel count or rate than the original.
pub fn rewrap_stream(original: &OggVorbis, ogg: &[u8]) -> Result<Imported<OggVorbis>, ImportError> {
    let Some((&CAPTURE_PATTERN, stream)) = ogg.split_first_chunk::<4>() else {
        return Err(ImportError::NotOgg);
    };
    if stream == original.stream.as_slice() {
        return Ok(Imported::Unchanged);
    }
    let written = OggVorbis {
        key: original.key,
        stream: stream.to_vec(),
    };
    written
        .checked_pages()
        .map_err(|error| ImportError::Pages(error.to_string()))?;
    let first = |ogg: Vec<u8>| {
        StreamBlocks::new(std::io::Cursor::new(ogg))?
            .next()
            .unwrap_or(Err(DecodeError::Shape("a stream without an audio packet")))
    };
    let source = first(ogg.to_vec()).map_err(ImportError::Source)?;
    let decoded = first(original.ogg()).map_err(ImportError::Original)?;
    same_shape(&source, &decoded)?;
    Ok(Imported::Changed(written))
}
