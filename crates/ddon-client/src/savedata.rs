//! The PC client's local save files: `savedata.dat`, the options and settings the client keeps
//! on the machine, and `edit\editdata<n>.dat`, a character-edit preset each.
//!
//! Both are one `sSavedata` key table written by `sSavedata::writeData` into a memory stream
//! and the stream's whole buffer written to the file (`sSavedata` saving through
//! `sSavedataExt`). The layout, all little-endian:
//!
//! - a 64-byte [`Header`]: the system version, the application version (the save's
//!   `DATA_VERSION`), the size of the label table, the SHA-1 digest of the data, the data's
//!   size and whether a user header follows;
//! - when the header says so, a `u32` size and that many bytes of user header (the edit
//!   preset's `cStorageDataBase::UserHeader`);
//! - the label table, a `u32` per entry: where the entry starts in the file;
//! - the entries, each a `sSavedata::DATA_HEADER` (the key's hash, its [`ValueType`], an
//!   8-byte value) and, for a binary value, the value's bytes;
//! - the rest of the stream's buffer, which the stream grew by doubling and never wrote:
//!   whatever memory it held, kept as [`SaveFile::tail`].
//!
//! The digest covers the [`Header::data_size`] bytes after the header, as the client computes
//! it, read as five native `u32` words. A key's hash is the CRC-32 of its name without the
//! final inversion ([`key_hash`]); the client sorts the table by hash, so the entries are in
//! that order. [`SaveFile::read`] and [`SaveFile::write`] round-trip a file byte for byte;
//! [`decode`] reads the known entries' contents field by field.

mod body;
mod cursor;

pub use body::{
    Decoded, EditBody, EditUserHeader, EntryName, FieldValue, Fields, InputKeyConfig, KeyCustom,
    KeyCustomManager, PadInfo, PadInfoList, SaveDataType, StorageData, decode,
};

use crate::core::{Payload, model};
use serde::Serialize;
use sha1::{Digest, Sha1};

/// The header's size: the data, and the digest, start after it.
pub const HEADER_SIZE: usize = 0x40;

/// The names of the keys the client writes, each with its hash ([`key_hash`]).
pub const KEYS: [&str; 7] = [
    "DATA_VERSION",
    "DATA_BODY",
    "DATA_LAUNCHER_VERSION",
    "DATA_LAUNCHER_BODY",
    "_UserHeader_",
    "SubTitle",
    "Detail",
];

/// A key's hash as `sSavedata::setData` computes it: the CRC-32 of its name, without the final
/// inversion.
#[must_use]
pub fn key_hash(name: &str) -> u32 {
    !crc::Crc::<u32>::new(&crc::CRC_32_ISO_HDLC).checksum(name.as_bytes())
}

/// The name of the key whose hash is `hash`, among [`KEYS`].
#[must_use]
pub fn key_name(hash: u32) -> Option<&'static str> {
    KEYS.into_iter().find(|name| key_hash(name) == hash)
}

/// Why a save file does not read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SaveError {
    /// The file ends inside a field.
    #[error("the file ends at {len} bytes, inside {what} at {at:#x}")]
    Truncated {
        /// The field.
        what: &'static str,
        /// Where it starts.
        at: usize,
        /// The bytes there are.
        len: usize,
    },
    /// A size that does not fit the platform's sizes.
    #[error("{what} of {value:#x} bytes does not fit")]
    Size {
        /// The field.
        what: &'static str,
        /// Its value.
        value: u64,
    },
    /// A binary value whose size is not the length of its bytes.
    #[error("entry {index}'s size {size} is not its {len} bytes")]
    Inconsistent {
        /// The entry's place.
        index: usize,
        /// Its size field.
        size: u32,
        /// Its bytes.
        len: usize,
    },
}

/// `sSavedata`'s file header, 64 bytes (`sSavedata::writeData`, `sSavedata::readData`).
#[model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// The save system's version; the client reads only 1.
    pub system_version: u32,
    /// The application's version, the save's `DATA_VERSION`.
    pub app_version: u32,
    /// The label table's size in bytes: four per entry.
    pub label_size: u32,
    /// The SHA-1 digest of the [`data_size`](Self::data_size) bytes after the header, as five
    /// native words.
    pub digest: [u32; 5],
    /// The bytes the digest covers: the label table and the entries, without the user header.
    pub data_size: u32,
    /// Non-zero when the user header's size and bytes follow the header.
    pub user_header_written: u32,
    /// The header's last 24 bytes, zero as the client writes them.
    pub reserved: [u8; 24],
}

