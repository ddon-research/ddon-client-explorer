//! Dragon's Dogma Online client files exported for a reader.
//!
//! Each format is a feature of its own, none on by default:
//!
//! - `document` (`document`): a resource's values as a JSON or YAML document, with their
//!   names from the client's files beside them; a mod's manifest and its JSON Schema.
//! - `font` (`font`): a GUI or browser font as an AngelCode BMFont with PNG pages, and back;
//!   its pages as RGBA with their glyphs' rectangles.
//! - `model` (`model`): a model as a glTF document with its textures as PNG images and a
//!   sidecar of what glTF has no place for, and back; motion lists, camera lists and collision
//!   files as glTF; the parts of a character assembled into one scene. A model's files are
//!   found through the client's routes one reference at a time, its whole dependency tree only
//!   on request.
//! - `gui` (`gui`): a screen's draw list drawn into an RGBA image.
//! - `shader` (`shader`): a Direct3D 9 shader model 3 program translated into a naga module,
//!   checked by naga's validator and written as WGSL.
//! - `sound` (`sound`): a sound's samples as 16-bit PCM, whole or block by block from a
//!   reader.
//! - `texture` (`texture`): an rTexture's pixels as a DDS file, RGBA images per mip level and
//!   array layer, or PNG files, and a texture with its pixels from them.
//!
//! The crate reads the client through `ddon-client`, never the file system: a caller gives
//! the bytes and takes the output, whole or through a [`sink::Sink`] that puts each file in a
//! folder the caller writes or in memory ([`sink::MemorySink`]).
//!
//! ```
//! use ddon_export::sink::{File, MemorySink, Part, Sink};
//!
//! # fn main() -> std::io::Result<()> {
//! let mut sink = MemorySink::new();
//! sink.put(&File { part: Part::Image, name: "page0.png", bytes: b"png" })?;
//! assert_eq!(sink.bytes("page0.png"), Some(&b"png"[..]));
//! # Ok(())
//! # }
//! ```

#[cfg(feature = "model")]
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod camera;
#[cfg(feature = "model")]
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod collision;
#[cfg(feature = "document")]
pub mod convo_graph;
#[cfg(feature = "document")]
pub mod document;
#[cfg(feature = "document")]
pub mod edit_ledger;
#[cfg(feature = "model")]
pub mod enemy;
#[cfg(feature = "model")]
pub mod event;
#[cfg(feature = "font")]
pub mod font;
#[cfg(feature = "model")]
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod gltf_builder;
pub mod gltf_read;
#[cfg(feature = "gui")]
pub mod gui;
#[cfg(feature = "gui")]
pub mod gui_raster;
#[cfg(feature = "gui")]
pub mod map_stitch;
#[cfg(feature = "document")]
pub mod mod_manifest;
#[cfg(all(feature = "document", feature = "model"))]
pub mod modding;
#[cfg(feature = "model")]
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod model;
#[cfg(feature = "model")]
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod motion;
#[cfg(feature = "model")]
pub mod navmesh;
#[cfg(feature = "model")]
pub mod npc;
#[cfg(feature = "model")]
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
pub mod scene;
#[cfg(feature = "shader")]
pub mod shader;
#[cfg(feature = "shader")]
mod shader_bind;
pub mod sink;
#[cfg(feature = "sound")]
pub mod sound;
#[cfg(feature = "model")]
pub mod stage;
#[cfg(feature = "texture")]
pub mod texture;

/// The SHA-256 digest of `data`, encoded as lowercase hexadecimal.
#[cfg(feature = "texture")]
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    base16ct::lower::encode_string(&Sha256::digest(data))
}
