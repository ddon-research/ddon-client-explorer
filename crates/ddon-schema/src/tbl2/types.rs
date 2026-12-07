//! The values an rTbl2 record's reads take, as binrw types: `MtDataReader`'s and
//! `nDDOIO::readData`'s forms, each refusing what its write would not give back.

use crate::core::model;
use crate::core::{FieldTable, FieldType, ReadContext, position, refused, stream_end};
use crate::{Error, FieldRow, Layout, Text};
use binrw::{BinRead, BinResult, BinWrite, Endian};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{self, Deserializer, SeqAccess, Visitor};
use serde::ser::{SerializeTuple, Serializer};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fmt;
use std::io::{Read, Seek, Write};
use std::marker::PhantomData;

/// `pos` as a byte offset in an [`Error`].
fn at(pos: u64) -> usize {
    usize::try_from(pos).unwrap_or(usize::MAX)
}

/// Whether `count` items of at least `width` bytes each fit in the rest of the stream.
fn fits<S: Seek>(stream: &mut S, count: u32, width: u64) -> BinResult<bool> {
    let here = position(stream)?;
    let room = stream_end(stream)?.saturating_sub(here);
    Ok(u64::from(count).saturating_mul(width) <= room)
}

/// A `u32` count of items at least `width` bytes each, refused as truncated when the rest of
/// the stream could not hold them.
fn counted<R: Read + Seek>(
    reader: &mut R,
    endian: Endian,
    width: u64,
    what: &'static str,
) -> BinResult<u32> {
    let pos = position(reader)?;
    let count = u32::read_options(reader, endian, ())?;
    if fits(reader, count, width)? {
        Ok(count)
    } else {
        Err(refused(pos, Error::Truncated { what, at: at(pos) }))
    }
}

/// `len` as the `u32` count the format stores.
fn count32(len: usize, pos: u64, what: &'static str) -> BinResult<u32> {
    u32::try_from(len).map_err(|_| refused(pos, Error::Overflow { what }))
}

/// An `f32`, in a document in the exact form of `crate::float`.
#[derive(Clone, Copy, Debug, Default, PartialEq, BinRead, BinWrite)]
pub struct F32(pub f32);

impl Serialize for F32 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        crate::float::serialize(&self.0, serializer)
    }
}

impl<'de> Deserialize<'de> for F32 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::float::deserialize(deserializer).map(Self)
    }
}

impl JsonSchema for F32 {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "F32".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        crate::float::json_schema(generator)
    }
}

/// An IEEE half, kept as its bits. In a document a finite value or an infinity is a number in
/// the form of `crate::float` (every half is exactly an `f32`), and a NaN is `"nan:0x"` and its
/// four hex digits, so its payload comes back. A number is read as the nearest half, ties to
/// even; one past the half's range is refused rather than made an infinity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, BinRead, BinWrite)]
pub struct F16(pub u16);

impl F16 {
    /// The value, exact; a NaN as `f32`'s NaN.
    pub fn value(self) -> f32 {
        half::f16::from_bits(self.0).to_f32()
    }
}

impl Serialize for F16 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let value = half::f16::from_bits(self.0);
        if value.is_nan() {
            serializer.serialize_str(&format!("nan:{:#06x}", self.0))
        } else {
            crate::float::serialize(&value.to_f32(), serializer)
        }
    }
}

impl<'de> Deserialize<'de> for F16 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Half)
    }
}

/// [`F16`]'s reading: a number, an infinity's spelling or a NaN's bits.
struct Half;

impl Half {
    /// The half nearest `value`, refused where a finite value is past the half's range.
    fn nearest<E: de::Error>(value: f64) -> Result<F16, E> {
        let half = half::f16::from_f64(value);
        if value.is_finite() && !half.is_finite() {
            return Err(E::custom(format!("{value} is past an f16's range")));
        }
        Ok(F16(half.to_bits()))
    }
}

