//! A property's typed values ([`crate::xfs::scalar`]) as JSON:
//!
//! - a bool as `true` or `false`, an integer as an integer;
//! - a 32-bit float as the shortest number that reads back as it, or, not finite, its bits as
//!   every document writes one; a 64-bit float as a number;
//! - a colour's `rgba` word as `"#rrggbbaa"` of the word's value;
//! - a vector or a matrix as its floats, in the order the file holds them.
//!
//! A value whose JSON does not read back as its bytes has none, and stays raw.

use crate::float;
use crate::xfs::Values;
use crate::xfs::scalar::{Element, Scalar};
use serde_json::{Number, Value};

/// `count` values from `bytes` as JSON; `None` where one has no reading, or its JSON does not
/// read back as its bytes.
pub(super) fn read(element: Element, count: u32, bytes: &[u8]) -> Option<Vec<Value>> {
    let width = element.width();
    let scalars = element.read(count, bytes)?;
    scalars
        .iter()
        .zip(bytes.chunks_exact(width))
        .map(|(scalar, chunk)| {
            let json = to_json(scalar)?;
            let back = element.bytes(&of_json(element, &json).ok()?).ok()?;
            (back.as_slice() == chunk).then_some(json)
        })
        .collect()
}

/// The property's values from its readable value: one value bare, any other count an array.
pub(super) fn write(element: Element, value: &Value) -> Result<Values, String> {
    let many = match (element, value) {
        (Element::Floats(_), Value::Array(items)) => items.iter().all(Value::is_array),
        (_, value) => value.is_array(),
    };
    let items: Vec<&Value> = match value {
        Value::Array(items) if many => items.iter().collect(),
        one => vec![one],
    };
    let mut bytes = Vec::with_capacity(items.len() * element.width());
    for (index, item) in items.iter().enumerate() {
        let scalar = of_json(element, item).map_err(|error| format!("[{index}]: {error}"))?;
        bytes.extend(
            element
                .bytes(&scalar)
                .map_err(|error| format!("[{index}]: {error}"))?,
        );
    }
    let count = u32::try_from(items.len()).map_err(|_| "too many values")?;
    Ok(Values::Raw { count, bytes })
}

fn to_json(scalar: &Scalar) -> Option<Value> {
    Some(match scalar {
        Scalar::Bool(value) => Value::Bool(*value),
        Scalar::Unsigned(value) => Value::from(*value),
        Scalar::Signed(value) => Value::from(*value),
        Scalar::F32(value) => f32_value(*value)?,
        Scalar::F64(value) => Value::Number(Number::from_f64(*value)?),
        Scalar::Color(word) => Value::from(format!("#{word:08x}")),
        Scalar::Floats(values) => Value::Array(
            values
                .iter()
                .map(|value| f32_value(*value))
                .collect::<Option<_>>()?,
        ),
    })
}

fn of_json(element: Element, value: &Value) -> Result<Scalar, String> {
    Ok(match element {
        Element::Bool => Scalar::Bool(value.as_bool().ok_or("a bool is `true` or `false`")?),
        Element::Unsigned(_) => Scalar::Unsigned(value.as_u64().ok_or("an unsigned integer")?),
        Element::Signed(_) => Scalar::Signed(value.as_i64().ok_or("an integer")?),
        Element::F32 => Scalar::F32(f32_of(value)?),
        Element::F64 => Scalar::F64(value.as_f64().ok_or("a number")?),
        Element::Color => {
            let digits = value
                .as_str()
                .and_then(|text| text.strip_prefix('#'))
                .filter(|digits| digits.len() == 8)
                .ok_or("a colour is `\"#rrggbbaa\"`")?;
            Scalar::Color(u32::from_str_radix(digits, 16).map_err(|error| error.to_string())?)
        }
        Element::Floats(count) => {
            let items = value
                .as_array()
                .filter(|items| items.len() == count)
                .ok_or_else(|| format!("a vector of {count} floats"))?;
            Scalar::Floats(items.iter().map(f32_of).collect::<Result<_, _>>()?)
        }
    })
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
