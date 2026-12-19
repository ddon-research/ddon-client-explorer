//! A sound's samples as 16-bit PCM, whole ([`decode`], [`decode_stream`]) or block by block
//! from a reader ([`WaveBlocks`], [`StreamBlocks`], a `.sngw` file's bytes through
//! [`SngwReader`]): a wave's Microsoft ADPCM decoded by symphonia's codec, its 16-bit PCM as
//! stored, every other encoding refused with its reason; a stream's Ogg Vorbis
//! ([`ddon_client::sound_source_ogg`]) read by symphonia's Ogg reader and decoded by lewton,
//! its first audio track's packets with the encoder's delay and padding trimmed. Decoded
//! samples encode to 16-bit WAV ([`encode_wav`]) or FLAC ([`encode_flac`]). A WAV, FLAC or Ogg
//! file goes back into a sound's class with the original as its template ([`import_wave`],
//! [`import_stream`], [`rewrap_stream`]).
//!
//! The `fmt ` chunk's fields are read here from [`ddon_client::wave`]'s chunk bytes:
//! `WAVEFORMATEX` (`wFormatTag`, `nChannels`, `nSamplesPerSec`, `nAvgBytesPerSec`,
//! `nBlockAlign`, `wBitsPerSample`, `cbSize`; Microsoft and IBM, *Multimedia Programming
//! Interface and Data Specifications 1.0*, 1991) and for tag 2 `ADPCMWAVEFORMAT`'s
//! `wSamplesPerBlock`, `wNumCoef` and the coefficient pairs (`mmreg.h`; *Multimedia Standards
//! Update*, 1994).

mod blocks;
mod import;

pub use blocks::{SngwReader, StreamBlocks, WaveBlocks};
pub use import::{
    ImportError, Imported, SoundImportKind, SoundImportOutput, SoundResourceKind, import_resource,
    import_stream, import_wave, read_source, rewrap_stream,
};

use ddon_client::sound_source_ogg::OggVorbis;
use ddon_client::wave::Wave;
use lewton::audio::{PreviousWindowRight, read_audio_packet_generic};
use lewton::header::{IdentHeader, SetupHeader, read_header_ident, read_header_setup};
use lewton::samples::InterleavedSamples;
use symphonia_codec_adpcm::AdpcmDecoder;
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
pub struct Pcm {
    /// The encoding's name: `MS_ADPCM`, `PCM16` or `OGG_VORBIS`.
    pub encoding: &'static str,
    /// The channels, whose samples alternate.
    pub channels: u16,
    /// The frames per second.
    pub sample_rate: u32,
    /// The samples, interleaved.
    pub samples: Vec<i16>,
}

