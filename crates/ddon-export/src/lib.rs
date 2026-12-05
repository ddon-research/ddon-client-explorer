//! Dragon's Dogma Online client files exported for a reader.
//!
//! Each format is a feature of its own, none on by default:
//!
//! - `document` (`document`): a resource's values as a JSON or YAML document, with their
//!   names from the client's files beside them.
//!
//! The crate reads the client through `ddon-client`, never the file system: a caller gives
//! the bytes and takes the output.

#[cfg(feature = "document")]
pub mod document;
