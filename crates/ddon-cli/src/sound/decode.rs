//! A sound's samples as 16-bit PCM: a wave's Microsoft ADPCM decoded by symphonia's codec, its
//! 16-bit PCM as stored, every other encoding refused with its reason; a stream's Ogg Vorbis
//! ([`ddon_client::sound_source_ogg`]) read by symphonia's Ogg reader and decoded by its Vorbis
//! codec, its first audio track's packets with the encoder's delay and padding trimmed.
//!
//! The `fmt ` chunk's fields are read here from [`ddon_client::wave`]'s chunk bytes:
//! `WAVEFORMATEX` (`wFormatTag`, `nChannels`, `nSamplesPerSec`, `nAvgBytesPerSec`,
//! `nBlockAlign`, `wBitsPerSample`, `cbSize`; Microsoft and IBM, *Multimedia Programming
//! Interface and Data Specifications 1.0*, 1991) and for tag 2 `ADPCMWAVEFORMAT`'s
//! `wSamplesPerBlock`, `wNumCoef` and the coefficient pairs (`mmreg.h`; *Multimedia Standards
//! Update*, 1994).

use ddon_client::sound_source_ogg::OggVorbis;
use ddon_client::wave::Wave;
use symphonia_codec_adpcm::AdpcmDecoder;
use symphonia_codec_vorbis::VorbisDecoder;
use symphonia_core::audio::Channels;
use symphonia_core::codecs::audio::well_known::CODEC_ID_ADPCM_MS;
use symphonia_core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use symphonia_core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia_core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia_core::packet::Packet;
use symphonia_core::units::{Duration, Timestamp};

/// `WAVE_FORMAT_PCM`.
const FORMAT_PCM: u16 = 1;
/// `WAVE_FORMAT_ADPCM`, Microsoft ADPCM.
const FORMAT_ADPCM: u16 = 2;
/// The seven coefficient pairs of every Microsoft ADPCM encoder (the *Multimedia Standards
/// Update*'s table), the ones symphonia's decoder holds.
const STANDARD_COEFFICIENTS: [[i16; 2]; 7] = [
    [256, 0],
    [512, -256],
    [0, 0],
    [192, 64],
    [240, 0],
    [460, -208],
    [392, -232],
];
/// The bytes of a Microsoft ADPCM block's preamble per channel: the predictor index, the
/// delta and the two first samples.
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
    #[error("the wave has no `{0}` chunk")]
    Missing(&'static str),
    #[error("format tag {0} is not one `sound` decodes (Microsoft ADPCM, 16-bit PCM)")]
    Tag(u16),
    #[error("{0}")]
    Shape(&'static str),
    #[error("Microsoft ADPCM: {0}")]
    Codec(String),
    #[error("Ogg Vorbis: {0}")]
    Vorbis(String),
}

/// The `fmt ` chunk's fields `sound` uses.
struct Format {
    tag: u16,
    channels: u16,
    sample_rate: u32,
    block_align: u16,
    bits_per_sample: u16,
    /// `ADPCMWAVEFORMAT`'s `wSamplesPerBlock` and coefficient pairs, for tag 2.
    adpcm: Option<(u16, Vec<[i16; 2]>)>,
}

/// Little-endian words of a chunk, refused past its end.
struct Words<'a>(&'a [u8]);

impl Words<'_> {
    fn u16(&mut self) -> Option<u16> {
        let (word, rest) = self.0.split_first_chunk::<2>()?;
        self.0 = rest;
        Some(u16::from_le_bytes(*word))
    }

    fn u32(&mut self) -> Option<u32> {
        let (word, rest) = self.0.split_first_chunk::<4>()?;
        self.0 = rest;
        Some(u32::from_le_bytes(*word))
    }
}

impl Format {
    fn read(bytes: &[u8]) -> Result<Self, DecodeError> {
        let short = DecodeError::Shape("a `fmt ` chunk shorter than its fields");
        let mut words = Words(bytes);
        let next16 = |words: &mut Words<'_>| words.u16().ok_or(short.clone());
        let tag = next16(&mut words)?;
        let channels = next16(&mut words)?;
        let sample_rate = words.u32().ok_or(short.clone())?;
        let _byte_rate = words.u32().ok_or(short.clone())?;
        let block_align = next16(&mut words)?;
        let bits_per_sample = next16(&mut words)?;
        let adpcm = if tag == FORMAT_ADPCM {
            let size = next16(&mut words)?;
            let samples_per_block = next16(&mut words)?;
            let count = next16(&mut words)?;
            if usize::from(size) != 4 + 4 * usize::from(count) {
                return Err(DecodeError::Shape("cbSize is not 4 + 4 × wNumCoef"));
            }
            let mut pairs = Vec::new();
            for _ in 0..count {
                let [first, second] = [next16(&mut words)?, next16(&mut words)?];
                pairs.push([first, second].map(|half| i16::from_le_bytes(half.to_le_bytes())));
            }
            Some((samples_per_block, pairs))
        } else {
            None
        };
        Ok(Self {
            tag,
            channels,
            sample_rate,
            block_align,
            bits_per_sample,
            adpcm,
        })
    }
}