/// `sSavedata::TYPE`, the kind of an entry's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    /// `TYPE_UNDEFINED`.
    Undefined,
    /// `TYPE_BOOLEAN`.
    Boolean,
    /// `TYPE_U8`.
    U8,
    /// `TYPE_U16`.
    U16,
    /// `TYPE_U32`.
    U32,
    /// `TYPE_U64`.
    U64,
    /// `TYPE_S8`.
    S8,
    /// `TYPE_S16`.
    S16,
    /// `TYPE_S32`.
    S32,
    /// `TYPE_S64`.
    S64,
    /// `TYPE_F32`.
    F32,
    /// `TYPE_F64`.
    F64,
    /// `TYPE_BINARY`: the value is the size of the bytes that follow.
    Binary,
}

impl ValueType {
    /// The type its number names, if any.
    #[must_use]
    pub fn of(raw: u32) -> Option<Self> {
        Some(match raw {
            0 => Self::Undefined,
            1 => Self::Boolean,
            2 => Self::U8,
            3 => Self::U16,
            4 => Self::U32,
            5 => Self::U64,
            6 => Self::S8,
            7 => Self::S16,
            8 => Self::S32,
            9 => Self::S64,
            10 => Self::F32,
            11 => Self::F64,
            12 => Self::Binary,
            _ => return None,
        })
    }

    /// The type's name in the client.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Undefined => "TYPE_UNDEFINED",
            Self::Boolean => "TYPE_BOOLEAN",
            Self::U8 => "TYPE_U8",
            Self::U16 => "TYPE_U16",
            Self::U32 => "TYPE_U32",
            Self::U64 => "TYPE_U64",
            Self::S8 => "TYPE_S8",
            Self::S16 => "TYPE_S16",
            Self::S32 => "TYPE_S32",
            Self::S64 => "TYPE_S64",
            Self::F32 => "TYPE_F32",
            Self::F64 => "TYPE_F64",
            Self::Binary => "TYPE_BINARY",
        }
    }
}

/// One entry: `sSavedata::DATA_HEADER` and, for a binary value, its bytes.
#[model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The key's hash ([`key_hash`]).
    pub hash: u32,
    /// The value's type, a [`ValueType`] number.
    #[serde(rename = "type")]
    pub value_type: u32,
    /// The 8-byte value: the number itself, or a binary value's size in its low word.
    pub value: u64,
    /// A binary value's bytes; empty for a number.
    pub data: Payload,
}

impl Entry {
    /// Whether the value is binary, so its bytes follow its header.
    #[must_use]
    pub fn is_binary(&self) -> bool {
        ValueType::of(self.value_type) == Some(ValueType::Binary)
    }

    /// The value's low word: a 32-bit number, or a binary value's size.
    #[must_use]
    pub fn low_word(&self) -> u32 {
        let [a, b, c, d, ..] = self.value.to_le_bytes();
        u32::from_le_bytes([a, b, c, d])
    }
}

/// A save file as it is on disk.
#[model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveFile {
    /// The header.
    pub header: Header,
    /// The user header's bytes, when the header says one follows.
    pub user_header: Option<Payload>,
    /// Where each entry starts in the file, in the table's order.
    pub labels: Vec<u32>,
    /// The entries, one per label.
    pub entries: Vec<Entry>,
    /// The stream buffer's bytes after the last entry, never written by the client.
    pub tail: Payload,
}

impl SaveFile {
    /// Reads a save file as `sSavedata::readData` does: the header, the user header when one
    /// follows, the label table and an entry per label; the rest is the tail.
    ///
    /// # Errors
    ///
    /// [`SaveError`] when the file ends inside a field.
    pub fn read(bytes: &[u8]) -> Result<Self, SaveError> {
        let mut at = cursor::Cursor::new(bytes);
        let header = Header {
            system_version: at.u32("the header")?,
            app_version: at.u32("the header")?,
            label_size: at.u32("the header")?,
            digest: [
                at.u32("the header")?,
                at.u32("the header")?,
                at.u32("the header")?,
                at.u32("the header")?,
                at.u32("the header")?,
            ],
            data_size: at.u32("the header")?,
            user_header_written: at.u32("the header")?,
            reserved: at.array("the header")?,
        };
        let user_header = if header.user_header_written == 0 {
            None
        } else {
            let size = at.u32("the user header's size")?;
            Some(Payload(
                at.bytes(cursor::size(size, "the user header")?, "the user header")?
                    .to_vec(),
            ))
        };
        let count = header.label_size / 4;
        let mut labels = Vec::new();
        for _ in 0..count {
            labels.push(at.u32("the label table")?);
        }
        let mut entries = Vec::new();
        for _ in 0..count {
            let hash = at.u32("an entry")?;
            let value_type = at.u32("an entry")?;
            let value = at.u64("an entry")?;
            let mut entry = Entry {
                hash,
                value_type,
                value,
                data: Payload::default(),
            };
            if entry.is_binary() {
                let size = cursor::size(entry.low_word(), "a binary value")?;
                entry.data = Payload(at.bytes(size, "a binary value")?.to_vec());
            }
            entries.push(entry);
        }
        Ok(Self {
            header,
            user_header,
            labels,
            entries,
            tail: Payload(at.rest().to_vec()),
        })
    }