/// Why a wave does not decode.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    /// The wave has no chunk of this name.
    #[error("the wave has no `{0}` chunk")]
    Missing(&'static str),
    /// The wave's format tag is not one decoded here.
    #[error("format tag {0} is not one `sound` decodes (Microsoft ADPCM, 16-bit PCM)")]
    Tag(u16),
    /// The wave's format or data is not of the shape its tag gives.
    #[error("{0}")]
    Shape(&'static str),
    /// symphonia's Microsoft ADPCM decoder refused a block.
    #[error("Microsoft ADPCM: {0}")]
    Codec(String),
    /// symphonia's Ogg reader or lewton's Vorbis decoder refused the stream.
    #[error("Ogg Vorbis: {0}")]
    Vorbis(String),
    /// The reader the sound is decoded from failed.
    #[error("reading the sound: {0}")]
    Read(String),
}

/// The `fmt ` chunk's fields the decoders use.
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
    /// The format of `wave`'s `fmt ` chunk.
    fn of(wave: &Wave) -> Result<Self, DecodeError> {
        let chunk = wave.chunk(*b"fmt ").ok_or(DecodeError::Missing("fmt "))?;
        let body = chunk
            .body()
            .map_err(|error| DecodeError::Read(error.to_string()))?;
        Self::read(&body)
    }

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
///
/// # Errors
///
/// [`DecodeError`] where the wave has no format or data chunk, or they do not decode.
pub fn decode(wave: &Wave) -> Result<Pcm, DecodeError> {
    let format = Format::of(wave)?;
    let data = wave.data().ok_or(DecodeError::Missing("data"))?;
    let (encoding, samples) = match format.tag {
        FORMAT_ADPCM => ("MS_ADPCM", adpcm(&format, data)?),
        FORMAT_PCM if format.bits_per_sample == 16 => ("PCM16", pcm16(format.channels, data)?),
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

/// 16-bit PCM's samples as stored, refused where `data` is not whole frames of `channels`.
fn pcm16(channels: u16, data: &[u8]) -> Result<Vec<i16>, DecodeError> {
    if !data.len().is_multiple_of(2 * usize::from(channels).max(1)) {
        return Err(DecodeError::Shape(
            "16-bit PCM data that is not whole frames",
        ));
    }
    let (pairs, _) = data.as_chunks::<2>();
    Ok(pairs.iter().map(|pair| i16::from_le_bytes(*pair)).collect())
}

/// A Microsoft ADPCM wave's blocks: their channels, bytes and frames.
#[derive(Debug, Clone, Copy)]
struct AdpcmShape {
    sample_rate: u32,
    channels: usize,
    align: usize,
    frames: usize,
}

impl AdpcmShape {
    /// The shape `format` gives, refused where symphonia's decoder does not take it.
    fn of(format: &Format) -> Result<Self, DecodeError> {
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
        if align <= PREAMBLE * channels || frames != frames_in(align, channels) {
            return Err(DecodeError::Shape(
                "wSamplesPerBlock is not the frames of nBlockAlign's bytes",
            ));
        }
        Ok(Self {
            sample_rate: format.sample_rate,
            channels,
            align,
            frames,
        })
    }

    /// The bytes of a block's preambles.
    const fn preamble(self) -> usize {
        PREAMBLE * self.channels
    }

    /// The samples of `data`, whole blocks but for a shorter last one, which is padded to a
    /// whole one and its frames past the stored nibbles dropped.
    fn decode(self, data: &[u8]) -> Result<Vec<i16>, DecodeError> {
        if data.is_empty() {
            return Ok(Vec::new());
        }
        let rest = data.len() % self.align;
        if rest != 0 && rest < self.preamble() {
            return Err(DecodeError::Shape("a last block shorter than its preamble"));
        }
        let blocks = data.len().div_ceil(self.align);
        let mut padded = data.to_vec();
        padded.resize(blocks * self.align, 0);
        let kept = if rest == 0 {
            blocks * self.frames
        } else {
            (blocks - 1) * self.frames + frames_in(rest, self.channels)
        };
        let mut decoded = run_decoder(self, blocks, padded)?;
        decoded.truncate(kept * self.channels);
        Ok(decoded)
    }
}

/// Microsoft ADPCM: whole blocks through symphonia's decoder; a shorter last block is padded
/// to a whole one and its frames past the stored nibbles dropped.
fn adpcm(format: &Format, data: &[u8]) -> Result<Vec<i16>, DecodeError> {
    AdpcmShape::of(format)?.decode(data)
}

/// The frames a block of `bytes` holds: two from the preamble, then two a byte per channel.
fn frames_in(bytes: usize, channels: usize) -> usize {
    (bytes - PREAMBLE * channels) * 2 / channels + 2
}

/// Decodes `blocks`, `block_count` whole blocks of `shape`, in one packet.
fn run_decoder(
    shape: AdpcmShape,
    block_count: usize,
    blocks: Vec<u8>,
) -> Result<Vec<i16>, DecodeError> {
    let codec = |error: symphonia_core::errors::Error| DecodeError::Codec(error.to_string());
    let wide = |value: usize| u64::try_from(value).unwrap_or(u64::MAX);
    let frames = block_count * shape.frames;
    let count = u16::try_from(shape.channels).unwrap_or(u16::MAX);
    let mut params = AudioCodecParameters::new();
    params
        .for_codec(CODEC_ID_ADPCM_MS)
        .with_sample_rate(shape.sample_rate)
        .with_channels(Channels::Discrete(count))
        .with_frames_per_block(wide(shape.frames))
        .with_max_frames_per_packet(wide(frames.max(shape.frames)));
    let mut decoder =
        AdpcmDecoder::try_new(&params, &AudioDecoderOptions::default()).map_err(codec)?;
    let packet = Packet::new(0, Timestamp::new(0), Duration::new(wide(frames)), blocks);
    let buffer = decoder.decode(&packet).map_err(codec)?;
    let mut samples = Vec::new();
    buffer.copy_to_vec_interleaved::<i16>(&mut samples);
    Ok(samples)
}

/// Standard size of a Vorbis identification header packet in bytes.
const VORBIS_IDENT_SIZE: usize = 30;
/// Leading count byte for 3-packet Xiph-laced Vorbis codec extra data.
const XIPH_LACED_LEADING_HEADER: u8 = 2;

/// Splits Vorbis identification and setup header packets from codec extra data, supporting both
/// raw concatenation (30-byte ident header followed by setup header) and Xiph-laced 3-packet
/// framing.
fn split_vorbis_extradata(extra_data: &[u8]) -> Result<(&[u8], &[u8]), DecodeError> {
    if extra_data.first() == Some(&XIPH_LACED_LEADING_HEADER) {
        let mut iter = extra_data[1..].iter();
        let mut lengths = [0usize; 2];
        for length in &mut lengths {
            loop {
                let &byte = iter.next().ok_or_else(|| {
                    DecodeError::Vorbis("truncated Xiph header lacing".to_owned())
                })?;
                *length = length
                    .checked_add(usize::from(byte))
                    .ok_or_else(|| DecodeError::Vorbis("Xiph header length overflow".to_owned()))?;
                if byte < 255 {
                    break;
                }
            }
        }
        let [ident_len, comment_len] = lengths;
        let body = iter.as_slice();
        let ident_and_comment = ident_len
            .checked_add(comment_len)
            .filter(|&len| len <= body.len())
            .ok_or_else(|| {
                DecodeError::Vorbis("Xiph header lengths exceed extra data".to_owned())
            })?;
        Ok((&body[..ident_len], &body[ident_and_comment..]))
    } else {
        if extra_data.len() <= VORBIS_IDENT_SIZE {
            return Err(DecodeError::Vorbis(
                "missing Vorbis identification or setup header".to_owned(),
            ));
        }
        Ok(extra_data.split_at(VORBIS_IDENT_SIZE))
    }
}

/// Vorbis packet decoder over an Ogg track's identification and setup headers, keeping the
/// previous window's right half for MDCT overlap-add across packets.
pub(crate) struct VorbisTrackDecoder {
    ident: IdentHeader,
    setup: SetupHeader,
    pwr: PreviousWindowRight,
    channels: u16,
    sample_rate: u32,
}

impl VorbisTrackDecoder {
    fn from_extra_data(extra_data: &[u8]) -> Result<Self, DecodeError> {
        let (ident_pkt, setup_pkt) = split_vorbis_extradata(extra_data)?;
        let ident =
            read_header_ident(ident_pkt).map_err(|error| DecodeError::Vorbis(error.to_string()))?;
        let setup = read_header_setup(
            setup_pkt,
            ident.audio_channels,
            (ident.blocksize_0, ident.blocksize_1),
        )
        .map_err(|error| DecodeError::Vorbis(error.to_string()))?;
        Ok(Self {
            channels: u16::from(ident.audio_channels),
            sample_rate: ident.audio_sample_rate,
            ident,
            setup,
            pwr: PreviousWindowRight::new(),
        })
    }

    pub(crate) const fn channels(&self) -> u16 {
        self.channels
    }

    pub(crate) const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Decodes one Vorbis audio packet to interleaved 16-bit PCM, applying `packet.trim_start`
    /// and `packet.trim_end` on subsequent packets (the first packet yields 0 samples after MDCT
    /// windowing).
    pub(crate) fn decode_packet(&mut self, packet: &Packet) -> Result<Vec<i16>, DecodeError> {
        let is_first = self.pwr.is_empty();
        let decoded = read_audio_packet_generic::<InterleavedSamples<i16>>(
            &self.ident,
            &self.setup,
            &packet.data,
            &mut self.pwr,
        )
        .map_err(|error| DecodeError::Vorbis(error.to_string()))?;
        let mut samples = decoded.samples;
        if !is_first {
            let ch = usize::from(self.channels);
            let total_frames = samples.len() / ch;
            let trim_end = usize::try_from(packet.trim_end.get())
                .unwrap_or(usize::MAX)
                .min(total_frames);
            let kept = total_frames - trim_end;
            samples.truncate(kept * ch);
            let trim_start = usize::try_from(packet.trim_start.get())
                .unwrap_or(usize::MAX)
                .min(kept);
            if trim_start > 0 {
                samples.drain(..trim_start * ch);
            }
        }
        Ok(samples)
    }
}

/// An opened Ogg container's default audio track and initialized Vorbis decoder.
pub(crate) struct OpenedVorbis<'s> {
    pub(crate) reader: symphonia_format_ogg::OggReader<'s>,
    pub(crate) track_id: u32,
    pub(crate) expected_samples: usize,
    pub(crate) decoder: VorbisTrackDecoder,
}

/// Opens `source`'s Ogg container and initializes [`VorbisTrackDecoder`] for its default audio
/// track.
pub(crate) fn open_vorbis_track(
    source: MediaSourceStream<'_>,
) -> Result<OpenedVorbis<'_>, DecodeError> {
    let vorbis = |error: symphonia_core::errors::Error| DecodeError::Vorbis(error.to_string());
    let reader = symphonia_format_ogg::OggReader::try_new(source, FormatOptions::default())
        .map_err(vorbis)?;
    let track = reader
        .default_track(TrackType::Audio)
        .ok_or(DecodeError::Missing("an audio track"))?;
    let track_id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or(DecodeError::Shape(
            "an audio track without its codec's parameters",
        ))?;
    let extra_data = params
        .extra_data
        .as_deref()
        .ok_or_else(|| DecodeError::Vorbis("missing Vorbis headers".to_owned()))?;
    let decoder = VorbisTrackDecoder::from_extra_data(extra_data)?;
    let expected_samples = track
        .num_frames
        .and_then(|frames| {
            usize::try_from(frames)
                .ok()?
                .checked_mul(usize::from(decoder.channels()))
        })
        .unwrap_or(0);
    Ok(OpenedVorbis {
        reader,
        track_id,
        expected_samples,
        decoder,
    })
}

/// The stream's samples: its first audio track's packets through the Vorbis decoder, in order,
/// interleaved; a packet of another track is skipped.
///
/// # Errors
///
/// [`DecodeError::Vorbis`] where the Ogg reader or the Vorbis decoder refuses the stream, and
/// [`DecodeError::Missing`] or [`DecodeError::Shape`] where it has no audio.
pub fn decode_stream(stream: &OggVorbis) -> Result<Pcm, DecodeError> {
    let vorbis = |error: symphonia_core::errors::Error| DecodeError::Vorbis(error.to_string());
    let source = MediaSourceStream::new(
        Box::new(std::io::Cursor::new(stream.ogg())),
        MediaSourceStreamOptions::default(),
    );
    let mut opened = open_vorbis_track(source)?;
    let mut samples = Vec::with_capacity(opened.expected_samples);
    let mut saw_packet = false;
    while let Some(packet) = opened.reader.next_packet().map_err(vorbis)? {
        if packet.track_id != opened.track_id {
            continue;
        }
        saw_packet = true;
        samples.extend(opened.decoder.decode_packet(&packet)?);
    }
    if !saw_packet {
        return Err(DecodeError::Shape("a stream without an audio packet"));
    }
    Ok(Pcm {
        encoding: "OGG_VORBIS",
        channels: opened.decoder.channels(),
        sample_rate: opened.decoder.sample_rate(),
        samples,
    })
}

/// Why 16-bit PCM samples do not encode to WAV or FLAC.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EncodeError {
    /// The sound has zero channels.
    #[error("sound has no channels")]
    NoChannels,
    /// The sound has a zero sample rate.
    #[error("sound has no sample rate")]
    ZeroSampleRate,
    /// The sample count is not a multiple of the channel count.
    #[error("sample count {samples} is not a multiple of {channels} channels")]
    MisalignedSamples {
        /// Total interleaved samples provided.
        samples: usize,
        /// Declared channel count.
        channels: u16,
    },
    /// Writing the RIFF WAVE container failed.
    #[error("WAV: {0}")]
    Wav(String),
    /// Encoding the FLAC stream failed.
    #[error("FLAC: {0}")]
    Flac(String),
}

