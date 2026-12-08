//! The parameter buffer of the effect families (`rEffect2D`, `rEffectList`): a head, an index
//! of typed offsets, then the records the index names, each followed by the blocks its own
//! offsets name.
//!
//! An index word is `type:8 | offset:24` (`E2D_INDEX`, `EFL_INDEX`): a record's type code and
//! its offset from the buffer's start, zero for a record that is absent. A record's blocks
//! (`nEffect::KEYFRAME_INDEX` and its keys, and the parameter structs a record names by
//! offset) are found by offsets from the record's start, zero for a block that is absent; each
//! block fills a whole number of 16-byte lines, its last line padded with zeros.
//!
//! The writer lays the records out in the order its family states and the blocks of a record in
//! the order of the offsets that name them, and computes every offset from that order
//! ([`place`]). The reader checks each offset against that order and refuses one that differs,
//! so a buffer that reads writes back byte for byte.
//!
//! The keyframe types are `nEffect`'s (`nEffect.h`): a [`Keyframes`] block holds the
//! `KEYFRAME_INDEX` word and `KeyframeNum` keys, each key a `KEYFRAME_COMMON::Frame` and the
//! parameter of the evaluator that reads the block: `nEffect::calcKeyframeU32` reads
//! [`U32Key`]s (`KEYFRAME_U32`, 8 bytes), `calcKeyframeF32` [`F32Key`]s (`KEYFRAME_F32`, 12),
//! `calcKeyframeColor` [`ColorKey`]s (`KEYFRAME_COLOR`, 12), `calcKeyframeVector2`
//! [`Vector2Key`]s (`KEYFRAME_VECTOR2`, 20) and `calcKeyframeVector3` [`Vector3Key`]s
//! (`KEYFRAME_VECTOR3`, 28).

use crate::Error;
use crate::core::model;
use crate::core::{FieldType, ReadContext, at, position, refused};
use crate::tbl2::types::{Array, F32};
use binrw::{BinRead, BinResult, BinWrite, Endian, binrw};
use std::io::{Read, Seek, Write};

/// The line a block fills a whole number of.
pub const LINE: usize = 16;

/// The bits of an index word's offset.
const OFFSET_BITS: u32 = 24;

/// A bit field's value from the low bits of `rest`, which then drops them.
pub fn take<T: TryFrom<u32> + Default>(rest: &mut u32, width: u32) -> T {
    let mask = 1u32.checked_shl(width).map_or(u32::MAX, |bit| bit - 1);
    let value = *rest & mask;
    *rest = rest.checked_shr(width).unwrap_or(0);
    T::try_from(value).unwrap_or_default()
}

/// A struct of bit fields that fill one little-endian `u32` from its lowest bit up, each field
/// read and written as an integer of its own.
macro_rules! bit_word {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident {
            $( $(#[$field_meta:meta])* $field:ident : $ty:ty = $width:literal, )+
        }
    ) => {
        $(#[$meta])*
        #[$crate::core::model]
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        $vis struct $name {
            $( $(#[$field_meta])* pub $field: $ty, )+
        }

        impl $name {
            /// The fields of `word`.
            pub fn from_word(word: u32) -> Self {
                let mut rest = word;
                Self { $( $field: $crate::effect_buffer::take(&mut rest, $width), )+ }
            }

            /// The word of the fields, refused as an overflow of a field past its width.
            pub fn to_word(&self) -> Result<u32, $crate::Error> {
                $crate::core::pack_bits(&[
                    $( $crate::core::Bits {
                        name: stringify!($field),
                        value: u32::from(self.$field),
                        width: $width,
                    }, )+
                ])
            }
        }

        impl binrw::BinRead for $name {
            type Args<'a> = ();

            fn read_options<R: std::io::Read + std::io::Seek>(
                reader: &mut R,
                endian: binrw::Endian,
                (): (),
            ) -> binrw::BinResult<Self> {
                u32::read_options(reader, endian, ()).map(Self::from_word)
            }
        }

        impl binrw::BinWrite for $name {
            type Args<'a> = ();

            fn write_options<W: std::io::Write + std::io::Seek>(
                &self,
                writer: &mut W,
                endian: binrw::Endian,
                (): (),
            ) -> binrw::BinResult<()> {
                let pos = $crate::core::position(writer)?;
                self.to_word()
                    .map_err(|error| $crate::core::refused(pos, error))?
                    .write_options(writer, endian, ())
            }
        }
    };
}

pub(crate) use bit_word;

bit_word! {
    /// `MtColor`: a colour, a byte a channel.
    pub struct Color {
        /// `r`.
        r: u8 = 8,
        /// `g`.
        g: u8 = 8,
        /// `b`.
        b: u8 = 8,
        /// `a`.
        a: u8 = 8,
    }
}

/// `MtRange`: a value `s` and the random range `r` added to it.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Range {
    /// `s`.
    pub s: i32,
    /// `r`.
    pub r: u32,
}

bit_word! {
    /// `MtRangeU16`: a value `s` and the random range `r` added to it.
    pub struct RangeU16 {
        /// `s`.
        s: u16 = 16,
        /// `r`.
        r: u16 = 16,
    }
}

/// `MtRangeF`: a value `s` and the random range `r` added to it.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RangeF {
    /// `s`.
    pub s: F32,
    /// `r`.
    pub r: F32,
}

/// `MtPoint`: a point in whole units.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    /// `x`.
    pub x: i32,
    /// `y`.
    pub y: i32,
}

/// An index word, `type:8 | offset:24`: a record's type code and its offset from the buffer's
/// start, zero when the record is absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypedOffset {
    /// The record's type code.
    pub type_code: u8,
    /// The record's offset.
    pub offset: u32,
}

