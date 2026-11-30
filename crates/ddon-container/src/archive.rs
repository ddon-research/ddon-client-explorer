//! The archive as a model: its records and each entry's stored stream, read from a file and
//! written back to the same bytes. `rArchive::load` reads the header, then `resource_num`
//! records right after it, then each entry's `datasize` bytes at its `offset`
//! (ddon-data-s2's `archive.md`).
//!
//! The layout is not in the records' format but in how the client's files were written,
//! measured over all 16,923 PC archives: the bytes no record or entry covers are zero in all,
//! and every file ends where its last entry ends, so the model keeps neither. A rebuilt layout
//! ([`ResourceArchive::relayout`]) is the one 16,461 of them have: the data from the first
//! 0x8000 boundary past the records, each entry right after the one before in record order.

use crate::cipher::{Cipher, Direction};
use crate::format::{
    ArcHeader, ArcKind, DATA_VERSION, HEADER_SIZE, PATH_SIZE, PackedSize, RESOURCE_INFO_SIZE,
    ResourceInfo,
};
use crate::zlib::{self, Inflated};
use crate::{ContainerError, slice_at};
use binrw::{BinRead, BinWrite};
use std::io::Cursor;

/// Where a rebuilt archive's data starts: the first multiple of this past the records.
pub const DATA_ALIGNMENT: usize = 0x8000;

/// Each entry's stored size is a multiple of this: the zlib stream, then zero bytes (every PC
/// entry, so that no cipher block is partial).
pub const STORED_ALIGNMENT: usize = 8;

/// The `orgsize` field's limit: 29 bits.
const ORGSIZE_LIMIT: usize = 1 << 29;

/// The size of one ARCS id.
const ID_SIZE: usize = 8;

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
    /// The ids, in the file's order.
    pub ids: Vec<u64>,
}

impl Archive {
    /// Takes `bytes` apart; `cipher` deciphers an ARCC file.
    pub fn read(bytes: &[u8], cipher: &Cipher) -> Result<Self, ContainerError> {
        let header = ArcHeader::read(&mut Cursor::new(slice_at(bytes, 0, HEADER_SIZE)?))
            .map_err(|error| malformed(&error))?;
        let count = usize::from(header.resource_num);
        match header.kind {
            ArcKind::Ids => IdList::read(bytes, count).map(Self::Ids),
            ArcKind::Plain => {
                ResourceArchive::read(bytes, count, Ciphering::Plain, cipher).map(Self::Resources)
            }
            ArcKind::Ciphered => ResourceArchive::read(bytes, count, Ciphering::Blowfish, cipher)
                .map(Self::Resources),
        }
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
    fn read(bytes: &[u8], count: usize) -> Result<Self, ContainerError> {
        let ids = slice_at(bytes, HEADER_SIZE, count * ID_SIZE)?
            .as_chunks::<ID_SIZE>()
            .0
            .iter()
            .map(|id| u64::from_le_bytes(*id))
            .collect();
        trailing(bytes.len(), HEADER_SIZE + count * ID_SIZE)?;
        Ok(Self { ids })
    }

    fn write(&self) -> Result<Vec<u8>, ContainerError> {
        let mut out = header_bytes(ArcKind::Ids, self.ids.len())?;
        for id in &self.ids {
            out.extend_from_slice(&id.to_le_bytes());
        }
        Ok(out)
    }
}

impl ResourceArchive {
    /// An archive with no entries.
    pub fn new(ciphering: Ciphering) -> Self {
        Self {
            ciphering,
            entries: Vec::new(),
        }
    }

    fn read(
        bytes: &[u8],
        count: usize,
        ciphering: Ciphering,
        cipher: &Cipher,
    ) -> Result<Self, ContainerError> {
        let mut table = slice_at(bytes, HEADER_SIZE, count * RESOURCE_INFO_SIZE)?.to_vec();
        if ciphering == Ciphering::Blowfish {
            cipher.apply(&mut table, Direction::Decipher)?;
        }
        let mut records = Cursor::new(&table[..]);
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            let info = ResourceInfo::read(&mut records).map_err(|error| malformed(&error))?;
            let mut stored =
                slice_at(bytes, to_usize(info.offset), to_usize(info.datasize))?.to_vec();
            if ciphering == Ciphering::Blowfish {
                cipher.apply(&mut stored, Direction::Decipher)?;
            }
            entries.push(Entry { info, stored });
        }
        let archive = Self { ciphering, entries };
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

