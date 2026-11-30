//! Dragon's Dogma Online's archive containers: ARC, ARCC and ARCS (`rArchive`), their
//! cipher and their compression.
//!
//! [`Archive::read`] takes a file apart into its records and each entry's stored stream;
//! [`Archive::write`] puts it back, so an archive read and written unchanged is the same bytes.
//! An entry given new content is recompressed the client's way and the archive laid out again
//! ([`ResourceArchive::relayout`]). Every offset and size comes from the file, so each one is
//! checked against the bytes there are before it is sliced ([`slice_at`]).

mod archive;
mod cipher;
mod cipher_key;
mod format;
mod verify;
mod zlib;

pub use archive::{
    Archive, Ciphering, DATA_ALIGNMENT, Entry, EntryName, IdList, ResourceArchive, STORED_ALIGNMENT,
};
pub use cipher::{BLOCK_SIZE, Cipher, Direction};
pub use format::{
    ArcHeader, ArcKind, DATA_VERSION, HEADER_SIZE, PATH_SIZE, PackedSize, RESOURCE_INFO_SIZE,
    ResourceInfo,
};
pub use verify::{ArchiveCheck, EntryFailure, Recompression, RoundTrip, check};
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

#[cfg(test)]
mod tests {
    use super::{ContainerError, slice_at};
    use rstest::rstest;

    const DATA: [u8; 4] = [0x10, 0x20, 0x30, 0x40];

    #[rstest]
    #[case::whole(0, 4, Ok(&DATA[..]))]
    #[case::at_offset_zero(0, 1, Ok(&DATA[..1]))]
    #[case::inside(1, 2, Ok(&DATA[1..3]))]
    #[case::last_byte(3, 1, Ok(&DATA[3..]))]
    #[case::empty_at_the_end(4, 0, Ok(&DATA[4..]))]
    #[case::one_past_the_end(3, 2, Err(out_of_bounds(3, 2)))]
    #[case::starts_past_the_end(5, 0, Err(out_of_bounds(5, 0)))]
    #[case::end_overflows(1, usize::MAX, Err(out_of_bounds(1, usize::MAX)))]
    fn a_range_is_sliced_only_inside_the_data(
        #[case] offset: usize,
        #[case] len: usize,
        #[case] expected: Result<&[u8], ContainerError>,
    ) {
        assert_eq!(slice_at(&DATA, offset, len), expected);
    }

    #[test]
    fn nothing_is_sliced_from_empty_data_but_the_empty_range() {
        assert_eq!(slice_at(&[], 0, 0), Ok(&[][..]));
        assert_eq!(
            slice_at(&[], 0, 1),
            Err(ContainerError::OutOfBounds {
                offset: 0,
                len: 1,
                size: 0
            })
        );
    }

    fn out_of_bounds(offset: usize, len: usize) -> ContainerError {
        ContainerError::OutOfBounds {
            offset,
            len,
            size: DATA.len(),
        }
    }
}
