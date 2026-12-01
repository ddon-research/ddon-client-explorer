//! The effect file's string pool: a name is the offset of its text, and the first place that
//! holds the text and a NUL is the one a name is written at, so a name reads back to the same
//! offset.

use crate::stream::{Reader, Writer};
use crate::{Error, Layout, Text, wide};
use std::collections::HashMap;

/// The pool's bytes as read.
pub(super) struct Pool<'a> {
    bytes: &'a [u8],
}

/// Each text the pool holds with a NUL after it, at the first offset that holds it.
pub(super) struct PoolIndex<'a>(HashMap<&'a [u8], u64>);

impl<'a> Pool<'a> {
    pub(super) const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    pub(super) const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    pub(super) fn index(&self) -> PoolIndex<'a> {
        let mut index = HashMap::new();
        for_each_suffix(self.bytes, 0, |text, at| {
            index.entry(text).or_insert(at);
        });
        PoolIndex(index)
    }

    /// A name's offset at the reader, and its text: `None` for 0; refused where the offset is
    /// not the first that holds its text, since the writer would write that one.
    pub(super) fn name(
        &self,
        reader: &mut Reader<'_>,
        layout: Layout,
        index: &PoolIndex<'_>,
        what: &'static str,
    ) -> Result<Option<Text>, Error> {
        let at = reader.at();
        let offset = reader.word(layout, what)?;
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
        crate::expect(what, at, offset, first)?;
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
    pub(super) fn new(bytes: &[u8]) -> Self {
        let mut index = HashMap::new();
        for_each_suffix(bytes, 0, |text, at| {
            index.entry(text.to_vec()).or_insert(at);
        });
        Self {
            bytes: bytes.to_vec(),
            index,
        }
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
        let start = self.bytes.len();
        self.bytes.extend_from_slice(text);
        self.bytes.push(0);
        let added = self.bytes[start..].to_vec();
        let index = &mut self.index;
        for_each_suffix(&added, wide(start), |text, at| {
            index.entry(text.to_vec()).or_insert(at);
        });
        Ok(wide(start))
    }

    /// A name's offset, written pointer-wide.
    pub(super) fn write_name(
        &mut self,
        writer: &mut Writer,
        name: Option<&Text>,
        layout: Layout,
        what: &'static str,
    ) -> Result<(), Error> {
        let offset = self.offset(name, what)?;
        writer.word(offset, layout, what)
    }
}
