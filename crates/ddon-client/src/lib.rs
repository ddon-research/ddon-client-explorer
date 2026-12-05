//! Dragon's Dogma Online's client storage, over the resource schema it re-exports
//! (`ddon-schema`, whose kernel is `ddon-schema-api`): every module of the schema is reachable
//! here by its name.
//!
//! - [`container`], the archives (ARC, ARCC and ARCS) that hold the files
//! - [`deps`], the resources a file names that load with it
//! - [`gui_scene`], a screen drawn in one state: its draw list, masks and blends
//! - [`enrich`], names for a document's stage numbers and quest ids
//! - [`pose`], a model posed by a motion
//! - [`index`], the archives' tables by path and key, read through a byte source
//! - [`resolve`], where a resource another names is found, and the tree of what a file names
//! - [`source`], archives and loose files held in memory

pub mod container;
pub mod deps;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod enrich;
pub mod gui_scene;
pub mod index;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod pose;
pub mod resolve;
pub mod source;

pub use ddon_schema::core;
pub use ddon_schema::*;
