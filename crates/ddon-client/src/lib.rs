//! Dragon's Dogma Online's client storage, over the resource schema it re-exports
//! (`ddon-schema`, whose kernel is `ddon-schema-api`): every module of the schema is reachable
//! here by its name.
//!
//! - [`container`], the archives (ARC, ARCC and ARCS) that hold the files
//! - [`deps`], the resources a file names that load with it
//! - [`gui_scene`], a screen drawn in one state: its draw list, masks and blends
//! - [`enrich`], names for a document's stage numbers and quest ids
//! - [`event`], an event's timelines, units, and dependency completeness report
//! - [`pose`], a model posed by a motion
//! - [`index`], the archives' tables by path and key, read through a byte source
//! - [`names`], the names of the client's ids, a row per id
//! - [`resolve`], where a resource another names is found, and the tree of what a file names
//! - [`source`], archives and loose files held in memory
//! - [`stage_events`], event calls extracted from a stage's AI FSMs
//!
//! An archive written with one entry and read back:
//!
//! ```
//! use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
//!
//! # fn main() -> Result<(), ddon_client::container::ContainerError> {
//! let mut archive = ResourceArchive::new(Ciphering::Plain);
//! let name = EntryName { path: "ui\\font", type_id: 0x1234, quality: 2 };
//! archive.entries.push(Entry::new(name, b"the file's bytes")?);
//! archive.relayout()?;
//! let cipher = Cipher::pc()?;
//! let bytes = Archive::Resources(archive).write(&cipher)?;
//!
//! match Archive::read(&bytes, &cipher)? {
//!     Archive::Resources(read) => {
//!         assert_eq!(read.entries[0].inflate()?.data, b"the file's bytes");
//!     }
//!     Archive::Ids(_) => panic!("an ARC file is a resource archive"),
//! }
//! # Ok(())
//! # }
//! ```

pub mod container;
pub mod deps;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod enrich;
pub mod event;
pub mod gui_scene;
pub mod index;
pub mod names;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod pose;
pub mod resolve;
pub mod savedata;
pub mod server_catalog;
pub mod shader_enum;
pub mod shader_reach;
pub mod shader_reverse;
pub mod shader_solve;
pub mod source;
pub mod stage_events;

pub use ddon_schema::core;
pub use ddon_schema::*;
