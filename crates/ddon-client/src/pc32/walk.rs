//! A translation that reads the source image front to back and writes the target side's twin
//! of each part: what a step reads on the source side, it writes on the target side, so one
//! plan drives both directions.

use super::{PS4, Refused, Side, put, slice, u32_at, wide_at, zeros};

pub(super) struct Walk<'a> {
    pub(super) image: &'a [u8],
    pub(super) at: usize,
    pub(super) out: Vec<u8>,
    from: Side,
    to: Side,
}

impl<'a> Walk<'a> {
    pub(super) fn new(image: &'a [u8], from: Side, to: Side) -> Self {
        Self {
            image,
            at: 0,
            out: Vec::with_capacity(image.len() * 2),
            from,
            to,
        }
    }

    /// `len` bytes, the same on both sides.
    pub(super) fn bytes(&mut self, len: usize, what: &'static str) -> Result<(), Refused> {
        self.out
            .extend_from_slice(slice(self.image, self.at, len, what)?);
        self.at += len;
        Ok(())
    }

    /// A pointer-width value, carried zero-extended or narrowed.
    pub(super) fn value(&mut self, what: &'static str) -> Result<(), Refused> {
        let value = self.pointer(what)?;
        put(&mut self.out, value, self.to.width, what)
    }

    /// A pointer-width signed value, carried sign-extended or narrowed: -1 crosses as -1.
    pub(super) fn signed(&mut self, what: &'static str) -> Result<(), Refused> {
        let value = if self.from == PS4 {
            let wide = self.pointer(what)?.cast_signed();
            i32::try_from(wide).map_err(|_| Refused::Overflow(what))?
        } else {
            let value = u32_at(self.image, self.at, what)?;
            self.at += self.from.width;
            value.cast_signed()
        };
        if self.to == PS4 {
            self.out.extend_from_slice(&i64::from(value).to_le_bytes());
        } else {
            self.out.extend_from_slice(&value.to_le_bytes());
        }
        Ok(())
    }

    /// The source side's pointer-width offset at the walk's place, read; [`Self::put_offset`]
    /// writes its twin.
    pub(super) fn offset(&mut self, what: &'static str) -> Result<usize, Refused> {
        usize::try_from(self.pointer(what)?).map_err(|_| Refused::Overflow(what))
    }

    /// The target side's pointer-width offset `value`.
    pub(super) fn put_offset(&mut self, value: usize, what: &'static str) -> Result<(), Refused> {
        put(&mut self.out, crate::wide(value), self.to.width, what)
    }

    /// An offset that must be `source` on this side and is `target` on the other.
    pub(super) fn fixed(
        &mut self,
        source: usize,
        target: usize,
        what: &'static str,
    ) -> Result<(), Refused> {
        if self.offset(what)? != source {
            return Err(Refused::Layout(
                "an offset not where its block's rule puts it",
            ));
        }
        self.put_offset(target, what)
    }

    /// `len` bytes of padding only `side` has.
    pub(super) fn pad(
        &mut self,
        side: Side,
        len: usize,
        what: &'static str,
    ) -> Result<(), Refused> {
        if self.from == side {
            zeros(self.image, self.at, len, what)?;
            self.at += len;
        }
        if self.to == side {
            self.out.resize(self.out.len() + len, 0);
        }
        Ok(())
    }

    /// Zero padding to the next multiple of `align` on each side.
    pub(super) fn align(&mut self, align: usize, what: &'static str) -> Result<(), Refused> {
        let next = self.at.next_multiple_of(align);
        zeros(self.image, self.at, next - self.at, what)?;
        self.at = next;
        self.out.resize(self.out.len().next_multiple_of(align), 0);
        Ok(())
    }

    /// The source's bytes not read yet.
    pub(super) fn rest(&self) -> &'a [u8] {
        self.image.get(self.at..).unwrap_or_default()
    }

    /// The translation, the source's last bytes carried as they are.
    pub(super) fn finish(mut self) -> Vec<u8> {
        self.out.extend_from_slice(self.rest());
        self.out
    }

    fn pointer(&mut self, what: &'static str) -> Result<u64, Refused> {
        let value = wide_at(self.image, self.at, self.from.width, what)?;
        self.at += self.from.width;
        Ok(value)
    }
}
