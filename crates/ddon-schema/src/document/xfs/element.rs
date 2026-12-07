//! The values of a property whose type `MtSerializer::writeClass` writes as one number or a few
//! floats, each value of the record's width, little-endian:
//!
//! - `TYPE_BOOL`, one byte, 1 or 0, as `true` or `false`;
//! - `TYPE_U8` … `TYPE_S64` as integers, `TYPE_F32` and `TYPE_F64` as numbers (a 32-bit float
//!   that is not finite as its bits, the way every document writes one);
//! - `TYPE_COLOR`, its `rgba` word, as `"#rrggbbaa"` of the word's value;
//! - `TYPE_VECTOR3`, `TYPE_VECTOR4` and `TYPE_FLOAT4`, an `MtVector4`, as four floats;
//!   `TYPE_FLOAT3`, an `MtFloat3`, as three; `TYPE_FLOAT2` and `TYPE_VECTOR2`, an `MtFloat2`,
//!   as two.
//!
//! A record whose width is not its type's, or a value its reading does not give back (a bool
//! byte that is not 0 or 1, a 64-bit float that is not finite), stays raw.

use crate::float;
use crate::xfs::{Bytes, Property, Values};
use serde_json::{Number, Value};

/// How one value of a property's type is read and written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Element {
    Bool,
    Unsigned(usize),
    Signed(usize),
    F32,
    F64,
    Color,
    Floats(usize),
}

impl Element {
    /// The reading of `property`'s values, when its type has one and its record its width.
    pub(super) fn of(property: &Property) -> Option<Self> {
        let element = match property.kind {
            3 => Self::Bool,
            4 => Self::Unsigned(1),
            5 => Self::Unsigned(2),
            6 => Self::Unsigned(4),
            7 => Self::Unsigned(8),
            8 => Self::Signed(1),
            9 => Self::Signed(2),
            10 => Self::Signed(4),
            11 => Self::Signed(8),
            12 => Self::F32,
            13 => Self::F64,
            15 => Self::Color,
            20 | 21 | 36 => Self::Floats(4),
            35 => Self::Floats(3),
            34 | 64 => Self::Floats(2),
            _ => return None,
        };
        (property.bytes == Bytes::Fixed(u16::try_from(element.width()).ok()?)).then_some(element)
    }

    fn width(self) -> usize {
        match self {
            Self::Bool => 1,
            Self::Unsigned(width) | Self::Signed(width) => width,
            Self::F32 | Self::Color => 4,
            Self::F64 => 8,
            Self::Floats(count) => count * 4,
        }
    }

    /// `count` values from `bytes`; `None` where one does not come back as it is written.
    pub(super) fn read(self, count: u32, bytes: &[u8]) -> Option<Vec<Value>> {
        let width = self.width();
        if usize::try_from(count).ok()?.checked_mul(width)? != bytes.len() {
            return None;
        }
        bytes
            .chunks_exact(width)
            .map(|chunk| {
                let value = self.value(chunk)?;
                (self.bytes(&value).ok()?.as_slice() == chunk).then_some(value)
            })
            .collect()
    }

