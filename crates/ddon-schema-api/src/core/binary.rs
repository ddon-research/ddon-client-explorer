//! The binary building blocks of a resource's records, as binrw types: each reads and writes
//! itself and refuses, with its position, a value its write would not give back.

use crate::core::model;
use crate::{BuildRange, ClientBuild, Error, Layout, Platform};
use binrw::{BinRead, BinResult, BinWrite, Endian};
use std::io::{Read, Seek, SeekFrom, Write};

/// What a read or write takes: the client build of the file, whose platform gives the layout
/// its records are in and whose number selects a layout where one version word has several.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ReadContext {
    /// The build the file belongs to.
    pub build: ClientBuild,
}

impl ReadContext {
    /// A file of `build`.
    pub const fn new(build: ClientBuild) -> Self {
        Self { build }
    }

    /// A file in `layout`'s platform, whose build number is not known.
    pub const fn of_layout(layout: Layout) -> Self {
        Self::new(ClientBuild {
            platform: Platform::of(layout),
            number: None,
        })
    }

    /// The layout the file's records are in.
    pub const fn layout(self) -> Layout {
        self.build.layout()
    }

    /// The same build, read in the PC layout: a PS4 file's PC image.
    #[must_use]
    pub const fn as_pc(self) -> Self {
        Self::new(ClientBuild {
            platform: Platform::Pc,
            number: self.build.number,
        })
    }

    /// Whether the build's number lies in `builds`; `false` where the number is not known.
    pub fn build_in(self, builds: BuildRange) -> bool {
        self.build
            .number
            .is_some_and(|number| builds.contains(number))
    }

    /// A pointer's width in bytes in this layout.
    pub const fn pointer_width(self) -> usize {
        self.layout().pointer_width()
    }
}

/// A file in `layout`, its build number not known.
impl From<Layout> for ReadContext {
    fn from(layout: Layout) -> Self {
        Self::of_layout(layout)
    }
}

impl From<&ReadContext> for ReadContext {
    fn from(ctx: &ReadContext) -> Self {
        *ctx
    }
}

/// The stream's position as a byte offset.
pub fn position<S: Seek>(stream: &mut S) -> BinResult<u64> {
    stream.stream_position().map_err(binrw::Error::Io)
}

/// A refusal at `pos`, carried through binrw as a custom error.
pub fn refused(pos: u64, error: Error) -> binrw::Error {
    binrw::Error::Custom {
        pos,
        err: Box::new(error),
    }
}

/// `pos` as a byte offset in an [`Error`].
pub fn at(pos: u64) -> usize {
    usize::try_from(pos).unwrap_or(usize::MAX)
}

/// A fixed little- or big-endian `u32` a file starts with (`'LMT\0'` is `0x00544d4c`): read
/// and refused unless it is `M`, written as `M`.
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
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
        #[model]
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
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
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[serde(transparent)]
pub struct Word(pub u64);

impl BinRead for Word {
    type Args<'a> = ReadContext;

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        ctx: ReadContext,
    ) -> BinResult<Self> {
        Ok(Self(match ctx.layout() {
            Layout::Pc => u32::read_options(reader, endian, ())?.into(),
            Layout::Ps4 => u64::read_options(reader, endian, ())?,
        }))
    }
}

impl BinWrite for Word {
    type Args<'a> = ReadContext;

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        ctx: ReadContext,
    ) -> BinResult<()> {
        match ctx.layout() {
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

/// A signed pointer-width word: an `s32` in a PC file, an `s64` in a PS4 file, carried
/// sign-extended so that -1 crosses as -1. A value past `s32` is refused when written in the PC
/// layout.
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[serde(transparent)]
pub struct SignedWord(pub i64);

impl BinRead for SignedWord {
    type Args<'a> = ReadContext;

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        ctx: ReadContext,
    ) -> BinResult<Self> {
        Ok(Self(match ctx.layout() {
            Layout::Pc => i32::read_options(reader, endian, ())?.into(),
            Layout::Ps4 => i64::read_options(reader, endian, ())?,
        }))
    }
}

impl BinWrite for SignedWord {
    type Args<'a> = ReadContext;

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        ctx: ReadContext,
    ) -> BinResult<()> {
        match ctx.layout() {
            Layout::Pc => {
                let pos = position(writer)?;
                let word = i32::try_from(self.0).map_err(|_| {
                    refused(
                        pos,
                        Error::Overflow {
                            what: "a signed pointer-width word",
                        },
                    )
                })?;
                word.write_options(writer, endian, ())
            }
            Layout::Ps4 => self.0.write_options(writer, endian, ()),
        }
    }
}

