//! Little-endian reading and writing with no alignment: `MtDataReader`'s and `MtDataWriter`'s
//! rules (each value read whole at the cursor, `recompilation/src/MT/MtDataReader.cpp`), which
//! every resource format here shares.

use crate::core::{Ctx, Parsed, emit_binrw, parse_binrw};
use crate::{Error, Layout};
use binrw::{BinRead, BinWrite};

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

    /// The cursor's offset from the start.
    pub(crate) const fn at(&self) -> usize {
        self.at
    }

    /// The bytes after the cursor.
    pub(crate) const fn remaining(&self) -> usize {
        self.bytes.len() - self.at
    }

    /// A binrw record at the cursor, read in `ctx`, which the cursor then passes.
    pub(crate) fn binrw<T>(&mut self, ctx: Ctx, what: &'static str) -> Result<T, Error>
    where
        T: for<'b> BinRead<Args<'b> = Ctx>,
    {
        let rest = self.bytes.get(self.at..).unwrap_or_default();
        let Parsed { value, end } = parse_binrw(rest, ctx, what)?;
        self.at += end;
        Ok(value)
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

    pub(crate) fn u8(&mut self, what: &'static str) -> Result<u8, Error> {
        self.array::<1>(what).map(|[byte]| byte)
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

    pub(crate) fn s32(&mut self, what: &'static str) -> Result<i32, Error> {
        self.array(what).map(i32::from_le_bytes)
    }

    pub(crate) fn f32(&mut self, what: &'static str) -> Result<f32, Error> {
        self.array(what).map(f32::from_le_bytes)
    }

    /// `N` consecutive `f32`s: a vector, a matrix, a bounding volume.
    pub(crate) fn f32s<const N: usize>(&mut self, what: &'static str) -> Result<[f32; N], Error> {
        let mut values = [0.0; N];
        for value in &mut values {
            *value = self.f32(what)?;
        }
        Ok(values)
    }

    /// A bool stored in one byte as 0 or 1; any other value would not survive the round trip.
    pub(crate) fn bool(&mut self, what: &'static str) -> Result<bool, Error> {
        let at = self.at;
        match self.u8(what)? {
            0 => Ok(false),
            1 => Ok(true),
            found => Err(Error::Unexpected {
                what,
                at,
                found: found.into(),
                expected: 1,
            }),
        }
    }

    /// An unsigned pointer-sized word (`size_t`, `uintptr`): a `u32` in the PC layout, a `u64`
    /// in the PS4 one.
    pub(crate) fn word(&mut self, layout: Layout, what: &'static str) -> Result<u64, Error> {
        match layout {
            Layout::Pc => self.u32(what).map(u64::from),
            Layout::Ps4 => self.u64(what),
        }
    }

    /// A signed pointer-sized word, sign-extended from the PC layout's 32 bits.
    pub(crate) fn signed_word(&mut self, layout: Layout, what: &'static str) -> Result<i64, Error> {
        match layout {
            Layout::Pc => self
                .array(what)
                .map(|bytes| i64::from(i32::from_le_bytes(bytes))),
            Layout::Ps4 => self.array(what).map(i64::from_le_bytes),
        }
    }

    /// A u32 in a slot `width` bytes wide (4 or 8): the bytes past the first four must be zero,
    /// since no value here needs them.
    pub(crate) fn u32_in(&mut self, width: usize, what: &'static str) -> Result<u32, Error> {
        let value = self.u32(what)?;
        self.zeros(width.saturating_sub(4), what)?;
        Ok(value)
    }

    /// `count` bytes no field holds, which must be zero: a writer of the model writes zeros
    /// there, so a non-zero byte would not survive the round trip.
    pub(crate) fn zeros(&mut self, count: usize, what: &'static str) -> Result<(), Error> {
        let start = self.at;
        let bytes = self.take(count, what)?;
        match bytes.iter().position(|byte| *byte != 0) {
            Some(index) => Err(Error::NonZero {
                what,
                at: start + index,
            }),
            None => Ok(()),
        }
    }

    /// `MtDataReader::readString`'s bytes: up to the NUL, which the cursor passes.
    pub(crate) fn cstring(&mut self, what: &'static str) -> Result<&'a [u8], Error> {
        let rest = self.bytes.get(self.at..).unwrap_or_default();
        let length = rest
            .iter()
            .position(|byte| *byte == 0)
            .ok_or(Error::Truncated { what, at: self.at })?;
        let text = self.take(length, what)?;
        self.at += 1;
        Ok(text)
    }

    /// The end of the file: no byte may follow the last field.
    pub(crate) fn finish(&self) -> Result<(), Error> {
        match self.bytes.len() - self.at {
            0 => Ok(()),
            count => Err(Error::Trailing { at: self.at, count }),
        }
    }
}

/// The writer's side: values appended little-endian.
#[derive(Debug, Default)]
pub(crate) struct Writer {
    pub(crate) bytes: Vec<u8>,
}

impl Writer {
    /// A binrw record, written in `ctx`.
    pub(crate) fn binrw<T>(&mut self, value: &T, ctx: Ctx) -> Result<(), Error>
    where
        T: for<'b> BinWrite<Args<'b> = Ctx>,
    {
        self.bytes.extend(emit_binrw(value, ctx)?);
        Ok(())
    }

    pub(crate) fn u8(&mut self, value: u8) {
        self.bytes.push(value);
    }

    pub(crate) fn u16(&mut self, value: u16) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn u32(&mut self, value: u32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn u64(&mut self, value: u64) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn s32(&mut self, value: i32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn f32(&mut self, value: f32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    /// Consecutive `f32`s.
    pub(crate) fn f32s(&mut self, values: &[f32]) {
        for value in values {
            self.f32(*value);
        }
    }

    pub(crate) fn bool(&mut self, value: bool) {
        self.u8(u8::from(value));
    }

    /// An unsigned pointer-sized word; the PC layout refuses one past 32 bits.
    pub(crate) fn word(
        &mut self,
        value: u64,
        layout: Layout,
        what: &'static str,
    ) -> Result<(), Error> {
        match layout {
            Layout::Pc => self.u32(u32::try_from(value).map_err(|_| Error::Overflow { what })?),
            Layout::Ps4 => self.u64(value),
        }
        Ok(())
    }

    /// A signed pointer-sized word; the PC layout refuses one past 32 bits.
    pub(crate) fn signed_word(
        &mut self,
        value: i64,
        layout: Layout,
        what: &'static str,
    ) -> Result<(), Error> {
        match layout {
            Layout::Pc => {
                let value = i32::try_from(value).map_err(|_| Error::Overflow { what })?;
                self.bytes.extend_from_slice(&value.to_le_bytes());
            }
            Layout::Ps4 => self.bytes.extend_from_slice(&value.to_le_bytes()),
        }
        Ok(())
    }

    /// A u32 in a slot `width` bytes wide, zero-extended.
    pub(crate) fn u32_in(&mut self, value: u32, width: usize) {
        self.u32(value);
        self.zeros(width.saturating_sub(4));
    }

    pub(crate) fn zeros(&mut self, count: usize) {
        self.bytes.resize(self.bytes.len() + count, 0);
    }

    /// A NUL-terminated string; a NUL inside would end it early on the way back, so it is refused.
    pub(crate) fn cstring(&mut self, text: &[u8], what: &'static str) -> Result<(), Error> {
        if text.contains(&0) {
            return Err(Error::Invalid {
                what,
                why: "a string holds a NUL",
            });
        }
        self.bytes.extend_from_slice(text);
        self.bytes.push(0);
        Ok(())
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

/// The field-table type of a `u32` bit field `width` bits wide, as DWARF's declaration spells
/// it (`u32 : 4`); a width past 32 is no `u32` bit field.
pub(crate) const fn u32_bit_field(width: u32) -> &'static str {
    const KINDS: [&str; 32] = [
        "u32 : 1", "u32 : 2", "u32 : 3", "u32 : 4", "u32 : 5", "u32 : 6", "u32 : 7", "u32 : 8",
        "u32 : 9", "u32 : 10", "u32 : 11", "u32 : 12", "u32 : 13", "u32 : 14", "u32 : 15",
        "u32 : 16", "u32 : 17", "u32 : 18", "u32 : 19", "u32 : 20", "u32 : 21", "u32 : 22",
        "u32 : 23", "u32 : 24", "u32 : 25", "u32 : 26", "u32 : 27", "u32 : 28", "u32 : 29",
        "u32 : 30", "u32 : 31", "u32 : 32",
    ];
    match width {
        1..=32 => KINDS[width as usize - 1],
        _ => "u32 bit field",
    }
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
