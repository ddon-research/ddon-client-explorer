//! The entries' compression: a zlib stream (RFC 1950) that inflates to `orgsize` bytes
//! (`rArchive::DecompressStream::read`; ddon-data-s2's `archive.md`). Reading goes through
//! flate2 and miniz_oxide; a rewrite goes through `ddon-deflate`, zlib 1.3.1's level 6 bit for
//! bit, which reproduces the client's streams where any compressor does.

use super::ContainerError;
use flate2::bufread::ZlibDecoder;
use flate2::{Decompress, FlushDecompress, Status};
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

/// Inflates `stored` into a fresh `Vec` of `orgsize` capacity, resetting and reusing
/// `decompressor`'s internal state.
pub(crate) fn inflate_with(
    stored: &[u8],
    orgsize: usize,
    decompressor: &mut Decompress,
) -> Result<Inflated, ContainerError> {
    decompressor.reset(true);
    let mut data = Vec::with_capacity(orgsize);
    loop {
        let in_before = decompressor.total_in();
        let out_before = decompressor.total_out();
        let consumed = usize::try_from(in_before)
            .map_err(|error| ContainerError::Inflate(error.to_string()))?;
        let input = stored.get(consumed..).unwrap_or_default();
        if data.len() == data.capacity() {
            let grow = if orgsize == 0 {
                64
            } else {
                data.len().max(4096)
            };
            data.reserve(grow);
        }
        let status = decompressor
            .decompress_vec(input, &mut data, FlushDecompress::None)
            .map_err(|error| ContainerError::Inflate(error.to_string()))?;
        match status {
            Status::StreamEnd => break,
            Status::Ok | Status::BufError => {
                if decompressor.total_in() == in_before && decompressor.total_out() == out_before {
                    if input.is_empty() {
                        return Err(ContainerError::Inflate(
                            "unexpected end of deflate stream".to_owned(),
                        ));
                    }
                    if data.len() < data.capacity() {
                        return Err(ContainerError::Inflate(
                            "deflate stream made no progress".to_owned(),
                        ));
                    }
                }
            }
        }
    }
    if data.len() != orgsize {
        return Err(ContainerError::OrgSize {
            orgsize,
            inflated: data.len(),
        });
    }
    let stream_len = usize::try_from(decompressor.total_in())
        .map_err(|error| ContainerError::Inflate(error.to_string()))?;
    Ok(Inflated { data, stream_len })
}

/// `data` as stock zlib's `compress2(…, 6)` writes it: the level-6 header, the raw deflate
/// stream, and the Adler-32 of `data`, big-endian.
pub fn deflate(data: &[u8]) -> Vec<u8> {
    let mut deflater = ddon_deflate::Deflater::new();
    let initial = if data.is_empty() {
        8
    } else {
        (data.len() / 2).saturating_add(22)
    };
    let mut stream = Vec::with_capacity(initial);
    deflate_with_into(data, &mut deflater, &mut stream);
    stream
}

/// Writes `data` as stock zlib's `compress2(…, 6)` into `stream` (clearing it first), reusing
/// `deflater`'s workspace and `stream`'s capacity.
pub(crate) fn deflate_with_into(
    data: &[u8],
    deflater: &mut ddon_deflate::Deflater,
    stream: &mut Vec<u8>,
) {
    stream.clear();
    stream.extend_from_slice(&LEVEL6_HEADER);
    deflater.append_raw_level6(data, stream);
    stream.extend_from_slice(&adler2::adler32_slice(data).to_be_bytes());
}
