//! The values of a property whose type `MtSerializer::writeClass` writes as one number or a few
//! floats, each value of the record's width, little-endian:
//!
//! - `TYPE_BOOL`, one byte, 1 or 0;
//! - `TYPE_U8` … `TYPE_S64` as integers of their width, `TYPE_F32` and `TYPE_F64` as floats;
//! - `TYPE_COLOR`, its `rgba` word;
//! - `TYPE_VECTOR3`, `TYPE_VECTOR4` and `TYPE_FLOAT4`, an `MtVector4`, as four floats;
//!   `TYPE_FLOAT3`, an `MtFloat3`, as three; `TYPE_FLOAT2` and `TYPE_VECTOR2`, an `MtFloat2`,
//!   as two;
//! - `TYPE_MATRIX33`, the twelve floats `f32 v[12]` the writer fills, as twelve; `TYPE_MATRIX`,
//!   an `MtMatrix` of the four float rows `m[0]` … `m[3]` that case reads, as sixteen;
//! - `TYPE_AABB`, `TYPE_SPHERE`, `TYPE_CYLINDER`, `TYPE_OBB`, `TYPE_HERMITECURVE` and
//!   `TYPE_QUATERNION`, an `MtAABB`, `MtSphere`, `MtCylinder`, `MtOBB`, `MtHermiteCurve` or
//!   `MtQuaternion`, as the floats of its named fields, a padding word a field of its own.
//!
//! A record whose width is not its type's has no reading, and a value whose reading does not
//! write back as its bytes (a bool byte that is not 0 or 1, a 64-bit float that is not
//! finite) has none either.

use super::{Bytes, Property};

/// One value of a property's type.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Scalar {
    Bool(bool),
    Unsigned(u64),
    Signed(i64),
    F32(f32),
    F64(f64),
    /// A colour's `rgba` word.
    Color(u32),
    Floats(Vec<f32>),
}

/// How one value of a property's type is read and written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Element {
    Bool,
    Unsigned(usize),
    Signed(usize),
    F32,
    F64,
    Color,
    Floats(usize),
    /// A struct of 32-bit floats, its fields by name and count, in the file's order.
    Struct(&'static [Field]),
}

