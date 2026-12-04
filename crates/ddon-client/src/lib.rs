//! Dragon's Dogma Online's client storage, over the resource schema it re-exports
//! (`ddon-schema`, whose kernel is `ddon-schema-api`): every module of the schema is reachable
//! here by its name.
//!
//! - [`container`], the archives (ARC, ARCC and ARCS) that hold the files
//! - [`deps`], the resources a file names that load with it
//! - [`enrich`], names for a document's stage numbers and quest ids
//! - [`pose`], a model posed by a motion

pub mod container;
pub mod deps;
pub mod enrich;
pub mod pose;

pub use ddon_schema::core;
pub use ddon_schema::*;
