//! One archive's check: read, written again and compared byte for byte, every entry inflated
//! to its `orgsize`, and, when asked, every entry recompressed to see whether the client's
//! stream comes back.

use super::archive::Archive;
use super::cipher::Cipher;
use super::format::{ArcHeader, ArcKind, HEADER_SIZE};
use super::{ContainerError, slice_at};
use binrw::BinRead;
use std::io::Cursor;

/// Whether a check recompresses every entry, which costs a deflate of all its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recompression {
    /// Only the round trip and the inflation.
    Skip,
    /// Also deflate each entry's content again and compare it with the stored stream.
    Measure,
}

/// How an archive's round trip ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoundTrip {
    /// Written back to the same bytes.
    Identical,
    /// Written back to other bytes, the first differing at `offset` (or at the shorter
    /// length's end).
    Differs {
        /// The first differing byte.
        offset: usize,
    },
    /// The file does not read, or its model does not write.
    Refused(ContainerError),
}

/// An entry that does not inflate to its `orgsize`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryFailure {
    /// The entry's path in its record.
    pub path: String,
    /// Why.
    pub error: ContainerError,
}

/// One archive's check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveCheck {
    /// The kind its magic names, or `None` when the header does not read.
    pub kind: Option<ArcKind>,
    /// The header's version ([`DATA_VERSION`](super::DATA_VERSION) in every file
    /// `rArchive::load` accepts), or `None` when the header does not read.
    pub version: Option<u16>,
    /// The round trip.
    pub round_trip: RoundTrip,
    /// How many entries its records list.
    pub entries: usize,
    /// How many of them inflate to their `orgsize`.
    pub inflated: usize,
    /// The ones that do not.
    pub failures: Vec<EntryFailure>,
    /// When measured: the paths of the entries whose content, recompressed, does not give the
    /// stored bytes back. Such an entry keeps its stored stream as long as it is unchanged.
    pub not_reproduced: Option<Vec<String>>,
}

/// Checks the archive file `bytes`.
pub fn check(bytes: &[u8], cipher: &Cipher, recompression: Recompression) -> ArchiveCheck {
    let header = slice_at(bytes, 0, HEADER_SIZE)
        .ok()
        .and_then(|header| ArcHeader::read(&mut Cursor::new(header)).ok());
    let mut check = ArchiveCheck {
        kind: header.map(|header| header.kind),
        version: header.map(|header| header.version),
        round_trip: RoundTrip::Identical,
        entries: 0,
        inflated: 0,
        failures: Vec::new(),
        not_reproduced: match recompression {
            Recompression::Skip => None,
            Recompression::Measure => Some(Vec::new()),
        },
    };
    let archive = match Archive::read(bytes, cipher) {
        Ok(archive) => archive,
        Err(error) => {
            check.round_trip = RoundTrip::Refused(error);
            return check;
        }
    };
    check.round_trip = match archive.write(cipher) {
        Ok(written) if written == bytes => RoundTrip::Identical,
        Ok(written) => RoundTrip::Differs {
            offset: written
                .iter()
                .zip(bytes)
                .position(|(a, b)| a != b)
                .unwrap_or(written.len().min(bytes.len())),
        },
        Err(error) => RoundTrip::Refused(error),
    };
    let Archive::Resources(archive) = archive else {
        return check;
    };
    check.entries = archive.entries.len();
    for entry in &archive.entries {
        let content = match entry.inflate() {
            Ok(content) => content,
            Err(error) => {
                check.failures.push(EntryFailure {
                    path: entry.info().path_text(),
                    error,
                });
                continue;
            }
        };
        check.inflated += 1;
        if let Some(not_reproduced) = &mut check.not_reproduced
            && !entry.recompresses_to_stored(&content.data)
        {
            not_reproduced.push(entry.info().path_text());
        }
    }
    check
}