impl Visitor<'_> for Half {
    type Value = F16;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an f16: a number, \"inf\", \"-inf\" or \"nan:0x\" and its bits")
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<F16, E> {
        Self::nearest(value)
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<F16, E> {
        #[expect(
            clippy::cast_precision_loss,
            reason = "an integer past f64's exact range is far past an f16's, refused below"
        )]
        Self::nearest(value as f64)
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<F16, E> {
        #[expect(
            clippy::cast_precision_loss,
            reason = "an integer past f64's exact range is far past an f16's, refused below"
        )]
        Self::nearest(value as f64)
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<F16, E> {
        let refused = || E::custom(format!("`{text}` is not an f16's spelling"));
        match text {
            "inf" => Ok(F16(half::f16::INFINITY.to_bits())),
            "-inf" => Ok(F16(half::f16::NEG_INFINITY.to_bits())),
            _ => {
                let digits = text.strip_prefix("nan:0x").ok_or_else(refused)?;
                let bits = (digits.len() == 4)
                    .then(|| u16::from_str_radix(digits, 16).ok())
                    .flatten()
                    .ok_or_else(refused)?;
                if half::f16::from_bits(bits).is_nan() {
                    Ok(F16(bits))
                } else {
                    Err(refused())
                }
            }
        }
    }
}

impl JsonSchema for F16 {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "F16".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "An f16: a number, or \"inf\", \"-inf\" or \"nan:0x\" and its bits",
            "anyOf": [
                { "type": "number" },
                { "type": "string", "pattern": "^(inf|-inf|nan:0x[0-9a-f]{4})$" }
            ]
        })
    }
}

macro_rules! boolean {
    ($name:ident, $int:ty, $doc:literal) => {
        #[doc = $doc]
        #[model]
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        #[serde(transparent)]
        pub struct $name(pub bool);

        impl BinRead for $name {
            type Args<'a> = ();

            fn read_options<R: Read + Seek>(
                reader: &mut R,
                endian: Endian,
                (): (),
            ) -> BinResult<Self> {
                let pos = position(reader)?;
                match <$int>::read_options(reader, endian, ())? {
                    0 => Ok(Self(false)),
                    1 => Ok(Self(true)),
                    found => Err(refused(
                        pos,
                        Error::Unexpected {
                            what: "a bool",
                            at: at(pos),
                            found: found.into(),
                            expected: 1,
                        },
                    )),
                }
            }
        }

        impl BinWrite for $name {
            type Args<'a> = ();

            fn write_options<W: Write + Seek>(
                &self,
                writer: &mut W,
                endian: Endian,
                (): (),
            ) -> BinResult<()> {
                <$int>::from(self.0).write_options(writer, endian, ())
            }
        }
    };
}

boolean!(
    Bool,
    u8,
    "`readData(bool&)`: one byte, 0 or 1; another byte would not survive the round trip."
);
boolean!(Bool32, u32, "`readU32() != 0`: four bytes, 0 or 1.");

/// A resource a `res_ptr` names: its class's name and its path.
#[model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceRef {
    pub class: Text,
    pub path: Text,
}

/// `res_ptr<T>`: a class name to a NUL and, when it is not empty, the path to a NUL; `None`
/// where the file names no resource.
#[model]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[serde(transparent)]
pub struct ResPtr(pub Option<ResourceRef>);

impl BinRead for ResPtr {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, (): ()) -> BinResult<Self> {
        let class = Text::read_options(reader, endian, ())?;
        if class.as_bytes().is_empty() {
            return Ok(Self(None));
        }
        let path = Text::read_options(reader, endian, ())?;
        Ok(Self(Some(ResourceRef { class, path })))
    }
}

impl BinWrite for ResPtr {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        let Some(resource) = &self.0 else {
            return 0u8.write_options(writer, endian, ());
        };
        if resource.class.as_bytes().is_empty() {
            return Err(refused(
                position(writer)?,
                Error::Invalid {
                    what: "a resource's class",
                    why: "an empty class name reads back as no resource",
                },
            ));
        }
        resource.class.write_options(writer, endian, ())?;
        resource.path.write_options(writer, endian, ())
    }
}

/// `cBitSet<N>`: a `u32` word count and the words; the writer counts the words it holds.
#[model]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[serde(transparent)]
pub struct Words(pub Vec<u32>);

impl BinRead for Words {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, (): ()) -> BinResult<Self> {
        let count = counted(reader, endian, 4, "a bit set's word count")?;
        (0..count)
            .map(|_| u32::read_options(reader, endian, ()))
            .collect::<BinResult<_>>()
            .map(Self)
    }
}

