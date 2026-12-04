//! A range of a source's file as a stream: read in chunks through the source's range reads,
//! as the reader asks for them.

use crate::{ByteSource, SourceName};
use std::io::{self, Read};

/// The most bytes one chunk of a [`RangeStream`] reads.
const CHUNK: usize = 0x1_0000;

/// The `len` bytes at an offset of a source's file, read a chunk at a time through
/// [`ByteSource::read_range`]: a reader that stops early reads only the chunks it reached.
pub struct RangeStream<'a, S: ?Sized> {
    source: &'a S,
    name: SourceName,
    offset: u64,
    left: u64,
    chunk: Vec<u8>,
    at: usize,
}

impl<'a, S: ByteSource + ?Sized> RangeStream<'a, S> {
    /// The stream of the `len` bytes at `offset` of `name` in `source`.
    pub fn new(source: &'a S, name: SourceName, offset: u64, len: u64) -> Self {
        Self {
            source,
            name,
            offset,
            left: len,
            chunk: Vec::new(),
            at: 0,
        }
    }
}

impl<S: ByteSource + ?Sized> Read for RangeStream<'_, S> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.at == self.chunk.len() {
            if self.left == 0 {
                return Ok(0);
            }
            let want = usize::try_from(self.left).map_or(CHUNK, |left| left.min(CHUNK));
            self.chunk = self.source.read_range(&self.name, self.offset, want)?;
            self.at = 0;
            if self.chunk.is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    format!("{} ends {} bytes short", self.name, self.left),
                ));
            }
            let got = u64::try_from(self.chunk.len()).map_err(io::Error::other)?;
            self.offset = self.offset.saturating_add(got);
            self.left = self.left.saturating_sub(got);
        }
        let rest = self.chunk.get(self.at..).unwrap_or_default();
        let n = rest.len().min(buf.len());
        if let (Some(to), Some(from)) = (buf.get_mut(..n), rest.get(..n)) {
            to.copy_from_slice(from);
        }
        self.at += n;
        Ok(n)
    }
}
