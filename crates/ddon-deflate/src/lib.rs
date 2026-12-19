//! zlib 1.3.1's raw deflate at level 6, bit for bit.
//!
//! [`deflate_raw_level6`] writes what zlib writes for `deflateInit2(6, Z_DEFLATED, -15, 8,
//! Z_DEFAULT_STRATEGY)` followed by one `deflate(Z_FINISH)` over the whole input with room for
//! all of its output: a 32 KiB window, a 15-bit hash, 16,383 symbols per block, and level 6's
//! lazy matching (good 8, lazy 16, nice 128, chain 128).
//!
//! This crate is a Rust port of zlib 1.3.1's deflate (`deflate.c`, `trees.c`), by Jean-loup
//! Gailly and Mark Adler, altered to that one configuration; zlib's licence notice is the
//! crate's `LICENSE-ZLIB`. Where zlib's C relies on unsigned wraparound, the port wraps
//! explicitly.
//!
//! ```
//! let raw = ddon_deflate::deflate_raw_level6(b"hello hello hello");
//! assert!(raw.len() < 17);
//! ```

mod block;
mod huffman;
mod matcher;
mod tables;

use std::fmt;

/// Reusable workspace for [`deflate_raw_level6`] across repeated calls, avoiding reallocating
/// the sliding window and hash tables on every input.
pub struct Deflater(matcher::Deflater);

impl Deflater {
    /// Allocates a fresh level-6 deflate workspace.
    pub fn new() -> Self {
        Self(matcher::Deflater::new())
    }

    /// Compresses `data` as a raw deflate stream, reusing this workspace's allocations.
    pub fn deflate_raw_level6(&mut self, data: &[u8]) -> Vec<u8> {
        let initial = if data.is_empty() {
            2
        } else {
            (data.len() / 2).saturating_add(16)
        };
        let mut out = Vec::with_capacity(initial);
        self.0.compress_into(data, &mut out);
        out
    }

    /// Appends `data` compressed as a raw deflate stream onto `out`, reusing this workspace's
    /// allocations.
    pub fn append_raw_level6(&mut self, data: &[u8], out: &mut Vec<u8>) {
        self.0.compress_into(data, out);
    }
}

impl Default for Deflater {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Deflater {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Deflater").finish_non_exhaustive()
    }
}

/// `data` compressed as a raw deflate stream (RFC 1951, no zlib header or checksum), exactly as
/// zlib 1.3.1 writes it at level 6 with a 32 KiB window and memory level 8.
///
/// ```
/// let raw = ddon_deflate::deflate_raw_level6(b"");
/// assert_eq!(raw, [0x03, 0x00]);
/// ```
pub fn deflate_raw_level6(data: &[u8]) -> Vec<u8> {
    Deflater::new().deflate_raw_level6(data)
}
