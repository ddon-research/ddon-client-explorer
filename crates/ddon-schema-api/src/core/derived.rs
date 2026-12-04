//! Values a writer derives from the rest of its model: optional in a document, computed when
//! left out, and checked when given, a disagreement refused naming its record and field.

use super::binary::{ReadContext, position, refused};
use crate::Error;
use binrw::{BinResult, BinWrite};
use std::fmt::Debug;
use std::io::{Seek, Write};

/// `given` checked against `computed`, or `computed` where nothing is given; a disagreement is
/// refused naming `record` and `field`.
pub fn derived<T: PartialEq + Debug>(
    record: impl FnOnce() -> String,
    field: &'static str,
    given: Option<T>,
    computed: T,
) -> Result<T, Error> {
    match given {
        Some(given) if given != computed => Err(Error::Field {
            record: record(),
            field,
            why: format!("is {given:?}, not the computed {computed:?}"),
        }),
        _ => Ok(computed),
    }
}

/// Each of consecutive ranges' first index, given their counts: a range starts where the one
/// before it ends, and together they must fit in the `len` items of `list`.
pub fn starts(
    counts: impl IntoIterator<Item = u64>,
    len: usize,
    list: &'static str,
) -> Result<Vec<u64>, Error> {
    let mut next = 0u64;
    let starts = counts
        .into_iter()
        .map(|count| {
            let start = next;
            next = next.saturating_add(count);
            start
        })
        .collect();
    if usize::try_from(next).is_ok_and(|end| end <= len) {
        Ok(starts)
    } else {
        Err(Error::Field {
            record: list.to_owned(),
            field: "ranges",
            why: format!("hold {next} items, past the {len} the list holds"),
        })
    }
}

/// An index into a list of `len` items, -1 for none, refused past the list.
pub fn index_in(
    record: impl FnOnce() -> String,
    field: &'static str,
    index: i64,
    len: usize,
) -> Result<(), Error> {
    if index == -1 || usize::try_from(index).is_ok_and(|index| index < len) {
        Ok(())
    } else {
        Err(Error::Field {
            record: record(),
            field,
            why: format!("is {index}, past the {len} it can name"),
        })
    }
}

/// A record holding a range of another list's items: its count, and its first item's index,
/// which a document may leave out.
pub trait Ranged: Sized {
    /// The record, as a refusal names it.
    const RECORD: &'static str;
    /// The first index's field.
    const FIELD: &'static str;
    /// The first index as the file holds it.
    type First: PartialEq + Debug;
    /// How many items the range holds.
    fn count(&self) -> u64;
    /// The first index the model gives, `None` where a document left it out.
    fn first(&self) -> Option<Self::First>;
    /// The first index of a range starting at `start` and holding `count` items.
    fn encode(start: u64, count: u64) -> Self::First;
    /// The record with its first index `first`.
    #[must_use]
    fn with_first(&self, first: Self::First) -> Self;
}

/// Records each holding a range of a `len`-item list, their ranges consecutive in the records'
/// order: each one's first index computed where it is left out, checked where it is given.
#[expect(
    clippy::ptr_arg,
    reason = "binrw's writer takes the field by reference"
)]
pub fn write_ranged<T, W>(
    records: &Vec<T>,
    writer: &mut W,
    endian: binrw::Endian,
    (ctx, len): (ReadContext, usize),
) -> BinResult<()>
where
    T: Ranged + for<'b> BinWrite<Args<'b> = ReadContext>,
    W: Write + Seek,
{
    let pos = position(writer)?;
    let counts = records.iter().map(Ranged::count);
    let firsts = starts(counts, len, T::RECORD).map_err(|error| refused(pos, error))?;
    for (at, (record, start)) in records.iter().zip(firsts).enumerate() {
        let first = derived(
            || format!("{} {at}", T::RECORD),
            T::FIELD,
            record.first(),
            T::encode(start, record.count()),
        )
        .map_err(|error| refused(pos, error))?;
        record
            .with_first(first)
            .write_options(writer, endian, ctx)?;
    }
    Ok(())
}

/// Records written in `ctx`, each first checked by `check` with its place.
#[expect(
    clippy::ptr_arg,
    reason = "binrw's writer takes the field by reference"
)]
pub fn write_checked<T, W, F>(
    records: &Vec<T>,
    writer: &mut W,
    endian: binrw::Endian,
    (ctx, check): (ReadContext, F),
) -> BinResult<()>
where
    T: for<'b> BinWrite<Args<'b> = ReadContext>,
    W: Write + Seek,
    F: Fn(usize, &T) -> Result<(), Error>,
{
    let pos = position(writer)?;
    for (at, record) in records.iter().enumerate() {
        check(at, record).map_err(|error| refused(pos, error))?;
        record.write_options(writer, endian, ctx)?;
    }
    Ok(())
}

/// The bytes of the block a load constructs its records in: the records, `record` bytes each,
/// rounded up to 16, then each record's list in turn, `element` bytes an item, the total
/// rounded up to 16 after each list. Refused as an overflow of `what` past a `u32`.
pub fn placed_size(
    record: usize,
    element: usize,
    lists: impl ExactSizeIterator<Item = usize>,
    what: &'static str,
) -> Result<u32, Error> {
    let bytes = |count: usize, size: usize| {
        u64::try_from(count)
            .unwrap_or(u64::MAX)
            .saturating_mul(u64::try_from(size).unwrap_or(u64::MAX))
    };
    let rounded = |size: u64| size.saturating_add(15) & !15;
    let records = rounded(bytes(lists.len(), record));
    let size = lists.fold(records, |size, list| {
        rounded(size.saturating_add(bytes(list, element)))
    });
    u32::try_from(size).map_err(|_| Error::Overflow { what })
}

/// The refusal of a block size at byte `at` that is not the `computed` one.
pub fn placed_refusal(
    what: &'static str,
    at: usize,
    found: u32,
    computed: Result<u32, Error>,
) -> Error {
    match computed {
        Ok(expected) => Error::Unexpected {
            what,
            at,
            found: found.into(),
            expected: expected.into(),
        },
        Err(error) => error,
    }
}