impl TypedOffset {
    /// The type code and offset of `word`.
    pub fn from_word(word: u32) -> Self {
        let mut rest = word;
        let type_code = take(&mut rest, 8);
        Self {
            type_code,
            offset: rest,
        }
    }

    /// The word, refused as an overflow of an offset past 24 bits.
    pub fn to_word(self) -> Result<u32, Error> {
        if self.offset >> OFFSET_BITS != 0 {
            return Err(Error::Overflow {
                what: "an index offset",
            });
        }
        Ok(u32::from(self.type_code) | self.offset << 8)
    }
}

/// A block's width with its padding: the next whole line.
pub fn padded(width: usize) -> usize {
    width.div_ceil(LINE) * LINE
}

/// The offsets of blocks or records of `widths` laid out in order from `start`, each padded
/// to whole lines: zero for an absent one.
pub fn place(start: usize, widths: &[Option<usize>]) -> Result<Vec<u32>, Error> {
    let mut next = start;
    widths
        .iter()
        .map(|width| {
            let Some(width) = width else {
                return Ok(0);
            };
            let offset = u32::try_from(next).map_err(|_| Error::Overflow { what: "an offset" })?;
            next = next
                .checked_add(padded(*width))
                .ok_or(Error::Overflow { what: "an offset" })?;
            Ok(offset)
        })
        .collect()
}

/// The width of blocks of `widths` laid out in order, each padded to whole lines.
pub fn blocks_width(widths: &[Option<usize>]) -> usize {
    widths.iter().flatten().map(|width| padded(*width)).sum()
}

/// The offset at `n` of [`place`]'s offsets.
pub fn nth(offsets: &[u32], n: usize) -> Result<u32, Error> {
    offsets.get(n).copied().ok_or(Error::Invalid {
        what: "a record's offsets",
        why: "it has fewer blocks than the offset's place",
    })
}

/// A block a record names by offset, with its width before padding.
pub trait Block {
    /// The block's width before its padding.
    fn width(&self) -> usize;
}

/// A block's width, `None` when it is absent.
pub fn width_of<T: Block>(block: Option<&T>) -> Option<usize> {
    block.map(Block::width)
}

/// [`read_block`] as a field's `parse_with`, where the block is named.
pub fn parse_block<T, R>(reader: &mut R, endian: Endian, named: Named) -> BinResult<Option<T>>
where
    T: Block + for<'a> BinRead<Args<'a> = ()>,
    R: Read + Seek,
{
    read_block_with(reader, endian, named, ())
}

/// [`write_block`] as a field's `write_with`.
pub fn put_block<T, W>(block: &Option<T>, writer: &mut W, endian: Endian, (): ()) -> BinResult<()>
where
    T: Block + for<'a> BinWrite<Args<'a> = ()>,
    W: Write + Seek,
{
    write_block(block.as_ref(), writer, endian)
}

/// The block `offset` names from the record at `record`, `None` for an offset of zero; the
/// block must start where the reader is, and its padding must be zeros.
pub fn read_block<T, R>(
    reader: &mut R,
    endian: Endian,
    record: u64,
    offset: u32,
    what: &'static str,
) -> BinResult<Option<T>>
where
    T: Block + for<'a> BinRead<Args<'a> = ()>,
    R: Read + Seek,
{
    read_block_with(
        reader,
        endian,
        Named {
            record,
            offset,
            what,
        },
        (),
    )
}

/// Where a block is named: its record's start, the offset that names it and the offset's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Named {
    /// The record's start in the stream.
    pub record: u64,
    /// The offset from the record's start, zero for an absent block.
    pub offset: u32,
    /// The offset's name.
    pub what: &'static str,
}

