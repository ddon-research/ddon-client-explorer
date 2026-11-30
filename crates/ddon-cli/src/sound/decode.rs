//! A wave's samples as 16-bit PCM: Microsoft ADPCM decoded by symphonia's codec, 16-bit PCM as
//! stored; every other encoding refused with its reason.

use ddon_schema::wave::{Extension, FORMAT_ADPCM, STANDARD_COEFFICIENTS, Wave};
use symphonia_codec_adpcm::AdpcmDecoder;
use symphonia_core::audio::Channels;
use symphonia_core::codecs::audio::well_known::CODEC_ID_ADPCM_MS;
use symphonia_core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use symphonia_core::packet::Packet;
use symphonia_core::units::{Duration, Timestamp};

/// `WAVE_FORMAT_PCM`.
const FORMAT_PCM: u16 = 1;
/// The bytes of a Microsoft ADPCM block's preamble per channel: the predictor index, the
/// delta and the two first samples (`ADPCMWAVEFORMAT`'s block header).
const PREAMBLE: usize = 7;

/// A wave's samples: interleaved 16-bit PCM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pcm {
    /// The encoding's name in the report.
    pub(crate) encoding: &'static str,
    pub(crate) channels: u16,
    pub(crate) sample_rate: u32,
    pub(crate) samples: Vec<i16>,
}

/// Why a wave does not decode.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum DecodeError {
    #[error("the wave has no data chunk")]
    NoData,
    #[error("format tag {0} is not one `sound` decodes (Microsoft ADPCM, 16-bit PCM)")]
    Tag(u16),
    #[error("{0}")]
    Shape(&'static str),
    #[error("Microsoft ADPCM: {0}")]
    Codec(String),
}

/// The wave's samples.
pub(crate) fn decode(wave: &Wave) -> Result<Pcm, DecodeError> {
    let data = wave.data().ok_or(DecodeError::NoData)?;
    let format = &wave.format;
    let samples = match format.tag {
        FORMAT_ADPCM => adpcm(wave, data)?,
        FORMAT_PCM if format.bits_per_sample == 16 => {
            if data.len() % (2 * usize::from(format.channels).max(1)) != 0 {
                return Err(DecodeError::Shape(
                    "16-bit PCM data that is not whole frames",
                ));
            }
            let (pairs, _) = data.as_chunks::<2>();
            pairs.iter().map(|pair| i16::from_le_bytes(*pair)).collect()
        }
        FORMAT_PCM => return Err(DecodeError::Shape("PCM of another width than 16 bits")),
        tag => return Err(DecodeError::Tag(tag)),
    };
    Ok(Pcm {
        encoding: if format.tag == FORMAT_ADPCM {
            "MS_ADPCM"
        } else {
            "PCM16"
        },
        channels: format.channels,
        sample_rate: format.sample_rate,
        samples,
    })
}

/// Microsoft ADPCM: whole blocks through symphonia's decoder; a shorter last block is padded
/// to a whole one and its frames past the stored nibbles dropped.
fn adpcm(wave: &Wave, data: &[u8]) -> Result<Vec<i16>, DecodeError> {
    let format = &wave.format;
    let Extension::Adpcm(fields) = &format.extension else {
        return Err(DecodeError::Shape(
            "Microsoft ADPCM without ADPCMWAVEFORMAT's fields",
        ));
    };
    if fields.coefficients != STANDARD_COEFFICIENTS {
        return Err(DecodeError::Shape(
            "Microsoft ADPCM with its own coefficients, which symphonia's decoder does not take",
        ));
    }
    if format.bits_per_sample != 4 {
        return Err(DecodeError::Shape(
            "Microsoft ADPCM of another width than 4 bits",
        ));
    }
    let channels = usize::from(format.channels);
    if !(1..=2).contains(&channels) {
        return Err(DecodeError::Shape(
            "Microsoft ADPCM of more than two channels",
        ));
    }
    let align = usize::from(format.block_align);
    let frames = usize::from(fields.samples_per_block);
    let preamble = PREAMBLE * channels;
    if align <= preamble || frames != frames_in(align, channels) {
        return Err(DecodeError::Shape(
            "wSamplesPerBlock is not the frames of nBlockAlign's bytes",
        ));
    }
    if data.is_empty() {
        return Ok(Vec::new());
    }
    let rest = data.len() % align;
    if rest != 0 && rest < preamble {
        return Err(DecodeError::Shape("a last block shorter than its preamble"));
    }
    let blocks = data.len().div_ceil(align);
    let mut padded = data.to_vec();
    padded.resize(blocks * align, 0);
    let kept = if rest == 0 {
        blocks * frames
    } else {
        (blocks - 1) * frames + frames_in(rest, channels)
    };
    let mut decoded = run_decoder(format.sample_rate, channels, frames, blocks, padded)?;
    decoded.truncate(kept * channels);
    Ok(decoded)
}

/// The frames a block of `bytes` holds: two from the preamble, then two a byte per channel.
fn frames_in(bytes: usize, channels: usize) -> usize {
    (bytes - PREAMBLE * channels) * 2 / channels + 2
}

/// Decodes `blocks`, `block_count` whole blocks of `frames_per_block` frames, in one packet.
fn run_decoder(
    sample_rate: u32,
    channels: usize,
    frames_per_block: usize,
    block_count: usize,
    blocks: Vec<u8>,
) -> Result<Vec<i16>, DecodeError> {
    let codec = |error: symphonia_core::errors::Error| DecodeError::Codec(error.to_string());
    let wide = |value: usize| u64::try_from(value).unwrap_or(u64::MAX);
    let frames = block_count * frames_per_block;
    let count = u16::try_from(channels).unwrap_or(u16::MAX);
    let mut params = AudioCodecParameters::new();
    params
        .for_codec(CODEC_ID_ADPCM_MS)
        .with_sample_rate(sample_rate)
        .with_channels(Channels::Discrete(count))
        .with_frames_per_block(wide(frames_per_block))
        .with_max_frames_per_packet(wide(frames.max(frames_per_block)));
    let mut decoder =
        AdpcmDecoder::try_new(&params, &AudioDecoderOptions::default()).map_err(codec)?;
    let packet = Packet::new(0, Timestamp::new(0), Duration::new(wide(frames)), blocks);
    let buffer = decoder.decode(&packet).map_err(codec)?;
    let mut samples = Vec::new();
    buffer.copy_to_vec_interleaved::<i16>(&mut samples);
    Ok(samples)
}