/// A field the writer computes (a `#[bw(calc)]`) whose type takes the layout ([`Word`],
/// [`Ps4Zeros`], …): it carries the layout to its write, since binrw passes a computed field no
/// arguments. Read with the layout as its arguments, like `T`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Computed<T> {
    /// The value the writer computed.
    pub value: T,
    /// The layout its write takes.
    pub ctx: ReadContext,
}

impl<T> Computed<T> {
    /// `value`, written in `ctx`'s layout.
    pub const fn new(value: T, ctx: ReadContext) -> Self {
        Self { value, ctx }
    }
}

impl<T: for<'a> BinRead<Args<'a> = ReadContext>> BinRead for Computed<T> {
    type Args<'a> = ReadContext;

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        ctx: ReadContext,
    ) -> BinResult<Self> {
        Ok(Self::new(T::read_options(reader, endian, ctx)?, ctx))
    }
}

impl<T: for<'a> BinWrite<Args<'a> = ReadContext>> BinWrite for Computed<T> {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        self.value.write_options(writer, endian, self.ctx)
    }
}

/// `count` bytes no field holds, refused unless each is zero.
fn read_zeros<R: Read + Seek>(reader: &mut R, count: usize) -> BinResult<()> {
    let pos = position(reader)?;
    let mut bytes = vec![0; count];
    reader.read_exact(&mut bytes).map_err(binrw::Error::Io)?;
    match bytes.iter().position(|byte| *byte != 0) {
        None => Ok(()),
        Some(index) => Err(refused(
            pos,
            Error::NonZero {
                what: "padding",
                at: at(pos).saturating_add(index),
            },
        )),
    }
}

fn write_zeros<W: Write>(writer: &mut W, count: usize) -> BinResult<()> {
    writer.write_all(&vec![0; count]).map_err(binrw::Error::Io)
}

/// `N` bytes of padding the PS4 layout has and the PC layout lacks: on the PS4 read as
/// [`Zeros`] are, on the PC nothing.
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Ps4Zeros<const N: usize>;

impl<const N: usize> BinRead for Ps4Zeros<N> {
    type Args<'a> = ReadContext;

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        ctx: ReadContext,
    ) -> BinResult<Self> {
        if ctx.layout() == Layout::Ps4 {
            Zeros::<N>::read_options(reader, endian, ())?;
        }
        Ok(Self)
    }
}

impl<const N: usize> BinWrite for Ps4Zeros<N> {
    type Args<'a> = ReadContext;

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        ctx: ReadContext,
    ) -> BinResult<()> {
        if ctx.layout() == Layout::Ps4 {
            Zeros::<N>.write_options(writer, endian, ())?;
        }
        Ok(())
    }
}

/// `N` bytes no field holds: read and refused unless each is zero, written as zeros.
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Zeros<const N: usize>;

impl<const N: usize> BinRead for Zeros<N> {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, _: Endian, (): ()) -> BinResult<Self> {
        read_zeros(reader, N).map(|()| Self)
    }
}

impl<const N: usize> BinWrite for Zeros<N> {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(&self, writer: &mut W, _: Endian, (): ()) -> BinResult<()> {
        write_zeros(writer, N)
    }
}

/// `N` bytes no field holds, each the fill byte `B` (MSVC's `0xCD` for memory a writer left
/// unset): read and refused unless each is `B`, written as `B`s.
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Fill<const N: usize, const B: u8>;

impl<const N: usize, const B: u8> BinRead for Fill<N, B> {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, _: Endian, (): ()) -> BinResult<Self> {
        let pos = position(reader)?;
        let mut bytes = [0; N];
        reader.read_exact(&mut bytes).map_err(binrw::Error::Io)?;
        match bytes.iter().position(|byte| *byte != B) {
            None => Ok(Self),
            Some(index) => {
                let at = at(pos).saturating_add(index);
                let found = bytes.get(index).copied().unwrap_or(B);
                Err(refused(
                    pos,
                    Error::Unexpected {
                        what: "fill",
                        at,
                        found: u64::from(found),
                        expected: u64::from(B),
                    },
                ))
            }
        }
    }
}

