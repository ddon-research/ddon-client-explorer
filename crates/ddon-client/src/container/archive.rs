//! The archive as a model: its records and each entry's stored stream, read from a file and
//! written back to the same bytes. `rArchive::load` reads the header, then `resource_num`
//! records right after it, then each entry's `datasize` bytes at its `offset`.
//!
//! The layout is not in the records' format but in how the client's files were written: the
//! bytes no record or entry covers are zero, and every file ends where its last entry ends, so
//! the model keeps neither. A rebuilt layout ([`ResourceArchive::relayout`]) is the one most
//! client archives have: the data from the first 0x8000 boundary past the records, each entry
//! right after the one before in record order.

use super::cipher::{Cipher, Direction};
use super::format::{
    ArcHeader, ArcKind, DATA_VERSION, HEADER_SIZE, PATH_SIZE, PackedSize, RESOURCE_INFO_SIZE,
    ResourceInfo,
};
use super::table::{self, ID_SIZE};
use super::zlib::{self, Inflated};
use super::{ContainerError, slice_at};
use binrw::BinWrite;
use std::borrow::Cow;
use std::fmt;
use std::io::Cursor;

/// Where a rebuilt archive's data starts: the first multiple of this past the records.
pub const DATA_ALIGNMENT: usize = 0x8000;

/// Each entry's stored size is a multiple of this: the zlib stream, then zero bytes (every PC
/// entry, so that no cipher block is partial).
pub const STORED_ALIGNMENT: usize = 8;

/// The `orgsize` field's limit: 29 bits.
const ORGSIZE_LIMIT: usize = 1 << 29;

/// An archive file of any kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Archive {
    /// ARC or ARCC: entry records and their data.
    Resources(ResourceArchive),
    /// ARCS: resource ids.
    Ids(IdList),
}

/// Whether a resource archive's records and data are enciphered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ciphering {
    /// `ARC\0`.
    Plain,
    /// `ARCC`.
    Blowfish,
}

/// An ARC or ARCC archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceArchive {
    /// The magic's choice.
    pub ciphering: Ciphering,
    /// The header's version ([`DATA_VERSION`] in every season 2 archive).
    pub version: u16,
    /// The entries, in their records' order.
    pub entries: Vec<Entry>,
}

/// One entry: its record and its stored bytes, deciphered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    info: ResourceInfo,
    stored: Vec<u8>,
}

/// What names a new entry: its record's fields but the sizes and the offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryName<'a> {
    /// The resource path without its extension, ASCII, at most 63 bytes.
    pub path: &'a str,
    /// The entry class's DTI id.
    pub type_id: u32,
    /// The quality bits, 0-7 (2 in every PC entry).
    pub quality: u8,
}

/// An ARCS file: ids of resources loaded elsewhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdList {
    /// The header's version ([`DATA_VERSION`] in every season 2 archive).
    pub version: u16,
    /// The ids, in the file's order.
    pub ids: Vec<u64>,
}

impl Archive {
    /// Takes `bytes` apart; `cipher` deciphers an ARCC file.
    pub fn read(bytes: &[u8], cipher: &Cipher) -> Result<Self, ContainerError> {
        slice_at(bytes, 0, HEADER_SIZE)?;
        let header = table::header(bytes)?;
        let ciphering = match header.kind {
            ArcKind::Ids => return IdList::read(bytes, header).map(Self::Ids),
            ArcKind::Plain => Ciphering::Plain,
            ArcKind::Ciphered => Ciphering::Blowfish,
        };
        ResourceArchive::read(bytes, header, ciphering, cipher).map(Self::Resources)
    }

    /// The file's bytes; `cipher` enciphers an ARCC file.
    pub fn write(&self, cipher: &Cipher) -> Result<Vec<u8>, ContainerError> {
        match self {
            Self::Resources(archive) => archive.write(cipher),
            Self::Ids(ids) => ids.write(),
        }
    }

    /// The archive's kind, as its magic says.
    pub fn kind(&self) -> ArcKind {
        match self {
            Self::Resources(archive) => archive.kind(),
            Self::Ids(_) => ArcKind::Ids,
        }
    }
}