/// The wave's samples.
pub(crate) fn decode(wave: &Wave) -> Result<Pcm, DecodeError> {
    let format = wave.chunk(*b"fmt ").ok_or(DecodeError::Missing("fmt "))?;
    let format = Format::read(&format.data)?;
    let data = &wave
        .chunk(*b"data")
        .ok_or(DecodeError::Missing("data"))?
        .data;
    let (encoding, samples) = match format.tag {
        FORMAT_ADPCM => ("MS_ADPCM", adpcm(&format, data)?),
        FORMAT_PCM if format.bits_per_sample == 16 => {
            if data.len() % (2 * usize::from(format.channels).max(1)) != 0 {
                return Err(DecodeError::Shape(
                    "16-bit PCM data that is not whole frames",
                ));
            }
            let (pairs, _) = data.as_chunks::<2>();
            let samples = pairs.iter().map(|pair| i16::from_le_bytes(*pair)).collect();
            ("PCM16", samples)
        }
        FORMAT_PCM => return Err(DecodeError::Shape("PCM of another width than 16 bits")),
        tag => return Err(DecodeError::Tag(tag)),
    };
    Ok(Pcm {
        encoding,
        channels: format.channels,
        sample_rate: format.sample_rate,
        samples,
    })
}

/// Microsoft ADPCM: whole blocks through symphonia's decoder; a shorter last block is padded
/// to a whole one and its frames past the stored nibbles dropped.
fn adpcm(format: &Format, data: &[u8]) -> Result<Vec<i16>, DecodeError> {
    let Some((samples_per_block, coefficients)) = &format.adpcm else {
        return Err(DecodeError::Shape(
            "Microsoft ADPCM without ADPCMWAVEFORMAT's fields",
        ));
    };
    if coefficients[..] != STANDARD_COEFFICIENTS[..] {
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
    let frames = usize::from(*samples_per_block);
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

/// The stream's samples: its first audio track's packets through the Vorbis decoder, in order,
/// interleaved; a packet of another track is skipped.
pub(crate) fn decode_stream(stream: &OggVorbis) -> Result<Pcm, DecodeError> {
    let vorbis = |error: symphonia_core::errors::Error| DecodeError::Vorbis(error.to_string());
    let source = MediaSourceStream::new(
        Box::new(std::io::Cursor::new(stream.ogg())),
        MediaSourceStreamOptions::default(),
    );
    let mut reader = symphonia_format_ogg::OggReader::try_new(source, FormatOptions::default())
        .map_err(vorbis)?;
    let track = reader
        .default_track(TrackType::Audio)
        .ok_or(DecodeError::Missing("an audio track"))?;
    let id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or(DecodeError::Shape(
            "an audio track without its codec's parameters",
        ))?
        .clone();
    let mut decoder =
        VorbisDecoder::try_new(&params, &AudioDecoderOptions::default()).map_err(vorbis)?;
    let mut samples = Vec::new();
    let mut packet_samples = Vec::new();
    let mut spec = None;
    while let Some(packet) = reader.next_packet().map_err(vorbis)? {
        if packet.track_id != id {
            continue;
        }
        let buffer = decoder.decode(&packet).map_err(vorbis)?;
        spec.get_or_insert_with(|| buffer.spec().clone());
        buffer.copy_to_vec_interleaved::<i16>(&mut packet_samples);
        samples.extend_from_slice(&packet_samples);
    }
    let spec = spec.ok_or(DecodeError::Shape("a stream without an audio packet"))?;
    let channels = u16::try_from(spec.channels().count())
        .map_err(|_| DecodeError::Shape("more channels than a WAV file holds"))?;
    Ok(Pcm {
        encoding: "OGG_VORBIS",
        channels,
        sample_rate: spec.rate(),
        samples,
    })
}