/// [`read_block`] of a block that reads with `args`.
pub fn read_block_with<T, R>(
    reader: &mut R,
    endian: Endian,
    Named {
        record,
        offset,
        what,
    }: Named,
    args: T::Args<'_>,
) -> BinResult<Option<T>>
where
    T: Block + BinRead,
    R: Read + Seek,
{
    if offset == 0 {
        return Ok(None);
    }
    let pos = position(reader)?;
    let expected = pos.saturating_sub(record);
    if u64::from(offset) != expected {
        return Err(refused(
            pos,
            Error::Unexpected {
                what,
                at: at(pos),
                found: offset.into(),
                expected,
            },
        ));
    }
    let block = T::read_options(reader, endian, args)?;
    read_padding(reader, block.width(), what)?;
    Ok(Some(block))
}

/// The zeros after a block of `width` bytes up to its line's end.
pub fn read_padding<R: Read + Seek>(
    reader: &mut R,
    width: usize,
    what: &'static str,
) -> BinResult<()> {
    let pos = position(reader)?;
    let mut padding = vec![0u8; padded(width) - width];
    reader.read_exact(&mut padding).map_err(binrw::Error::Io)?;
    if let Some(index) = padding.iter().position(|byte| *byte != 0) {
        let at_byte = pos + crate::wide(index);
        return Err(refused(
            at_byte,
            Error::Unexpected {
                what,
                at: at(at_byte),
                found: padding[index].into(),
                expected: 0,
            },
        ));
    }
    Ok(())
}

/// `block` and its padding, nothing for `None`.
pub fn write_block<T, W>(block: Option<&T>, writer: &mut W, endian: Endian) -> BinResult<()>
where
    T: Block + for<'a> BinWrite<Args<'a> = ()>,
    W: Write + Seek,
{
    write_block_with(block, writer, endian, ())
}

/// [`write_block`] of a block that writes with `args`.
pub fn write_block_with<T, W>(
    block: Option<&T>,
    writer: &mut W,
    endian: Endian,
    args: T::Args<'_>,
) -> BinResult<()>
where
    T: Block + BinWrite,
    W: Write + Seek,
{
    let Some(block) = block else {
        return Ok(());
    };
    block.write_options(writer, endian, args)?;
    let width = block.width();
    writer
        .write_all(&vec![0u8; padded(width) - width])
        .map_err(binrw::Error::Io)
}

/// A key of a keyframe block: its width and its parameter.
pub trait Key: Sized {
    /// The key's width, `KEYFRAME_COMMON` with the parameter.
    const WIDTH: usize;
}

/// `nEffect::KEYFRAME_U32`: a key of `calcKeyframeU32`.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct U32Key {
    /// `Frame`.
    pub frame: u32,
    /// `Param`.
    pub param: RangeU16,
}

/// `nEffect::KEYFRAME_F32`: a key of `calcKeyframeF32`.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct F32Key {
    /// `Frame`.
    pub frame: u32,
    /// `Param`.
    pub param: RangeF,
}

/// `nEffect::KEYFRAME_COLOR`: a key of `calcKeyframeColor`, a colour and the colour its
/// random rate blends to.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ColorKey {
    /// `Frame`.
    pub frame: u32,
    /// `Param`.
    pub param: Array<Color, 2>,
}

/// `nEffect::KEYFRAME_VECTOR2`: a key of `calcKeyframeVector2`.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector2Key {
    /// `Frame`.
    pub frame: u32,
    /// `Param`.
    pub param: Array<RangeF, 2>,
}

/// `nEffect::KEYFRAME_VECTOR3`: a key of `calcKeyframeVector3`.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector3Key {
    /// `Frame`.
    pub frame: u32,
    /// `Param`.
    pub param: Array<RangeF, 3>,
}

/// `nEffect::KEYFRAME_VECTOR3` with fixed-point angles: a key of `calcKeyframeFixAngleVector3`.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FixAngleVector3Key {
    /// `Frame`.
    pub frame: u32,
    /// `Param`.
    pub param: Array<Range, 3>,
}

impl Key for U32Key {
    const WIDTH: usize = 8;
}

impl Key for F32Key {
    const WIDTH: usize = 12;
}

impl Key for ColorKey {
    const WIDTH: usize = 12;
}

impl Key for Vector2Key {
    const WIDTH: usize = 20;
}

impl Key for Vector3Key {
    const WIDTH: usize = 28;
}

impl Key for FixAngleVector3Key {
    const WIDTH: usize = 28;
}