/// A struct's field: its name and how many floats it holds.
pub(crate) type Field = (&'static str, usize);

/// `MtAABB`: `minpos` and `maxpos`, each an `MtVector3` of three floats and its padding word.
const AABB: &[Field] = &[
    ("minpos", 3),
    ("minpos_pad", 1),
    ("maxpos", 3),
    ("maxpos_pad", 1),
];
/// `MtSphere`: `pos`, an `MtFloat3A`, and the radius `r`.
const SPHERE: &[Field] = &[("pos", 3), ("r", 1)];
/// `MtCylinder`: `p0` and `p1`, each an `MtVector3`, the radius `r`, and the three words that
/// pad it to 16-byte alignment.
const CYLINDER: &[Field] = &[
    ("p0", 3),
    ("p0_pad", 1),
    ("p1", 3),
    ("p1_pad", 1),
    ("r", 1),
    ("tail_pad", 3),
];
/// `MtOBB`: `coord`, an `MtMatrix`, and `extent`, an `MtVector3`.
const OBB: &[Field] = &[("coord", 16), ("extent", 3), ("extent_pad", 1)];
/// `MtHermiteCurve`: `x[8]` and `y[8]`.
const HERMITE_CURVE: &[Field] = &[("x", 8), ("y", 8)];
/// `MtQuaternion`: `x`, `y`, `z` and `w`.
const QUATERNION: &[Field] = &[("x", 1), ("y", 1), ("z", 1), ("w", 1)];

/// Why converting a scalar value to its binary representation failed.
#[derive(Debug, thiserror::Error)]
pub enum ScalarBytesError {
    /// An unsigned integer exceeded the property's byte width.
    #[error("{value} is past {width} bytes")]
    UnsignedOverflow {
        /// The supplied unsigned value.
        value: u64,
        /// Byte width of the target property.
        width: usize,
    },
    /// A signed integer exceeded the property's byte width.
    #[error("{value} is past {width} bytes")]
    SignedOverflow {
        /// The supplied signed value.
        value: i64,
        /// Byte width of the target property.
        width: usize,
    },
    /// A float vector had the wrong number of elements.
    #[error("a vector of {count} floats")]
    FloatCount {
        /// Required float count.
        count: usize,
    },
    /// The scalar value's kind did not match the target element type.
    #[error("not a value of {element}")]
    TypeMismatch {
        /// Description of the expected element type.
        element: String,
    },
}

impl Element {
    /// The reading of `property`'s values, when its type has one and its record its width.
    pub(crate) fn of(property: &Property) -> Option<Self> {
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
            19 => Self::Floats(16),
            22 => Self::Struct(QUATERNION),
            45 => Self::Struct(SPHERE),
            47 => Self::Struct(AABB),
            48 => Self::Struct(OBB),
            49 => Self::Struct(CYLINDER),
            57 => Self::Struct(HERMITE_CURVE),
            65 => Self::Floats(12),
            20 | 21 | 36 => Self::Floats(4),
            35 => Self::Floats(3),
            34 | 64 => Self::Floats(2),
            _ => return None,
        };
        (property.bytes == Bytes::Fixed(u16::try_from(element.width()).ok()?)).then_some(element)
    }

    pub(crate) fn width(self) -> usize {
        match self {
            Self::Bool => 1,
            Self::Unsigned(width) | Self::Signed(width) => width,
            Self::F32 | Self::Color => 4,
            Self::F64 => 8,
            Self::Floats(count) => count * 4,
            Self::Struct(fields) => fields.iter().map(|(_, floats)| floats).sum::<usize>() * 4,
        }
    }

    /// `count` values from `bytes`; `None` where one has no reading.
    pub(crate) fn read(self, count: u32, bytes: &[u8]) -> Option<Vec<Scalar>> {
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

    fn value(self, chunk: &[u8]) -> Option<Scalar> {
        Some(match self {
            Self::Bool => match chunk {
                [0] => Scalar::Bool(false),
                [1] => Scalar::Bool(true),
                _ => return None,
            },
            Self::Unsigned(_) => Scalar::Unsigned(unsigned(chunk)),
            Self::Signed(width) => {
                let shift = 64 - 8 * u32::try_from(width).ok()?;
                #[expect(
                    clippy::cast_possible_wrap,
                    reason = "the word's bits, sign-extended from the value's width"
                )]
                let signed = ((unsigned(chunk) << shift) as i64) >> shift;
                Scalar::Signed(signed)
            }
            Self::F32 => Scalar::F32(f32::from_le_bytes(chunk.try_into().ok()?)),
            Self::F64 => {
                let value = f64::from_le_bytes(chunk.try_into().ok()?);
                if !value.is_finite() {
                    return None;
                }
                Scalar::F64(value)
            }
            Self::Color => Scalar::Color(u32::try_from(unsigned(chunk)).ok()?),
            Self::Floats(_) | Self::Struct(_) => Scalar::Floats(
                chunk
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|word| f32::from_le_bytes(*word))
                    .collect(),
            ),
        })
    }

    /// One value's bytes; why not where the value is not of this element or past its width.
    pub(crate) fn bytes(self, value: &Scalar) -> Result<Vec<u8>, ScalarBytesError> {
        let width = self.width();
        let integer = |value: u64| value.to_le_bytes().get(..width).map(<[u8]>::to_vec);
        Ok(match (self, value) {
            (Self::Bool, Scalar::Bool(value)) => vec![u8::from(*value)],
            (Self::Unsigned(_), Scalar::Unsigned(number)) => (width == 8
                || number >> (8 * width) == 0)
                .then(|| integer(*number))
                .flatten()
                .ok_or(ScalarBytesError::UnsignedOverflow {
                    value: *number,
                    width,
                })?,
            (Self::Signed(_), Scalar::Signed(number)) => {
                let shift = 64 - 8 * width;
                #[expect(
                    clippy::cast_sign_loss,
                    reason = "the value's two's complement bits, cut to its width"
                )]
                let bits = *number as u64;
                (width == 8 || (number << shift) >> shift == *number)
                    .then(|| integer(bits))
                    .flatten()
                    .ok_or(ScalarBytesError::SignedOverflow {
                        value: *number,
                        width,
                    })?
            }
            (Self::F32, Scalar::F32(value)) => value.to_le_bytes().to_vec(),
            (Self::F64, Scalar::F64(value)) => value.to_le_bytes().to_vec(),
            (Self::Color, Scalar::Color(word)) => word.to_le_bytes().to_vec(),
            (Self::Struct(_), Scalar::Floats(values)) if values.len() * 4 == width => values
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect(),
            (Self::Floats(count), Scalar::Floats(values)) if values.len() == count => values
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect(),
            (Self::Floats(count), Scalar::Floats(_)) => {
                return Err(ScalarBytesError::FloatCount { count });
            }
            (element, _) => {
                return Err(ScalarBytesError::TypeMismatch {
                    element: format!("{element:?}"),
                });
            }
        })
    }
}

/// A little-endian unsigned integer of up to eight bytes.
fn unsigned(chunk: &[u8]) -> u64 {
    chunk
        .iter()
        .rev()
        .fold(0, |word, &byte| word << 8 | u64::from(byte))
}
