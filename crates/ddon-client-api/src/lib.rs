//! The ports of a Dragon's Dogma Online client's storage.
//!
//! A [`ByteSource`] reads the bytes of a named archive or loose file: a range of them, or the
//! range as a stream that reads in chunks and stops when it is dropped. A [`ResourceIndex`]
//! maps a resource's key to the records that hold it, and carries the client build it
//! indexes. Both are `Send + Sync`, so one value is shared through an `Arc` between threads.
//!
//! Archives under the client's `rom` folder are named by their path under `rom`, as a
//! string with `/` between folders ([`SourceName::Archive`]); archives outside `rom` by
//! their path under the source's native folder ([`SourceName::NativeArchive`]); and a file
//! outside the archives by its path under the source's folder ([`SourceName::Loose`]). A
//! source on disk and one held in memory give the same names.
//!
//! # Example
//!
//! A source that holds one loose file in memory, read whole, as a range and as a stream cut
//! short by `take`:
//!
//! ```
//! use ddon_client_api::{ByteSource, SourceName, Stamp};
//! use std::io::{self, Read};
//!
//! struct One(Vec<u8>);
//!
//! impl ByteSource for One {
//!     fn read_range(&self, _: &SourceName, offset: u64, len: usize) -> io::Result<Vec<u8>> {
//!         let start = usize::try_from(offset).map_err(io::Error::other)?.min(self.0.len());
//!         let end = start.saturating_add(len).min(self.0.len());
//!         Ok(self.0.get(start..end).unwrap_or_default().to_vec())
//!     }
//!
//!     fn stamp(&self, _: &SourceName) -> Option<Stamp> {
//!         Some(Stamp { size: self.0.len() as u64, modified: None })
//!     }
//!
//!     fn names(&self) -> io::Result<Vec<SourceName>> {
//!         Ok(vec![SourceName::Loose("sound/a.sngw".to_owned())])
//!     }
//! }
//!
//! let source = One(b"OggS and more".to_vec());
//! let name = SourceName::Loose("sound/a.sngw".to_owned());
//! assert_eq!(source.read(&name)?, b"OggS and more");
//! assert_eq!(source.read_range(&name, 5, 3)?, b"and");
//! let mut magic = Vec::new();
//! source.stream(&name, 0, 13)?.take(4).read_to_end(&mut magic)?;
//! assert_eq!(magic, b"OggS");
//! # Ok::<(), io::Error>(())
//! ```

mod stream;

pub use ddon_schema_api::{BuildNumber, ClientBuild, Platform};
pub use stream::RangeStream;

use serde::{Deserialize, Serialize};
use std::fmt;
use std::io::{self, Read};
use std::sync::Arc;
use std::time::Duration;

/// A file a source holds, named the same way whatever the source keeps it in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SourceName {
    /// An archive, by its path under the client's `rom` folder, `/` between folders
    /// (`stage/st0100/st0100.arc`).
    Archive(String),
    /// An archive outside the `rom` folder, by its path under the source's native folder, `/`
    /// between folders (`sa/DX9/root.arc`).
    NativeArchive(String),
    /// A file outside the archives, by its path under the source's folder (the native folder
    /// of a client), `/` between folders (`sound/se/a.sngw`).
    Loose(String),
}

impl SourceName {
    /// The name's path, `/` between folders.
    pub fn path(&self) -> &str {
        match self {
            Self::Archive(path) | Self::NativeArchive(path) | Self::Loose(path) => path,
        }
    }
}

/// The path.
impl fmt::Display for SourceName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.path())
    }
}

/// What a file's cached reads are kept under: its size, and when it last changed where the
/// source keeps such a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    /// The file's size in bytes.
    pub size: u64,
    /// When the file last changed, from the Unix epoch; `None` where the source keeps no
    /// such time.
    pub modified: Option<Duration>,
}

