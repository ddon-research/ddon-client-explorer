//! The binary building blocks of a resource's records, as binrw types: each reads and writes
//! itself and refuses, with its position, a value its write would not give back.

use crate::{Error, Layout};
use binrw::{BinRead, BinResult, BinWrite, Endian};
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, Write};

/// What a record's read and write take: the client layout of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ctx {
    pub layout: Layout,
}

impl Ctx {
    pub const fn new(layout: Layout) -> Self {
        Self { layout }
    }

    /// A pointer's width in bytes in this layout.
    pub const fn pointer_width(self) -> usize {
        self.layout.pointer_width()
    }
}

/// The stream's position as a byte offset.
fn position<S: Seek>(stream: &mut S) -> BinResult<u64> {
    stream.stream_position().map_err(binrw::Error::Io)
}

/// A refusal at `pos`, carried through binrw as a custom error.
fn refused(pos: u64, error: Error) -> binrw::Error {
    binrw::Error::Custom {
        pos,
        err: Box::new(error),
    }
}

/// `pos` as a byte offset in an [`Error`].
fn at(pos: u64) -> usize {
    usize::try_from(pos).unwrap_or(usize::MAX)
}

/// A fixed little- or big-endian `u32` a file starts with (`'LMT\0'` is `0x00544d4c`): read
/// and refused unless it is `M`, written as `M`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Magic<const M: u32>;

impl<const M: u32> BinRead for Magic<M> {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, (): ()) -> BinResult<Self> {
        let pos = position(reader)?;
        let found = u32::read_options(reader, endian, ())?;
        if found == M {
            Ok(Self)
        } else {
            Err(refused(
                pos,
                Error::Unexpected {
                    what: "magic",
                    at: at(pos),
                    found: found.into(),
                    expected: M.into(),
                },
            ))
        }
    }
}

impl<const M: u32> BinWrite for Magic<M> {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        M.write_options(writer, endian, ())
    }
}

macro_rules! version {
    ($name:ident, $int:ty, $doc:literal) => {
        #[doc = $doc]
        ///
        /// A resource whose files hold several versions makes each one a variant that starts
        /// with its own version, and a raw variant last for a version with no layout yet: a
        /// mismatch here moves the read on to the next variant.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub struct $name<const V: $int>;

        impl<const V: $int> BinRead for $name<V> {
            type Args<'a> = ();

            fn read_options<R: Read + Seek>(
                reader: &mut R,
                endian: Endian,
                (): (),
            ) -> BinResult<Self> {
                let pos = position(reader)?;
                let found = <$int>::read_options(reader, endian, ())?;
                if found == V {
                    Ok(Self)
                } else {
                    Err(refused(
                        pos,
                        Error::Unexpected {
                            what: "version",
                            at: at(pos),
                            found: found.into(),
                            expected: V.into(),
                        },
                    ))
                }
            }
        }

        impl<const V: $int> BinWrite for $name<V> {
            type Args<'a> = ();

            fn write_options<W: Write + Seek>(
                &self,
                writer: &mut W,
                endian: Endian,
                (): (),
            ) -> BinResult<()> {
                V.write_options(writer, endian, ())
            }
        }
    };
}

version!(
    Version16,
    u16,
    "A version stored as a `u16`: read and refused unless it is `V`, written as `V`."
);
version!(
    Version32,
    u32,
    "A version stored as a `u32`: read and refused unless it is `V`, written as `V`."
);

/// A pointer-width word: a `u32` in a PC file, a `u64` in a PS4 file. A value past `u32` is
/// refused when written in the PC layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Word(pub u64);

impl BinRead for Word {
    type Args<'a> = Ctx;

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, ctx: Ctx) -> BinResult<Self> {
        Ok(Self(match ctx.layout {
            Layout::Pc => u32::read_options(reader, endian, ())?.into(),
            Layout::Ps4 => u64::read_options(reader, endian, ())?,
        }))
    }
}

impl BinWrite for Word {
    type Args<'a> = Ctx;

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        ctx: Ctx,
    ) -> BinResult<()> {
        match ctx.layout {
            Layout::Pc => {
                let pos = position(writer)?;
                let word = u32::try_from(self.0).map_err(|_| {
                    refused(
                        pos,
                        Error::Overflow {
                            what: "a pointer-width word",
                        },
                    )
                })?;
                word.write_options(writer, endian, ())
            }
            Layout::Ps4 => self.0.write_options(writer, endian, ()),
        }
    }
}

/// `N` bytes no field holds: read and refused unless each is zero, written as zeros.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Zeros<const N: usize>;

impl<const N: usize> BinRead for Zeros<N> {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, _: Endian, (): ()) -> BinResult<Self> {
        let pos = position(reader)?;
        let mut bytes = [0; N];
        reader.read_exact(&mut bytes).map_err(binrw::Error::Io)?;
        match bytes.iter().position(|byte| *byte != 0) {
            None => Ok(Self),
            Some(index) => Err(refused(
                pos,
                Error::NonZero {
                    what: "padding",
                    at: at(pos).saturating_add(index),
                },
            )),
        }
    }
}

impl<const N: usize> BinWrite for Zeros<N> {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(&self, writer: &mut W, _: Endian, (): ()) -> BinResult<()> {
        writer.write_all(&[0; N]).map_err(binrw::Error::Io)
    }
}

/// An offset the load relocates: a pointer-width [`Word`] holding a byte offset from the
/// file's start, which the load adds the file's address to; 0 is a null pointer, `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RelOffset(pub Option<u64>);

impl BinRead for RelOffset {
    type Args<'a> = Ctx;

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, ctx: Ctx) -> BinResult<Self> {
        let Word(word) = Word::read_options(reader, endian, ctx)?;
        Ok(Self((word != 0).then_some(word)))
    }
}

impl BinWrite for RelOffset {
    type Args<'a> = Ctx;

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        ctx: Ctx,
    ) -> BinResult<()> {
        let pos = position(writer)?;
        if self.0 == Some(0) {
            return Err(refused(
                pos,
                Error::Invalid {
                    what: "a relocated offset",
                    why: "offset 0 is the file's start, which the file writes as a null pointer",
                },
            ));
        }
        Word(self.0.unwrap_or(0)).write_options(writer, endian, ctx)
    }
}

/// Every byte to the end of the file: a version with no cited layout yet, kept as it is so the
/// file still writes back byte for byte.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Rest(#[serde(with = "crate::bytes")] pub Vec<u8>);

impl BinRead for Rest {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, _: Endian, (): ()) -> BinResult<Self> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).map_err(binrw::Error::Io)?;
        Ok(Self(bytes))
    }
}

impl BinWrite for Rest {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(&self, writer: &mut W, _: Endian, (): ()) -> BinResult<()> {
        writer.write_all(&self.0).map_err(binrw::Error::Io)
    }
}
