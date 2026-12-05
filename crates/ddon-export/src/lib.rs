//! Dragon's Dogma Online client files exported for a reader.
//!
//! Each format is a feature of its own, none on by default:
//!
//! - `document` (`document`): a resource's values as a JSON or YAML document, with their
//!   names from the client's files beside them.
//! - `font` (`font`): a GUI or browser font as an AngelCode BMFont with PNG pages, and back;
//!   its pages as RGBA with their glyphs' rectangles.
//! - `sound` (`sound`): a sound's samples as 16-bit PCM, whole or block by block from a
//!   reader.
//! - `texture` (`texture`): an rTexture's pixels as a DDS file, RGBA images per mip level and
//!   array layer, or PNG files, and a texture with its pixels from them.
//!
//! The crate reads the client through `ddon-client`, never the file system: a caller gives
//! the bytes and takes the output.

#[cfg(feature = "document")]
pub mod document;
#[cfg(feature = "font")]
pub mod font;
#[cfg(feature = "sound")]
pub mod sound;
#[cfg(feature = "texture")]
pub mod texture;