impl IdList {
    /// A list of `ids` under the [`DATA_VERSION`] header.
    pub fn new(ids: Vec<u64>) -> Self {
        Self {
            version: DATA_VERSION,
            ids,
        }
    }

    fn read(bytes: &[u8], header: ArcHeader) -> Result<Self, ContainerError> {
        let count = usize::from(header.resource_num);
        let ids = table::ids(bytes, header)?;
        trailing(bytes.len(), HEADER_SIZE + count * ID_SIZE)?;
        Ok(Self {
            version: header.version,
            ids,
        })
    }

    fn write(&self) -> Result<Vec<u8>, ContainerError> {
        let mut out = header_bytes(ArcKind::Ids, self.version, self.ids.len())?;
        for id in &self.ids {
            out.extend_from_slice(&id.to_le_bytes());
        }
        Ok(out)
    }
}

impl ResourceArchive {
    /// An archive with no entries, under the [`DATA_VERSION`] header.
    pub fn new(ciphering: Ciphering) -> Self {
        Self {
            ciphering,
            version: DATA_VERSION,
            entries: Vec::new(),
        }
    }

    fn read(
        bytes: &[u8],
        header: ArcHeader,
        ciphering: Ciphering,
        cipher: &Cipher,
    ) -> Result<Self, ContainerError> {
        let records = table::records(bytes, header, ciphering, cipher)?;
        let mut entries = Vec::with_capacity(records.len());
        for info in records {
            let stored = table::deciphered(
                slice_at(bytes, to_usize(info.offset), to_usize(info.datasize))?,
                ciphering,
                cipher,
            )?
            .into_owned();
            entries.push(Entry { info, stored });
        }
        let archive = Self {
            ciphering,
            version: header.version,
            entries,
        };
        archive.check_gaps(bytes)?;
        trailing(bytes.len(), archive.len())?;
        Ok(archive)
    }

    /// Fails at the first non-zero byte outside the header, the records and the entries.
    fn check_gaps(&self, bytes: &[u8]) -> Result<(), ContainerError> {
        let mut ranges: Vec<(usize, usize)> = self
            .entries
            .iter()
            .map(Entry::range)
            .chain(std::iter::once((0, self.table_end())))
            .collect();
        ranges.sort_unstable();
        let mut covered_to = 0;
        for (start, end) in ranges.into_iter().chain(std::iter::once((bytes.len(), 0))) {
            if let Some(gap) = bytes.get(covered_to..start)
                && let Some(at) = gap.iter().position(|&byte| byte != 0)
            {
                return Err(ContainerError::NonZeroGap {
                    offset: covered_to + at,
                });
            }
            covered_to = covered_to.max(end);
        }
        Ok(())
    }

    /// Whether two of the records' and the entries' ranges share a byte.
    fn shares_bytes(&self) -> bool {
        let mut ranges: Vec<(usize, usize)> = self
            .entries
            .iter()
            .map(Entry::range)
            .filter(|(start, end)| start < end)
            .chain(std::iter::once((0, self.table_end())))
            .collect();
        ranges.sort_unstable();
        let mut covered_to = 0;
        for (start, end) in ranges {
            if start < covered_to {
                return true;
            }
            covered_to = covered_to.max(end);
        }
        false
    }

    fn write(&self, cipher: &Cipher) -> Result<Vec<u8>, ContainerError> {
        let table_end = self.table_end();
        let mut out = vec![0; self.len()];
        let header_buf = slice_mut_at(&mut out, 0, table_end)?;
        self.write_records_into(header_buf, cipher)?;
        for entry in &self.entries {
            let dest = slice_mut_at(&mut out, to_usize(entry.info.offset), entry.stored.len())?;
            dest.copy_from_slice(&entry.stored);
            if self.ciphering == Ciphering::Blowfish {
                cipher.apply(dest, Direction::Encipher)?;
            }
        }
        if self.shares_bytes() {
            let records = self.records(cipher)?;
            self.check_shared(&out, &records, cipher)?;
        }
        Ok(out)
    }