    fn write(&self, cipher: &Cipher) -> Result<Vec<u8>, ContainerError> {
        let mut out = vec![0; self.len()];
        let header = header_bytes(self.kind(), self.entries.len())?;
        place(&mut out, 0, &header)?;
        let mut table = Cursor::new(Vec::with_capacity(self.table_end()));
        for entry in &self.entries {
            entry
                .info
                .write(&mut table)
                .map_err(|error| malformed(&error))?;
        }
        let mut table = table.into_inner();
        if self.ciphering == Ciphering::Blowfish {
            cipher.apply(&mut table, Direction::Encipher)?;
        }
        place(&mut out, HEADER_SIZE, &table)?;
        for entry in &self.entries {
            let mut stored = entry.stored.clone();
            if self.ciphering == Ciphering::Blowfish {
                cipher.apply(&mut stored, Direction::Encipher)?;
            }
            place(&mut out, to_usize(entry.info.offset), &stored)?;
        }
        Ok(out)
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
}

impl Entry {
    /// A new entry holding `data`, compressed the client's way; its offset is zero until the
    /// archive is laid out again.
    pub fn new(name: EntryName<'_>, data: &[u8]) -> Result<Self, ContainerError> {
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
        let mut entry = Self {
            info: ResourceInfo {
                path,
                type_id: name.type_id,
                datasize: 0,
                size: PackedSize::new().with_quality(name.quality),
                offset: 0,
            },
            stored: Vec::new(),
        };
        entry.set_content(data)?;
        Ok(entry)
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

    /// Gives the entry new content: zlib at level 6, zero-padded to [`STORED_ALIGNMENT`], with
    /// `datasize` and `orgsize` to match. Its offset stays until the archive is laid out again.
    pub fn set_content(&mut self, data: &[u8]) -> Result<(), ContainerError> {
        if data.len() >= ORGSIZE_LIMIT {
            return Err(ContainerError::TooLarge {
                field: "RESOURCE_INFO.orgsize",
                value: data.len(),
            });
        }
        let mut stored = zlib::deflate(data);
        stored.resize(stored.len().next_multiple_of(STORED_ALIGNMENT), 0);
        self.info.datasize = to_u32("RESOURCE_INFO.datasize", stored.len())?;
        self.info.size = self
            .info
            .size
            .with_orgsize(to_u32("RESOURCE_INFO.orgsize", data.len())?);
        self.stored = stored;
        Ok(())
    }

    /// The bytes the entry covers in the file.
    fn range(&self) -> (usize, usize) {
        let start = to_usize(self.info.offset);
        (start, start + self.stored.len())
    }
}

/// The header of a `kind` file with `count` records or ids.
fn header_bytes(kind: ArcKind, count: usize) -> Result<Vec<u8>, ContainerError> {
    let header = ArcHeader {
        kind,
        version: DATA_VERSION,
        resource_num: u16::try_from(count).map_err(|_| ContainerError::TooLarge {
            field: "ARCHIVE_HDR.resource_num",
            value: count,
        })?,
    };
    let mut out = Cursor::new(Vec::with_capacity(HEADER_SIZE));
    header.write(&mut out).map_err(|error| malformed(&error))?;
    Ok(out.into_inner())
}

/// Copies `bytes` into `out` at `offset`, which must hold them.
fn place(out: &mut [u8], offset: usize, bytes: &[u8]) -> Result<(), ContainerError> {
    let size = out.len();
    let out_of_bounds = ContainerError::OutOfBounds {
        offset,
        len: bytes.len(),
        size,
    };
    let end = offset
        .checked_add(bytes.len())
        .ok_or(out_of_bounds.clone())?;
    out.get_mut(offset..end)
        .ok_or(out_of_bounds)?
        .copy_from_slice(bytes);
    Ok(())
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
fn to_usize(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

fn to_u32(field: &'static str, value: usize) -> Result<u32, ContainerError> {
    u32::try_from(value).map_err(|_| ContainerError::TooLarge { field, value })
}

fn malformed(error: &binrw::Error) -> ContainerError {
    ContainerError::Malformed(error.to_string())
}
