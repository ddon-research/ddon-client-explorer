//! rSoundSourceOggVorbis (`.sngw`): the PC client's sound streams, loose under `nativePC/sound`,
//! each an Ogg Vorbis stream stored under a byte transform.
//!
//! The PS4 build has no such class, so there is no `load` to cite. The file's first four bytes
//! are a key; every byte after them is the stream's byte with its nibbles swapped and XORed
//! with the key's byte `i & 3`, `i` the byte's offset in the file ([`encode`], [`decode`]). The
//! key stands where the stream's first page has its capture pattern `OggS`, so the decoded
//! file is the Ogg stream from its fifth byte on. The offset counts from the file's start;
//! since the key is four bytes, counting from the byte after it gives the same key byte.
//!
//! The stream is Ogg (RFC 3533): pages, each a 27-byte header (the capture pattern `OggS`, the
//! version, the header type, the granule position, the serial number, the sequence number, the
//! CRC-32 and the segment count), the segment table and the segments, which carry Vorbis I
//! packets. [`OggVorbis::checked_pages`] walks the pages and checks each one's CRC-32
//! (RFC 3533 §6: the generator polynomial 0x04c11db7, unreflected, from zero, over the page with
//! its CRC field zeroed).
//!
//! The file has no version word: the key is data, kept as it is. A file of four bytes or more
//! reads, and any key and stream write back byte for byte, since the transform is a bijection.

use crate::Error;
use crate::core::model;
use crate::core::{FieldTable, Ps4Route, Rest, resource};

/// An Ogg page's capture pattern, the stream's first four bytes.
pub const CAPTURE_PATTERN: [u8; 4] = *b"OggS";

/// The bytes of an Ogg page's header before its segment table.
const PAGE_HEADER: usize = 27;
/// Where the header's CRC-32 field starts.
const CRC_FIELD: usize = 22;
/// Where the header's segment count is.
const SEGMENT_COUNT: usize = 26;

/// The Ogg page checksum (RFC 3533 §6): CRC-32 with the generator polynomial 0x04c11db7,
/// unreflected, from zero and without a final XOR.
const OGG_CRC: crc::Algorithm<u32> = crc::Algorithm {
    width: 32,
    poly: 0x04c1_1db7,
    init: 0,
    refin: false,
    refout: false,
    xorout: 0,
    check: 0x89a1_897f,
    residue: 0,
};

/// A sound stream: its key and its Ogg stream after the first capture pattern.
#[resource(class = "rSoundSourceOggVorbis", ext = "sngw", ps4 = Ps4Route::Same)]
#[derive(FieldTable)]
#[field_table(record = "file")]
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OggVorbis {
    /// The key, in place of the first page's capture pattern; a document holds it as its
    /// little-endian word.
    #[field(name = "key", kind = "u8[4]")]
    #[serde(with = "crate::key_word")]
    pub key: [u8; 4],
    /// The Ogg stream from its fifth byte, decoded: what `sound import` writes from an Ogg
    /// file, under the key of the file it takes as its template.
    #[field(name = "body", kind = "u8[], swap_nibbles(b ^ key[i & 3])")]
    #[br(map = |rest: Rest| decode(key, &rest.0))]
    #[bw(map = |stream: &Vec<u8>| Rest(encode(*key, stream)))]
    #[schemars(extend("x-edit" = {"kind": "payload", "route": "sound import"}))]
    #[serde(with = "crate::bytes")]
    pub stream: Vec<u8>,
}

/// The body's bytes as the stream's: each XORed with the key's byte `i & 3`, `i` its offset in
/// the file, then its nibbles swapped.
pub fn decode(key: [u8; 4], body: &[u8]) -> Vec<u8> {
    body.iter()
        .zip(key.iter().cycle())
        .map(|(byte, key)| (byte ^ key).rotate_left(4))
        .collect()
}

/// The stream's bytes as the body's: [`decode`] undone, each byte's nibbles swapped, then
/// XORed with the key's byte `i & 3`.
pub fn encode(key: [u8; 4], stream: &[u8]) -> Vec<u8> {
    stream
        .iter()
        .zip(key.iter().cycle())
        .map(|(byte, key)| byte.rotate_left(4) ^ key)
        .collect()
}

impl OggVorbis {
    /// The whole Ogg stream: the capture pattern, then [`Self::stream`].
    pub fn ogg(&self) -> Vec<u8> {
        [&CAPTURE_PATTERN[..], &self.stream].concat()
    }

    /// The stream's pages, each checked: its capture pattern, its whole length within the
    /// stream and its CRC-32. Returns how many there are; a page that fails is refused at its
    /// offset in the file.
    pub fn checked_pages(&self) -> Result<usize, Error> {
        let ogg = self.ogg();
        let crc = crc::Crc::<u32>::new(&OGG_CRC);
        let mut pages = 0;
        let mut at = 0;
        while at < ogg.len() {
            let page = &ogg[at..];
            let header = page.get(..PAGE_HEADER).ok_or(Error::Truncated {
                what: "a page's header",
                at,
            })?;
            if header[..4] != CAPTURE_PATTERN {
                return Err(Error::Unexpected {
                    what: "a page's capture pattern",
                    at,
                    found: u32::from_le_bytes([header[0], header[1], header[2], header[3]]).into(),
                    expected: u32::from_le_bytes(CAPTURE_PATTERN).into(),
                });
            }
            let segments = usize::from(header[SEGMENT_COUNT]);
            let table = page
                .get(PAGE_HEADER..PAGE_HEADER + segments)
                .ok_or(Error::Truncated {
                    what: "a page's segment table",
                    at,
                })?;
            let size =
                PAGE_HEADER + segments + table.iter().map(|&lace| usize::from(lace)).sum::<usize>();
            let page = page.get(..size).ok_or(Error::Truncated {
                what: "a page's segments",
                at,
            })?;
            let stored = u32::from_le_bytes([
                page[CRC_FIELD],
                page[CRC_FIELD + 1],
                page[CRC_FIELD + 2],
                page[CRC_FIELD + 3],
            ]);
            let mut digest = crc.digest();
            digest.update(&page[..CRC_FIELD]);
            digest.update(&[0; 4]);
            digest.update(&page[CRC_FIELD + 4..]);
            let computed = digest.finalize();
            if computed != stored {
                return Err(Error::Unexpected {
                    what: "a page's CRC-32",
                    at: at + CRC_FIELD,
                    found: stored.into(),
                    expected: computed.into(),
                });
            }
            pages += 1;
            at += size;
        }
        Ok(pages)
    }
}