    /// Writes the header and records directly into `dest` (exact length `self.table_end()`),
    /// enciphering the records in place in an ARCC file.
    fn write_records_into(&self, dest: &mut [u8], cipher: &Cipher) -> Result<(), ContainerError> {
        let header = ArcHeader {
            kind: self.kind(),
            version: self.version,
            resource_num: u16::try_from(self.entries.len()).map_err(|_| {
                ContainerError::TooLarge {
                    field: "ARCHIVE_HDR.resource_num",
                    value: self.entries.len(),
                }
            })?,
        };
        let mut cursor = Cursor::new(dest);
        header
            .write(&mut cursor)
            .map_err(|error| malformed(&error))?;
        for entry in &self.entries {
            entry
                .info
                .write(&mut cursor)
                .map_err(|error| malformed(&error))?;
        }
        if self.ciphering == Ciphering::Blowfish {
            let dest = cursor.into_inner();
            cipher.apply(&mut dest[HEADER_SIZE..], Direction::Encipher)?;
        }
        Ok(())
    }

    /// The header and the records, enciphered in an ARCC file.
    fn records(&self, cipher: &Cipher) -> Result<Vec<u8>, ContainerError> {
        let mut out = vec![0; self.table_end()];
        self.write_records_into(&mut out, cipher)?;
        Ok(out)
    }

    /// An entry's stored bytes as the file holds them, enciphered in an ARCC file.
    fn stored<'a>(
        &self,
        entry: &'a Entry,
        cipher: &Cipher,
    ) -> Result<Cow<'a, [u8]>, ContainerError> {
        if self.ciphering == Ciphering::Blowfish {
            let mut stored = entry.stored.clone();
            cipher.apply(&mut stored, Direction::Encipher)?;
            Ok(Cow::Owned(stored))
        } else {
            Ok(Cow::Borrowed(&entry.stored))
        }
    }

    /// Fails at the first entry whose bytes are not the ones `out` holds where it lies, or
    /// whose range covers records that `out` no longer holds: entries that share bytes with
    /// the records or with each other and hold other bytes there have no single file.
    fn check_shared(
        &self,
        out: &[u8],
        records: &[u8],
        cipher: &Cipher,
    ) -> Result<(), ContainerError> {
        let records_kept = out.get(..records.len()) == Some(records);
        for entry in &self.entries {
            let (start, end) = entry.range();
            let over_records = start < records.len() && start < end;
            if out.get(start..end) != Some(&self.stored(entry, cipher)?[..])
                || (over_records && !records_kept)
            {
                return Err(ContainerError::SharedBytes {
                    entry: entry.info.path_text(),
                    offset: start,
                });
            }
        }
        Ok(())
    }

    /// The archive's kind, as its magic says.
    pub fn kind(&self) -> ArcKind {
        match self.ciphering {
            Ciphering::Plain => ArcKind::Plain,
            Ciphering::Blowfish => ArcKind::Ciphered,
        }
    }

    /// Where the records end.
    pub fn table_end(&self) -> usize {
        HEADER_SIZE + self.entries.len() * RESOURCE_INFO_SIZE
    }

    /// The file's length: where its last entry ends, or its records when no entry lies past
    /// them.
    pub fn len(&self) -> usize {
        self.entries
            .iter()
            .map(|entry| entry.range().1)
            .fold(self.table_end(), usize::max)
    }

    /// Whether the archive has no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Places every entry again: the first at the first [`DATA_ALIGNMENT`] boundary past the
    /// records, each next one right after the one before, in record order. An archive read
    /// from the client and laid out again is the same bytes unless it had holes.
    pub fn relayout(&mut self) -> Result<(), ContainerError> {
        let mut offset = self.table_end().next_multiple_of(DATA_ALIGNMENT);
        for entry in &mut self.entries {
            entry.info.offset = to_u32("RESOURCE_INFO.offset", offset)?;
            offset += entry.stored.len();
        }
        to_u32("the archive's length", offset).map(|_| ())
    }

    /// Whether every entry lies where [`ResourceArchive::relayout`] places it.
    pub fn has_fresh_layout(&self) -> bool {
        let mut offset = self.table_end().next_multiple_of(DATA_ALIGNMENT);
        self.entries.iter().all(|entry| {
            let here = to_usize(entry.info.offset) == offset;
            offset += entry.stored.len();
            here
        })
    }
}

