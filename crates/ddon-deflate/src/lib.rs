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

/// `data` compressed as a raw deflate stream (RFC 1951, no zlib header or checksum), exactly as
/// zlib 1.3.1 writes it at level 6 with a 32 KiB window and memory level 8.
///
/// ```
/// let raw = ddon_deflate::deflate_raw_level6(b"");
/// assert_eq!(raw, [0x03, 0x00]);
/// ```
pub fn deflate_raw_level6(data: &[u8]) -> Vec<u8> {
    matcher::Deflater::new(data).finish()
}