impl BinWrite for Words {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        let pos = position(writer)?;
        count32(self.0.len(), pos, "a bit set's word count")?.write_options(writer, endian, ())?;
        self.0.write_options(writer, endian, ())
    }
}

/// A counted list: a `u32` count and its records.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
#[serde(transparent)]
#[schemars(rename = "List_{T}")]
pub struct List<T>(pub Vec<T>);

impl<T> BinRead for List<T>
where
    T: for<'a> BinRead<Args<'a> = ()>,
{
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, (): ()) -> BinResult<Self> {
        let count = counted(reader, endian, 1, "a list's count")?;
        (0..count)
            .map(|_| T::read_options(reader, endian, ()))
            .collect::<BinResult<_>>()
            .map(Self)
    }
}

impl<T> BinWrite for List<T>
where
    T: for<'a> BinWrite<Args<'a> = ()>,
{
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        let pos = position(writer)?;
        count32(self.0.len(), pos, "a list's count")?.write_options(writer, endian, ())?;
        self.0
            .iter()
            .try_for_each(|item| item.write_options(writer, endian, ()))
    }
}

/// A fixed array: its elements' reads in order, and a sequence in a document.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Array<T, const N: usize>(pub [T; N]);

impl<T: Default + Copy, const N: usize> Default for Array<T, N> {
    fn default() -> Self {
        Self([T::default(); N])
    }
}

impl<T, const N: usize> BinRead for Array<T, N>
where
    T: for<'a> BinRead<Args<'a> = ()>,
{
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(reader: &mut R, endian: Endian, (): ()) -> BinResult<Self> {
        let pos = position(reader)?;
        let items = (0..N)
            .map(|_| T::read_options(reader, endian, ()))
            .collect::<BinResult<Vec<_>>>()?;
        <[T; N]>::try_from(items).map(Self).map_err(|_| {
            refused(
                pos,
                Error::Invalid {
                    what: "an array",
                    why: "it read another number of elements than its own",
                },
            )
        })
    }
}

impl<T, const N: usize> BinWrite for Array<T, N>
where
    T: for<'a> BinWrite<Args<'a> = ()>,
{
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        self.0
            .iter()
            .try_for_each(|item| item.write_options(writer, endian, ()))
    }
}

impl<T: Serialize, const N: usize> Serialize for Array<T, N> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut tuple = serializer.serialize_tuple(N)?;
        for item in &self.0 {
            tuple.serialize_element(item)?;
        }
        tuple.end()
    }
}

impl<'de, T: Deserialize<'de>, const N: usize> Deserialize<'de> for Array<T, N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Items<T, const N: usize>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>, const N: usize> Visitor<'de> for Items<T, N> {
            type Value = Array<T, N>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(formatter, "an array of {N} elements")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut items = Vec::with_capacity(N);
                while let Some(item) = seq.next_element()? {
                    items.push(item);
                }
                let len = items.len();
                <[T; N]>::try_from(items)
                    .map(Array)
                    .map_err(|_| de::Error::invalid_length(len, &self))
            }
        }

        deserializer.deserialize_tuple(N, Items(PhantomData))
    }
}

impl<T: JsonSchema, const N: usize> JsonSchema for Array<T, N> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        format!("Array_{N}_{}", T::schema_name()).into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "array",
            "items": generator.subschema_for::<T>(),
            "minItems": N,
            "maxItems": N
        })
    }
}

/// Several arrays of `N` elements read in turn, element 0 of each of the `K` arrays, then
/// element 1 of each, and so on: one contiguous read of `[[T; K]; N]`.
pub type Interleaved<T, const K: usize, const N: usize> = Array<Array<T, K>, N>;

impl<T: Copy, const K: usize, const N: usize> Interleaved<T, K, N> {
    /// The elements of array `k`, `None` past the `K` arrays.
    pub fn column(&self, k: usize) -> Option<[T; N]> {
        (k < K).then(|| self.0.map(|row| row.0[k]))
    }
}

/// `rTbl2<T>::loadCore` after the version: the class's head (`()` for the default `loadCore`),
/// a `u32` count and the records.
#[model]
#[derive(Clone, Debug, Default, PartialEq)]
#[schemars(rename = "Tbl2Body_{R}")]
pub struct Tbl2Body<H, R> {
    pub head: H,
    pub records: Vec<R>,
}

