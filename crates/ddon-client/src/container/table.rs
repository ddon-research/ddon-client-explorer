//! An archive's table without its data: the header, then `resource_num` records (deciphered in
//! an ARCC file) or an ARCS file's ids, read from a prefix of the file; and one entry's content
//! from its stored bytes alone. `rArchive::load` reads the header and the records before any
//! entry, so the table is whole in the file's first [`ArchiveTable::len_of`] bytes.

use super::archive::{Ciphering, IdList, to_usize};
use super::cipher::{Cipher, Direction};
use super::format::{ArcHeader, ArcKind, HEADER_SIZE, RESOURCE_INFO_SIZE, ResourceInfo};
use super::zlib;
use super::{ContainerError, slice_at};
use crate::dti::ResPathId;
use binrw::BinRead;
use std::borrow::Cow;
use std::io::Cursor;

/// The size of one ARCS id.
pub(super) const ID_SIZE: usize = 8;

/// An archive's header and records, or its ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveTable {
    /// ARC or ARCC: the entries' records, deciphered, in the file's order.
    Resources {
        /// The magic's choice, which says whether the entries' data is enciphered.
        ciphering: Ciphering,
        /// The header's version.
        version: u16,
        /// The records.
        records: Vec<ResourceInfo>,
    },
    /// ARCS: resource ids.
    Ids(IdList),
}

impl ArchiveTable {
    /// The table of the file whose first bytes are `prefix`; `cipher` deciphers an ARCC file's
    /// records. A prefix that ends inside the table is [`ContainerError::ShortPrefix`], which
    /// names the bytes the table needs; the bytes after the table are not read.
    pub fn read(prefix: &[u8], cipher: &Cipher) -> Result<Self, ContainerError> {
        let header = header(prefix)?;
        let needed = Self::len_of(header);
        if prefix.len() < needed {
            return Err(ContainerError::ShortPrefix {
                needed,
                have: prefix.len(),
            });
        }
        let ciphering = match header.kind {
            ArcKind::Ids => {
                return Ok(Self::Ids(IdList {
                    version: header.version,
                    ids: ids(prefix, header)?,
                }));
            }
            ArcKind::Plain => Ciphering::Plain,
            ArcKind::Ciphered => Ciphering::Blowfish,
        };
        Ok(Self::Resources {
            ciphering,
            version: header.version,
            records: records(prefix, header, ciphering, cipher)?,
        })
    }

    /// How many of the file's first bytes the table takes: the header and its records or ids.
    pub fn byte_len(&self) -> usize {
        let (count, each) = match self {
            Self::Resources { records, .. } => (records.len(), RESOURCE_INFO_SIZE),
            Self::Ids(list) => (list.ids.len(), ID_SIZE),
        };
        HEADER_SIZE + count * each
    }

    /// How many of the file's first bytes hold the table `header` begins: the header and its
    /// records or ids.
    pub fn len_of(header: ArcHeader) -> usize {
        let each = match header.kind {
            ArcKind::Ids => ID_SIZE,
            ArcKind::Plain | ArcKind::Ciphered => RESOURCE_INFO_SIZE,
        };
        HEADER_SIZE + usize::from(header.resource_num) * each
    }
}

/// The content of the entry `info` records, from the `datasize` bytes at its `offset`
/// (`stored`): deciphered in an ARCC file, inflated, and checked against `orgsize`.
pub fn entry_content(
    info: &ResourceInfo,
    stored: &[u8],
    ciphering: Ciphering,
    cipher: &Cipher,
) -> Result<Vec<u8>, ContainerError> {
    let datasize = to_usize(info.datasize);
    if stored.len() != datasize {
        return Err(ContainerError::OutOfBounds {
            offset: to_usize(info.offset),
            len: datasize,
            size: stored.len(),
        });
    }
    let stored = deciphered(stored, ciphering, cipher)?;
    zlib::inflate(&stored, to_usize(info.size.orgsize())).map(|inflated| inflated.data)
}

/// Like [`entry_content`], deciphering owned `stored` bytes in place.
pub(crate) fn entry_content_in_place(
    info: &ResourceInfo,
    mut stored: Vec<u8>,
    ciphering: Ciphering,
    cipher: &Cipher,
) -> Result<Vec<u8>, ContainerError> {
    let datasize = to_usize(info.datasize);
    if stored.len() != datasize {
        return Err(ContainerError::OutOfBounds {
            offset: to_usize(info.offset),
            len: datasize,
            size: stored.len(),
        });
    }
    if ciphering == Ciphering::Blowfish {
        cipher.apply(&mut stored, Direction::Decipher)?;
    }
    zlib::inflate(&stored, to_usize(info.size.orgsize())).map(|inflated| inflated.data)
}

impl ResourceInfo {
    /// The resource's key, as a `cResPath` names it: the class's DTI id in the high word and
    /// jamcrc of the record's path bytes up to their NUL in the low word.
    pub fn resource_key(&self) -> ResPathId {
        let end = self
            .path
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(self.path.len());
        ResPathId::of(self.type_id, &self.path[..end])
    }

    /// Where the entry's stored bytes lie in the file: their offset and length.
    pub fn stored_range(&self) -> (u64, usize) {
        (u64::from(self.offset), to_usize(self.datasize))
    }
}

/// The header at the start of `bytes`; fewer than [`HEADER_SIZE`] bytes is a short prefix.
pub(super) fn header(bytes: &[u8]) -> Result<ArcHeader, ContainerError> {
    let Some(head) = bytes.get(..HEADER_SIZE) else {
        return Err(ContainerError::ShortPrefix {
            needed: HEADER_SIZE,
            have: bytes.len(),
        });
    };
    ArcHeader::read(&mut Cursor::new(head))
        .map_err(|error| ContainerError::Malformed(error.to_string()))
}

/// The `resource_num` records after the header, deciphered in an ARCC file.
pub(super) fn records(
    bytes: &[u8],
    header: ArcHeader,
    ciphering: Ciphering,
    cipher: &Cipher,
) -> Result<Vec<ResourceInfo>, ContainerError> {
    let count = usize::from(header.resource_num);
    let table = deciphered(
        slice_at(bytes, HEADER_SIZE, count * RESOURCE_INFO_SIZE)?,
        ciphering,
        cipher,
    )?;
    let mut cursor = Cursor::new(&table[..]);
    (0..count)
        .map(|_| {
            ResourceInfo::read(&mut cursor)
                .map_err(|error| ContainerError::Malformed(error.to_string()))
        })
        .collect()
}

/// The `resource_num` ids after an ARCS header.
pub(super) fn ids(bytes: &[u8], header: ArcHeader) -> Result<Vec<u64>, ContainerError> {
    let count = usize::from(header.resource_num);
    Ok(slice_at(bytes, HEADER_SIZE, count * ID_SIZE)?
        .as_chunks::<ID_SIZE>()
        .0
        .iter()
        .map(|id| u64::from_le_bytes(*id))
        .collect())
}

/// `bytes` as the plain ones: borrowed when plain, deciphered into a copy in an ARCC file.
pub(super) fn deciphered<'a>(
    bytes: &'a [u8],
    ciphering: Ciphering,
    cipher: &Cipher,
) -> Result<Cow<'a, [u8]>, ContainerError> {
    if ciphering == Ciphering::Blowfish {
        let mut plain = bytes.to_vec();
        cipher.apply(&mut plain, Direction::Decipher)?;
        Ok(Cow::Owned(plain))
    } else {
        Ok(Cow::Borrowed(bytes))
    }
}
