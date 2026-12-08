//! The effect file's string pool: NUL-terminated texts, one after the other. A name is an
//! offset into it, at a text's start or within it where the name is the text's tail (the
//! file's `Height` is the tail of its `SprHeight`), and the first place that holds the name's
//! text and a NUL is the one a name is written at, so a name reads back to the same offset.

use crate::{Error, Text, wide};
use std::collections::HashMap;

/// The pool's bytes as read.
pub(super) struct Pool<'a> {
    bytes: &'a [u8],
}

/// Each text the pool holds before a NUL, at the first offset that holds it.
pub(super) struct PoolIndex<'a>(HashMap<&'a [u8], u64>);

/// The refusal of a pool whose last text has no NUL after it.
pub const POOL_UNENDED: Error = Error::Invalid {
    what: "the string pool",
    why: "its last text has no NUL after it",
};

/// The texts of the pool `bytes`, in order; refused where the last has no NUL after it.
pub fn texts(bytes: &[u8]) -> Result<Vec<Text>, Error> {
    if bytes.last().is_some_and(|byte| *byte != 0) {
        return Err(POOL_UNENDED);
    }
    Ok(bytes
        .split_inclusive(|byte| *byte == 0)
        .map(|text| Text::from(&text[..text.len() - 1]))
        .collect())
}

/// The pool's bytes: each text and a NUL after it.
pub fn bytes(texts: &[Text]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for text in texts {
        bytes.extend_from_slice(text.as_bytes());
        bytes.push(0);
    }
    bytes
}

impl<'a> Pool<'a> {
    pub(super) const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    pub(super) fn index(&self) -> PoolIndex<'a> {
        let mut index = HashMap::new();
        for_each_suffix(self.bytes, 0, |text, at| {
            index.entry(text).or_insert(at);
        });
        PoolIndex(index)
    }

    /// The text of the name at pool offset `offset`, which the file holds at `at`: `None` for
    /// 0; refused where the offset is not the first that holds its text, since the writer
    /// would write that one.
    pub(super) fn name(
        &self,
        index: &PoolIndex<'_>,
        offset: u64,
        at: usize,
        what: &'static str,
    ) -> Result<Option<Text>, Error> {
        if offset == 0 {
            return Ok(None);
        }
        let start = usize::try_from(offset).unwrap_or(usize::MAX);
        let rest = self.bytes.get(start..).unwrap_or_default();
        let length = rest
            .iter()
            .position(|byte| *byte == 0)
            .ok_or(Error::Truncated { what, at })?;
        let text = &rest[..length];
        let first = index.0.get(text).copied().unwrap_or(offset);
        if offset != first {
            return Err(Error::Unexpected {
                what,
                at,
                found: offset,
                expected: first,
            });
        }
        Ok(Some(Text::from(text)))
    }
}

/// Calls `found` with every text the pool holds before a NUL, from each of its offsets, in
/// offset order (`base` added to each).
fn for_each_suffix<'a>(bytes: &'a [u8], base: u64, mut found: impl FnMut(&'a [u8], u64)) {
    let mut start = 0;
    for (end, byte) in bytes.iter().enumerate() {
        if *byte == 0 {
            for at in start..=end {
                found(&bytes[at..end], base + wide(at));
            }
            start = end + 1;
        }
    }
}

/// The pool a write builds: the one read, with each new name added at its end.
pub(super) struct Builder {
    bytes: Vec<u8>,
    index: HashMap<Vec<u8>, u64>,
}

impl Builder {
    pub(super) fn new(texts: &[Text]) -> Self {
        let bytes = bytes(texts);
        let mut index = HashMap::new();
        for_each_suffix(&bytes, 0, |text, at| {
            index.entry(text.to_vec()).or_insert(at);
        });
        Self { bytes, index }
    }

    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The offset a name is written as: 0 for none, its first place in the pool otherwise,
    /// added at the end when the pool lacks it.
    pub(super) fn offset(&mut self, name: Option<&Text>, what: &'static str) -> Result<u64, Error> {
        let Some(name) = name else {
            return Ok(0);
        };
        let text = name.as_bytes();
        if text.is_empty() || text.contains(&0) {
            return Err(Error::Invalid {
                what,
                why: "a name is not empty and holds no NUL",
            });
        }
        if let Some(at) = self.index.get(text) {
            return Ok(*at);
        }
        let first = self.bytes.len();
        let start = wide(first);
        self.bytes.extend_from_slice(text);
        self.bytes.push(0);
        let added = self.bytes[first..].to_vec();
        let index = &mut self.index;
        for_each_suffix(&added, start, |text, at| {
            index.entry(text.to_vec()).or_insert(at);
        });
        Ok(start)
    }
}
