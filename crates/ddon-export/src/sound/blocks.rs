//! A sound decoded block by block from a reader, which is read only as far as the blocks taken:
//! a wave's data chunk a block of `nBlockAlign` bytes at a time ([`WaveBlocks`]), an Ogg
//! Vorbis stream a packet at a time ([`StreamBlocks`]), and a `.sngw` file's bytes as its Ogg
//! stream's as they are read ([`SngwReader`]).

use super::{AdpcmShape, DecodeError, FORMAT_ADPCM, FORMAT_PCM, Format, Pcm, pcm16};
use ddon_client::sound_source_ogg::{self, CAPTURE_PATTERN};
use ddon_client::wave::Wave;
use std::io::{self, Read};
use symphonia_codec_vorbis::VorbisDecoder;
use symphonia_core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia_core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia_core::io::{MediaSourceStream, MediaSourceStreamOptions, ReadOnlySource};

/// The frames of a 16-bit PCM block, which has no block of its own.
const PCM_BLOCK_FRAMES: usize = 4096;

/// How a wave's blocks decode.
#[derive(Debug, Clone, Copy)]
enum Blocks {
    /// Microsoft ADPCM, each block on its own.
    Adpcm(AdpcmShape),
    /// 16-bit PCM, as stored, [`PCM_BLOCK_FRAMES`] frames a block.
    Pcm16,
}

/// A wave's samples, one block at a time, its data read from `R` a block at a time: each
/// item is a block's interleaved samples, and the last block may be shorter. Dropping it
/// reads no more.
pub struct WaveBlocks<R> {
    data: R,
    blocks: Blocks,
    channels: u16,
    sample_rate: u32,
    done: bool,
}

impl<'a> WaveBlocks<&'a [u8]> {
    /// The blocks of `wave`'s data chunk, in memory.
    ///
    /// # Errors
    ///
    /// As [`WaveBlocks::new`], and [`DecodeError::Missing`] where the wave has no format or
    /// data chunk.
    pub fn of_wave(wave: &'a Wave) -> Result<Self, DecodeError> {
        let format = Format::of(wave)?;
        let data = wave.data().ok_or(DecodeError::Missing("data"))?;
        Self::with_format(&format, data)
    }
}

impl<R: Read> WaveBlocks<R> {
    /// The blocks of the data chunk `data` reads, of the format `format_chunk` (the `fmt `
    /// chunk's bytes) gives.
    ///
    /// # Errors
    ///
    /// [`DecodeError`] where the format is not one decoded here.
    pub fn new(format_chunk: &[u8], data: R) -> Result<Self, DecodeError> {
        Self::with_format(&Format::read(format_chunk)?, data)
    }

    /// The blocks of the data chunk `data` reads, of `format`.
    fn with_format(format: &Format, data: R) -> Result<Self, DecodeError> {
        let blocks = match format.tag {
            FORMAT_ADPCM => Blocks::Adpcm(AdpcmShape::of(format)?),
            FORMAT_PCM if format.bits_per_sample == 16 => Blocks::Pcm16,
            FORMAT_PCM => return Err(DecodeError::Shape("PCM of another width than 16 bits")),
            tag => return Err(DecodeError::Tag(tag)),
        };
        Ok(Self {
            data,
            blocks,
            channels: format.channels,
            sample_rate: format.sample_rate,
            done: false,
        })
    }

    /// The channels, whose samples alternate.
    #[must_use]
    pub const fn channels(&self) -> u16 {
        self.channels
    }

    /// The frames per second.
    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// The encoding's name: `MS_ADPCM` or `PCM16`.
    #[must_use]
    pub const fn encoding(&self) -> &'static str {
        match self.blocks {
            Blocks::Adpcm(_) => "MS_ADPCM",
            Blocks::Pcm16 => "PCM16",
        }
    }

    /// The bytes of a whole block.
    fn block_bytes(&self) -> usize {
        match self.blocks {
            Blocks::Adpcm(shape) => shape.align,
            Blocks::Pcm16 => PCM_BLOCK_FRAMES * 2 * usize::from(self.channels).max(1),
        }
    }

    /// The next block's samples, `None` past the data's end.
    fn next_block(&mut self) -> Result<Option<Vec<i16>>, DecodeError> {
        let want = self.block_bytes();
        let mut block = Vec::with_capacity(want);
        (&mut self.data)
            .take(u64::try_from(want).unwrap_or(u64::MAX))
            .read_to_end(&mut block)
            .map_err(|error| DecodeError::Read(error.to_string()))?;
        if block.len() < want {
            self.done = true;
        }
        if block.is_empty() {
            return Ok(None);
        }
        let samples = match self.blocks {
            Blocks::Adpcm(shape) => shape.decode(&block)?,
            Blocks::Pcm16 => pcm16(self.channels, &block)?,
        };
        Ok(Some(samples))
    }
}