impl<const N: usize, const B: u8> BinWrite for Fill<N, B> {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(&self, writer: &mut W, _: Endian, (): ()) -> BinResult<()> {
        writer.write_all(&[B; N]).map_err(binrw::Error::Io)
    }
}

/// The zero bytes from the stream's position to the next multiple of `N` from the file's
/// start: read and refused unless each is zero, written as zeros.
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Align<const N: u64>;

/// The bytes from `pos` to the next multiple of `n`.
fn to_multiple(pos: u64, n: u64) -> usize {
    at(pos.next_multiple_of(n.max(1)) - pos)
}

impl<const N: u64> BinRead for Align<N> {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, _: Endian, (): ()) -> BinResult<Self> {
        let pos = position(reader)?;
        read_zeros(reader, to_multiple(pos, N)).map(|()| Self)
    }
}

impl<const N: u64> BinWrite for Align<N> {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(&self, writer: &mut W, _: Endian, (): ()) -> BinResult<()> {
        let pos = position(writer)?;
        write_zeros(writer, to_multiple(pos, N))
    }
}

/// A header's offset to a block, and where the header holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// The offset the header holds.
    pub offset: u64,
    /// The offset's own position in the file.
    pub at: u64,
    /// The offset, as a refusal names it.
    pub what: &'static str,
}

/// Where a block starts: read as no bytes, refused unless the stream is at the offset the
/// header holds for it ([`Place`]); written as no bytes, since the writer computes the
/// header's offsets from the blocks.
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Placed;

impl BinRead for Placed {
    type Args<'a> = Place;

    fn read_options<R: Read + Seek>(reader: &mut R, _: Endian, place: Place) -> BinResult<Self> {
        let pos = position(reader)?;
        if pos == place.offset {
            Ok(Self)
        } else {
            Err(refused(
                place.at,
                Error::Unexpected {
                    what: place.what,
                    at: at(place.at),
                    found: place.offset,
                    expected: pos,
                },
            ))
        }
    }
}

impl BinWrite for Placed {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(&self, _: &mut W, _: Endian, (): ()) -> BinResult<()> {
        Ok(())
    }
}

/// Where a [`RelOffset`]'s data lies, and the field's name in a refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelBounds {
    /// The file's layout.
    pub ctx: ReadContext,
    /// The data's first byte, as a file offset: the file stores an offset from its own start,
    /// the model one from here.
    pub start: u64,
    /// The data's end, as a file offset; `None` for the end of the file.
    pub end: Option<u64>,
    /// The field, as a refusal names it.
    pub what: &'static str,
    /// How the file writes a null pointer.
    pub null: NullOffset,
}

/// How a file writes a [`RelOffset`]'s null pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NullOffset {
    /// 0, the file's start.
    Zero,
    /// -1, pointer-wide.
    MinusOne,
}

impl RelBounds {
    /// The bounds from `start` to `end` of the field `what`, whose null pointer is 0.
    pub const fn new(ctx: ReadContext, start: u64, end: Option<u64>, what: &'static str) -> Self {
        Self {
            ctx,
            start,
            end,
            what,
            null: NullOffset::Zero,
        }
    }

    /// These bounds for a file that writes a null pointer as -1.
    #[must_use]
    pub const fn null_at_minus_one(self) -> Self {
        Self {
            null: NullOffset::MinusOne,
            ..self
        }
    }

    /// The word a null pointer is in the file.
    const fn null_word(self) -> u64 {
        match (self.null, self.ctx.layout()) {
            (NullOffset::Zero, _) => 0,
            (NullOffset::MinusOne, Layout::Pc) => u32::MAX as u64,
            (NullOffset::MinusOne, Layout::Ps4) => u64::MAX,
        }
    }
}

/// An offset into a file's data that the load turns into a pointer: the file stores a
/// pointer-width [`Word`] counting from its own start, 0 for a null pointer; the model holds the
/// offset from the data's start ([`RelBounds::start`]), `None` for a null pointer. One that
/// points before the data or past its end is refused.
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[serde(transparent)]
pub struct RelOffset(pub Option<u32>);

