//! The offsets of a file its class loads as one memory block (`rMaterial`, `rScheduler`,
//! `rDDOModelMontage`, `rMotionList`): the load adds the block's address to each, so in the
//! file each is a byte offset from the file's start, and 0 a null pointer.
//!
//! A class that keeps the data after its tables as bytes keeps each offset into that data
//! relative to the data's start, so the model does not change when a table grows.

use crate::Error;
use crate::stream::Writer;

/// `value`, a file offset, as an offset into the data from `start` to `end`; `None` for 0. One
/// before the data or past its end is refused.
pub(crate) fn relative(
    value: u32,
    start: usize,
    end: usize,
    what: &'static str,
) -> Result<Option<u32>, Error> {
    if value == 0 {
        return Ok(None);
    }
    let at = usize::try_from(value).unwrap_or(usize::MAX);
    if at < start || at > end {
        return Err(Error::Invalid {
            what,
            why: "it does not point into the data after the tables",
        });
    }
    Ok(Some(Writer::len32(at - start, what)?))
}

/// The file offset of `relative`, an offset into the data from `start` to `end`; 0 for none.
pub(crate) fn absolute(
    relative: Option<u32>,
    start: usize,
    end: usize,
    what: &'static str,
) -> Result<u32, Error> {
    let Some(relative) = relative else {
        return Ok(0);
    };
    let at = start.saturating_add(usize::try_from(relative).unwrap_or(usize::MAX));
    if at > end {
        return Err(Error::Invalid {
            what,
            why: "it points past the data",
        });
    }
    Writer::len32(at, what)
}
