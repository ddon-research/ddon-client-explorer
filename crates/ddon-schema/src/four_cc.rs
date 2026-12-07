//! A four-character code's serde form: a RIFF chunk id (`fmt `, `data`, `smpl`) as the text of
//! its four bytes, each byte one character (ISO 8859-1), so any id reads back as its bytes.
//! Reading refuses a string that is not four characters, or one with a character past U+00FF.
//!
//! A field opts in with `#[serde(with = "crate::four_cc")]`.

use schemars::{Schema, SchemaGenerator, json_schema};
use serde::de::{self, Deserializer, Visitor};
use serde::ser::Serializer;
use std::fmt;

/// The form's JSON Schema: a string of four characters up to U+00FF.
pub(crate) fn json_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({
        "description": "A four-character code: its four bytes as characters U+0000 to U+00FF",
        "type": "string",
        "pattern": "^[\\u0000-\\u00ff]{4}$"
    })
}

/// The code's bytes as four characters.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `with` passes the field by reference"
)]
pub(crate) fn serialize<S: Serializer>(code: &[u8; 4], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(
        &code
            .iter()
            .map(|&byte| char::from(byte))
            .collect::<String>(),
    )
}

/// The bytes of a four-character string.
pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<[u8; 4], D::Error> {
    deserializer.deserialize_str(FourCc)
}

struct FourCc;

impl Visitor<'_> for FourCc {
    type Value = [u8; 4];

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a four-character code, each character up to U+00FF")
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<[u8; 4], E> {
        let bytes = text
            .chars()
            .map(u8::try_from)
            .collect::<Result<Vec<u8>, _>>()
            .map_err(|_| E::custom(format!("{text:?} has a character past U+00FF")))?;
        <[u8; 4]>::try_from(bytes)
            .map_err(|_| E::custom(format!("{text:?} is not four characters")))
    }
}
