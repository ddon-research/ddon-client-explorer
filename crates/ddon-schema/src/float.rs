//! An `f32` field's serde form, which keeps its exact bits through a text format.
//!
//! A finite value goes out as a number: JSON's and YAML's serializers write the shortest
//! decimal that reads back to the same `f32`, negative zero as `-0.0`. A value no text number
//! holds, an infinity or a NaN with its payload, goes out as a string of its bits, `"inf"`,
//! `"-inf"` or `"nan:0x7fc00000"`, since JSON has no such number and YAML's `.nan` drops the
//! payload. Reading takes either form back; a number out of `f32`'s range, or an integer `f32`
//! cannot hold exactly, is refused rather than rounded.
//!
//! A field opts in with `#[serde(with = "crate::float")]`, an array of them with
//! `#[serde(with = "crate::float::array")]`.

use schemars::{Schema, SchemaGenerator, json_schema};
use serde::de::{self, Deserializer, Visitor};
use serde::ser::Serializer;
use std::fmt;

/// The form's JSON Schema: a number, or the string of a value no number holds.
pub(crate) fn json_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({
        "description": "An f32: a number, or \"inf\", \"-inf\" or \"nan:0x\" and its bits",
        "anyOf": [
            { "type": "number" },
            { "type": "string", "pattern": "^(inf|-inf|nan:0x[0-9a-f]{8})$" }
        ]
    })
}

/// `value` as a number when it is finite, its bits as a string otherwise.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `with` passes the field by reference"
)]
pub(crate) fn serialize<S: Serializer>(value: &f32, serializer: S) -> Result<S::Ok, S::Error> {
    if value.is_finite() {
        serializer.serialize_f32(*value)
    } else {
        serializer.serialize_str(&spelling(*value))
    }
}

/// A number, or the string [`serialize`] writes for a value no number holds.
pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f32, D::Error> {
    deserializer.deserialize_any(Float)
}

/// The string of a value that is not finite.
fn spelling(value: f32) -> String {
    match (value.is_nan(), value.is_sign_negative()) {
        (true, _) => format!("nan:{:#010x}", value.to_bits()),
        (false, false) => INFINITY.to_owned(),
        (false, true) => NEGATIVE_INFINITY.to_owned(),
    }
}

const INFINITY: &str = "inf";
const NEGATIVE_INFINITY: &str = "-inf";

struct Float;

impl Visitor<'_> for Float {
    type Value = f32;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an f32: a number, \"inf\", \"-inf\" or \"nan:0x\" and its bits")
    }

    fn visit_f32<E: de::Error>(self, value: f32) -> Result<f32, E> {
        Ok(value)
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<f32, E> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "rounding to the nearest f32 is the reading of a decimal; one past its range \
                      is refused below"
        )]
        let narrowed = value as f32;
        if value.is_finite() && !narrowed.is_finite() {
            return Err(E::custom(format!("{value} is past f32's range")));
        }
        Ok(narrowed)
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<f32, E> {
        exact(value, i128::from(value))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<f32, E> {
        exact(value, i128::from(value))
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<f32, E> {
        let refused = || E::custom(format!("`{text}` is not an f32's spelling"));
        match text {
            INFINITY => Ok(f32::INFINITY),
            NEGATIVE_INFINITY => Ok(f32::NEG_INFINITY),
            _ => {
                let bits = text.strip_prefix("nan:0x").ok_or_else(refused)?;
                let value = u32::from_str_radix(bits, 16)
                    .map(f32::from_bits)
                    .map_err(|_| refused())?;
                if value.is_nan() {
                    Ok(value)
                } else {
                    Err(refused())
                }
            }
        }
    }
}

/// An integer as an `f32`, refused unless the `f32` is exactly it.
fn exact<E: de::Error>(value: impl fmt::Display, wide: i128) -> Result<f32, E> {
    #[expect(
        clippy::cast_precision_loss,
        reason = "the value is checked to come back unchanged"
    )]
    let narrowed = wide as f32;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the value is checked to come back unchanged"
    )]
    let back = narrowed as i128;
    if back == wide {
        Ok(narrowed)
    } else {
        Err(E::custom(format!("{value} is not exactly an f32")))
    }
}

/// An `f32` in [`serialize`]'s form, for an array's elements.
struct Element(f32);

impl serde::Serialize for Element {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serialize(&self.0, serializer)
    }
}

impl<'de> serde::Deserialize<'de> for Element {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserialize(deserializer).map(Self)
    }
}

