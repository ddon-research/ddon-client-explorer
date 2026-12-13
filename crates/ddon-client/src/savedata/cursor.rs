//! Little-endian reads over a save file's bytes, each failing with the field it was in.

use super::SaveError;

/// A place in a byte slice.
pub(crate) struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    /// The bytes not read yet.
    pub(crate) fn rest(&self) -> &'a [u8] {
        self.bytes.get(self.at..).unwrap_or_default()
    }

    pub(crate) fn bytes(&mut self, len: usize, what: &'static str) -> Result<&'a [u8], SaveError> {
        let end = self.at.checked_add(len);
        let slice = end.and_then(|end| self.bytes.get(self.at..end));
        match slice {
            Some(slice) => {
                self.at += len;
                Ok(slice)
            }
            None => Err(SaveError::Truncated {
                what,
                at: self.at,
                len: self.bytes.len(),
            }),
        }
    }

    pub(crate) fn array<const N: usize>(
        &mut self,
        what: &'static str,
    ) -> Result<[u8; N], SaveError> {
        let mut out = [0_u8; N];
        out.copy_from_slice(self.bytes(N, what)?);
        Ok(out)
    }

    pub(crate) fn u8(&mut self, what: &'static str) -> Result<u8, SaveError> {
        Ok(self.array::<1>(what)?[0])
    }

    pub(crate) fn u16(&mut self, what: &'static str) -> Result<u16, SaveError> {
        Ok(u16::from_le_bytes(self.array(what)?))
    }

    pub(crate) fn u32(&mut self, what: &'static str) -> Result<u32, SaveError> {
        Ok(u32::from_le_bytes(self.array(what)?))
    }

    pub(crate) fn i32(&mut self, what: &'static str) -> Result<i32, SaveError> {
        Ok(i32::from_le_bytes(self.array(what)?))
    }

    pub(crate) fn i64(&mut self, what: &'static str) -> Result<i64, SaveError> {
        Ok(i64::from_le_bytes(self.array(what)?))
    }

    pub(crate) fn u64(&mut self, what: &'static str) -> Result<u64, SaveError> {
        Ok(u64::from_le_bytes(self.array(what)?))
    }

    pub(crate) fn f32(&mut self, what: &'static str) -> Result<f32, SaveError> {
        Ok(f32::from_le_bytes(self.array(what)?))
    }

    /// A string written with its terminating zero.
    pub(crate) fn c_string(&mut self, what: &'static str) -> Result<String, SaveError> {
        let rest = self.rest();
        let len = rest
            .iter()
            .position(|&byte| byte == 0)
            .ok_or(SaveError::Truncated {
                what,
                at: self.at,
                len: self.bytes.len(),
            })?;
        let text = self.bytes(len + 1, what)?;
        Ok(text_of(text))
    }
}

/// A size field as a length.
pub(crate) fn size(value: u32, what: &'static str) -> Result<usize, SaveError> {
    usize::try_from(value).map_err(|_| SaveError::Size {
        what,
        value: u64::from(value),
    })
}

/// The text of a zero-padded character array: the bytes before the first zero, as UTF-8 with
/// any invalid sequence replaced.
pub(crate) fn text_of(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(bytes.get(..end).unwrap_or_default()).into_owned()
}