bit_word! {
    /// `nEffect::KEYFRAME_INDEX` after `KeyframeNum`, which the writer computes from the keys.
    pub struct KeyframeFlags {
        /// `FixAngleFlag`.
        fix_angle_flag: u8 = 1,
        /// `SingleParamFlag`: a colour key's second colour is not read.
        single_param_flag: u8 = 1,
        /// `Reserved0601`.
        reserved_0601: u8 = 6,
        /// `Reserved0802`.
        reserved_0802: u8 = 8,
        /// `RefType`: the timer the keys' frames count.
        ref_type: u8 = 3,
        /// `InpType`: linear, Hermite, spline or stepped between keys.
        inp_type: u8 = 3,
        /// `LoopFlag`.
        loop_flag: u8 = 1,
        /// `InitOnlyFlag`.
        init_only_flag: u8 = 1,
    }
}

/// A keyframe block: `nEffect::KEYFRAME_INDEX` and its `KeyframeNum` keys.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keyframes<K> {
    /// The index's fields after `KeyframeNum`.
    pub flags: KeyframeFlags,
    /// The keys, `KeyframeNum` of them.
    pub keys: Vec<K>,
}

/// The bits of `KeyframeNum`.
const KEYFRAME_NUM_BITS: u32 = 8;

impl<K: Key> Block for Keyframes<K> {
    fn width(&self) -> usize {
        4 + K::WIDTH * self.keys.len()
    }
}

impl<K> BinRead for Keyframes<K>
where
    K: for<'a> BinRead<Args<'a> = ()>,
{
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, (): ()) -> BinResult<Self> {
        let mut rest = u32::read_options(reader, endian, ())?;
        let num: usize = take(&mut rest, KEYFRAME_NUM_BITS);
        let keys = (0..num)
            .map(|_| K::read_options(reader, endian, ()))
            .collect::<BinResult<Vec<K>>>()?;
        Ok(Self {
            flags: KeyframeFlags::from_word(rest),
            keys,
        })
    }
}

impl<K> BinWrite for Keyframes<K>
where
    K: for<'a> BinWrite<Args<'a> = ()>,
{
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        let pos = position(writer)?;
        let fail = |error: Error| refused(pos, error);
        let num: u8 = crate::core::count(self.keys.len(), "KeyframeNum").map_err(fail)?;
        let flags = self.flags.to_word().map_err(fail)?;
        let word = flags
            .checked_shl(KEYFRAME_NUM_BITS)
            .filter(|word| word >> KEYFRAME_NUM_BITS == flags)
            .ok_or_else(|| {
                fail(Error::Overflow {
                    what: "KEYFRAME_INDEX",
                })
            })?;
        (word | u32::from(num)).write_options(writer, endian, ())?;
        self.keys
            .iter()
            .try_for_each(|key| key.write_options(writer, endian, ()))
    }
}

/// `nEffect::SimpleCurve`: a curve through four points.
#[binrw]
#[brw(little)]
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SimpleCurve {
    /// `mX`: the inner points' x.
    pub x: Array<F32, 3>,
    /// `mLoopFlag`.
    pub loop_flag: u32,
    /// `mY`.
    pub y: Array<F32, 4>,
}

/// `MT_CHAR[64]`: a path to its NUL, the bytes after it zeros.
#[model]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[serde(transparent)]
pub struct Path64(pub crate::Text);

/// A path's width.
const PATH: usize = 64;

impl BinRead for Path64 {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, (): ()) -> BinResult<Self> {
        let pos = position(reader)?;
        let bytes = <[u8; PATH]>::read_options(reader, endian, ())?;
        let length = bytes.iter().position(|byte| *byte == 0).ok_or_else(|| {
            refused(
                pos,
                Error::Invalid {
                    what: "a path",
                    why: "it has no NUL in its 64 bytes",
                },
            )
        })?;
        if let Some(index) = bytes[length..].iter().position(|byte| *byte != 0) {
            let at_byte = pos + crate::wide(length + index);
            return Err(refused(
                at_byte,
                Error::Unexpected {
                    what: "a path's bytes after its NUL",
                    at: at(at_byte),
                    found: bytes[length + index].into(),
                    expected: 0,
                },
            ));
        }
        Ok(Self(crate::Text::from(&bytes[..length])))
    }
}

impl BinWrite for Path64 {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(&self, writer: &mut W, _: Endian, (): ()) -> BinResult<()> {
        let pos = position(writer)?;
        let text = self.0.as_bytes();
        if text.len() >= PATH || text.contains(&0) {
            return Err(refused(
                pos,
                Error::Invalid {
                    what: "a path",
                    why: "it does not fit 63 bytes without a NUL",
                },
            ));
        }
        let mut bytes = [0u8; PATH];
        bytes[..text.len()].copy_from_slice(text);
        writer.write_all(&bytes).map_err(binrw::Error::Io)
    }
}

impl FieldType for Path64 {
    fn kind(_: ReadContext) -> &'static str {
        "char[64]"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(PATH)
    }
}
