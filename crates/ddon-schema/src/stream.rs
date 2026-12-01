//! Little-endian reading and writing with no alignment: `MtDataReader`'s and `MtDataWriter`'s
//! rules (each value read whole at the cursor, `recompilation/src/MT/MtDataReader.cpp`), which
//! every resource format here shares.

use crate::Error;

/// A cursor over a file's bytes that fails closed: every read names what it reads, and a read
/// past the end is [`Error::Truncated`].
#[derive(Debug)]
pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub(crate) const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    /// The bytes after the cursor.
    pub(crate) const fn remaining(&self) -> usize {
        self.bytes.len() - self.at
    }

    /// The next `count` bytes.
    pub(crate) fn take(&mut self, count: usize, what: &'static str) -> Result<&'a [u8], Error> {
        let bytes = self
            .at
            .checked_add(count)
            .and_then(|end| self.bytes.get(self.at..end))
            .ok_or(Error::Truncated { what, at: self.at })?;
        self.at += count;
        Ok(bytes)
    }

    fn array<const N: usize>(&mut self, what: &'static str) -> Result<[u8; N], Error> {
        let mut array = [0; N];
        array.copy_from_slice(self.take(N, what)?);
        Ok(array)
    }

    pub(crate) fn u16(&mut self, what: &'static str) -> Result<u16, Error> {
        self.array(what).map(u16::from_le_bytes)
    }

    pub(crate) fn u32(&mut self, what: &'static str) -> Result<u32, Error> {
        self.array(what).map(u32::from_le_bytes)
    }

    pub(crate) fn u64(&mut self, what: &'static str) -> Result<u64, Error> {
        self.array(what).map(u64::from_le_bytes)
    }
}

/// The writer's side: values appended little-endian.
#[derive(Debug, Default)]
pub(crate) struct Writer {
    pub(crate) bytes: Vec<u8>,
}

impl Writer {
    pub(crate) fn u16(&mut self, value: u16) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn u32(&mut self, value: u32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn u64(&mut self, value: u64) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    /// A count or size as the u32 the format stores.
    pub(crate) fn len32(count: usize, what: &'static str) -> Result<u32, Error> {
        u32::try_from(count).map_err(|_| Error::Overflow { what })
    }
}

/// A bit field of a packed word: `width` bits from `shift` (clang lays a little-endian
/// target's bit fields from the low bit up).
pub(crate) const fn bits(word: u32, shift: u32, width: u32) -> u32 {
    (word >> shift) & ((1 << width) - 1)
}

/// `value` packed in `width` bits at `shift`, refused when it does not fit.
pub(crate) fn pack(value: u32, shift: u32, width: u32, what: &'static str) -> Result<u32, Error> {
    if value >> width == 0 {
        Ok(value << shift)
    } else {
        Err(Error::Overflow { what })
    }
}

/// A bit field's value in its member's narrower type, which [`bits`]' mask makes fit.
pub(crate) fn narrow<T: TryFrom<u32> + Default>(value: u32) -> T {
    T::try_from(value).unwrap_or_default()
}