/// The bytes of a client's archives and loose files, read by name.
///
/// A read past a file's end gives fewer bytes, never an error; a file the source does not hold
/// is an [`io::ErrorKind::NotFound`] error.
pub trait ByteSource: Send + Sync {
    /// Up to `len` bytes at `offset` of the file `name`: fewer only where the file ends.
    fn read_range(&self, name: &SourceName, offset: u64, len: usize) -> io::Result<Vec<u8>>;

    /// The stamp of the file `name`, `None` where the source holds no such file.
    fn stamp(&self, name: &SourceName) -> Option<Stamp>;

    /// The stamp of each of `names` that the source holds, in their order; a file that is
    /// gone or does not stat is left out.
    fn stamps(&self, names: &[SourceName]) -> Vec<(SourceName, Stamp)> {
        names
            .iter()
            .filter_map(|name| Some((name.clone(), self.stamp(name)?)))
            .collect()
    }

    /// Every archive and loose file the source holds, sorted.
    fn names(&self) -> io::Result<Vec<SourceName>>;

    /// The whole file `name`.
    fn read(&self, name: &SourceName) -> io::Result<Vec<u8>> {
        let stamp = self.stamp(name).ok_or_else(|| not_found(name))?;
        let len = usize::try_from(stamp.size).map_err(io::Error::other)?;
        self.read_range(name, 0, len)
    }

    /// The `len` bytes at `offset` of the file `name` as a stream, read in chunks as they are
    /// asked for; dropping the stream reads no more.
    fn stream<'a>(
        &'a self,
        name: &SourceName,
        offset: u64,
        len: u64,
    ) -> io::Result<Box<dyn Read + Send + 'a>> {
        Ok(Box::new(RangeStream::new(self, name.clone(), offset, len)))
    }

    /// The file `name` as messages show it: its path in the source's own terms.
    fn shown(&self, name: &SourceName) -> String {
        name.path().to_owned()
    }
}

/// A boxed source reads through the source it holds.
impl<S: ByteSource + ?Sized> ByteSource for Box<S> {
    fn read_range(&self, name: &SourceName, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        (**self).read_range(name, offset, len)
    }

    fn stamp(&self, name: &SourceName) -> Option<Stamp> {
        (**self).stamp(name)
    }

    fn stamps(&self, names: &[SourceName]) -> Vec<(SourceName, Stamp)> {
        (**self).stamps(names)
    }

    fn names(&self) -> io::Result<Vec<SourceName>> {
        (**self).names()
    }

    fn stream<'a>(
        &'a self,
        name: &SourceName,
        offset: u64,
        len: u64,
    ) -> io::Result<Box<dyn Read + Send + 'a>> {
        (**self).stream(name, offset, len)
    }

    fn shown(&self, name: &SourceName) -> String {
        (**self).shown(name)
    }
}

/// A shared source reads through the source it shares.
impl<S: ByteSource + ?Sized> ByteSource for Arc<S> {
    fn read_range(&self, name: &SourceName, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        (**self).read_range(name, offset, len)
    }

    fn stamp(&self, name: &SourceName) -> Option<Stamp> {
        (**self).stamp(name)
    }

    fn stamps(&self, names: &[SourceName]) -> Vec<(SourceName, Stamp)> {
        (**self).stamps(names)
    }

    fn names(&self) -> io::Result<Vec<SourceName>> {
        (**self).names()
    }

    fn stream<'a>(
        &'a self,
        name: &SourceName,
        offset: u64,
        len: u64,
    ) -> io::Result<Box<dyn Read + Send + 'a>> {
        (**self).stream(name, offset, len)
    }

    fn shown(&self, name: &SourceName) -> String {
        (**self).shown(name)
    }
}

/// The error of a read of a file the source does not hold.
pub fn not_found(name: &SourceName) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("no file {name}"))
}

/// The records of a client's resources by key, and the build they are of.
pub trait ResourceIndex: Send + Sync {
    /// What a resource is looked up by.
    type Key: ?Sized;
    /// A record that holds a resource.
    type Holder;

    /// The client build the index is of.
    fn build(&self) -> ClientBuild;

    /// Every record that holds `key`, in the order a lookup prefers them.
    fn holders(&self, key: &Self::Key) -> Vec<Self::Holder>;
}
