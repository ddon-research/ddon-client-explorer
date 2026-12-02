//! `slice_at`: a range comes out of the data only when every byte of it lies inside.

use ddon_client::container::{ContainerError, slice_at};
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
