//! Dragon's Dogma Online's archive containers.
//!
//! E1 adds ARC, ARCC and ARCS, the cipher layer, zlib and the DTI table. Today the crate holds
//! the checked range every entry read goes through: an archive's offsets and sizes come from
//! the file, so each one is checked against the bytes there are before it is sliced.

/// A read past the bytes a container holds.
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
