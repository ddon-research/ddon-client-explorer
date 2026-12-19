//! An archive entry's content as a stream: its stored bytes deciphered block by block in an
//! ARCC file and inflated as the reader asks for them, checked against the record's size at
//! the end.

use crate::container::{BLOCK_SIZE as BLOCK, Cipher, Ciphering, Direction, ResourceInfo};
use flate2::read::ZlibDecoder;
use std::io::{self, Read};

/// The most stored bytes one read of the decipherer asks its source for.
const CHUNK: usize = 0x1_0000;

/// An entry's content, read as a stream: [`std::io::Read`] over the inflated bytes, reading
/// the archive's stored bytes only as far as the reader goes.
pub struct EntryReader<'a> {
    inflate: ZlibDecoder<Deciphering<'a>>,
    expected: u64,
    given: u64,
}

impl<'a> EntryReader<'a> {
    /// The reader of the entry `info` records, from its stored bytes `stored`.
    pub(crate) fn new(
        stored: Box<dyn Read + Send + 'a>,
        ciphering: Ciphering,
        cipher: &'a Cipher,
        info: &ResourceInfo,
    ) -> Self {
        let deciphering = Deciphering {
            stored,
            cipher: (ciphering == Ciphering::Blowfish).then_some(cipher),
            plain: Vec::new(),
            at: 0,
            pending: Vec::new(),
            chunk: Vec::new(),
        };
        Self {
            inflate: ZlibDecoder::new(deciphering),
            expected: u64::from(info.size.orgsize()),
            given: 0,
        }
    }

    /// How many bytes of the entry's content the reader has given.
    pub const fn given(&self) -> u64 {
        self.given
    }
}

impl Read for EntryReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inflate.read(buf)?;
        self.given = self
            .given
            .saturating_add(u64::try_from(n).map_err(io::Error::other)?);
        if (n == 0 && !buf.is_empty() && self.given != self.expected) || self.given > self.expected
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "the entry inflates to {} bytes, its record says {}",
                    self.given, self.expected
                ),
            ));
        }
        Ok(n)
    }
}

/// The stored bytes, deciphered a whole block at a time where the archive is enciphered.
struct Deciphering<'a> {
    stored: Box<dyn Read + Send + 'a>,
    cipher: Option<&'a Cipher>,
    plain: Vec<u8>,
    at: usize,
    pending: Vec<u8>,
    chunk: Vec<u8>,
}

impl Deciphering<'_> {
    /// Reads the next chunk of stored bytes into `plain`, deciphered; `false` at their end.
    fn refill(&mut self) -> io::Result<bool> {
        let Some(cipher) = self.cipher else {
            self.plain.resize(CHUNK, 0);
            let n = self.stored.read(&mut self.plain)?;
            self.plain.truncate(n);
            self.at = 0;
            return Ok(n > 0);
        };
        self.chunk.resize(CHUNK, 0);
        let n = self.stored.read(&mut self.chunk)?;
        if n == 0 {
            if self.pending.is_empty() {
                return Ok(false);
            }
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{} stored bytes past the last whole block",
                    self.pending.len()
                ),
            ));
        }
        self.pending.extend_from_slice(&self.chunk[..n]);
        let whole = self.pending.len() - self.pending.len() % BLOCK;
        self.plain.clear();
        self.plain.extend_from_slice(&self.pending[..whole]);
        self.pending.drain(..whole);
        cipher
            .apply(&mut self.plain, Direction::Decipher)
            .map_err(io::Error::other)?;
        self.at = 0;
        Ok(true)
    }
}

impl Read for Deciphering<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.at == self.plain.len() {
            if !self.refill()? {
                return Ok(0);
            }
        }
        let rest = self.plain.get(self.at..).unwrap_or_default();
        let n = rest.len().min(buf.len());
        if let (Some(to), Some(from)) = (buf.get_mut(..n), rest.get(..n)) {
            to.copy_from_slice(from);
        }
        self.at += n;
        Ok(n)
    }
}