impl<R: Read> Iterator for WaveBlocks<R> {
    type Item = Result<Vec<i16>, DecodeError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let block = self.next_block();
        if block.is_err() {
            self.done = true;
        }
        block.transpose()
    }
}

/// An Ogg Vorbis stream's samples, one packet at a time, its pages read from the reader as
/// the packets need them: each item is a packet of its first audio track, decoded. Dropping
/// it reads no more.
pub struct StreamBlocks<'s> {
    reader: symphonia_format_ogg::OggReader<'s>,
    decoder: VorbisDecoder,
    track: u32,
    done: bool,
}

impl<'s> StreamBlocks<'s> {
    /// The packets of the Ogg stream `ogg` reads, read as far as its headers.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Vorbis`] where the stream's headers do not read, and
    /// [`DecodeError::Missing`] or [`DecodeError::Shape`] where it has no audio track.
    pub fn new<R: Read + Send + Sync + 's>(ogg: R) -> Result<Self, DecodeError> {
        let vorbis = |error: symphonia_core::errors::Error| DecodeError::Vorbis(error.to_string());
        let source = MediaSourceStream::new(
            Box::new(ReadOnlySource::new(ogg)),
            MediaSourceStreamOptions::default(),
        );
        let reader = symphonia_format_ogg::OggReader::try_new(source, FormatOptions::default())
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
        let decoder =
            VorbisDecoder::try_new(&params, &AudioDecoderOptions::default()).map_err(vorbis)?;
        Ok(Self {
            reader,
            decoder,
            track: id,
            done: false,
        })
    }

    /// The next packet's samples with their channels and rate, `None` past the stream's end.
    fn next_packet(&mut self) -> Result<Option<Pcm>, DecodeError> {
        let vorbis = |error: symphonia_core::errors::Error| DecodeError::Vorbis(error.to_string());
        while let Some(packet) = self.reader.next_packet().map_err(vorbis)? {
            if packet.track_id != self.track {
                continue;
            }
            let buffer = self.decoder.decode(&packet).map_err(vorbis)?;
            let spec = buffer.spec().clone();
            let mut samples = Vec::new();
            buffer.copy_to_vec_interleaved::<i16>(&mut samples);
            let channels = u16::try_from(spec.channels().count())
                .map_err(|_| DecodeError::Shape("more channels than a WAV file holds"))?;
            return Ok(Some(Pcm {
                encoding: "OGG_VORBIS",
                channels,
                sample_rate: spec.rate(),
                samples,
            }));
        }
        Ok(None)
    }
}

impl Iterator for StreamBlocks<'_> {
    type Item = Result<Pcm, DecodeError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let packet = self.next_packet();
        if !matches!(packet, Ok(Some(_))) {
            self.done = true;
        }
        packet.transpose()
    }
}

/// A `.sngw` file's Ogg stream, read from the file's bytes as it is read: the capture pattern
/// in place of the key, then each body byte through the file's transform
/// ([`sound_source_ogg::decode`]). A file shorter than its key fails the first read.
pub struct SngwReader<R> {
    file: R,
    key: Option<[u8; 4]>,
    /// The capture pattern's bytes already given.
    pattern: usize,
    /// The body's bytes already given.
    at: usize,
}

impl<R: Read> SngwReader<R> {
    /// The Ogg stream of the `.sngw` file `file` reads.
    pub const fn new(file: R) -> Self {
        Self {
            file,
            key: None,
            pattern: 0,
            at: 0,
        }
    }

    /// The file's key, read from its first four bytes the first time.
    fn key(&mut self) -> io::Result<[u8; 4]> {
        if let Some(key) = self.key {
            return Ok(key);
        }
        let mut key = [0; 4];
        self.file.read_exact(&mut key)?;
        self.key = Some(key);
        Ok(key)
    }
}

impl<R: Read> Read for SngwReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let key = self.key()?;
        if let Some(rest) = CAPTURE_PATTERN
            .get(self.pattern..)
            .filter(|rest| !rest.is_empty())
        {
            let given = rest.len().min(buf.len());
            buf[..given].copy_from_slice(&rest[..given]);
            self.pattern += given;
            return Ok(given);
        }
        let read = self.file.read(buf)?;
        // The key's byte for the body's byte `i` is `i & 3`: the key turned to this read's
        // first byte.
        let turned = [0, 1, 2, 3].map(|step| key[(self.at + step) & 3]);
        let stream = sound_source_ogg::decode(turned, &buf[..read]);
        buf[..read].copy_from_slice(&stream);
        self.at += read;
        Ok(read)
    }
}
