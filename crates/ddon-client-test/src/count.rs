//! A source that counts what is read through it: the bytes in all, and the reads and bytes of
//! each file.

use ddon_client_api::{ByteSource, SourceName, Stamp};
use std::collections::BTreeMap;
use std::io::{self, Read};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

/// What was read of one file: how many reads, a range or a stream each, and the bytes they
/// gave.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    /// The range reads and the streams opened.
    pub reads: u64,
    /// The bytes they gave.
    pub bytes: u64,
}

/// A source whose reads, range and stream alike, add the bytes they give to a count, in all
/// and per file.
pub struct Counted<S> {
    inner: S,
    read: AtomicU64,
    files: Mutex<BTreeMap<SourceName, Tally>>,
}

impl<S> Counted<S> {
    /// `inner`, its counts at zero.
    pub const fn new(inner: S) -> Self {
        Self {
            inner,
            read: AtomicU64::new(0),
            files: Mutex::new(BTreeMap::new()),
        }
    }

    /// How many bytes the reads through it have given.
    pub fn bytes_read(&self) -> u64 {
        self.read.load(Ordering::Relaxed)
    }

    /// What was read of each file, by name: the files never read are left out.
    pub fn tallies(&self) -> BTreeMap<SourceName, Tally> {
        self.files
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// What was read of the file `name`: zero for a file never read.
    pub fn tally(&self, name: &SourceName) -> Tally {
        self.tallies().get(name).copied().unwrap_or_default()
    }

    /// The source it reads through.
    pub const fn inner(&self) -> &S {
        &self.inner
    }

    /// One more read of `name`.
    fn opened(&self, name: &SourceName) {
        self.with(name, |tally| tally.reads += 1);
    }

    /// `n` more bytes of `name`.
    fn add(&self, name: &SourceName, n: usize) {
        let n = u64::try_from(n).unwrap_or(u64::MAX);
        self.read.fetch_add(n, Ordering::Relaxed);
        self.with(name, |tally| tally.bytes = tally.bytes.saturating_add(n));
    }

    fn with(&self, name: &SourceName, change: impl FnOnce(&mut Tally)) {
        let mut files = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        change(files.entry(name.clone()).or_default());
    }
}

impl<S: ByteSource> ByteSource for Counted<S> {
    fn read_range(&self, name: &SourceName, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        let bytes = self.inner.read_range(name, offset, len)?;
        self.opened(name);
        self.add(name, bytes.len());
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
        self.opened(name);
        Ok(Box::new(Counting {
            inner,
            name: name.clone(),
            counted: self,
        }))
    }

    fn shown(&self, name: &SourceName) -> String {
        self.inner.shown(name)
    }
}

/// A stream of a [`Counted`] source, adding what it reads to the source's counts.
struct Counting<'a, S> {
    inner: Box<dyn Read + Send + 'a>,
    name: SourceName,
    counted: &'a Counted<S>,
}

impl<S> Read for Counting<'_, S> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.counted.add(&self.name, n);
        Ok(n)
    }
}