impl<H, R> BinRead for Tbl2Body<H, R>
where
    H: for<'a> BinRead<Args<'a> = ()>,
    R: for<'a> BinRead<Args<'a> = ()>,
{
    type Args<'a> = ();

    fn read_options<S: Read + Seek>(reader: &mut S, endian: Endian, (): ()) -> BinResult<Self> {
        let head = H::read_options(reader, endian, ())?;
        let count = u32::read_options(reader, endian, ())?;
        // The count comes from the file: reserve no more than its bytes could hold.
        let room = stream_end(reader)?.saturating_sub(position(reader)?);
        let mut records =
            Vec::with_capacity(usize::try_from(u64::from(count).min(room)).unwrap_or_default());
        for _ in 0..count {
            records.push(R::read_options(reader, endian, ())?);
        }
        Ok(Self { head, records })
    }
}

impl<H, R> BinWrite for Tbl2Body<H, R>
where
    H: for<'a> BinWrite<Args<'a> = ()>,
    R: for<'a> BinWrite<Args<'a> = ()>,
{
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (): (),
    ) -> BinResult<()> {
        self.head.write_options(writer, endian, ())?;
        let pos = position(writer)?;
        count32(self.records.len(), pos, "the record count")?.write_options(writer, endian, ())?;
        self.records
            .iter()
            .try_for_each(|record| record.write_options(writer, endian, ()))
    }
}

/// A table class's field table: the version, the head after it, the count, then the record's
/// fields from the record's start.
pub fn table_rows<H: FieldTable, R: FieldTable>(layout: Layout) -> Vec<FieldRow> {
    rows_after::<H, R>(layout, "rTbl2", &[("version", "u32", 4)])
}

/// An `rTable` class's field table: `rTable::mMagic`, the `u16` version, the head after it,
/// the count, then the record's fields from the record's start.
pub fn rtable_rows<H: FieldTable, R: FieldTable>(layout: Layout) -> Vec<FieldRow> {
    rows_after::<H, R>(
        layout,
        "rTable",
        &[("magic", "u32", 4), ("version", "u16", 2)],
    )
}

/// The words `lead` (name, kind, width), the head after them, the `u32` count, then the
/// record's fields.
fn rows_after<H: FieldTable, R: FieldTable>(
    layout: Layout,
    record: &'static str,
    lead: &[(&'static str, &'static str, usize)],
) -> Vec<FieldRow> {
    let row = |name, kind, offset, width| FieldRow {
        record,
        name,
        kind,
        offset,
        width: Some(width),
        member_offset: None,
    };
    let mut rows = Vec::new();
    let mut start = 0;
    for &(name, kind, width) in lead {
        rows.push(row(name, kind, Some(start), width));
        start += width;
    }
    let mut end = Some(start);
    for head in H::field_table(layout) {
        end = head
            .offset
            .zip(head.width)
            .and_then(|(offset, width)| offset.checked_add(width + start));
        rows.push(FieldRow {
            offset: head.offset.map(|offset| offset + start),
            ..head
        });
    }
    rows.push(row("count", "u32", end, 4));
    rows.extend(R::field_table(layout));
    rows
}

macro_rules! field_type {
    ($($ty:ty => $kind:literal, $width:expr;)*) => {$(
        impl FieldType for $ty {
            fn kind(_: ReadContext) -> &'static str {
                $kind
            }

            fn width(_: ReadContext) -> Option<usize> {
                $width
            }
        }
    )*};
}

field_type! {
    F32 => "f32", Some(4);
    F16 => "f16", Some(2);
    Bool => "bool", Some(1);
    Bool32 => "bool32", Some(4);
    ResPtr => "resource", None;
    Words => "words", None;
}

impl<T> FieldType for List<T> {
    fn kind(_: ReadContext) -> &'static str {
        "list"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

impl<T: FieldType, const N: usize> FieldType for Array<T, N> {
    fn kind(ctx: ReadContext) -> &'static str {
        T::kind(ctx)
    }

    fn width(ctx: ReadContext) -> Option<usize> {
        T::width(ctx).and_then(|width| width.checked_mul(N))
    }
}