    /// Writes the file back: the bytes [`read`](Self::read) read, in their order.
    ///
    /// # Errors
    ///
    /// [`SaveError`] when a binary value's size is not the length of its bytes, or a user
    /// header's length does not fit its size field.
    pub fn write(&self) -> Result<Vec<u8>, SaveError> {
        let mut out = Vec::new();
        let header = &self.header;
        for word in [header.system_version, header.app_version, header.label_size] {
            out.extend_from_slice(&word.to_le_bytes());
        }
        for word in header.digest {
            out.extend_from_slice(&word.to_le_bytes());
        }
        out.extend_from_slice(&header.data_size.to_le_bytes());
        out.extend_from_slice(&header.user_header_written.to_le_bytes());
        out.extend_from_slice(&header.reserved);
        if let Some(user_header) = &self.user_header {
            let size = u32::try_from(user_header.0.len()).map_err(|_| SaveError::Size {
                what: "the user header",
                value: u64::try_from(user_header.0.len()).unwrap_or(u64::MAX),
            })?;
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&user_header.0);
        }
        for label in &self.labels {
            out.extend_from_slice(&label.to_le_bytes());
        }
        for (index, entry) in self.entries.iter().enumerate() {
            if entry.is_binary()
                && cursor::size(entry.low_word(), "a binary value")? != entry.data.0.len()
            {
                return Err(SaveError::Inconsistent {
                    index,
                    size: entry.low_word(),
                    len: entry.data.0.len(),
                });
            }
            out.extend_from_slice(&entry.hash.to_le_bytes());
            out.extend_from_slice(&entry.value_type.to_le_bytes());
            out.extend_from_slice(&entry.value.to_le_bytes());
            out.extend_from_slice(&entry.data.0);
        }
        out.extend_from_slice(&self.tail.0);
        Ok(out)
    }

    /// The entry whose key is `name`.
    #[must_use]
    pub fn entry(&self, name: &str) -> Option<&Entry> {
        let hash = key_hash(name);
        self.entries.iter().find(|entry| entry.hash == hash)
    }
}

/// The digest the client computes over `bytes`, a whole file: the SHA-1 of the
/// [`Header::data_size`] bytes after the header, as five native words; `None` when the file
/// is shorter than its header says.
#[must_use]
pub fn data_digest(bytes: &[u8], data_size: u32) -> Option<[u32; 5]> {
    let end = HEADER_SIZE.checked_add(usize::try_from(data_size).ok()?)?;
    let data = bytes.get(HEADER_SIZE..end)?;
    let digest = Sha1::digest(data);
    let mut words = [0_u32; 5];
    for (word, chunk) in words.iter_mut().zip(digest.as_chunks::<4>().0) {
        *word = u32::from_be_bytes(*chunk);
    }
    Some(words)
}

/// A save file as a document: the file, which [`file_of_document`] reads back, beside whether
/// its digest matches and its decoded entries, which it does not.
#[derive(Debug, Clone, Serialize)]
pub struct SaveDocument {
    /// Whether the stored digest is the one the data gives; `None` when the file is shorter
    /// than its header says.
    pub digest_matches: Option<bool>,
    /// The decoded entries.
    pub decoded: Decoded,
    /// The file.
    pub file: SaveFile,
}

impl SaveDocument {
    /// Reads `bytes` and decodes its entries.
    ///
    /// # Errors
    ///
    /// [`SaveError`] when the file does not read.
    pub fn read(bytes: &[u8]) -> Result<Self, SaveError> {
        let file = SaveFile::read(bytes)?;
        let digest_matches =
            data_digest(bytes, file.header.data_size).map(|digest| digest == file.header.digest);
        Ok(Self {
            digest_matches,
            decoded: decode(&file),
            file,
        })
    }
}

/// The file of a [`SaveDocument`]'s JSON: its `file` object; the rest is not read.
///
/// # Errors
///
/// The JSON's error when the text is not JSON or its `file` is not a [`SaveFile`].
pub fn file_of_document(json: &[u8]) -> Result<SaveFile, serde_json::Error> {
    let mut document: serde_json::Value = serde_json::from_slice(json)?;
    let file = document
        .get_mut("file")
        .map(serde_json::Value::take)
        .unwrap_or_default();
    serde_json::from_value(file)
}