    fn value(self, chunk: &[u8]) -> Option<Value> {
        Some(match self {
            Self::Bool => match chunk {
                [0] => Value::Bool(false),
                [1] => Value::Bool(true),
                _ => return None,
            },
            Self::Unsigned(_) => Value::from(unsigned(chunk)),
            Self::Signed(width) => {
                let shift = 64 - 8 * u32::try_from(width).ok()?;
                #[expect(
                    clippy::cast_possible_wrap,
                    reason = "the word's bits, sign-extended from the value's width"
                )]
                let signed = ((unsigned(chunk) << shift) as i64) >> shift;
                Value::from(signed)
            }
            Self::F32 => f32_value(f32::from_le_bytes(chunk.try_into().ok()?))?,
            Self::F64 => Value::Number(Number::from_f64(f64::from_le_bytes(
                chunk.try_into().ok()?,
            ))?),
            Self::Color => Value::from(format!("#{:08x}", unsigned(chunk))),
            Self::Floats(_) => Value::Array(
                chunk
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|word| f32_value(f32::from_le_bytes(*word)))
                    .collect::<Option<_>>()?,
            ),
        })
    }

    /// One value's bytes.
    fn bytes(self, value: &Value) -> Result<Vec<u8>, String> {
        let width = self.width();
        let integer = |value: u64| value.to_le_bytes().get(..width).map(<[u8]>::to_vec);
        let out = match self {
            Self::Bool => vec![u8::from(
                value.as_bool().ok_or("a bool is `true` or `false`")?,
            )],
            Self::Unsigned(_) => {
                let number = value.as_u64().ok_or("an unsigned integer")?;
                (width == 8 || number >> (8 * width) == 0)
                    .then(|| integer(number))
                    .flatten()
                    .ok_or_else(|| format!("{number} is past {width} bytes"))?
            }
            Self::Signed(_) => {
                let number = value.as_i64().ok_or("an integer")?;
                let shift = 64 - 8 * width;
                #[expect(
                    clippy::cast_sign_loss,
                    reason = "the value's two's complement bits, cut to its width"
                )]
                let bits = number as u64;
                (width == 8 || (number << shift) >> shift == number)
                    .then(|| integer(bits))
                    .flatten()
                    .ok_or_else(|| format!("{number} is past {width} bytes"))?
            }
            Self::F32 => f32_of(value)?.to_le_bytes().to_vec(),
            Self::F64 => value.as_f64().ok_or("a number")?.to_le_bytes().to_vec(),
            Self::Color => {
                let digits = value
                    .as_str()
                    .and_then(|text| text.strip_prefix('#'))
                    .filter(|digits| digits.len() == 8)
                    .ok_or("a colour is `\"#rrggbbaa\"`")?;
                u32::from_str_radix(digits, 16)
                    .map_err(|error| error.to_string())?
                    .to_le_bytes()
                    .to_vec()
            }
            Self::Floats(count) => {
                let items = value
                    .as_array()
                    .filter(|items| items.len() == count)
                    .ok_or_else(|| format!("a vector of {count} floats"))?;
                let mut out = Vec::with_capacity(width);
                for item in items {
                    out.extend(f32_of(item)?.to_le_bytes());
                }
                out
            }
        };
        Ok(out)
    }

    /// The property's values from its readable value: one value bare, any other count an
    /// array.
    pub(super) fn write(self, value: &Value) -> Result<Values, String> {
        let many = match (self, value) {
            (Self::Floats(_), Value::Array(items)) => items.iter().all(Value::is_array),
            (_, value) => value.is_array(),
        };
        let items: Vec<&Value> = match value {
            Value::Array(items) if many => items.iter().collect(),
            one => vec![one],
        };
        let mut bytes = Vec::with_capacity(items.len() * self.width());
        for (index, item) in items.iter().enumerate() {
            bytes.extend(
                self.bytes(item)
                    .map_err(|error| format!("[{index}]: {error}"))?,
            );
        }
        let count = u32::try_from(items.len()).map_err(|_| "too many values")?;
        Ok(Values::Raw { count, bytes })
    }
}

/// A little-endian unsigned integer of up to eight bytes.
fn unsigned(chunk: &[u8]) -> u64 {
    chunk
        .iter()
        .rev()
        .fold(0, |word, &byte| word << 8 | u64::from(byte))
}

/// A 32-bit float as the shortest number that reads back as it, or its spelling when it is
/// not finite.
fn f32_value(value: f32) -> Option<Value> {
    if value.is_finite() {
        format!("{value:?}")
            .parse::<Number>()
            .ok()
            .map(Value::Number)
    } else {
        float::serialize(&value, serde_json::value::Serializer).ok()
    }
}

fn f32_of(value: &Value) -> Result<f32, String> {
    float::deserialize(value).map_err(|error| error.to_string())
}
