//! A class's crossing between its PC and PS4 files: the two translations between its whole PC
//! and PS4 images, each failing closed with a [`Refused`].

use crate::{Error, Layout};

/// Why a translation refuses an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// Not this format.
    NotFormat(&'static str),
    /// The named part runs past the image's end.
    Truncated(&'static str),
    /// The layout does not hold.
    Layout(&'static str),
    /// The byte, which the translation drops, is not zero.
    NonZero(usize),
    /// The named value does not fit the target's width.
    Overflow(&'static str),
}

impl From<Refused> for Error {
    fn from(refused: Refused) -> Self {
        match refused {
            Refused::NotFormat(why) | Refused::Layout(why) => Self::Invalid {
                what: "the PS4 translation",
                why,
            },
            Refused::Truncated(what) => Self::Invalid {
                what,
                why: "it runs past the image's end",
            },
            Refused::NonZero(at) => Self::NonZero {
                what: "a byte the PS4 translation drops",
                at,
            },
            Refused::Overflow(what) => Self::Overflow { what },
        }
    }
}

/// The refusal of a PS4 file whose PC image does not widen back to it.
pub const NOT_NARROWED: Error = Error::Invalid {
    what: "the PS4 file",
    why: "its PC image does not widen back to it byte for byte",
};

/// A class's two translations, between its whole PC and PS4 images.
pub struct Crossing {
    /// The whole PC image widened to the PS4 layout.
    pub to_ps4: fn(&[u8]) -> Result<Vec<u8>, Refused>,
    /// The whole PS4 image narrowed to the PC layout.
    pub to_pc: fn(&[u8]) -> Result<Vec<u8>, Refused>,
}

impl std::fmt::Debug for Crossing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Crossing")
    }
}

impl Crossing {
    /// The model `read_pc` reads from `bytes` in `layout`: a PS4 file through its PC image,
    /// which must widen back to it byte for byte.
    pub fn read<T>(
        &self,
        bytes: &[u8],
        layout: Layout,
        read_pc: impl FnOnce(&[u8]) -> Result<T, Error>,
    ) -> Result<T, Error> {
        match layout {
            Layout::Pc => read_pc(bytes),
            Layout::Ps4 => {
                let pc = (self.to_pc)(bytes)?;
                if (self.to_ps4)(&pc)? != bytes {
                    return Err(NOT_NARROWED);
                }
                read_pc(&pc)
            }
        }
    }

    /// The PC image `pc` in `layout`.
    pub fn write(&self, pc: Vec<u8>, layout: Layout) -> Result<Vec<u8>, Error> {
        match layout {
            Layout::Pc => Ok(pc),
            Layout::Ps4 => Ok((self.to_ps4)(&pc)?),
        }
    }
}
