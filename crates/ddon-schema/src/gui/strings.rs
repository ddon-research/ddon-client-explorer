//! The string pool (`pString`): texts, each followed by a NUL, in the order the file holds
//! them. A record names a text by the offset it starts at; the writer lays the texts out in
//! their order and refuses a record's offset, other than 0xffffffff for none, that does not
//! start one.

use crate::{Error, Text};

/// An offset that names no text.
const NONE: u32 = 0xffff_ffff;

/// The texts of the pool `bytes`; a pool that does not end with a NUL is refused.
pub(crate) fn read(bytes: &[u8]) -> Result<Vec<Text>, Error> {
    let Some(body) = bytes.strip_suffix(&[0]) else {
        return if bytes.is_empty() {
            Ok(Vec::new())
        } else {
            Err(Error::Invalid {
                what: "rGUI's string pool",
                why: "it does not end with a NUL",
            })
        };
    };
    Ok(body.split(|byte| *byte == 0).map(Text::from).collect())
}

/// The pool's bytes: each text, then a NUL.
pub(crate) fn lay_out(texts: &[Text]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for text in texts {
        bytes.extend_from_slice(text.as_bytes());
        bytes.push(0);
    }
    bytes
}

/// The offset each text starts at, in order.
pub(crate) fn starts(texts: &[Text]) -> Vec<usize> {
    let mut at = 0;
    texts
        .iter()
        .map(|text| {
            let start = at;
            at += text.as_bytes().len() + 1;
            start
        })
        .collect()
}

/// The text that starts at `offset`, without its NUL.
pub(crate) fn at(texts: &[Text], offset: u32) -> Option<&[u8]> {
    let offset = usize::try_from(offset).ok()?;
    let index = starts(texts).binary_search(&offset).ok()?;
    texts.get(index).map(Text::as_bytes)
}

/// Refuses an offset of `named` that starts no text of `texts`.
pub(crate) fn check(
    texts: &[Text],
    named: impl IntoIterator<Item = (&'static str, u32)>,
) -> Result<(), Error> {
    let starts = starts(texts);
    for (record, offset) in named {
        if offset == NONE {
            continue;
        }
        let found = usize::try_from(offset)
            .ok()
            .is_some_and(|offset| starts.binary_search(&offset).is_ok());
        if !found {
            return Err(Error::Field {
                record: record.to_owned(),
                field: "a name's offset",
                why: format!("0x{offset:x} starts no text of the string pool"),
            });
        }
    }
    Ok(())
}