/// A fixed array of `f32`, each element in [`serialize`]'s form.
pub(crate) mod array {
    use super::Element;
    use schemars::{Schema, SchemaGenerator, json_schema};
    use serde::de::{self, Deserializer, SeqAccess, Visitor};
    use serde::ser::{SerializeTuple, Serializer};
    use std::fmt;

    /// The form's JSON Schema: an array of [`super::json_schema`]'s values.
    pub(crate) fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "array", "items": super::json_schema(generator) })
    }

    pub(crate) fn serialize<S: Serializer, const N: usize>(
        values: &[f32; N],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let mut tuple = serializer.serialize_tuple(N)?;
        for value in values {
            tuple.serialize_element(&Element(*value))?;
        }
        tuple.end()
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>, const N: usize>(
        deserializer: D,
    ) -> Result<[f32; N], D::Error> {
        deserializer.deserialize_tuple(N, Elements::<N>)
    }

    struct Elements<const N: usize>;

    impl<'de, const N: usize> Visitor<'de> for Elements<N> {
        type Value = [f32; N];

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(formatter, "{N} f32 values")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<[f32; N], A::Error> {
            let mut values = [0.0; N];
            for (index, value) in values.iter_mut().enumerate() {
                let Element(element) = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(index, &self))?;
                *value = element;
            }
            if seq.next_element::<de::IgnoredAny>()?.is_some() {
                return Err(de::Error::invalid_length(N + 1, &self));
            }
            Ok(values)
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Serialize, Deserialize)]
    struct One(#[serde(with = "super")] f32);

    #[derive(Debug, Serialize, Deserialize)]
    struct Three(#[serde(with = "super::array")] [f32; 3]);

    #[rstest]
    #[case::zero(0.0, "0.0")]
    #[case::negative_zero(-0.0, "-0.0")]
    #[case::one(1.0, "1.0")]
    #[case::a_tenth(0.1, "0.1")]
    #[case::the_smallest_subnormal(f32::from_bits(1), "1e-45")]
    #[case::the_largest(f32::MAX, "3.4028235e+38")]
    #[case::the_lowest(f32::MIN, "-3.4028235e+38")]
    #[case::infinity(f32::INFINITY, "\"inf\"")]
    #[case::negative_infinity(f32::NEG_INFINITY, "\"-inf\"")]
    #[case::a_quiet_nan(f32::from_bits(0x7fc0_0000), "\"nan:0x7fc00000\"")]
    #[case::a_nan_payload(f32::from_bits(0xffc0_1234), "\"nan:0xffc01234\"")]
    #[case::a_signalling_nan(f32::from_bits(0x7f80_0001), "\"nan:0x7f800001\"")]
    fn a_value_keeps_its_bits_through_json(#[case] value: f32, #[case] json: &str) {
        let text = serde_json::to_string(&One(value)).expect("serializes");
        assert_eq!(text, json);
        let One(back) = serde_json::from_str(&text).expect("reads back");
        assert_eq!(back.to_bits(), value.to_bits());
    }

    #[rstest]
    #[case::an_integer("3", Some(3.0))]
    #[case::a_negative_integer("-16777216", Some(-16_777_216.0))]
    #[case::an_integer_no_f32_holds("16777217", None)]
    #[case::past_the_range("1e39", None)]
    #[case::not_a_spelling("\"nan\"", None)]
    #[case::bits_of_a_number("\"nan:0x3f800000\"", None)]
    #[case::not_hexadecimal("\"nan:0xzz\"", None)]
    #[case::a_boolean("true", None)]
    fn other_text_reads_exactly_or_is_refused(#[case] json: &str, #[case] expected: Option<f32>) {
        let read = serde_json::from_str::<One>(json)
            .ok()
            .map(|One(value)| value);
        assert_eq!(read, expected);
    }

    #[rstest]
    #[case::three("[1.0,\"inf\",-0.0]", Some([1.0, f32::INFINITY, -0.0]))]
    #[case::two("[1.0,2.0]", None)]
    #[case::four("[1.0,2.0,3.0,4.0]", None)]
    fn an_array_holds_its_length(#[case] json: &str, #[case] expected: Option<[f32; 3]>) {
        let read = serde_json::from_str::<Three>(json).ok();
        assert_eq!(
            read.as_ref().map(|Three(values)| values.map(f32::to_bits)),
            expected.map(|values| values.map(f32::to_bits))
        );
        if let Some(Three(values)) = read {
            assert_eq!(
                serde_json::to_string(&Three(values)).expect("serializes"),
                json
            );
        }
    }
}
