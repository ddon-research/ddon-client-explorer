//! Dragon's Dogma Online's archive containers: ARC, ARCC and ARCS (`rArchive`), their
//! cipher and their compression.
//!
//! [`Archive::read`] takes a file apart into its records and each entry's stored stream;
//! [`Archive::write`] puts it back, so an archive read and written unchanged is the same bytes.
//! An entry given new content is recompressed the client's way and the archive laid out again
//! ([`ResourceArchive::relayout`]). Every offset and size comes from the file, so each one is
//! checked against the bytes there are before it is sliced ([`slice_at`]).
//!
//! [`ArchiveTable::read`] reads the header and the records alone, from a prefix of the file,
//! and [`entry_content`] one entry from its stored bytes, so a lookup reads no whole archive.

mod archive;
mod cipher;
mod cipher_key;
mod format;
mod table;
mod verify;
mod zlib;

pub use archive::{
    Archive, Ciphering, DATA_ALIGNMENT, Entry, EntryName, IdList, RecompressScratch,
    ResourceArchive, STORED_ALIGNMENT,
};
pub use cipher::{BLOCK_SIZE, Cipher, Direction};
pub use format::{
    ArcHeader, ArcKind, DATA_VERSION, HEADER_SIZE, PATH_SIZE, PackedSize, RESOURCE_INFO_SIZE,
    ResourceInfo,
};
pub(crate) use table::entry_content_in_place;
pub use table::{ArchiveTable, entry_content};
pub use verify::{
    ArchiveCheck, CheckedContainer, EntryCheck, EntryFailure, Recompression, RoundTrip, check,
    check_container, check_entry_with,
};
pub use zlib::{Inflated, LEVEL6_HEADER, deflate, inflate};

/// Why an archive could not be read, written or inflated.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContainerError {
    /// The range ends past the data, or its end does not fit in a `usize`.
    #[error("{len} bytes at offset {offset} lie outside the {size} bytes there are")]
    OutOfBounds {
        /// Where the range starts; zero is a valid offset.
        offset: usize,
        /// How many bytes it covers.
        len: usize,
        /// How many bytes the data holds.
        size: usize,
    },
    /// The bytes given end before the archive's table does.
    #[error("the table needs the file's first {needed} bytes, {have} were read")]
    ShortPrefix {
        /// How many bytes from the file's start hold the table, or its header when fewer than
        /// a header's were given.
        needed: usize,
        /// How many were given.
        have: usize,
    },
    /// A record does not parse: an unknown magic, another version, a short read.
    #[error("malformed record: {0}")]
    Malformed(String),
    /// Bytes no record or entry covers are not zero, so a rebuilt file could not hold them.
    #[error("the byte at offset {offset} lies in no record or entry and is not zero")]
    NonZeroGap {
        /// The first such byte.
        offset: usize,
    },
    /// The file holds bytes past its last id or entry.
    #[error("{extra} bytes follow the last id or entry")]
    TrailingBytes {
        /// How many.
        extra: usize,
    },
    /// Ciphered bytes that are not whole 8-byte blocks.
    #[error("{len} bytes are not whole cipher blocks")]
    PartialBlock {
        /// Their length.
        len: usize,
    },
    /// The key does not suit Blowfish.
    #[error("the cipher key's length does not suit Blowfish")]
    KeyLength,
    /// An entry's stored bytes are not a zlib stream.
    #[error("the entry does not inflate: {0}")]
    Inflate(String),
    /// A stored stream given for content inflates to other bytes.
    #[error("the stored stream inflates to other bytes than the entry's content")]
    StreamContent,
    /// An entry shares bytes with the records or another entry and holds other bytes there,
    /// so no file holds both.
    #[error("the entry `{entry}` at offset {offset} shares bytes that hold other data")]
    SharedBytes {
        /// The entry's path in its record.
        entry: String,
        /// Where it starts; zero is a valid offset.
        offset: usize,
    },
    /// An entry inflates to another size than its record's `orgsize`.
    #[error("the entry inflates to {inflated} bytes, its orgsize is {orgsize}")]
    OrgSize {
        /// The record's size.
        orgsize: usize,
        /// The inflated size.
        inflated: usize,
    },
    /// A value does not fit its field: a count over `u16`, a size or offset over `u32`, an
    /// `orgsize` over 29 bits.
    #[error("{value} does not fit {field}")]
    TooLarge {
        /// The field.
        field: &'static str,
        /// The value.
        value: usize,
    },
}

/// The `len` bytes at `offset` in `data`, or [`ContainerError::OutOfBounds`] when any of them
/// lies outside it. An empty range at the data's end is in bounds.
pub fn slice_at(data: &[u8], offset: usize, len: usize) -> Result<&[u8], ContainerError> {
    let out_of_bounds = ContainerError::OutOfBounds {
        offset,
        len,
        size: data.len(),
    };
    let end = offset.checked_add(len).ok_or(out_of_bounds.clone())?;
    data.get(offset..end).ok_or(out_of_bounds)
}