impl Entry {
    /// A new entry holding `data`, compressed the client's way; its offset is zero until the
    /// archive is laid out again.
    pub fn new(name: EntryName<'_>, data: &[u8]) -> Result<Self, ContainerError> {
        let mut entry = Self::named(name)?;
        entry.set_content(data)?;
        Ok(entry)
    }

    /// A new entry holding `data` as the stored bytes `stored` (a zlib stream and its padding)
    /// hold it, which must inflate to `data`; its offset is zero until the archive is laid out
    /// again or [`Entry::set_offset`] places it.
    pub fn with_stream(
        name: EntryName<'_>,
        data: &[u8],
        stored: Vec<u8>,
    ) -> Result<Self, ContainerError> {
        let mut entry = Self::named(name)?;
        if zlib::inflate(&stored, data.len())?.data != data {
            return Err(ContainerError::StreamContent);
        }
        entry.store(data.len(), stored)?;
        Ok(entry)
    }

    /// Places the entry's stored bytes at `offset` in the file.
    pub fn set_offset(&mut self, offset: u32) {
        self.info.offset = offset;
    }

    /// Whether `content`, compressed the client's way ([`Entry::set_content`]), gives the
    /// entry's stored bytes back.
    pub fn recompresses_to_stored(&self, content: &[u8]) -> bool {
        self.recompresses_to_stored_with(content, &mut RecompressScratch::new())
    }

    /// Whether `content`, compressed the client's way ([`Entry::set_content`]) using `scratch`
    /// to avoid reallocating the compressor's workspace, gives the entry's stored bytes back.
    pub fn recompresses_to_stored_with(
        &self,
        content: &[u8],
        scratch: &mut RecompressScratch,
    ) -> bool {
        if to_usize(self.info.size.orgsize()) != content.len() {
            return false;
        }
        zlib::deflate_with_into(content, &mut scratch.deflater, &mut scratch.stream);
        scratch
            .stream
            .resize(scratch.stream.len().next_multiple_of(STORED_ALIGNMENT), 0);
        scratch.stream == self.stored
    }

    /// An entry of `name` with no content yet.
    fn named(name: EntryName<'_>) -> Result<Self, ContainerError> {
        let mut path = [0; PATH_SIZE];
        if !name.path.is_ascii() || name.path.len() >= PATH_SIZE {
            return Err(ContainerError::TooLarge {
                field: "RESOURCE_INFO.path, ASCII and NUL-terminated",
                value: name.path.len(),
            });
        }
        path[..name.path.len()].copy_from_slice(name.path.as_bytes());
        if name.quality > 7 {
            return Err(ContainerError::TooLarge {
                field: "RESOURCE_INFO.quality",
                value: usize::from(name.quality),
            });
        }
        Ok(Self {
            info: ResourceInfo {
                path,
                type_id: name.type_id,
                datasize: 0,
                size: PackedSize::new().with_quality(name.quality),
                offset: 0,
            },
            stored: Vec::new(),
        })
    }

    /// The entry's record.
    pub fn info(&self) -> &ResourceInfo {
        &self.info
    }

    /// The stored bytes, deciphered: the zlib stream and its padding.
    pub fn stored(&self) -> &[u8] {
        &self.stored
    }

    /// The entry's content.
    pub fn inflate(&self) -> Result<Inflated, ContainerError> {
        zlib::inflate(&self.stored, to_usize(self.info.size.orgsize()))
    }

    /// The entry's content, resetting and reusing `decompressor`.
    pub(super) fn inflate_with(
        &self,
        decompressor: &mut flate2::Decompress,
    ) -> Result<Inflated, ContainerError> {
        zlib::inflate_with(
            &self.stored,
            to_usize(self.info.size.orgsize()),
            decompressor,
        )
    }

