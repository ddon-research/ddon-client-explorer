//! A byte buffer's serde form: one base64 string (RFC 4648, standard alphabet, padded) rather
//! than an array of numbers, so a document with a wave's samples or an effect's parameter
//! buffer stays a line of text. Reading refuses a string that is not base64.
//!
//! A field opts in with `#[serde(with = "crate::bytes")]`.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use schemars::{Schema, SchemaGenerator, json_schema};
use serde::de::{self, Deserializer, Visitor};
use serde::ser::Serializer;
use std::fmt;

/// The form's JSON Schema: a base64 string.
pub(crate) fn json_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": "string", "contentEncoding": "base64" })
}

/// The bytes as one base64 string.
pub(crate) fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&STANDARD.encode(bytes))
}

/// The bytes of a base64 string.
pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
    deserializer.deserialize_str(Base64)
}

struct Base64;

impl Visitor<'_> for Base64 {
    type Value = Vec<u8>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("bytes as a base64 string")
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Vec<u8>, E> {
        STANDARD
            .decode(text)
            .map_err(|error| E::custom(format!("not base64: {error}")))
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Buffer(#[serde(with = "super")] Vec<u8>);

    #[rstest]
    #[case::empty(&[], "\"\"")]
    #[case::one(&[0xff], "\"/w==\"")]
    #[case::many(b"RIFF", "\"UklGRg==\"")]
    fn bytes_go_out_as_base64_and_back(#[case] bytes: &[u8], #[case] json: &str) {
        let buffer = Buffer(bytes.to_vec());
        assert_eq!(serde_json::to_string(&buffer).expect("serializes"), json);
        assert_eq!(
            serde_json::from_str::<Buffer>(json).expect("and back"),
            buffer
        );
    }

    #[rstest]
    #[case::not_base64("\"#\"")]
    #[case::numbers("[1,2]")]
    fn a_string_that_is_not_base64_is_refused(#[case] json: &str) {
        assert!(serde_json::from_str::<Buffer>(json).is_err());
    }
}
