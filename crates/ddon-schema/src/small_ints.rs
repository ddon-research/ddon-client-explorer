//! The serde form of a member the class declares as a short array of `u8` values that are
//! numbers (indices, codes), not bytes: the array of integers from 0 to 255, so a document
//! holds each value as a number.
//!
//! A field opts in with `#[serde(with = "crate::small_ints::two")]` (`three`, `four`, `five`, `twenty_four`), by its length.

macro_rules! small_ints {
    ($name:ident, $len:literal, $what:literal) => {
        #[doc = concat!("An array of ", $what, " `u8` numbers.")]
        pub(crate) mod $name {
            use schemars::{Schema, SchemaGenerator, json_schema};
            use serde::{Deserialize, Deserializer, Serializer};

            /// The form's JSON Schema: the integers, each from 0 to 255.
            pub(crate) fn json_schema(_: &mut SchemaGenerator) -> Schema {
                json_schema!({
                    "type": "array",
                    "items": { "type": "integer", "minimum": 0, "maximum": 255 },
                    "minItems": $len,
                    "maxItems": $len
                })
            }

            /// The values as integers.
            pub(crate) fn serialize<S: Serializer>(
                values: &[u8; $len],
                serializer: S,
            ) -> Result<S::Ok, S::Error> {
                serializer.collect_seq(values)
            }

            /// The values of the integers, refused unless there are exactly as many.
            pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
                deserializer: D,
            ) -> Result<[u8; $len], D::Error> {
                let values = Vec::<u8>::deserialize(deserializer)?;
                <[u8; $len]>::try_from(values).map_err(|_| {
                    serde::de::Error::custom(concat!("not ", $what, " integers"))
                })
            }
        }
    };
}

small_ints!(two, 2, "two");
small_ints!(three, 3, "three");
small_ints!(four, 4, "four");
small_ints!(five, 5, "five");
small_ints!(twenty_four, 24, "twenty-four");