fn validate_pcm(pcm: &Pcm) -> Result<usize, EncodeError> {
    let channels = usize::from(pcm.channels);
    if channels == 0 {
        return Err(EncodeError::NoChannels);
    }
    if pcm.sample_rate == 0 {
        return Err(EncodeError::ZeroSampleRate);
    }
    if !pcm.samples.len().is_multiple_of(channels) {
        return Err(EncodeError::MisalignedSamples {
            samples: pcm.samples.len(),
            channels: pcm.channels,
        });
    }
    Ok(channels)
}

/// Encodes `pcm` as a 16-bit PCM RIFF WAVE file.
///
/// # Errors
///
/// [`EncodeError::NoChannels`] when `pcm.channels` is zero, [`EncodeError::ZeroSampleRate`]
/// when `pcm.sample_rate` is zero, [`EncodeError::MisalignedSamples`] when `pcm.samples` is
/// not a multiple of `pcm.channels`, or [`EncodeError::Wav`] when the WAV writer refuses the
/// specification or samples.
pub fn encode_wav(pcm: &Pcm) -> Result<Vec<u8>, EncodeError> {
    validate_pcm(pcm)?;
    let spec = hound::WavSpec {
        channels: pcm.channels,
        sample_rate: pcm.sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut bytes = std::io::Cursor::new(Vec::with_capacity(
        pcm.samples.len().saturating_mul(2).saturating_add(44),
    ));
    let mut writer = hound::WavWriter::new(&mut bytes, spec)
        .map_err(|error| EncodeError::Wav(error.to_string()))?;
    let mut samples = writer.get_i16_writer(u32::try_from(pcm.samples.len()).unwrap_or(u32::MAX));
    for sample in &pcm.samples {
        samples.write_sample(*sample);
    }
    samples
        .flush()
        .map_err(|error| EncodeError::Wav(error.to_string()))?;
    writer
        .finalize()
        .map_err(|error| EncodeError::Wav(error.to_string()))?;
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

/// Encodes `pcm` as a 16-bit FLAC file.
///
/// # Errors
///
/// [`EncodeError::NoChannels`] when `pcm.channels` is zero, [`EncodeError::ZeroSampleRate`]
/// when `pcm.sample_rate` is zero, [`EncodeError::MisalignedSamples`] when `pcm.samples` is
/// not a multiple of `pcm.channels`, or [`EncodeError::Flac`] when the FLAC encoder refuses
/// the stream parameters or fails to serialize.
pub fn encode_flac(pcm: &Pcm) -> Result<Vec<u8>, EncodeError> {
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;

    let channels = validate_pcm(pcm)?;
    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|(_, error)| EncodeError::Flac(format!("{error:?}")))?;
    let rate =
        usize::try_from(pcm.sample_rate).map_err(|error| EncodeError::Flac(error.to_string()))?;
    let source = PcmSource {
        samples: &pcm.samples,
        channels,
        sample_rate: rate,
        offset: 0,
        scratch: Vec::with_capacity(config.block_size * channels),
    };
    let mut stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|error| EncodeError::Flac(format!("{error:?}")))?;
    // STREAMINFO's block sizes leave out the last block, which may be shorter (RFC 9639,
    // section 8.2): every block but the last is the fixed size. flacenc counts the last one in
    // the minimum, which a reader refuses when it is under 16 samples.
    stream
        .stream_info_mut()
        .set_block_sizes(config.block_size, config.block_size)
        .map_err(|error| EncodeError::Flac(format!("{error:?}")))?;
    let mut sink = flacenc::bitsink::ByteSink::with_capacity(stream.count_bits());
    stream
        .write(&mut sink)
        .map_err(|error| EncodeError::Flac(format!("{error:?}")))?;
    Ok(sink.into_inner())
}
