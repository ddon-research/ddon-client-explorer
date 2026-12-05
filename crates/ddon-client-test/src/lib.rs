//! What the Dragon's Dogma Online client crates' tests share. A dev-dependency only.
//!
//! - [`round_trip`]: a class's model through both layouts and JSON, a file's words, a field
//!   table's rows and a file of another version.
//! - [`fixture`]: files written with the schema: a texture, a material file, a resource
//!   archive, a model with its effect file, a collision mesh; with the feature `model`, a
//!   model's glTF export and import, the colour mask's effect and material file, and motion
//!   and camera lists with their glTF documents.
//! - [`client`]: a synthetic client held in memory: archives written by the archive writer,
//!   loose files and a version list, as a [`MemorySource`](ddon_client::source::MemorySource)
//!   or as the files of an install folder.
//! - `scene`, with the feature `model`: what an exported glTF document draws, read back.
//! - [`count`]: a byte source that counts its reads and the bytes they give, per file.
//! - [`source`]: the byte-source conformance suite every source passes.
//! - [`conformance`]: what the conformance families share over the client folder
//!   `DDON_CLIENT_DIR` names, each reporting `unavailable` without it.
//!
//! A helper fails the test that calls it by panicking, as a test does.
//!
//! # Example
//!
//! A synthetic client of one archive, read through a counting source:
//!
//! ```
//! use ddon_client::index::{ByteSource, SourceName};
//! use ddon_client_test::client::SyntheticClient;
//! use ddon_client_test::count::Counted;
//! use ddon_client_test::fixture::archive::{ArchiveEntry, texture};
//!
//! let client = SyntheticClient::pc(None).archive(
//!     "obj/m01.arc",
//!     &[ArchiveEntry { path: "obj\\m01\\m01_BM", class: "rTexture", bytes: texture() }],
//! );
//! let source = Counted::new(client.source());
//! let archive = SourceName::Archive("obj/m01.arc".to_owned());
//! let bytes = source.read(&archive)?;
//! assert_eq!(source.tally(&archive).reads, 1);
//! assert_eq!(source.tally(&archive).bytes, bytes.len() as u64);
//! # Ok::<(), std::io::Error>(())
//! ```

#![expect(
    clippy::expect_used,
    clippy::missing_panics_doc,
    reason = "a test kit's helper fails the test that calls it, as a test does"
)]

pub mod client;
pub mod conformance;
pub mod count;
pub mod fixture;
pub mod round_trip;
#[cfg(feature = "model")]
#[expect(
    missing_docs,
    clippy::return_self_not_must_use,
    clippy::should_implement_trait,
    reason = "the scene check's tallies name themselves, and `add` sums two of them"
)]
pub mod scene;
pub mod source;