impl BinRead for RelOffset {
    type Args<'a> = RelBounds;

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        bounds: RelBounds,
    ) -> BinResult<Self> {
        let pos = position(reader)?;
        let Word(word) = Word::read_options(reader, endian, bounds.ctx)?;
        if word == bounds.null_word() {
            return Ok(Self(None));
        }
        let end = match bounds.end {
            Some(end) => end,
            None => stream_end(reader)?,
        };
        let outside = Error::Invalid {
            what: bounds.what,
            why: "it does not point into the data after the tables",
        };
        if word < bounds.start || word > end {
            return Err(refused(pos, outside));
        }
        let relative = u32::try_from(word - bounds.start)
            .map_err(|_| refused(pos, Error::Overflow { what: bounds.what }))?;
        Ok(Self(Some(relative)))
    }
}

impl BinWrite for RelOffset {
    type Args<'a> = RelBounds;

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        bounds: RelBounds,
    ) -> BinResult<()> {
        let pos = position(writer)?;
        let Some(relative) = self.0 else {
            return Word(bounds.null_word()).write_options(writer, endian, bounds.ctx);
        };
        let at = bounds.start.saturating_add(relative.into());
        if bounds.end.is_some_and(|end| at > end) {
            return Err(refused(
                pos,
                Error::Invalid {
                    what: bounds.what,
                    why: "it points past the data",
                },
            ));
        }
        if at == bounds.null_word() {
            return Err(refused(
                pos,
                Error::Invalid {
                    what: bounds.what,
                    why: match bounds.null {
                        NullOffset::Zero => {
                            "offset 0 is the file's start, which the file writes as a null pointer"
                        }
                        NullOffset::MinusOne => "it is -1, which the file writes as a null pointer",
                    },
                },
            ));
        }
        Word(at).write_options(writer, endian, bounds.ctx)
    }
}

/// The stream's length, its position left where it was.
pub fn stream_end<S: Seek>(stream: &mut S) -> BinResult<u64> {
    let here = position(stream)?;
    let end = stream.seek(SeekFrom::End(0)).map_err(binrw::Error::Io)?;
    stream
        .seek(SeekFrom::Start(here))
        .map_err(binrw::Error::Io)?;
    Ok(end)
}

/// `len` as a count field of type `T` (a `#[bw(try_calc)]`, which carries the error with its
/// position), refused as an overflow of `what` when `T` cannot hold it.
pub fn count<T: TryFrom<usize>>(len: usize, what: &'static str) -> Result<T, Error> {
    T::try_from(len).map_err(|_| Error::Overflow { what })
}

/// A bit field of a value: a field `#[field(bits)]` word's part, as a `#[br(calc)]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bits {
    /// The field's name.
    pub name: &'static str,
    /// Its value.
    pub value: u32,
    /// Its width in bits.
    pub width: u32,
}

/// The word of `fields` packed from the lowest bit up (a `#[bw(try_calc)]`), refused as an
/// overflow of the first field whose value does not fit its width or the word.
pub fn pack_bits(fields: &[Bits]) -> Result<u32, Error> {
    let mut word = 0u32;
    let mut shift = 0u32;
    for field in fields {
        let fits = field.value.checked_shr(field.width).unwrap_or(0) == 0;
        if !fits || shift.saturating_add(field.width) > 32 {
            return Err(Error::Overflow { what: field.name });
        }
        word |= field.value.checked_shl(shift).unwrap_or(0);
        shift += field.width;
    }
    Ok(word)
}

/// The bit field of `word` `width` bits wide from bit `shift` (a `#[br(calc)]`); every field a
/// word holds fits the type its model gives it, which is at least `width` bits wide.
pub fn bit_field<T: TryFrom<u32> + Default>(word: u32, shift: u32, width: u32) -> T {
    let mask = 1u32.checked_shl(width).map_or(u32::MAX, |bit| bit - 1);
    T::try_from(word.checked_shr(shift).unwrap_or(0) & mask).unwrap_or_default()
}

/// Every byte to the end of the file: a version with no cited layout yet, kept as it is so the
/// file still writes back byte for byte.
#[model]
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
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
