//! The entries' compression: a zlib stream (RFC 1950) that inflates to `orgsize` bytes
//! (`rArchive::DecompressStream::read`; ddon-data-s2's `archive.md`). Reading goes through
//! flate2 and miniz_oxide; a rewrite goes through zlib-bitexact-rs at zlib's level 6, which
//! reproduces the client's streams bit for bit where any compressor does.

use super::ContainerError;
use flate2::bufread::ZlibDecoder;
use std::io::Read;

/// The zlib header stock zlib writes at level 6: deflate, a 32 KiB window, `FLEVEL` 2.
pub const LEVEL6_HEADER: [u8; 2] = [0x78, 0x9c];

/// An entry's inflated content and how many of its stored bytes the zlib stream took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inflated {
    /// The resource file the stream holds.
    pub data: Vec<u8>,
    /// The stream's length, header and Adler-32 included; the stored bytes after it are the
    /// entry's padding.
    pub stream_len: usize,
}

/// Inflates `stored`, which must give exactly `orgsize` bytes.
pub fn inflate(stored: &[u8], orgsize: usize) -> Result<Inflated, ContainerError> {
    let mut decoder = ZlibDecoder::new(stored);
    let mut data = Vec::with_capacity(orgsize);
    decoder
        .read_to_end(&mut data)
        .map_err(|error| ContainerError::Inflate(error.to_string()))?;
    if data.len() != orgsize {
        return Err(ContainerError::OrgSize {
            orgsize,
            inflated: data.len(),
        });
    }
    let stream_len = usize::try_from(decoder.total_in())
        .map_err(|error| ContainerError::Inflate(error.to_string()))?;
    Ok(Inflated { data, stream_len })
}

/// `data` as stock zlib's `compress2(…, 6)` writes it: the level-6 header, the raw deflate
/// stream, and the Adler-32 of `data`, big-endian.
pub fn deflate(data: &[u8]) -> Vec<u8> {
    let raw = zlib_bitexact_rs::deflate_raw_level6(data);
    let mut stream = Vec::with_capacity(raw.len() + 6);
    stream.extend_from_slice(&LEVEL6_HEADER);
    stream.extend_from_slice(&raw);
    stream.extend_from_slice(&adler2::adler32_slice(data).to_be_bytes());
    stream
}
