//! The effect file's string pool: NUL-terminated texts, one after the other. A name is an
//! offset into it, at a text's start or within it where the name is the text's tail (the
//! file's `Height` is the tail of its `SprHeight`), and the first place that holds the name's
//! text and a NUL is the one a name is written at, so a name reads back to the same offset.

use crate::{Error, Text, wide};
use std::collections::HashMap;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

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
    let cap = texts.iter().map(|text| text.as_bytes().len() + 1).sum();
    let mut bytes = Vec::with_capacity(cap);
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
        let mut index = HashMap::with_capacity(self.bytes.len());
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

#[derive(Clone, Copy)]
struct SuffixRange {
    start: usize,
    end: usize,
}

const EMPTY_RANGE: SuffixRange = SuffixRange {
    start: usize::MAX,
    end: usize::MAX,
};

/// Open-addressing hash index storing `(start, end)` byte ranges into the pool buffer.
struct SuffixIndex {
    slots: Vec<SuffixRange>,
    len: usize,
    state: RandomState,
}

impl SuffixIndex {
    fn with_capacity(entries: usize) -> Self {
        let cap = entries.saturating_mul(2).next_power_of_two().max(16);
        Self {
            slots: vec![EMPTY_RANGE; cap],
            len: 0,
            state: RandomState::new(),
        }
    }

    fn hash_bytes(&self, slice: &[u8]) -> u64 {
        let mut hasher = self.state.build_hasher();
        hasher.write(slice);
        hasher.finish()
    }

    fn mask(&self) -> usize {
        self.slots.len().wrapping_sub(1)
    }

    fn get(&self, bytes: &[u8], text: &[u8]) -> Option<u64> {
        let mask = self.mask();
        let mut idx = usize::try_from(self.hash_bytes(text) & wide(mask)).unwrap_or(0);
        loop {
            let slot = self.slots[idx];
            if slot.start == usize::MAX {
                return None;
            }
            if &bytes[slot.start..slot.end] == text {
                return Some(wide(slot.start));
            }
            idx = (idx + 1) & mask;
        }
    }

    fn insert_if_absent(&mut self, bytes: &[u8], start: usize, end: usize) {
        if self.len.saturating_add(1).saturating_mul(2) > self.slots.len() {
            self.grow(bytes);
        }
        let text = &bytes[start..end];
        let mask = self.mask();
        let mut idx = usize::try_from(self.hash_bytes(text) & wide(mask)).unwrap_or(0);
        loop {
            let slot = self.slots[idx];
            if slot.start == usize::MAX {
                self.slots[idx] = SuffixRange { start, end };
                self.len += 1;
                return;
            }
            if &bytes[slot.start..slot.end] == text {
                return;
            }
            idx = (idx + 1) & mask;
        }
    }

    fn grow(&mut self, bytes: &[u8]) {
        let new_cap = self.slots.len().saturating_mul(2);
        let mut new_slots = vec![EMPTY_RANGE; new_cap];
        let mask = new_cap.wrapping_sub(1);
        for &slot in &self.slots {
            if slot.start == usize::MAX {
                continue;
            }
            let text = &bytes[slot.start..slot.end];
            let mut idx = usize::try_from(self.hash_bytes(text) & wide(mask)).unwrap_or(0);
            while new_slots[idx].start != usize::MAX {
                idx = (idx + 1) & mask;
            }
            new_slots[idx] = slot;
        }
        self.slots = new_slots;
    }
}

/// The pool a write builds: the one read, with each new name added at its end.
pub(super) struct Builder {
    bytes: Vec<u8>,
    index: SuffixIndex,
}

impl Builder {
    pub(super) fn new(texts: &[Text]) -> Self {
        let bytes = bytes(texts);
        let mut index = SuffixIndex::with_capacity(bytes.len());
        let mut start = 0;
        for (end, byte) in bytes.iter().enumerate() {
            if *byte == 0 {
                for at in start..=end {
                    index.insert_if_absent(&bytes, at, end);
                }
                start = end + 1;
            }
        }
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
        if let Some(at) = self.index.get(&self.bytes, text) {
            return Ok(at);
        }
        let first = self.bytes.len();
        let start = wide(first);
        self.bytes.extend_from_slice(text);
        self.bytes.push(0);
        let end = self.bytes.len() - 1;
        for at in first..=end {
            self.index.insert_if_absent(&self.bytes, at, end);
        }
        Ok(start)
    }
}
