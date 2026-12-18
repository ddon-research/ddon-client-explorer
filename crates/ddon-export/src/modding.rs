//! Pure modding helpers: document and import validation, resource reference integrity checks,
//! field-level JSON diffs, tolerance checks for round-tripped entries, and atomic in-memory
//! archive patching.
//!
//! Nothing here touches the file system or the process environment: callers pass archive bytes,
//! edited payloads, and a [`ddon_client::resolve::Resolver`] where reference lookup is needed.

pub mod archive;
pub mod buffer;
pub mod diff;
mod error;
pub mod references;
pub mod validate;

pub use error::{ApplyError, ModdingError};
