//! A four-byte XOR key's serde form: the little-endian word of its bytes, so a stream's key is
//! one number. The key's byte `i & 3` is the word's byte `i & 3`, least significant first.
//!
//! A field opts in with `#[serde(with = "crate::key_word")]`.

use schemars::{Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serializer};

/// The form's JSON Schema: an unsigned 32-bit integer.
pub(crate) fn json_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({
        "description": "A four-byte key as its little-endian word",
        "type": "integer",
        "format": "uint32",
        "minimum": 0,
        "maximum": u32::MAX
    })
}

/// The key as its little-endian word.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `with` passes the field by reference"
)]
pub(crate) fn serialize<S: Serializer>(key: &[u8; 4], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_u32(u32::from_le_bytes(*key))
}

/// The key of a little-endian word.
pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<[u8; 4], D::Error> {
    u32::deserialize(deserializer).map(u32::to_le_bytes)
}
