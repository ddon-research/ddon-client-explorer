//! A source that counts the bytes read through it.

use crate::{ByteSource, SourceName, Stamp};
use std::io::{self, Read};
use std::sync::atomic::{AtomicU64, Ordering};

/// A source whose reads, range and stream alike, add the bytes they give to a count.
pub struct Counted<S> {
    inner: S,
    read: AtomicU64,
}

impl<S> Counted<S> {
    /// `inner`, its count at zero.
    pub const fn new(inner: S) -> Self {
        Self {
            inner,
            read: AtomicU64::new(0),
        }
    }

    /// How many bytes the reads through it have given.
    pub fn bytes_read(&self) -> u64 {
        self.read.load(Ordering::Relaxed)
    }

    /// The source it reads through.
    pub const fn inner(&self) -> &S {
        &self.inner
    }

    fn add(&self, n: usize) {
        let n = u64::try_from(n).unwrap_or(u64::MAX);
        self.read.fetch_add(n, Ordering::Relaxed);
    }
}

impl<S: ByteSource> ByteSource for Counted<S> {
    fn read_range(&self, name: &SourceName, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        let bytes = self.inner.read_range(name, offset, len)?;
        self.add(bytes.len());
        Ok(bytes)
    }

    fn stamp(&self, name: &SourceName) -> Option<Stamp> {
        self.inner.stamp(name)
    }

    fn names(&self) -> io::Result<Vec<SourceName>> {
        self.inner.names()
    }

    fn stream<'a>(
        &'a self,
        name: &SourceName,
        offset: u64,
        len: u64,
    ) -> io::Result<Box<dyn Read + Send + 'a>> {
        let inner = self.inner.stream(name, offset, len)?;
        Ok(Box::new(Counting {
            inner,
            counted: self,
        }))
    }

    fn shown(&self, name: &SourceName) -> String {
        self.inner.shown(name)
    }
}

/// A stream of a [`Counted`] source, adding what it reads to the source's count.
struct Counting<'a, S> {
    inner: Box<dyn Read + Send + 'a>,
    counted: &'a Counted<S>,
}

impl<S> Read for Counting<'_, S> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.counted.add(n);
        Ok(n)
    }
}