    /// Gives the entry new content: zlib at level 6, zero-padded to [`STORED_ALIGNMENT`], with
    /// `datasize` and `orgsize` to match. Its offset stays until the archive is laid out again.
    pub fn set_content(&mut self, data: &[u8]) -> Result<(), ContainerError> {
        let mut stored = zlib::deflate(data);
        stored.resize(stored.len().next_multiple_of(STORED_ALIGNMENT), 0);
        self.store(data.len(), stored)
    }

    /// Takes `stored` as the stored bytes of content of `orgsize` bytes, with `datasize` and
    /// `orgsize` to match.
    fn store(&mut self, orgsize: usize, stored: Vec<u8>) -> Result<(), ContainerError> {
        if orgsize >= ORGSIZE_LIMIT {
            return Err(ContainerError::TooLarge {
                field: "RESOURCE_INFO.orgsize",
                value: orgsize,
            });
        }
        self.info.datasize = to_u32("RESOURCE_INFO.datasize", stored.len())?;
        self.info.size = self
            .info
            .size
            .with_orgsize(to_u32("RESOURCE_INFO.orgsize", orgsize)?);
        self.stored = stored;
        Ok(())
    }

    /// The bytes the entry covers in the file.
    fn range(&self) -> (usize, usize) {
        let start = to_usize(self.info.offset);
        (start, start + self.stored.len())
    }
}

/// Reusable workspace for [`Entry::recompresses_to_stored_with`] and
/// [`check_entry_with`](super::check_entry_with).
pub struct RecompressScratch {
    deflater: ddon_deflate::Deflater,
    pub(super) decompressor: flate2::Decompress,
    stream: Vec<u8>,
}

impl Default for RecompressScratch {
    fn default() -> Self {
        Self {
            deflater: ddon_deflate::Deflater::default(),
            decompressor: flate2::Decompress::new(true),
            stream: Vec::new(),
        }
    }
}

impl RecompressScratch {
    /// An empty workspace, ready for repeated recompression checks.
    pub fn new() -> Self {
        Self::default()
    }
}

impl fmt::Debug for RecompressScratch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecompressScratch").finish_non_exhaustive()
    }
}

/// The header of a `kind` file of `version` with `count` records or ids.
fn header_bytes(kind: ArcKind, version: u16, count: usize) -> Result<Vec<u8>, ContainerError> {
    let header = ArcHeader {
        kind,
        version,
        resource_num: u16::try_from(count).map_err(|_| ContainerError::TooLarge {
            field: "ARCHIVE_HDR.resource_num",
            value: count,
        })?,
    };
    let mut out = Cursor::new(Vec::with_capacity(HEADER_SIZE));
    header.write(&mut out).map_err(|error| malformed(&error))?;
    Ok(out.into_inner())
}

/// Mutable slice of `len` bytes at `offset` in `out`, or [`ContainerError::OutOfBounds`].
fn slice_mut_at(out: &mut [u8], offset: usize, len: usize) -> Result<&mut [u8], ContainerError> {
    let size = out.len();
    let out_of_bounds = ContainerError::OutOfBounds { offset, len, size };
    let end = offset.checked_add(len).ok_or(out_of_bounds.clone())?;
    out.get_mut(offset..end).ok_or(out_of_bounds)
}

/// Fails when the file holds bytes past `end`, where its model ends.
fn trailing(len: usize, end: usize) -> Result<(), ContainerError> {
    match len.checked_sub(end) {
        Some(0) | None => Ok(()),
        Some(extra) => Err(ContainerError::TrailingBytes { extra }),
    }
}

/// A file's `u32` as an index; every target this crate builds for has a `usize` of 32 bits or
/// more, so the fallback never applies.
pub(super) fn to_usize(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

fn to_u32(field: &'static str, value: usize) -> Result<u32, ContainerError> {
    u32::try_from(value).map_err(|_| ContainerError::TooLarge { field, value })
}

fn malformed(error: &binrw::Error) -> ContainerError {
    ContainerError::Malformed(error.to_string())
}
