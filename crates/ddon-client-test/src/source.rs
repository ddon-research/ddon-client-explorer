//! The byte-source conformance suite: what every [`ByteSource`] gives for the files it holds,
//! one [`Check`] at a time, so a source in memory, on disk or wrapped reads as any other.

use ddon_client_api::{ByteSource, SourceName};
use std::io::{self, Read};

/// A file a source under test holds: its name and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// The file's name.
    pub name: SourceName,
    /// Its bytes.
    pub bytes: Vec<u8>,
}

/// One check of the suite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// `names` lists the files held, sorted, and no other.
    Names,
    /// `read` gives each file whole.
    Whole,
    /// `stamp` gives each file's size.
    Stamp,
    /// `read_range` gives the bytes of a range inside each file.
    Range,
    /// `read_range` past a file's end gives the bytes up to the end, and none from the end on.
    PastEnd,
    /// `stream` gives the bytes of a range, read in small chunks.
    Stream,
    /// A stream cut short gives its first bytes and reads no further.
    StreamCutShort,
    /// A file the source does not hold has no stamp, and reads as `NotFound`.
    Missing,
}

impl Check {
    /// Every check, in the suite's order.
    pub const ALL: [Self; 8] = [
        Self::Names,
        Self::Whole,
        Self::Stamp,
        Self::Range,
        Self::PastEnd,
        Self::Stream,
        Self::StreamCutShort,
        Self::Missing,
    ];
}

/// Why a source fails a check: the check, the file and what differs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    /// The check.
    pub check: Check,
    /// What the source gave and what the check expects.
    pub what: String,
}

/// The name of a file no source under test holds.
fn missing() -> SourceName {
    SourceName::Loose("no/such/file.sngw".to_owned())
}

/// `check` over `source`, which holds exactly the files `held`.
///
/// # Errors
///
/// [`Failed`] with what the source gave where the check expects otherwise.
pub fn check<S: ByteSource + ?Sized>(
    check: Check,
    source: &S,
    held: &[Held],
) -> Result<(), Failed> {
    let failed = |what: String| Failed { check, what };
    let io = |name: &SourceName, error: io::Error| failed(format!("{name}: {error}"));
    match check {
        Check::Names => {
            let mut expected: Vec<SourceName> = held.iter().map(|file| file.name.clone()).collect();
            expected.sort();
            let names = source.names().map_err(|error| failed(error.to_string()))?;
            if names != expected {
                return Err(failed(format!("names {names:?}, expected {expected:?}")));
            }
        }
        Check::Whole => {
            for file in held {
                let read = source
                    .read(&file.name)
                    .map_err(|error| io(&file.name, error))?;
                same(&file.name, &read, &file.bytes).map_err(failed)?;
            }
        }
        Check::Stamp => {
            for file in held {
                let size = source.stamp(&file.name).map(|stamp| stamp.size);
                let expected = u64::try_from(file.bytes.len()).ok();
                if size != expected {
                    return Err(failed(format!(
                        "{}: size {size:?}, expected {expected:?}",
                        file.name
                    )));
                }
            }
        }
        Check::Range => {
            for file in held {
                let len = file.bytes.len();
                let (offset, count) = (len / 3, len / 3);
                let read = source
                    .read_range(&file.name, as_u64(offset), count)
                    .map_err(|error| io(&file.name, error))?;
                let expected = file.bytes.get(offset..offset + count).unwrap_or_default();
                same(&file.name, &read, expected).map_err(failed)?;
            }
        }
        Check::PastEnd => {
            for file in held {
                let len = file.bytes.len();
                let offset = len / 2;
                let read = source
                    .read_range(&file.name, as_u64(offset), len)
                    .map_err(|error| io(&file.name, error))?;
                let expected = file.bytes.get(offset..).unwrap_or_default();
                same(&file.name, &read, expected).map_err(failed)?;
                let beyond = source
                    .read_range(&file.name, as_u64(len), 16)
                    .map_err(|error| io(&file.name, error))?;
                same(&file.name, &beyond, &[]).map_err(failed)?;
            }
        }
        Check::Stream => {
            for file in held {
                streamed(source, file).map_err(failed)?;
            }
        }
        Check::StreamCutShort => {
            for file in held {
                cut_short(source, file).map_err(failed)?;
            }
        }
        Check::Missing => {
            let name = missing();
            if let Some(stamp) = source.stamp(&name) {
                return Err(failed(format!("{name}: a stamp {stamp:?}")));
            }
            match source.read(&name) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(failed(format!("{name}: {error}, not NotFound"))),
                Ok(bytes) => return Err(failed(format!("{name}: {} bytes", bytes.len()))),
            }
        }
    }
    Ok(())
}

/// The file's bytes from a quarter on, streamed in chunks of seven bytes.
fn streamed<S: ByteSource + ?Sized>(source: &S, file: &Held) -> Result<(), String> {
    let error = |error: io::Error| format!("{}: {error}", file.name);
    let len = file.bytes.len();
    let offset = len / 4;
    let mut stream = source
        .stream(&file.name, as_u64(offset), as_u64(len - offset))
        .map_err(error)?;
    let mut read = Vec::new();
    let mut chunk = [0u8; 7];
    loop {
        let n = stream.read(&mut chunk).map_err(error)?;
        let Some(bytes) = chunk.get(..n).filter(|bytes| !bytes.is_empty()) else {
            break;
        };
        read.extend_from_slice(bytes);
    }
    same(
        &file.name,
        &read,
        file.bytes.get(offset..).unwrap_or_default(),
    )
}

/// The file's first four bytes, from a stream of the whole file cut short.
fn cut_short<S: ByteSource + ?Sized>(source: &S, file: &Held) -> Result<(), String> {
    let error = |error: io::Error| format!("{}: {error}", file.name);
    let first = file.bytes.len().min(4);
    let mut read = Vec::new();
    source
        .stream(&file.name, 0, as_u64(file.bytes.len()))
        .map_err(error)?
        .take(as_u64(first))
        .read_to_end(&mut read)
        .map_err(error)?;
    same(
        &file.name,
        &read,
        file.bytes.get(..first).unwrap_or_default(),
    )
}

/// The bytes read of `name` against those expected.
fn same(name: &SourceName, read: &[u8], expected: &[u8]) -> Result<(), String> {
    if read == expected {
        return Ok(());
    }
    let at = read
        .iter()
        .zip(expected)
        .position(|(a, b)| a != b)
        .unwrap_or(read.len().min(expected.len()));
    Err(format!(
        "{name}: {} bytes, expected {}, first difference at {at}",
        read.len(),
        expected.len()
    ))
}

fn as_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// Files of every size class a source holds: an archive, an empty loose file, a one-byte one
/// and one of many bytes, to hand a source under test and [`check`] it against.
pub fn sample() -> Vec<Held> {
    let many: Vec<u8> = (0..5_000u32)
        .map(|n| u8::try_from(n % 251).unwrap_or(0))
        .collect();
    vec![
        Held {
            name: SourceName::Archive("obj/m01.arc".to_owned()),
            bytes: many.iter().rev().copied().collect(),
        },
        Held {
            name: SourceName::Loose("sound/empty.sngw".to_owned()),
            bytes: Vec::new(),
        },
        Held {
            name: SourceName::Loose("sound/one.sngw".to_owned()),
            bytes: vec![0x4f],
        },
        Held {
            name: SourceName::Loose("sound/se/many.sngw".to_owned()),
            bytes: many,
        },
    ]
}
